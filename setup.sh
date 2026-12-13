#!/bin/sh
set -eu
if [ "$#" -eq 0 ] || [ "$1" = "--new" ] || [ "$1" = "--take-update" ]; then
    if [ "${1-}" = "--take-update" ]; then
        if [ "$#" -gt 1 ]; then
            echo "--take-update cannot be combined with other options." >&2
            exit 1
        fi
        if [ ! -f "$PWD/.hooks/hard-eng-source.json" ]; then
            echo "--take-update requires an existing Hard Eng install (.hooks/hard-eng-source.json)." >&2
            exit 1
        fi
    elif [ "${1-}" = "--new" ]; then
        for arg in "$@"; do
            if [ "$arg" = "--take-update" ]; then
                echo "--take-update cannot be combined with --new." >&2
                exit 1
            fi
        done
    fi
    temporary=$(mktemp -d)
    trap 'rm -rf "$temporary"' EXIT HUP INT TERM
    git clone --quiet --depth 1 --branch main https://github.com/sgaabdu4/hard-eng.git "$temporary/source"
    revision=$(uv run --project "$temporary/source" --locked --no-dev python -I -c 'import sys; sys.path.insert(0, sys.argv[1]); from update import latest_verified; print(latest_verified("") or sys.exit("No CI-verified Hard Eng revision is available; nothing installed."))' "$temporary/source/.hooks")
    git -C "$temporary/source" fetch --quiet --depth 1 origin "$revision"
    git -C "$temporary/source" checkout --quiet --detach "$revision"
    git -C "$temporary/source" submodule update --init --recursive --depth=1 --quiet
    sh "$temporary/source/setup.sh" "$temporary/source" "$@"
elif [ "${1#-}" != "$1" ]; then
    echo "Unknown option: $1" >&2
    exit 1
elif [ -f "$PWD/.hooks/hard-eng-source.json" ]; then
    source=$1
    shift
    if [ "$#" -gt 1 ] || { [ "$#" -eq 1 ] && [ "$1" != "--take-update" ]; }; then
        echo "Unsupported option for an installed repository: $*" >&2
        exit 1
    fi
    uv run --project "$source" --locked --no-dev python -I -c 'import subprocess, sys
from pathlib import Path
sys.path.insert(0, sys.argv[1])
from update_runner import locked_update
try:
    print(locked_update(Path.cwd(), repair=True, **({"take_update": True} if sys.argv[2:] else {})))
except (OSError, TypeError, ValueError, subprocess.SubprocessError) as error:
    sys.exit(str(error))' "$source/.hooks" "$@"
else
    source=$1
    shift
    for arg in "$@"; do
        if [ "$arg" = "--take-update" ]; then
            echo "--take-update requires an existing Hard Eng install (.hooks/hard-eng-source.json)." >&2
            exit 1
        fi
    done
    uv run --project "$source" --locked --no-dev python "$source/setup.py" "$PWD" "$@"
fi
