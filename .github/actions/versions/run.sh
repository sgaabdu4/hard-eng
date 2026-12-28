#!/bin/sh
# run.sh compare <program> <repository> <work folder>: compares the program with the newest public one.
# It starts in the checkout of the change. The judge is the folder of this file, and `ci.yml` takes that from the newest public version.
# A change of this folder is left to a person, as `decide` does with all that judges a request.
set -eu
judge=$(cd "$(dirname "$0")" && pwd)

case "$#:${1:-}" in
4:compare)
    program=$2 repository=$3 work=$4
    from=https://github.com/sgaabdu4/hard-eng/releases
    mkdir -p "$work"
    get() {
        curl --fail --silent --show-error --location --retry 3 --output "$work/$1" "$2"
    }
    # The version before this one can be merged and not yet public, so the newest public one says its own number.
    get hard-eng.lock "$from/latest/download/hard-eng.lock"
    old=$(sed -n 's|^linux-x64 .*/hard-eng-\([0-9.]*\)-linux-x64\.gz$|\1|p' "$work/hard-eng.lock")
    if [ -z "$old" ]; then
        echo "versions: the lock of the newest public version names no program for this machine" >&2
        exit 1
    fi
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
    echo "usage: run.sh compare <program> <repository> <work folder>" >&2
    exit 2
    ;;
esac
