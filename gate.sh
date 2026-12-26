#!/bin/sh
set -eu
cd "$(dirname "$0")"
unset RULE_VARIANTS
# A caller can name a repository in these; no test may write to it.
unset $(git rev-parse --local-env-vars)
# The joins of a batch need this Git, so with an older one many tests fail and none says why.
least=2.45
found=$(git --version | sed 's/^git version //')
if [ "$(printf '%s\n' "$least" "$found" | sort -t . -k1,1n -k2,2n | head -n 1)" != "$least" ]; then
    echo "gate: this is Git $found. The tests need Git $least or later." >&2
    exit 1
fi
# This file mostly waits for a browser, so it runs beside the others.
waits=screen_browser
keep=
# These hold the program to a time. The parts of GitHub start a program that builds fast, so a part of its own runs these with an optimized one.
timed='check::alarms::correct_code_of_a_large_size_is_judged_in_a_time_that_grows_with_its_size
check::alarms::many_lines_with_exceptions_are_judged_in_a_time_that_grows_with_their_number
guard::many_values_do_not_slow_the_guard
screen_layout::the_measure_time_grows_in_line_with_the_page
settled::the_first_check_starts_its_jobs_before_it_has_read_the_installed_files'
# The parts use a small build of the browser. That part looks at every kind of page fault, and at sound pages, once more in the whole one.
whole_browser='screen_browser::a_clean_page_of_each_kind_has_no_finding
screen_browser::a_planted_fault_of_each_kind_is_a_new_finding'

# Reads each file as one line, because an attribute can stand on several.
switch_offs='
    function judge() {
        gap = "([ \n]|/[*]([^*]|[*]+[^*/])*[*]+/|//[^\n]*\n)*"
        if (match(text, "#" gap "!?" gap "[[]" gap "(allow|expect|ignore|rustfmt::skip)|cfg_attr" gap "[(][^]]*[] \n(,/](allow|expect|ignore)[] \n(,=)/]"))
            print name ": " substr(text, RSTART, RLENGTH)
        text = ""
    }
    FNR == 1 { judge(); name = FILENAME }
    { text = text "\n" $0 }
    END { judge() }'

lint() {
    cargo fmt --all --check
    cargo clippy --locked --all-targets -- -D warnings

    # A file that is gone, or a link to nowhere, must not stop the reading of the others.
    found=$(git ls-files -co --exclude-standard -z -- '*.rs' | LC_ALL=C JUDGE="$switch_offs" xargs -0 sh -c '
        for file; do
            shift
            [ ! -f "$file" ] || set -- "$@" "./$file"
        done
        [ "$#" = 0 ] || exec awk "$JUDGE" "$@"' sh)
    if [ -n "$found" ]; then
        printf '%s\ngate: a switch-off attribute is refused. Fix the code.\n' "$found" >&2
        exit 1
    fi
    listed_files
}

# Each test file stands directly in tests/, in the one program and in the table of times, and each name there has its file.
listed_files() {
    names=$(for file in tests/*.rs; do [ ! -e "$file" ] || basename "$file" .rs; done | LC_ALL=C sort)
    for file in tests/*/main.rs; do
        [ -e "$file" ] && [ "$file" != tests/all/main.rs ] || continue
        echo "gate: no part runs $file. Put its tests in a file directly in tests/." >&2
        exit 1
    done
    [ -n "$names" ] || return 0
    for list in tests/all/main.rs tests/seconds.txt; do
        case $list in
            *.rs) found=$(sed -n 's/^mod \(.*\);$/\1/p' "$list" | LC_ALL=C sort) ;;
            *) found=$(sed 's/^[0-9]* //' "$list" | LC_ALL=C sort) ;;
        esac
        if [ "$names" != "$found" ]; then
            other=$(printf '%s\n' "$names" "$found" | LC_ALL=C sort | uniq -c | awk '$1 != 2 { print $2 }')
            echo "gate: $list must hold each file of tests/ one time. Look at: $other" >&2
            exit 1
        fi
    done
}

# Every test file goes to one part, the longest first, each to the part with the least work.
files_of_part() {
    printf '%s\n' $files | awk 'NR == FNR { seconds[$2] = $1; next } { print ($1 in seconds ? seconds[$1] : 3), $1 }' tests/seconds.txt - |
        LC_ALL=C sort -k1,1nr -k2 |
        awk -v part="$1" -v parts="$2" '
            {
                least = 1
                for (i = 2; i <= parts; i++) if (load[i] < load[least]) least = i
                load[least] += $1
                if (least == part) print $2
            }'
}

# Prints the program that cargo builds from the test code. That code itself is not optimized: it builds in a third of the
# time and starts the real program.
program_of() {
    said=$(cargo rustc --locked --profile test --message-format json-render-diagnostics "$@" -- -C opt-level=0) || return
    printf '%s\n' "$said" | jq -ers '
        [.[] | select(.reason == "compiler-artifact" and .profile.test and .executable != null) | .executable]
        | select(length == 1) | .[0]' || { echo "gate: cargo did not name the program of $*." >&2; return 1; }
}

# Runs a command with an empty data folder that must stay empty, and with a scratch folder of its own that goes after a pass.
guarded() {
    scratch=${CARGO_TARGET_DIR:-$PWD/target}/tmp
    mkdir -p "$scratch"
    tests/sweep.sh "$scratch"
    scratch=$scratch/run.$$
    export HARD_ENG_TEST_SCRATCH="$scratch"
    guard=$(mktemp -d)
    other=
    trap '[ -z "$other" ] || { kill "$other"; wait "$other"; } 2>/dev/null || :; rm -rf -- "$guard" "$guard.beside" "$guard.digests" 2>/dev/null || :' EXIT
    trap 'exit 130' INT
    trap 'exit 143' TERM
    export HARD_ENG_TEST_DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
    export HARD_ENG_TEST_GUARD="$guard"
    export HARD_ENG_TEST_DIGESTS="$guard.digests"
    export XDG_DATA_HOME="$guard"
    status=0
    "$@" || status=$?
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
    if [ "$status" = 0 ] && [ -z "$keep" ] && [ -d "$scratch" ]; then
        find "$scratch" -type d ! -perm -700 -exec chmod u+rwx {} \;
        rm -rf -- "$scratch"
    fi
    exit "$status"
}

# The tests inside src/.
library() {
    made=$(program_of --lib) || exit 1
    (guarded "$made")
}

# All files of tests/ are one program, so they are built and linked one time. Its tests are named "<file>::<test>".
# The tests of the examples and of src/main.rs need the optimized library, which is built here.
build() {
    cargo test --locked --doc
    (guarded cargo test --locked --bin hard-eng)
    made=$(program_of --test all) || exit 1
    mkdir -p "$1"
    cp "$made" "$1/all"
}

run_named() {
    beside=$(printf '%s\n' "$names" | grep "^$waits::" || true)
    names=$(printf '%s\n' "$names" | grep -v "^$waits::" || true)
    ended=0
    if [ -n "$beside" ]; then
        "$1" --exact --test-threads=9 $beside >"$guard.beside" 2>&1 &
        other=$!
    fi
    if [ -n "$names" ]; then
        "$1" --exact $names || ended=$?
    fi
    if [ -n "$beside" ]; then
        wait "$other" || ended=$?
        other=
        cat "$guard.beside"
    fi
    return "$ended"
}

listed() {
    listed=$("$1/all" --list --format terse) || exit 1
    names=$(printf '%s\n' "$listed" | sed -n 's/: test$//p')
    if [ -z "$names" ]; then
        echo "gate: no test is listed. At least one real test must run." >&2
        exit 1
    fi
}

timed() {
    listed "$1"
    wanted=$(printf '%s\n' "$timed" "$whole_browser" | LC_ALL=C sort)
    names=$(printf '%s\n' "$names" | grep -Fx "$wanted" | LC_ALL=C sort)
    if [ "$names" != "$wanted" ]; then
        echo "gate: a test that gate.sh names in \`timed\` or \`whole_browser\` is gone." >&2
        exit 1
    fi
    guarded run_named "$1/all"
}

# The test files of one part.
find_part() {
    listed "$3"
    files=$(printf '%s\n' "$names" | sed 's/::.*//' | LC_ALL=C sort -u)
    mine=$(files_of_part "$1" "$2")
    if [ -z "$mine" ]; then
        echo "gate: part $1/$2 holds no test." >&2
        exit 2
    fi
}

tests() {
    find_part "$@"
    names=$(printf '%s\n' "$names" | MINE="$mine" awk -F '::' '
        BEGIN { split(ENVIRON["MINE"], list, "\n"); for (i in list) mine[list[i]] = 1 }
        $1 in mine')
    [ "$2" = 1 ] || names=$(printf '%s\n' "$names" | grep -Fxv "$timed")
    # GitHub throws the machine of a part away, so nothing waits there up to 30 seconds for a removal.
    keep=${GITHUB_ACTIONS:-}
    guarded run_named "$3/all"
}

case "$#:${1:-}:${2:-}" in
    0::)
        (lint)
        (library)
        programs=$(mktemp -d)
        trap 'rm -rf -- "$programs"' EXIT
        (build "$programs")
        (tests 1 1 "$programs")
        ;;
    1:lint:) lint ;;
    1:library:) library ;;
    2:build:?*) build "$2" ;;
    2:timed:?*) timed "$2" ;;
    3:tests:[1-9]/[1-9] | 3:tests:[1-9]/[1-9][0-9] | 3:tests:[1-9][0-9]/[1-9][0-9] | \
        3:files:[1-9]/[1-9] | 3:files:[1-9]/[1-9][0-9] | 3:files:[1-9][0-9]/[1-9][0-9])
        part=${2%/*}
        parts=${2#*/}
        if [ "$part" -gt "$parts" ]; then
            echo "gate: there is no part $2." >&2
            exit 2
        fi
        if [ "$1" = files ]; then
            find_part "$part" "$parts" "$3"
            printf '%s\n' "$mine"
        else
            tests "$part" "$parts" "$3"
        fi
        ;;
    *)
        echo "usage: gate.sh [lint | library | build <folder> | tests <part>/<parts> <folder> | files <part>/<parts> <folder> | timed <folder>]" >&2
        exit 2
        ;;
esac
