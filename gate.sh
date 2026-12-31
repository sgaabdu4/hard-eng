#!/bin/sh
set -eu
cd "$(dirname "$0")"
unset RULE_VARIANTS
# A caller can name a repository in these; no test may write to it.
unset $(git rev-parse --local-env-vars)
# Joining two commits without a checkout needs this Git, so with an older one many tests fail and none says why.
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
    told_losses
    named_commands
    proved_notes
    program_size
}

# Commands that only tests start. This list may only get shorter.
doors='apps help jobs pipeline'

# Each command is named outside cli.rs, help.rs, tests, plans and release notes: by a workflow, a hook, a guide or a message of another part.
# A command that nothing names is unused and goes.
named_commands() {
    # A tree with no command line, as a test of the gate, has no command to judge.
    [ -f src/cli.rs ] || return 0
    # Each word of the first place of an arm, as "ask" | "answers".
    commands=$(sed -n 's/^ *\[\([^],]*\)[],].*=>.*/\1/p' src/cli.rs | grep -oE '"[a-z][a-z-]*"' | tr -d '"' | LC_ALL=C sort -u) || true
    if [ -z "$commands" ]; then
        echo "gate: no command was read from src/cli.rs." >&2
        exit 1
    fi
    if ! grep -qx "doors='$doors'" gate.sh; then
        echo "gate: the list of doors in gate.sh is not one line doors='<command> ...'." >&2
        exit 1
    fi
    if ! base=$(git merge-base HEAD origin/main 2>/dev/null); then
        echo "gate: not judged, because origin/main is not here: which commands only tests start." >&2
        [ -z "${GITHUB_ACTIONS:-}" ] || exit 1
    else
        before=$(git show "$base:gate.sh" | sed -n "s/^doors='\(.*\)'$/\1/p")
        # The first version with the list sets it.
        if [ -z "$before" ] && git show "$base:gate.sh" | grep -q '^doors='; then
            echo "gate: the list of doors of origin/main cannot be read." >&2
            exit 1
        fi
        [ -n "$before" ] || before=$doors
        for door in $doors; do
            case " $before " in
            *" $door "*) ;;
            *)
                echo "gate: \`$door\` is a new command that only tests start. Name it where a person or a job uses it, or take it out." >&2
                exit 1
                ;;
            esac
        done
    fi
    unnamed=
    for command in $commands; do
        case " $doors " in *" $command "*) continue ;; esac
        found=$(listed_by_git -hE "hard-eng[\"']?\)? +$command([^a-z-]|\$)" -- . ':!src/cli.rs' ':!src/help.rs' ':!tests' ':!features' ':!release/notes.md' |
            grep -vE "usage: hard-eng $command|hard-eng $command: " | head -n 1) || true
        [ -n "$found" ] || unnamed="$unnamed $command"
    done
    if [ -n "$unnamed" ]; then
        printf 'gate: nothing names these commands outside cli.rs, help.rs, tests, plans and release notes:%s\ngate: an unused command goes, with a line Gone: <command>, rule 13: <reason>.\n' "$unnamed" >&2
        exit 1
    fi
}

# Each line of the notes of a version that is not out yet claims only what this version proves: release/proof.tsv names,
# for the bold words that start the line, a test that the last version did not have, or a line Gone: of a commit since then.
proved_notes() {
    [ -f release/notes.md ] && [ -f Cargo.toml ] || return 0
    version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
    if git rev-parse -q --verify "refs/tags/hard-eng-$version" >/dev/null; then
        # Code that changed after the last version comes with a new version, whose notes say what it is for.
        if ! git diff --quiet "refs/tags/hard-eng-$version" HEAD -- src; then
            echo "gate: src/ changed since hard-eng-$version, and $version is out. Give the change a new version: its line in release/notes.md, a new test of it in release/proof.tsv, and Notes: <bold words of the line> in each commit that changes src/." >&2
            exit 1
        fi
        return 0
    fi
    lines=$(awk -v head="## New in $version" '$0 == head { on = 1; next } on && /^(## |\*\*Do )/ { exit } on && /^[-*+] /' release/notes.md)
    if [ -z "$lines" ]; then
        echo "gate: release/notes.md has no line under ## New in $version, and that version is not out yet." >&2
        exit 1
    fi
    if ! last=$(git describe --tags --abbrev=0 --match 'hard-eng-*' HEAD 2>/dev/null); then
        echo "gate: no tag of an earlier version is here, so nothing tells what the notes of $version may claim." >&2
        exit 1
    fi
    # Each commit that changes src/ names the line of the notes that it is for: code that no line names is a part nobody asked for.
    leads=$(printf '%s\n' "$lines" | sed -n 's/^[-*+] \*\*\([^*]*\)\*\*.*/\1/p' | sed 's/:$//')
    unasked=$(git log --no-merges --format=%H "$last..HEAD" -- src | while IFS= read -r commit; do
        named=$(git log -1 --format=%B "$commit" | sed -n 's/^Notes: *//p' | sed 's/ *$//')
        if [ -z "$named" ] || ! printf '%s\n' "$named" | while IFS= read -r one; do printf '%s\n' "$leads" | grep -qxF -- "$one" || exit 1; done; then
            git log -1 --format='%h %s' "$commit"
        fi
    done)
    if [ -n "$unasked" ]; then
        printf '%s\ngate: these commits change src/ and name no line of the notes of %s. Add Notes: <bold words of its line> to each, or take the change out.\n' "$unasked" "$version" >&2
        exit 1
    fi
    lists=$(mktemp -d)
    tests_of "$last" | LC_ALL=C sort -u >"$lists/before"
    tests_of | LC_ALL=C sort -u >"$lists/now"
    # Each name of a line Gone: <name>, <name>: <reason>.
    git log --format=%B "$last..HEAD" | sed -n 's/^Gone: //p' | sed 's/`//g; s/: .*//' | tr ',' '\n' | sed 's/^ *//; s/ *$//' >"$lists/gone"
    proofs_file=release/proof.tsv
    [ -f "$proofs_file" ] || proofs_file=/dev/null
    found=$(printf '%s\n' "$lines" | while IFS= read -r line; do
        lead=$(printf '%s\n' "$line" | sed -n 's/^[-*+] \*\*\([^*]*\)\*\*.*/\1/p' | sed 's/:$//')
        if [ -z "$lead" ]; then
            echo "a line with no bold words at its start: $line"
            continue
        fi
        proofs=$(awk -F '\t' -v lead="$lead" '$1 == lead { print $2 }' "$proofs_file" | tr ',' '\n' | sed 's/^ *//; s/ *$//' | grep -v '^$') || true
        if [ -z "$proofs" ]; then
            echo "$lead: no row in release/proof.tsv"
            continue
        fi
        printf '%s\n' "$proofs" | while IFS= read -r proof; do
            case $proof in
            (Gone:*)
                name=${proof#Gone: }
                grep -qxF -- "$name" "$lists/gone" || echo "$lead: no commit since $last says Gone: $name"
                ;;
            (*)
                if ! grep -qxF -- "$proof" "$lists/now"; then
                    echo "$lead: no test $proof"
                elif grep -qxF -- "$proof" "$lists/before"; then
                    echo "$lead: $proof is in $last already, so it proves nothing new"
                fi
                ;;
            esac
        done
    done)
    rm -rf -- "$lists"
    if [ -n "$found" ]; then
        printf '%s\ngate: a line of the notes of %s claims what no test of this version proves. Give it a row in release/proof.tsv: <bold words><tab><file>::<new test>, or Gone: <name>.\n' "$found" "$version" >&2
        exit 1
    fi
}

# Prints how much the program grows, so each request shows it. Tests and plans are not counted.
program_size() {
    base=$(git merge-base HEAD origin/main 2>/dev/null) || return 0
    git diff --numstat "$base" -- . ':!tests' ':!features' |
        awk '$1 != "-" { added += $1; removed += $2 } END { printf "gate: program lines since origin/main: +%d -%d, net %+d\n", added, removed, added - removed }' >&2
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
    last_program "$1"
}

# For a version that is not out: the program of the last public version, from the lock file of its release, so that part 1
# can run the tests of each new notes line with it.
last_program() {
    version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
    ! git rev-parse -q --verify "refs/tags/hard-eng-$version" >/dev/null || return 0
    last=$(git describe --tags --abbrev=0 --match 'hard-eng-*' HEAD) || {
        echo "gate: no tag of an earlier version is here, so the last public program is not known." >&2
        exit 1
    }
    lock=$(mktemp)
    curl -q --fail --silent --show-error --location --proto '=https' --retry 3 --output "$lock" \
        "https://github.com/sgaabdu4/hard-eng/releases/download/$last/hard-eng.lock" || {
        echo "gate: the lock file of $last cannot be fetched." >&2
        exit 1
    }
    sh release/fetch.sh "$lock" "$1/hard-eng-last"
    rm -f -- "$lock"
}

# Each notes line of a version that is not out is caught: one of its tests fails with the last public program in the place of
# the program and passes with the new one. A line whose tests pass with the old program too claims nothing new.
caught_notes() {
    version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
    last=$(git describe --tags --abbrev=0 --match 'hard-eng-*' HEAD)
    place=${CARGO_TARGET_DIR:-$PWD/target}/debug/hard-eng
    kept=$(mktemp)
    cp -p -- "$place" "$kept"
    lines=$(awk -v head="## New in $version" '$0 == head { on = 1; next } on && /^(## |\*\*Do )/ { exit } on && /^[-*+] /' release/notes.md)
    found=$(printf '%s\n' "$lines" | while IFS= read -r line; do
        lead=$(printf '%s\n' "$line" | sed -n 's/^[-*+] \*\*\([^*]*\)\*\*.*/\1/p' | sed 's/:$//')
        proofs=$(awk -F '\t' -v lead="$lead" '$1 == lead { print $2 }' release/proof.tsv | tr ',' '\n' | sed 's/^ *//; s/ *$//' | grep -v '^$' | grep -v '^Gone:') || continue
        said=
        for proof in $proofs; do
            name=$(grep -m 1 -x -- "\(.*::\)\{0,1\}$proof" "$listing") || continue
            cp -p -- "$1/hard-eng-last" "$place"
            old=0
            (guarded "$1/all" --exact "$name") >/dev/null 2>&1 || old=$?
            cp -p -- "$kept" "$place"
            new=0
            (guarded "$1/all" --exact "$name") >/dev/null 2>&1 || new=$?
            if [ "$old" != 0 ] && [ "$new" = 0 ]; then
                said=caught
                break
            fi
            said="$said$lead: $proof $([ "$old" = 0 ] && echo "passes with $last too" || echo "fails with this version too"), "
        done
        [ "$said" = caught ] || echo "${said%, }"
    done)
    cp -p -- "$kept" "$place"
    rm -f -- "$kept"
    if [ -n "$found" ]; then
        printf '%s\ngate: a line of the notes of %s is not caught: none of its tests fails with the program of %s and passes with this one. Write a test of what the line claims, through the program, or take the line and its part out.\n' "$found" "$version" "$last" >&2
        exit 1
    fi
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
    # The tests run in a shell of their own, which ends with their status; an interrupt ends this one too, with its own status.
    trap 'exit 130' INT
    trap 'exit 143' TERM
    (guarded run_named "$3/all") || exit
    if [ "$1" = 1 ] && [ -f "$3/hard-eng-last" ]; then
        listing=$(mktemp)
        printf '%s\n' "$listed" | sed -n 's/: test$//p' >"$listing"
        caught_notes "$3"
        rm -f -- "$listing"
    fi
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
