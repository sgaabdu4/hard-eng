#!/bin/sh
set -eu
cd "$(dirname "$0")"
unset RULE_VARIANTS
part=0

lint() {
    cargo fmt --all --check
    cargo clippy --locked --all-targets -- -D warnings

    if git ls-files -co --exclude-standard -z -- '*.rs' |
        xargs -0 -r grep -nE '#!?\[(allow|expect|ignore|rustfmt::skip)|cfg_attr\([^)]*(allow|expect|ignore)'; then
        echo "gate: a switch-off attribute is refused. Fix the code." >&2
        exit 1
    fi
}

# Every test file that cargo knows goes to one part, the longest first, each to the part with the least work.
files_of_part() {
    metadata=$(cargo metadata --locked --no-deps --format-version 1) || return
    names=$(printf '%s\n' "$metadata" | grep -o '"kind":\["test"\][^}]*' | sed 's/.*"name":"\([^"]*\)".*/\1/')
    if [ -z "$names" ]; then
        echo "gate: cargo names no test file." >&2
        return 1
    fi
    printf 'library\n%s\n' "$names" | awk 'NR == FNR { seconds[$2] = $1; next } { print ($1 in seconds ? seconds[$1] : 3), $1 }' tests/seconds.txt - |
        LC_ALL=C sort -k1,1nr -k2 |
        awk -v part="$1" -v parts="$2" '
            {
                least = 1
                for (i = 2; i <= parts; i++) if (load[i] < load[least]) least = i
                load[least] += $1
                if (least == part) print ($2 == "library" ? "--lib --bins" : "--test " $2)
            }'
}

tests() {
    listed=$(cargo test --locked "$@" -- --list --format terse | grep -c ': test$' || true)
    if [ "$listed" -eq 0 ]; then
        echo "gate: no test is listed. At least one real test must run." >&2
        exit 1
    fi
    guard=$(mktemp -d)
    trap 'rm -rf -- "$guard" 2>/dev/null || :' EXIT
    export HARD_ENG_TEST_DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
    export HARD_ENG_TEST_GUARD="$guard"
    export XDG_DATA_HOME="$guard"
    status=0
    cargo test --locked "$@" || status=$?
    if [ "$part" -eq 1 ] && [ "$status" -eq 0 ]; then
        cargo test --locked --doc || status=$?
    fi
    entries=
    for entry in "$guard"/* "$guard"/.[!.]* "$guard"/..?*; do
        [ -e "$entry" ] || [ -L "$entry" ] || continue
        entries="$entries ${entry##*/}"
    done
    if [ -n "$entries" ]; then
        names=$(printf '%s' "${entries# }" | tr '\r\n' '??')
        printf 'gate: a test used the shared data folder (%s). Give it a private XDG_DATA_HOME.\n' "$names" >&2
        if [ -f "$guard/accessed" ] && [ ! -L "$guard/accessed" ]; then
            cat "$guard/accessed" >&2
        fi
        exit 1
    fi
    exit "$status"
}

case "$#:${1:-}:${2:-}" in
    0::)
        lint
        tests
        ;;
    1:lint:) lint ;;
    2:tests:[1-9]/[1-9])
        part=${2%/*}
        parts=${2#*/}
        files=$(files_of_part "$part" "$parts")
        if [ "$part" -gt "$parts" ] || [ -z "$files" ]; then
            echo "gate: part $2 holds no test." >&2
            exit 2
        fi
        tests $files
        ;;
    *)
        echo "usage: gate.sh [lint | tests <part>/<parts>]" >&2
        exit 2
        ;;
esac
