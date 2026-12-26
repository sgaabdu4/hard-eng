#!/usr/bin/env bash
# Written by `hard-eng install`. The jobs `check` and `verify` of .he/gitlab-ci.yml start it with their name.
set -euo pipefail
COMMAND=$1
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

# A later start by hand reads which commit of the branch passed last.
passed() {
    mkdir -p hard-eng-records
    echo "$CI_COMMIT_SHA" >hard-eng-records/commit
}

# The commit that the last pipeline of this branch with no failed job judged. Its job left the name.
last_passed() {
    local said
    # It follows no redirect, which would take the token to another host.
    said=$(curl -fsS --retry 3 --header "JOB-TOKEN: $CI_JOB_TOKEN" \
        "$CI_API_V4_URL/projects/$CI_PROJECT_ID/jobs/artifacts/${CI_COMMIT_REF_NAME//\//%2F}/raw/hard-eng-records/commit?job=$COMMAND") || return
    [[ $said =~ ^[0-9a-f]{40,64}$ ]] || return
    git merge-base --is-ancestor "$said" HEAD || return
    echo "$said"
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
elif [ "$CI_PIPELINE_SOURCE" != push ]; then
    if ! base=$(last_passed); then
        echo "hard-eng: GitLab names no commit of this branch that passed before, so there is nothing to compare a start by hand with, and nothing was judged. Next step: open the pipeline of the last push and retry the job that you need." >&2
        exit 1
    fi
    if [ "$base" = "$CI_COMMIT_SHA" ]; then
        echo "hard-eng: \`$COMMAND\` passed for this commit before, so it leaves nothing to judge."
        passed
        exit 0
    fi
    tools
    prepare
else
    base=$CI_COMMIT_BEFORE_SHA
    # GitLab names zeros before the first push of a branch.
    if [ -z "${base//0/}" ]; then
        echo "hard-eng: this is the first push of the branch, so there is no commit to compare it with, and nothing was judged. Next step: open a merge request, or push again; both are judged. .he/hard-eng whole judges each file." >&2
        exit 1
    fi
    .he/hard-eng tools install bun
    prepare
    # Without an answer the job runs.
    said=$(.he/hard-eng stage --root . --base "$base" --base-branch "$CI_COMMIT_BRANCH" | tee /dev/stderr) || said=
    case ", ${said##*parts: }," in
        *", $COMMAND covered,"* | *", $COMMAND nothing,"*)
            echo "hard-eng: this push leaves \`$COMMAND\` nothing to judge: it is proved already, or no file is in its reach."
            passed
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
if [ "$CI_PIPELINE_SOURCE" != merge_request_event ]; then passed; fi
