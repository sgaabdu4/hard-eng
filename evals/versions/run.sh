#!/bin/sh
# run.sh changed <base>: says `version=new` when the version of Cargo.toml differs from the one at the base, else `version=same`.
# run.sh compare <program> <repository> <work folder>: compares the program with the newest public one.
set -eu
cd "$(dirname "$0")/../.."

version_of() {
    sed -n 's/^version = "\([0-9.]*\)"$/\1/p' | head -n 1
}

case "$#:${1:-}" in
2:changed)
    old=$(git show "$2:Cargo.toml" | version_of)
    new=$(version_of <Cargo.toml)
    if [ -z "$old" ] || [ -z "$new" ]; then
        echo "versions: Cargo.toml names no version here or at $2" >&2
        exit 1
    fi
    if [ "$old" = "$new" ]; then echo version=same; else echo version=new; fi
    ;;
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
    git log --format=%B "hard-eng-$old..HEAD" >"$work/messages"
    python3 -I -B -u evals/versions/compare.py --old "$work/hard-eng-$old" --new "$program" \
        --old-tools "$work/old-tools.json" --accepted "$work/messages" \
        --repository "$repository" --work "$work/run" --out "$work/numbers.json"
    ;;
*)
    echo "usage: run.sh changed <base> | compare <program> <repository> <work folder>" >&2
    exit 2
    ;;
esac
