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
# A folder name for a run that stands aside from the others.
aside=
# planned, and steady with what it uses.
. ./gate-steps.sh
# These hold the program to a time. The parts of GitHub start a program that builds fast, so a part of its own runs these with an optimized one.
timed='check::alarms::many_lines_with_exceptions_are_judged_in_a_time_that_grows_with_their_number
guard::many_values_do_not_slow_the_guard
screen_layout::the_measure_time_grows_in_line_with_the_page
settled::the_first_check_starts_its_jobs_before_it_has_read_the_installed_files'
# This one waits a minute for a tool, whatever the program is, so it shares a machine only with the whole browser.
alone='check::alarms::correct_code_of_a_large_size_is_judged_in_a_time_that_grows_with_its_size'
# What the program is built from: a change here is a change of the program, which a line of the notes asks for.
program_paths='src text rules assets addons build.rs tools.lock.json rust-toolchain.toml release/launch.sh release/fetch.sh, and the packages in Cargo.toml and Cargo.lock'
# Runs a Git command on the files that the program is built from.
in_program() {
    "$@" -- src text rules assets addons build.rs tools.lock.json rust-toolchain.toml release/launch.sh release/fetch.sh
}
# The version of Hard Eng itself, in the part [package] of Cargo.toml or after its name in Cargo.lock, reads the same in all.
own_version() {
    awk '
        /^\[/ { package = ($0 == "[package]"); mine = 0 }
        /^name = "hard-eng"$/ { mine = 1 }
        /^version = / && (package || mine) { print "version = this"; mine = 0; next }
        { print }'
}
# Whether the packages of the program differ between two commits: Cargo.toml and Cargo.lock with the version of Hard Eng
# itself left out, so that the commit of a new version is no change of the program.
# The packages of Cargo.lock at a commit, one "name version" a line, Hard Eng itself left out.
packages_at() {
    git show "$1:Cargo.lock" 2>/dev/null | awk '
        /^\[\[package\]\]$/ { name = "" }
        /^name = / { name = $3 }
        /^version = / && name != "" && name != "\"hard-eng\"" { print name, $3; name = "" }'
}
# Whether a commit brings a package, or a version of one, that was not there before: taking one out adds nothing.
packages_added() {
    before=$(packages_at "$1")
    packages_at "$2" | while IFS= read -r one; do printf '%s\n' "$before" | grep -qxF -- "$one" || exit 1; done && return 1
    return 0
}
packages_differ() {
    for file in Cargo.toml Cargo.lock; do
        a=$(git show "$1:$file" 2>/dev/null | own_version) || a=
        b=$(git show "$2:$file" 2>/dev/null | own_version) || b=
        [ "$a" = "$b" ] || return 0
    done
    return 1
}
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
    planned
    measured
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
        if ! in_program git diff --quiet "refs/tags/hard-eng-$version" HEAD || packages_differ "refs/tags/hard-eng-$version" HEAD; then
            echo "gate: the program ($program_paths) changed since hard-eng-$version, and $version is out. Give the change a new version: its line in release/notes.md, a new test of it in release/proof.tsv, and Notes: <bold words of the line> in each commit that changes the program." >&2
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
    # Each commit that changes the program names the line of the notes that it is for: code that no line names is a part nobody asked for.
    # One release can hold more than one version, so the lines of each version written since the last tag count.
    # The lines of this version as the notes hold them: a release that holds more than one version holds all their lines
    # under this heading, and a line that went takes the right of its code with it.
    leads=$(printf '%s\n' "$lines" | sed -n 's/^[-*+] \*\*\([^*]*\)\*\*.*/\1/p' | sed 's/:$//' | sort -u)
    # The lines whose rows in release/proof.tsv are all Gone: rows.
    removals=$(awk -F '\t' 'NF >= 2 { all = 1; n = split($2, rows, ","); for (i = 1; i <= n; i++) { row = rows[i]; sub(/^ +/, "", row); if (row !~ /^Gone:/) all = 0 } if (all) print $1 }' release/proof.tsv 2>/dev/null) || :
    # A merge counts only for what it changes itself, beyond both sides.
    unasked=$(git log --format=%H "$last..HEAD" | while IFS= read -r commit; do
        if [ -n "$(git rev-parse -q --verify "$commit^2" 2>/dev/null)" ]; then
            joined=$(git merge-tree --write-tree "$commit^1" "$commit^2" 2>/dev/null | head -n 1) || :
            # A merge that settled a conflict in program files names its line, as other code does.
            [ -z "$joined" ] || ! in_program git diff --quiet "$joined" "$commit" || packages_differ "$joined" "$commit" || continue
        else
            [ -n "$(in_program git diff-tree --no-commit-id --name-only -r "$commit")" ] || packages_differ "$commit^" "$commit" || continue
        fi
        named=$(git log -1 --format=%B "$commit" | sed -n 's/^Notes: *//p' | sed 's/ *$//')
        if [ -z "$named" ] || ! printf '%s\n' "$named" | while IFS= read -r one; do printf '%s\n' "$leads" | grep -qxF -- "$one" || exit 1; done; then
            git log -1 --format='%h %s' "$commit"
            continue
        fi
        # A line that only tells of a removal is proven by nothing that runs, so a commit that names it may only take lines
        # out, whatever other line it names too.
        printf '%s\n' "$named" | while IFS= read -r one; do ! printf '%s\n' "$removals" | grep -qxF -- "$one" || exit 1; done && continue
        if [ -n "$(git rev-parse -q --verify "$commit^2" 2>/dev/null)" ]; then from=${joined:-$commit^1}; else from=$commit^; fi
        # A changed line is one taken out and one put in, so only lines beyond those taken out of the same file count as added.
        added=$(in_program git diff --numstat "$from" "$commit" | awk '$1 != "-" && $1 > $2 { n += $1 - $2 } END { print n + 0 }')
        if [ "$added" -gt 0 ]; then
            git log -1 --format="removes|%h %s (adds $added lines)" "$commit"
        elif packages_added "$from" "$commit"; then
            git log -1 --format="removes|%h %s (adds or raises a package)" "$commit"
        fi
    done)
    adding=$(printf '%s\n' "$unasked" | sed -n 's/^removes|//p')
    unasked=$(printf '%s\n' "$unasked" | sed '/^removes|/d')
    if [ -n "$adding" ]; then
        printf '%s\ngate: these commits name a line of the notes that only tells of a removal, and add to the program. Take the added part out, or give it a line of its own that a new test proves.\n' "$adding" >&2
        exit 1
    fi
    if [ -n "$unasked" ]; then
        printf '%s\ngate: these commits change the program (%s) and name no line of the notes since %s. Add a line Notes: <bold words of its line> to each (one such line for each line of the notes it serves), or take the change out.\n' "$unasked" "$program_paths" "$last" >&2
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
                # What it names was in the last version and is not in this one: a test, a check, a rule or a command.
                if grep -qxF -- "$name" "$lists/before"; then
                    ! grep -qxF -- "$name" "$lists/now" || echo "$lead: Gone: $name, but the test is still here"
                elif ! { names_of_commit "$last"; commands_of "$last"; } | grep -qxF -- "$name"; then
                    echo "$lead: Gone: $name names no test, check, rule or command of $last"
                elif { names_of_commit HEAD; commands_of HEAD; } | grep -qxF -- "$name"; then
                    echo "$lead: Gone: $name, but it is still here"
                fi
                ;;
            (*)
                if ! grep -qxF -- "$proof" "$lists/now"; then
                    echo "$lead: no test $proof"
                elif [ -z "$(git ls-files -- "tests/${proof%%::*}.rs" "tests/${proof%%::*}/mod.rs" "tests/*/${proof%%::*}.rs" "tests/*/${proof%%::*}/mod.rs")" ]; then
                    echo "$lead: $proof is a test inside the program, which part 1 cannot run with the last version; prove the line with a test under tests/"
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

# The code that a version is measured on: every file of the commit but the tests, the plans, the evals, the release texts and
# scripts, the workflows, this gate and the texts of the repository. A change of any other file needs the table again.
program_code() {
    git ls-tree -r --full-tree HEAD | awk -F '\t' '
        $2 == "release/launch.sh" || $2 == "release/fetch.sh" { print; next }
        $2 ~ /^(tests|features|evals|release|\.github|\.agents|\.githooks)\// { next }
        $2 == "gate.sh" || $2 == "gate-steps.sh" || $2 == "proved.sh" || $2 == "clippy.toml" || $2 == ".gitignore" || $2 ~ /^[^\/]*\.md$/ { next }
        { print }' | if command -v sha256sum >/dev/null 2>&1; then sha256sum; else shasum -a 256; fi | cut -d ' ' -f 1
}

# A version goes into main only measured: release/column.txt holds the column of the criteria table of this version against
# the last public one, with a pass, and names the code it was measured on. A request into main and main itself need it; a
# branch of work may push before it is measured, but a column it holds must still be of its code.
measured() {
    [ -f release/notes.md ] && [ -f Cargo.toml ] || return 0
    version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
    ! git rev-parse -q --verify "refs/tags/hard-eng-$version" >/dev/null || return 0
    grep -qxF -- "## New in $version" release/notes.md || return 0
    last=$(git describe --tags --abbrev=0 --match 'hard-eng-*' HEAD 2>/dev/null) || return 0
    column=release/column.txt
    # Only a request into main and main itself must be measured; a branch of work is told, and a column of an earlier
    # version that stays in the file is no column of this one.
    case "${GITHUB_BASE_REF:-}:${GITHUB_REF:-}" in
    main:* | *:refs/heads/main) into_main=yes ;;
    *) into_main= ;;
    esac
    if ! grep -q "^COLUMN PASS: $version against " "$column" 2>/dev/null; then
        [ -n "$into_main" ] || return 0
        echo "gate: $version goes into main unmeasured. Run the column of the criteria table of $version against ${last#hard-eng-} on this code, and write its result with the line code \$(./gate.sh code) into $column." >&2
        exit 1
    fi
    code=$(program_code)
    found=
    grep -qxF -- "COLUMN PASS: $version against ${last#hard-eng-}" "$column" ||
        found="$found  no line COLUMN PASS: $version against ${last#hard-eng-}
"
    ! grep -qE '^(COLUMN STOP|WORSE )' "$column" || found="$found  a row is worse
"
    [ "$(grep -c '^code ' "$column")" = 1 ] || found="$found  it names more than one code, or none
"
    grep -qxF -- "code $code" "$column" || found="$found  it was not measured on this code ($code); a request is judged as merged into main, so take main in first, then measure
"
    # Counts of started programs and own instructions decide speed, not timing; a tool that moves is run old beside new on the
    # same input, because the counts see the same start of another tool as no change.
    exact=$(grep '^exact: EXACT PASS: ' "$column" | head -n 1)
    if [ -z "$exact" ]; then
        found="$found  no line exact: EXACT PASS (the exact judge of the same cases)
"
    else
        # On main itself the request was judged before its merge, and a rebase merge leaves the judged commit on no branch,
        # so there only the old side is looked at. A push to main goes through a request by the branch rules. A later request
        # that keeps main's column as it is was judged with it too; its code line still ties it to this program.
        judged_whole=yes
        [ "${GITHUB_REF:-}" != refs/heads/main ] || [ -n "${GITHUB_BASE_REF:-}" ] || judged_whole=
        ! same_as_main "$column" || judged_whole=
        judged_here "$exact" "$judged_whole" || found="$found  the line $exact does not judge this code against ${last}: judge a commit with the program of HEAD against $last
"
    fi
    if ! moved=$(tools_moved "$last"); then
        found="$found  $moved
"
        moved=
    fi
    for one in $moved; do
        line="shadow: SAME $(echo "$one" | tr ':' ' ')"
        has_line "$line" "$column" || found="$found  no line $line (a tool that moves is run beside the old one on the same input: same findings on the trial, no more CPU)
"
    done
    if [ -n "$found" ] && [ -z "$into_main" ]; then
        printf 'gate: %s is not yet of this code; a request into main needs it measured again:\n%s' "$column" "$found" >&2
        return 0
    fi
    if [ -n "$found" ]; then
        printf 'gate: %s does not pass this version:\n%sgate: run the column again on this code and write its result there.\n' "$column" "$found" >&2
        exit 1
    fi
}

# True when the file is on origin/main as it is here, so main already took it. With no origin/main it is not.
same_as_main() {
    main_text=$(git show "refs/remotes/origin/main:$1" 2>/dev/null) || return 1
    [ "$main_text" = "$(cat "$1")" ]
}

# Whether the exact line "exact: EXACT PASS: <new> against <old> (...)" judges against the commit of the last public
# version, and, unless the second word is empty, a commit whose program and packages are those of HEAD.
judged_here() {
    judged_new=$(printf '%s\n' "$1" | awk '{ print $4 }')
    judged_old=$(printf '%s\n' "$1" | awk '{ print $6 }')
    [ "${#judged_new}" -ge 7 ] && [ "${#judged_old}" -ge 7 ] || return 1
    case "$(git rev-parse "$last^{commit}")" in "$judged_old"*) ;; *) return 1 ;; esac
    [ -n "$2" ] || return 0
    judged_commit=$(git rev-parse -q --verify "$judged_new^{commit}") || return 1
    in_program git diff --quiet "$judged_commit" HEAD || return 1
    ! packages_differ "$judged_commit" HEAD
}

# Each pinned tool whose version differs from the last public version, as name:old:->:new. The lock is read as JSON; with
# no jq, or a lock that cannot be read, it fails with the reason, so no column line can stand in for the list.
tools_moved() {
    [ -f tools.lock.json ] || return 0
    command -v jq >/dev/null 2>&1 || { echo "jq is missing, and the gate reads tools.lock.json with it"; return 1; }
    versions='.tools | to_entries[] | "\(.key) \(.value.version)"'
    new=$(jq -er "$versions" tools.lock.json) || { echo "tools.lock.json cannot be read"; return 1; }
    git cat-file -e "$1:tools.lock.json" 2>/dev/null || return 0
    old=$(git show "$1:tools.lock.json" | jq -er "$versions") || { echo "tools.lock.json of $1 cannot be read"; return 1; }
    printf '%s\n' "$new" | while read -r name version; do
        was=$(printf '%s\n' "$old" | awk -v n="$name" '$1 == n { print $2 }')
        if [ -n "$was" ] && [ "$was" != "$version" ]; then printf '%s:%s:->:%s\n' "$name" "$was" "$version"; fi
    done
}

# True when the column holds the line itself, alone or followed by ": " and its numbers.
has_line() {
    awk -v l="$1" 'index($0, l) == 1 && (length($0) == length(l) || substr($0, length(l) + 1, 2) == ": ") { f = 1 } END { exit !f }' "$2"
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

# The commands of the program in a commit, as src/cli.rs reads them.
commands_of() {
    git show "$1:src/cli.rs" 2>/dev/null | sed -n 's/^ *\[\([^],]*\)[],].*=>.*/\1/p' | grep -oE '"[a-z][a-z-]*"' | tr -d '"' || :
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

# The processes that still carry the mark of this run. Linux shows the environment of each in /proc; a Mac has no /proc,
# so `ps` tells it there, behind the arguments. Neither the lister nor this shell carries the mark, since it is unset first.
marked() {
    if [ -d /proc/self ]; then
        # The list of processes can be longer than one command takes, so it goes through xargs; printf is built in.
        printf '%s\0' /proc/[0-9]*/environ | xargs -0 grep -lzxF -- "$run_mark" 2>/dev/null | sed 's|^/proc/||; s|/environ$||'
        return 0
    fi
    # A list that could not be read would let every leftover live on unseen.
    said=$(/bin/ps -A -E -ww -o pid=,command=) || { echo "gate: ps could not list the processes." >&2; return 1; }
    printf '%s\n' "$said" | awk -v mark="$run_mark" '$1 ~ /^[0-9]+$/ { for (i = 2; i <= NF; i++) if ($i == mark) { print $1; next } }'
}

# Names and ends what still runs with the mark. A process that ends this moment gets a second; the rest fails the run.
end_left() {
    unset HARD_ENG_TEST_RUN
    left=$(marked) || return 1
    [ -n "$left" ] || return 0
    sleep 1
    left=$(marked) || return 1
    [ -n "$left" ] || return 0
    for pid in $left; do
        printf 'gate: still running: %s %s\n' "$pid" "$(ps -o command= -p "$pid" 2>/dev/null | cut -c1-200)" >&2
    done
    kill -TERM $left 2>/dev/null || :
    sleep 1
    left=$(marked)
    [ -z "$left" ] || kill -KILL $left 2>/dev/null || :
    return 1
}

# Runs a command with an empty data folder that must stay empty, and with a scratch folder of its own that goes after a pass.
guarded() {
    scratch=${CARGO_TARGET_DIR:-$PWD/target}/tmp
    mkdir -p "$scratch"
    tests/sweep.sh "$scratch"
    # The number of the process comes last, because tests/sweep.sh reads it there.
    scratch=$scratch/run.${aside:-}$$
    export HARD_ENG_TEST_SCRATCH="$scratch"
    # Every process that this run starts carries this mark, also one that opened a session of its own, so none outlives the run.
    run_mark=HARD_ENG_TEST_RUN=gate.$$.$(od -An -N8 -tx1 /dev/urandom | tr -d ' \n')
    export "$run_mark"
    guard=$(mktemp -d)
    other=
    trap '[ -z "$other" ] || { kill "$other"; wait "$other"; } 2>/dev/null || :; end_left || :; rm -rf -- "$guard" "$guard.beside" "$guard.digests" 2>/dev/null || :' EXIT
    trap 'exit 129' HUP
    trap 'exit 130' INT
    trap 'exit 143' TERM
    export HARD_ENG_TEST_DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
    export HARD_ENG_TEST_GUARD="$guard"
    export HARD_ENG_TEST_DIGESTS="$guard.digests"
    export XDG_DATA_HOME="$guard"
    status=0
    "$@" || status=$?
    if ! end_left; then
        echo "gate: a test left the processes above running after its run. End each process that a test starts, also one in a session of its own." >&2
        exit 1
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
    # GitHub runs the parts that judge a version; a gate on a machine of one's own needs no network. The folder says which
    # it is, so that a part on GitHub never takes a missing program of the last version for one that was not asked for.
    if [ -n "${GITHUB_ACTIONS:-}" ]; then
        last_program "$1"
        echo hosted >"$1/built"
    else
        echo here >"$1/built"
    fi
}

# The program of the last public version, from the lock file of its release, so that part 1 can run the tests of each new
# notes line with it. The newest public tag below this version comes from GitHub, so no history of tags is needed here.
last_program() {
    version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
    rm -f -- "$1/hard-eng-last" "$1/hard-eng-last.version"
    tags=$(git ls-remote --tags --refs https://github.com/sgaabdu4/hard-eng 'refs/tags/hard-eng-*') || {
        echo "gate: the versions of Hard Eng on GitHub cannot be read, so the last public program is not known." >&2
        exit 1
    }
    ! printf '%s\n' "$tags" | grep -q "refs/tags/hard-eng-$version\$" || return 0
    last=$(printf '%s\n' "$tags" | sed -n 's|.*refs/tags/hard-eng-\([0-9]*\.[0-9]*\.[0-9]*\)$|\1|p' | awk -F . -v version="$version" '
        BEGIN { split(version, v, ".") }
        ($1 < v[1]) || ($1 == v[1] && $2 < v[2]) || ($1 == v[1] && $2 == v[2] && $3 < v[3]) { print }' |
        sort -t . -k1,1n -k2,2n -k3,3n | tail -n 1)
    if [ -z "$last" ]; then
        echo "gate: GitHub has no version of Hard Eng before $version, so the last public program is not known." >&2
        exit 1
    fi
    lock=$(mktemp)
    if ! curl -q --fail --silent --show-error --location --proto '=https' --proto-redir '=https' --retry 3 \
        --connect-timeout 20 --max-time 300 --output "$lock" \
        "https://github.com/sgaabdu4/hard-eng/releases/download/hard-eng-$last/hard-eng.lock" ||
        ! sh release/fetch.sh "$lock" "$1/hard-eng-last"; then
        rm -f -- "$lock"
        echo "gate: the program of hard-eng-$last cannot be fetched." >&2
        exit 1
    fi
    rm -f -- "$lock"
    printf 'hard-eng-%s\n' "$last" >"$1/hard-eng-last.version"
}

# Puts a program in the place that the tests start, by a new file, so that nothing that still runs the old one is touched.
place_program() {
    cp -p -- "$1" "$2.$$"
    mv -f -- "$2.$$" "$2"
}

# Each notes line of a version that is not out is caught: one of its tests fails with the last public program in the place of
# the program and passes with the new one. A line whose tests pass with the old program too claims nothing new, and a line
# with no test that ran here is not caught either. A line whose rows are all Gone: tells of a removal, which the lint part
# judges. Runs in a shell of its own, which puts the new program back however it ends.
caught_notes() (
    version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
    # The build names the version that it fetched; GitHub's tags need no history here.
    last=$(cat "$1/hard-eng-last.version" 2>/dev/null) || last=$(git describe --tags --abbrev=0 --match 'hard-eng-*' HEAD 2>/dev/null) || {
        echo "gate: nothing names the last public version, so its program cannot be judged against this one." >&2
        exit 1
    }
    place=${CARGO_TARGET_DIR:-$PWD/target}/debug/hard-eng
    # Once the old files may be in place, the trap puts the new ones back; a second interrupt does not cut that short.
    scripts='' work=''
    trap 'trap "" INT TERM; [ ! -f "$work/swapped" ] || { place_program "$work/kept" "$place"; scripts_of now; }; rm -rf -- "$work"' EXIT
    trap 'exit 130' INT
    trap 'exit 143' TERM
    work=$(mktemp -d)
    cp -p -- "$place" "$work/kept"
    listing=$work/listing
    printf '%s\n' "$listed" | sed -n 's/: test$//p' >"$listing"
    # The scripts of the repository that the program does not hold (this gate, the release scripts) are of the last public
    # version too while its program runs: a line about them is caught the same way. Kept here, they come back however it ends.
    scripts=$(git diff --name-only --no-renames "$last" HEAD -- . ':!src' ':!tests' ':!features' ':!evals' ':!text' ':!rules' \
        ':!assets' ':!addons' ':!*.md' ':!release/proof.tsv' ':!release/column.txt' ':!Cargo.toml' ':!Cargo.lock' ':!build.rs' ':!.github') || {
        echo "gate: the files of $last cannot be read here, so its scripts cannot be judged against these." >&2
        exit 1
    }
    mkdir "$work/now" "$work/then"
    for file in $scripts; do
        folder=$(dirname -- "$file")
        mkdir -p "$work/now/$folder" "$work/then/$folder"
        [ ! -e "$file" ] || cp -p -- "$file" "$work/now/$file"
        ! git cat-file -e "$last:$file" 2>/dev/null || {
            git show "$last:$file" >"$work/then/$file"
            chmod "$(git ls-tree "$last" -- "$file" | awk '{ print ($1 == "100755" ? 755 : 644) }')" "$work/then/$file"
        }
    done
    # Each file goes in by a new name, so a shell that still reads this gate reads it to its end.
    scripts_of() {
        for file in $scripts; do
            if [ -e "$work/$1/$file" ]; then
                mkdir -p "$(dirname -- "$file")"
                place_program "$work/$1/$file" "$file"
            else
                rm -f -- "$file"
            fi
        done
    }
    scratch=${CARGO_TARGET_DIR:-$PWD/target}/tmp/run.$$
    lines=$(awk -v head="## New in $version" '$0 == head { on = 1; next } on && /^(## |\*\*Do )/ { exit } on && /^[-*+] /' release/notes.md)
    printf '%s\n' "$lines" | while IFS= read -r line; do
        lead=$(printf '%s\n' "$line" | sed -n 's/^[-*+] \*\*\([^*]*\)\*\*.*/\1/p' | sed 's/:$//')
        rows=$(awk -F '\t' -v lead="$lead" '$1 == lead { print $2 }' release/proof.tsv | tr ',' '\n' | sed 's/^ *//; s/ *$//' | grep -v '^$') || true
        proofs=$(printf '%s\n' "$rows" | grep -v '^Gone:') || true
        if [ -n "$rows" ] && [ -z "$proofs" ]; then
            continue
        fi
        said='' ran=0
        for proof in $proofs; do
            name=$(grep -x -- "\(.*::\)\{0,1\}$proof" "$listing") || continue
            [ "$(printf '%s\n' "$name" | wc -l)" -eq 1 ] || {
                said="$said$lead: $proof names more than one test, "
                continue
            }
            ran=$((ran + 1))
            : >"$work/swapped"
            place_program "$1/hard-eng-last" "$place"
            scripts_of "then"
            old=0
            (guarded "$1/all" --exact "$name") >"$work/old" 2>&1 || old=$?
            rm -rf -- "$scratch"
            place_program "$work/kept" "$place"
            scripts_of now
            new=0
            (guarded "$1/all" --exact "$name") >"$work/new" 2>&1 || new=$?
            # Only a check of the test's own file that failed proves the line: not a run that broke before any test, and not a
            # set-up step (a `?` that returned an error, or a helper of another file) that failed before the check was reached.
            # A test of a module inside a file panics in that module's file: any file named by a part of its path counts.
            file=${name%%::*}
            parts=$(printf '%s\n' "${name%::*}" | sed 's/::/|/g')
            if [ "$old" != 0 ] && [ "$new" = 0 ] && grep -q '^test result: FAILED' "$work/old" &&
                grep -qE "panicked at tests/(all/\.\./)?(($parts)/)*($parts)(/mod)?\.rs:" "$work/old"; then
                said=caught
                break
            fi
            if [ "$old" != 0 ] && [ "$new" = 0 ] && ! grep -q '^test result: FAILED' "$work/old"; then
                said="$said$lead: $proof never ran a test with $last: $(tail -n 5 "$work/old" | tr '\n' ' '), "
            elif [ "$old" != 0 ] && [ "$new" = 0 ]; then
                said="$said$lead: $proof fails with $last only in its set-up, before a check of tests/$file.rs (a helper that checks is marked #[track_caller]): $(grep -E '^Error: |panicked at' "$work/old" | head -n 2 | tr '\n' ' '), "
            elif [ "$old" = 0 ]; then
                said="$said$lead: $proof passes with $last too, "
            else
                said="$said$lead: $proof fails with this version too: $(tail -n 5 "$work/new" | tr '\n' ' '), "
            fi
        done
        [ "$said" = caught ] && continue
        [ "$ran" != 0 ] || said="$said${lead:-$line}: no test of it ran here, "
        echo "${said%, }"
    done >"$work/found"
    if [ -s "$work/found" ]; then
        printf '%s\ngate: a line of the notes of %s is not caught: none of its tests fails with the program of %s and passes with this one. Write a test of what the line claims, through the program, or take the line and its part out.\n' "$(cat "$work/found")" "$version" "$last" >&2
        exit 1
    fi
)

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
    # As before, a failed step of the guard ends these parts too.
    steady "$1" strict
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
    steady "$3"
    [ "$1" = 1 ] && [ -f release/notes.md ] && [ -f Cargo.toml ] || return 0
    version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
    grep -qxF -- "## New in $version" release/notes.md || return 0
    ! git rev-parse -q --verify "refs/tags/hard-eng-$version" >/dev/null || return 0
    # A build on GitHub fetches the last public program or fails, so a folder of such a build without it stops part 1.
    # A build on a machine of one's own fetches nothing, and a folder that no build made is not judged.
    if [ ! -f "$3/hard-eng-last" ]; then
        case $(cat "$3/built" 2>/dev/null || :) in
        hosted)
            echo "gate: the build brought no program of the last public version, so the new lines of the notes are not judged." >&2
            exit 1
            ;;
        here) echo "gate: the new lines of the notes of $version are judged against the last public program on GitHub only." >&2 ;;
        esac
        return 0
    fi
    caught_notes "$3"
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
    1:code:)
        # A column is of committed code: the hash is of HEAD.
        if [ -n "$(git status --porcelain --untracked-files=no)$(in_program git status --porcelain --untracked-files=all)" ]; then
            echo "gate: the checkout has changes that are not committed, so no code of a commit names what is measured. Commit them first." >&2
            exit 1
        fi
        program_code
        ;;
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
        echo "usage: gate.sh [lint | code | library | build <folder> | tests <part>/<parts> <folder> | files <part>/<parts> <folder> | timed <folder> | alone <folder>]" >&2
        exit 2
        ;;
esac
