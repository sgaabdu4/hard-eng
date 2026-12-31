#!/usr/bin/env bash
# Written by `hard-eng install`. The jobs `check` and `verify` of .he/gitlab-ci.yml start it with their name.
set -euo pipefail
COMMAND=$1
# Hard Eng ends red, with the part that took the time, 3 minutes before the job's own limit: GitLab would cancel it with no word.
# GitLab gives that limit, the smaller of the job's timeout and the runner's, in seconds from the job's start. Else the hour of gitlab-ci.yml.
# GNU date first, then the date of busybox images; else the start of this script.
started=$(date -d "${CI_JOB_STARTED_AT:-now}" +%s 2>/dev/null ||
    date -u -D '%Y-%m-%dT%H:%M:%SZ' -d "${CI_JOB_STARTED_AT:-}" +%s 2>/dev/null || date +%s)
case ${CI_JOB_TIMEOUT:-} in '' | 0* | *[!0-9]*) limit=3600 ;; *) limit=$CI_JOB_TIMEOUT ;; esac
# A limit of 6 minutes or less keeps half of it.
margin=180
[ "$limit" -gt 360 ] || margin=$((limit / 2))
export HARD_ENG_UNTIL=$((started + limit - margin))
work=$(mktemp -d)
data=${XDG_DATA_HOME:-$HOME/.local/share}/hard-eng
cached=.hard-eng-cache

need() {
    local program package missing=()
    for program in "$@"; do
        package=$program
        case $program in xz) package=xz-utils ;; esac
        command -v "$program" >/dev/null || missing+=("$package")
    done
    if [ "${#missing[@]}" -eq 0 ]; then return; fi
    if [ "$(id -u)" -ne 0 ] || ! command -v apt-get >/dev/null; then
        echo "hard-eng: the image of this job lacks ${missing[*]}. Next step: take an image that holds them." >&2
        exit 1
    fi
    apt-get update -qq
    apt-get install -qq -y --no-install-recommends "${missing[@]}" >/dev/null
}

# Runs the lines of its input in a shell of their own. A line that fails ends the job.
step() {
    echo "hard-eng: $1"
    cat >"$work/step.sh"
    : >"$work/path"
    RUNNER_TEMP=$work GITHUB_PATH=$work/path bash --noprofile --norc -eo pipefail "$work/step.sh" </dev/null
    local folder
    while IFS= read -r folder; do PATH=$folder:$PATH; done <"$work/path"
}

prepare() {
    :
    # @STEPS@
}

tools() {
    .he/hard-eng tools install
    # @BROWSER@
}

installed() {
    find "$data/tools" -mindepth 2 -maxdepth 2 -type d 2>/dev/null | sort || :
}

# A cache is stored again only when it lacked a tool.
end() {
    local code=$?
    if [ "$code" -ne 0 ]; then echo "hard-eng: the job \`$COMMAND\` failed." >&2; fi
    if [ "$(installed)" != "$before" ]; then
        mkdir -p "$cached"
        cp -R "$data/tools" "$cached/"
    fi
    rm -rf "$work"
    exit "$code"
}

need git curl @NEEDS@
# Each branch can write a cache, so it holds only tools that are checked before they start.
if [ -e "$cached" ] || [ -L "$cached" ]; then
    find "$cached" -type l -delete
    if [ -d "$cached/tools" ]; then
        mkdir -p "$data"
        cp -R "$cached/tools" "$data/"
    fi
    rm -rf "$cached"
fi
before=$(installed)
trap end EXIT

if [ "$CI_PIPELINE_SOURCE" = merge_request_event ]; then
    base=$CI_MERGE_REQUEST_DIFF_BASE_SHA
    tools
    prepare
else
    # It ends with an error where GitLab gives no answer, and says why.
    passed=$(.he/hard-eng stage --last-passed "$COMMAND") || passed=none
    if [ "$passed" = "$CI_COMMIT_SHA" ]; then
        echo "hard-eng: \`$COMMAND\` passed for this commit before, so it leaves nothing to judge."
        exit 0
    fi
    base=$CI_COMMIT_BEFORE_SHA
    if [ "$CI_PIPELINE_SOURCE" != push ]; then
        if [[ $passed == none || $passed == red* ]]; then
            echo "hard-eng: no commit of this branch is known that passed \`$COMMAND\`, so there is nothing to compare a start by hand with, and nothing was judged. Next step: open the pipeline of the last push and retry the job that you need." >&2
            exit 1
        fi
        base=$passed
    elif passed=${passed#red } && [ "$passed" != none ] && [ "$passed" != "$base" ] && git merge-base --is-ancestor "$passed" "$base"; then
        echo "hard-eng: \`$COMMAND\` has not passed for the commit before this push, so it judges what came after $passed."
        base=$passed
    fi
    .he/hard-eng tools install bun
    prepare
    # What an earlier push left unjudged is in no merge request of this one. Without an answer the job runs.
    said=
    if [ "$base" = "$CI_COMMIT_BEFORE_SHA" ]; then
        said=$(.he/hard-eng stage --root . --base "$base" --base-branch "$CI_COMMIT_BRANCH" | tee /dev/stderr) || said=
    fi
    case ", ${said##*parts: }," in
        *", $COMMAND covered,"* | *", $COMMAND nothing,"*)
            echo "hard-eng: this push leaves \`$COMMAND\` nothing to judge: it is proved already, or no file is in its reach."
            exit 0
            ;;
    esac
    tools
fi

if [ "$COMMAND" = check ]; then .he/hard-eng packages refresh --base "$base"; fi
.he/hard-eng "$COMMAND" --base "$base" --records "$work/records"
# @SCRIPTS@
mkdir -p hard-eng-records "$work/records"
kept=$PWD/hard-eng-records
(cd "$work/records" && find . -type f \( -name '*.json' -o -name lcov.info \) -exec cp --parents {} "$kept" \;)
