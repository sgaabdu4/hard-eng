#!/bin/sh
set -eu
cd "$(dirname "$0")"
unset RULE_VARIANTS
# This file mostly waits for a browser, so it runs beside the others.
waits=screen_browser

lint() {
    cargo fmt --all --check
    cargo clippy --locked --all-targets -- -D warnings

    if git ls-files -co --exclude-standard -z -- '*.rs' |
        xargs -0 -r grep -nE '#!?\[(allow|expect|ignore|rustfmt::skip)|cfg_attr\([^)]*(allow|expect|ignore)'; then
        echo "gate: a switch-off attribute is refused. Fix the code." >&2
        exit 1
    fi
}

# Every test file goes to one part, the longest first, each to the part with the least work. "library" is the tests inside src/.
files_of_part() {
    printf '%s\n' library $files | awk 'NR == FNR { seconds[$2] = $1; next } { print ($1 in seconds ? seconds[$1] : 3), $1 }' tests/seconds.txt - |
        LC_ALL=C sort -k1,1nr -k2 |
        awk -v part="$1" -v parts="$2" '
            {
                least = 1
                for (i = 2; i <= parts; i++) if (load[i] < load[least]) least = i
                load[least] += $1
                if (least == part) print $2
            }'
}

# All files of tests/ are one program, so they are built and linked one time. Its tests are named "<file>::<test>".
tests() {
    listed=$(cargo test --locked --test all -- --list --format terse) || exit 1
    names=$(printf '%s\n' "$listed" | sed -n 's/: test$//p')
    if [ -z "$names" ]; then
        echo "gate: no test is listed. At least one real test must run." >&2
        exit 1
    fi
    files=$(printf '%s\n' "$names" | sed 's/::.*//' | LC_ALL=C sort -u)
    mine=$(files_of_part "$1" "$2")
    if [ -z "$mine" ]; then
        echo "gate: part $1/$2 holds no test." >&2
        exit 2
    fi
    names=$(printf '%s\n' "$names" | MINE="$mine" awk -F '::' '
        BEGIN { split(ENVIRON["MINE"], list, "\n"); for (i in list) mine[list[i]] = 1 }
        $1 in mine')
    guard=$(mktemp -d)
    trap 'rm -rf -- "$guard" "$guard.beside" 2>/dev/null || :' EXIT
    export HARD_ENG_TEST_DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
    export HARD_ENG_TEST_GUARD="$guard"
    export XDG_DATA_HOME="$guard"
    status=0
    if printf '%s\n' "$mine" | grep -qx library; then
        cargo test --locked --lib --bins || status=$?
        cargo test --locked --doc || status=$?
    fi
    beside=$(printf '%s\n' "$names" | grep "^$waits::" || true)
    names=$(printf '%s\n' "$names" | grep -v "^$waits::" || true)
    if [ -n "$beside" ]; then
        cargo test --locked --test all -- --exact $beside >"$guard.beside" 2>&1 &
        other=$!
    fi
    if [ -n "$names" ]; then
        cargo test --locked --test all -- --exact $names || status=$?
    fi
    if [ -n "$beside" ]; then
        wait "$other" || status=$?
        cat "$guard.beside"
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
        tests 1 1
        ;;
    1:lint:) lint ;;
    2:tests:[1-9]/[1-9])
        part=${2%/*}
        parts=${2#*/}
        if [ "$part" -gt "$parts" ]; then
            echo "gate: there is no part $2." >&2
            exit 2
        fi
        tests "$part" "$parts"
        ;;
    *)
        echo "usage: gate.sh [lint | tests <part>/<parts>]" >&2
        exit 2
        ;;
esac
