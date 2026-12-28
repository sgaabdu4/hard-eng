#!/bin/sh
# run.sh newest: prints the number of the newest public version.
# run.sh compare <program> <repository> <work folder>: compares the program with that one.
# It starts in the checkout of the change. The judge is the folder of this file, and `ci.yml` takes that from the newest public version.
# A change of this folder is left to a person, as `decide` does with all that judges a request.
set -eu
judge=$(cd "$(dirname "$0")" && pwd)

from=https://github.com/sgaabdu4/hard-eng/releases

# A version on trial is public too. The "latest" one of GitHub is only the one that a person approved, so it can be older.
newest() {
    curl --fail --silent --show-error --location --retry 3 --header "Authorization: Bearer $TRIAL_TOKEN" \
        "https://api.github.com/repos/sgaabdu4/hard-eng/releases?per_page=100" >"$1"
    jq -er '[.[] | select(.draft | not) | .tag_name | capture("^hard-eng-(?<version>[0-9]+([.][0-9]+)+)$").version]
        | max_by(split(".") | map(tonumber)) // empty' "$1"
}

case "$#:${1:-}" in
1:newest)
    list=$(mktemp)
    trap 'rm -f -- "$list"' EXIT
    newest "$list"
    ;;
4:compare)
    program=$2 repository=$3 work=$4
    mkdir -p "$work"
    get() {
        curl --fail --silent --show-error --location --retry 3 --output "$work/$1" "$2"
    }
    old=$(newest "$work/releases.json")
    get hard-eng.lock "$from/download/hard-eng-$old/hard-eng.lock"
    get "hard-eng-$old.gz" "$from/download/hard-eng-$old/hard-eng-$old-linux-x64.gz"
    sum=$(sha256sum "$work/hard-eng-$old.gz" | cut -d ' ' -f 1)
    if ! grep -q "^linux-x64 .*$sum" "$work/hard-eng.lock"; then
        echo "versions: the public program of $old does not have the checksum of its lock" >&2
        exit 1
    fi
    gunzip -c "$work/hard-eng-$old.gz" >"$work/hard-eng-$old"
    chmod 755 "$work/hard-eng-$old" "$program"
    git show "hard-eng-$old:tools.lock.json" >"$work/old-tools.json"
    # Python finds the second file of the judge beside the first one, and nothing of the checkout.
    python3 -E -s -B -u "$judge/compare.py" --old "$work/hard-eng-$old" --new "$program" \
        --old-tools "$work/old-tools.json" --more evals/versions/cases.json \
        --repository "$repository" --work "$work/run" --out "$work/numbers.json"
    ;;
*)
    echo "usage: run.sh newest | run.sh compare <program> <repository> <work folder>" >&2
    exit 2
    ;;
esac
