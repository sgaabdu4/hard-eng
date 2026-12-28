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
timed='check::alarms::many_lines_with_exceptions_are_judged_in_a_time_that_grows_with_their_number
guard::many_values_do_not_slow_the_guard
screen_layout::the_measure_time_grows_in_line_with_the_page
settled::the_first_check_starts_its_jobs_before_it_has_read_the_installed_files'
# This one waits a minute for a tool, whatever the program is, so it shares a machine only with the whole browser.
alone='check::alarms::correct_code_of_a_large_size_is_judged_in_a_time_that_grows_with_its_size'
# The parts use a small build of the browser. One machine looks at every kind of page fault, and at sound pages, once more in the whole one.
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
    hidden_tests
    held_rules
    texts_apart
    leftovers
    told_losses
}

# The settings of a person must not change what a list holds.
listed_by_git() {
    git -c color.ui=false -c color.grep=false -c grep.column=false -c grep.patternType=default -c submodule.recurse=false grep "$@"
}

# A block comment and a condition that never holds take tests away without a sign.
hidden_tests() {
    [ -d tests ] || return 0
    found=$(listed_by_git -nE --untracked -e '^ *(#!?\[cfg\( *any\( *\) *\)|/\*)' -- 'tests/*.rs' 'src/*.rs' | grep -v '\*/' || :)
    if [ -n "$found" ]; then
        printf '%s\ngate: tests can go here with no sign. Write a comment with //, a sample with a block comment as one line with \\n, and leave out a condition that never holds.\n' "$found" >&2
        exit 1
    fi
}

# The tests of the files on the disk, or of a commit, each as "<file>::<test>". One with an empty body is none.
tests_of() {
    listed_by_git -n -A9 -e '^ *#\[test\]' "${1:---untracked}" -- tests src | awk '
        function tell() { if (name != "") print name; name = "" }
        name != "" {
            line = $0
            sub(/^.*\.rs-[0-9]+-/, "", line)
            if (line ~ /^ *(Ok\(\(\)\)|\/\/.*)?$/) next
            if (line ~ /^ *}$/) name = ""
            tell()
        }
        /^--$/ { open = 0 }
        /\.rs:[0-9]+: *#\[test\]/ { open = 1; next }
        open && match($0, /fn [a-z0-9_]+/) {
            open = 0
            if ($0 ~ /{ *(Ok\(\(\)\))? *}$/) next
            test = substr($0, RSTART + 3, RLENGTH - 3)
            sub(/(\/mod)?\.rs-.*/, "")
            sub(/.*\//, "")
            name = $0 "::" test
        }
        END { tell() }'
}

# Each rule of RULES.md names tests that exist, or has its question for the reader, or both.
held_rules() {
    [ -e RULES.md ] || return 0
    if [ ! -e .agents/review.md ]; then
        echo "gate: .agents/review.md is not here. It holds the questions of RULES.md for the reader." >&2
        exit 1
    fi
    found=$(tests_of "" | awk -F ' *[|] *' '
        FILENAME == "-" { tests[$0]; next }
        FILENAME == ARGV[2] {
            if (match($0, /^- [0-9]+: ./)) { split($0, part, /[ :]/); asked[part[2]] }
            next
        }
        /^[|] [0-9]+ [|]/ {
            held = 0
            count = split($4, names, /, */)
            for (i = 1; i <= count; i++) {
                name = names[i]
                gsub(/`/, "", name)
                if (name == "reader") {
                    if ($2 in asked) held = 1
                    else print "rule " $2 " has no question in .agents/review.md"
                    delete asked[$2]
                } else if (name in tests) held = 1
                else print "rule " $2 " names " name ", and no test has that name"
            }
            if (!held) print "rule " $2 " is held by nothing"
            next
        }
        /^[|]/ && !/^[|] (#|---) [|]/ { print "this line is no rule: " $0 }
        END { for (rule in asked) print ".agents/review.md asks for rule " rule ", and its row does not say reader" }
    ' - .agents/review.md RULES.md)
    if [ -n "$found" ]; then
        printf '%s\ngate: RULES.md does not hold. Name the test that stops a break, or write reader and its question.\n' "$found" >&2
        exit 1
    fi
}

# AGENTS.md is for the building of Hard Eng, and text/block.md is what each project gets.
texts_apart() {
    [ -e text/block.md ] || return 0
    found=$({
        grep -nE 'cargo|Cargo|gate\.sh|crate|building Hard Eng' text/block.md | sed 's/^/text\/block.md, for projects, tells how to build Hard Eng: /' || :
        grep -n '<!-- hard-eng:' AGENTS.md | sed 's/^/AGENTS.md holds the block for projects: /' || :
        awk 'NR == FNR { if (length($0) > 20) lines[$0]; next } $0 in lines { print "in both texts: " $0 }' AGENTS.md text/block.md
        [ "$(wc -c <AGENTS.md)" -lt 2048 ] || echo "AGENTS.md is over 2047 bytes"
    })
    if [ -n "$found" ]; then
        printf '%s\ngate: AGENTS.md is for the building of Hard Eng and text/block.md for each project. Keep them short and apart.\n' "$found" >&2
        exit 1
    fi
}

# The names of all tests, checks and rules in a commit.
names_of_commit() {
    tests_of "$1" | sed 's/.*:://'
    listed_by_git -h -E '^(id|language): ' "$1" -- rules | awk '$1 == "id:" { id = $2; next } { print id " (" $2 ")" }'
    listed_by_git -hoE '^pub const [A-Z_]+: &str = "[a-z-]+"' "$1" -- src/jobs.rs | sed 's/.*"\(.*\)"/\1/'
    # A rule in other words and one that a test no longer holds are gone too.
    listed_by_git -hE '^[|] [0-9]+ [|]' "$1" -- RULES.md | awk -F ' *[|] *' '{
        print "rule " $2 ": " $3
        count = split($4, names, /, */)
        for (i = 1; i <= count; i++) {
            gsub(/`|.*::/, "", names[i])
            print "rule " $2 ": " names[i]
        }
    }'
    listed_by_git -hE '^- [0-9]+: ' "$1" -- .agents/review.md | sed 's/^- \([0-9]*\): /rule \1: the question /'
}

# What the commits since origin/main take away stands in one of their messages, with its reason.
# Rust names no unused public part of a library, and no tool here names a copy.
leftovers() {
    [ -d src ] || return 0
    found=$(git ls-files -co --exclude-standard -z -- 'src/*.rs' | LC_ALL=C xargs -0 sh -c '
        for file; do
            shift
            [ ! -f "$file" ] || set -- "$@" "$file"
        done
        [ "$#" = 0 ] || exec awk "
            FNR == 1 { held = 0 }
            {
                sub(/^[ \t]+/, \"\"); sub(/[ \t]+\$/, \"\")
                if (/^\/\//) next
                line = \$0
                if (line ~ /^pub(\\([a-z]+\\))? /) {
                    name = line
                    sub(/^pub(\\([a-z]+\\))? ((const|async|unsafe) )*(fn|struct|enum|trait|type|const|static) /, \"\", name)
                    if (name != line && name !~ /^pub/) { sub(/[^A-Za-z0-9_].*/, \"\", name); at[name] = FILENAME \":\" FNR }
                }
                rest = line
                while (match(rest, /[A-Za-z_][A-Za-z0-9_]*/)) {
                    times[substr(rest, RSTART, RLENGTH)]++
                    rest = substr(rest, RSTART + RLENGTH)
                }
                if (length(line) < 4 || line ~ /^use /) next
                kept[held % 8] = line
                place[held % 8] = FNR
                held++
                if (held < 8) next
                block = \"\"
                for (i = held; i < held + 8; i++) block = block kept[i % 8] \"\\n\"
                if (block in first) {
                    if (FILENAME != file || held > last) print FILENAME \":\" place[held % 8] \": these 8 lines stand at \" first[block] \" too\"
                    file = FILENAME
                    last = held + 8
                } else first[block] = FILENAME \":\" place[held % 8]
            }
            END { for (name in at) if (times[name] == 1) print at[name] \": nothing in src uses \" name }
        " "$@"' sh)
    base=$(git merge-base HEAD origin/main 2>/dev/null) || base=
    found=$(printf '%s\n' "$found" | while read -r line; do
        case $line in
            *": nothing in src uses "*)
                # What nothing used before stays, and what lost its last use here does not. With no origin/main nobody knows it, and told_losses says so.
                [ -n "$base" ] || continue
                before=$(listed_by_git -hw "${line##* }" "$base" -- src | grep -v '^[[:space:]]*//' | grep -ow "${line##* }" | wc -l)
                [ "$before" -ne 1 ] || continue
                ;;
        esac
        printf '%s\n' "$line"
    done)
    if [ -n "$found" ]; then
        printf '%s\ngate: dead or repeated code is refused. Take it out, or give it one place that both use.\n' "$found" >&2
        exit 1
    fi
}

told_losses() {
    if ! base=$(git merge-base HEAD origin/main 2>/dev/null); then
        echo "gate: not judged, because origin/main is not here: which tests, checks and rules this change takes away." >&2
        [ -z "${GITHUB_ACTIONS:-}" ] || exit 1
        return 0
    fi
    [ "$base" != "$(git rev-parse HEAD)" ] || return 0
    lists=$(mktemp -d)
    names_of_commit "$base" | LC_ALL=C sort >"$lists/before"
    names_of_commit HEAD | LC_ALL=C sort >"$lists/after"
    if [ ! -s "$lists/before" ]; then
        echo "gate: Git lists no test of origin/main, so nothing tells what this change takes away." >&2
        exit 1
    fi
    # A name can stand in several files, so each of its places counts.
    LC_ALL=C comm -23 "$lists/before" "$lists/after" >"$lists/gone"
    found=$(git log --format=%B "$base..HEAD" | awk '
        FILENAME == "-" {
            if (match($0, /^Gone: .*[^ :]: +[^ ]+ +[^ ]/)) {
                gsub(/`/, "")
                split($0, part, /: +/)
                count = split(part[2], names, /, */)
                for (i = 1; i <= count; i++) { sub(/.*::/, "", names[i]); told[names[i]] }
            }
            next
        }
        { name = $0; if (name ~ /^rule [0-9]+: /) sub(/: .*/, "", name) }
        !(name in told)' - "$lists/gone")
    rm -rf -- "$lists"
    if [ -n "$found" ]; then
        printf '%s\ngate: this is gone since origin/main. Bring it back, or give the reason in a commit message, on one line and in two words or more: Gone: <name>, rule <number>: <reason>\n' "$found" >&2
        exit 1
    fi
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

# The tests of a part. The longest file goes first, each to the part with the least work. A file that is longer than an
# even part is cut into pieces, and its tests go to the pieces in turn.
names_of_part() {
    printf '%s\n' "$names" | awk -v parts="$2" '
        NR == FNR { seconds[$2] = $1; next }
        { file = $1; sub(/::.*/, "", file); if (!count[file]++) all += file in seconds ? seconds[file] : 3 }
        END {
            for (file in count) {
                work = file in seconds ? seconds[file] : 3
                pieces = 1
                while (pieces < count[file] && work * parts > all * pieces) pieces++
                for (piece = 0; piece < pieces; piece++) print work / pieces, file, piece, pieces
            }
        }' tests/seconds.txt - |
        LC_ALL=C sort -k1,1nr -k2,2 -k3,3n |
        awk -v part="$1" -v parts="$2" '
            NR == FNR {
                least = 1
                for (i = 2; i <= parts; i++) if (load[i] < load[least]) least = i
                load[least] += $1
                pieces[$2] = $4
                if (least == part) mine[$2, $3]
                next
            }
            { file = $1; sub(/::.*/, "", file); if ((file, turn[file]++ % pieces[file]) in mine) print }
        ' - "$listing"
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

# The tests that a list of this file names, and no other.
only() {
    listed "$1"
    wanted=$(printf '%s\n' "$2" | LC_ALL=C sort)
    names=$(printf '%s\n' "$names" | grep -Fx "$wanted" | LC_ALL=C sort)
    if [ "$names" != "$wanted" ]; then
        echo "gate: a test that gate.sh names in \`timed\`, \`alone\` or \`whole_browser\` is gone." >&2
        exit 1
    fi
    guarded run_named "$1/all"
}

# The test files of one part.
find_part() {
    listed "$3"
    [ "$2" = 1 ] || names=$(printf '%s\n' "$names" | grep -Fxv "$timed
$alone")
    listing=$(mktemp)
    printf '%s\n' "$names" >"$listing"
    names=$(names_of_part "$1" "$2")
    rm -f -- "$listing"
    if [ -z "$names" ]; then
        echo "gate: part $1/$2 holds no test." >&2
        exit 2
    fi
}

tests() {
    find_part "$@"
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
    2:timed:?*)
        # Two of them at once take each other's time.
        export RUST_TEST_THREADS=1
        only "$2" "$timed"
        ;;
    2:alone:?*) only "$2" "$alone
$whole_browser" ;;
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
            printf '%s\n' "$names" | sed 's/::.*//' | LC_ALL=C sort -u
        else
            tests "$part" "$parts" "$3"
        fi
        ;;
    *)
        echo "usage: gate.sh [lint | library | build <folder> | tests <part>/<parts> <folder> | files <part>/<parts> <folder> | timed <folder> | alone <folder>]" >&2
        exit 2
        ;;
esac
