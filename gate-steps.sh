#!/bin/sh
# Steps of gate.sh in a file of their own, so that each of the two is read whole. gate.sh reads this file and calls them; it
# does nothing by itself.

# A plan says only what this version holds. Its outcome and scope name no other version of Hard Eng while this one is
# not out, and a size that a criterion states stands in the test that proves it, so that a size that moved is not left.
planned() {
    set -- features/*/criteria.json
    [ -f "$1" ] || return 0
    wrong=
    version=
    [ ! -f Cargo.toml ] || version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
    # Only the plans added or changed since the last version: an older plan names the version it was made for.
    if [ -n "$version" ] && ! git rev-parse -q --verify "refs/tags/hard-eng-$version" >/dev/null &&
        last=$(git describe --tags --abbrev=0 --match 'hard-eng-*' HEAD 2>/dev/null); then
        # A version after "Version" is ours only where a sentence starts: another tool has versions too.
        changed=$(git -c core.quotePath=false diff --name-only --no-renames --diff-filter=AM "$last" -- 'features/*/criteria.json')
        wrong=$(printf '%s\n' "$changed" | while IFS= read -r file; do
            [ -z "$file" ] || jq -r --arg version "$version" '
            ["outcome", .outcome], ["scope", .scope] | .[0] as $field | .[1] | strings
            | scan("((?:\\bHard Eng (?:version |v ?)?|\\bnotes of |(?:\\A|(?<=[.] ))Version )([0-9]+[.][0-9]+[.][0-9]+))")
            | select(.[1] != $version)
            | "\(input_filename): \($field) names \(.[0]), but this is \($version)"' "$file" || exit 1
        done)
    fi
    sizes=$(jq -r '
        .criteria[]? | . as $row | select(.proof.kind == "test") | .text | strings
        | scan("(?<![0-9.,_])([0-9][0-9,_]*)\\s+(characters|bytes|kilobytes|tokens)\\b")
        | (.[0] | gsub("[,_]"; "")) as $number | select(($number | tonumber) >= 10)
        | [input_filename, $row.id, .[0], $number, .[1], $row.proof.file, $row.proof.test] | join("\u001f")' "$@")
    unheld=$(printf '%s\n' "$sizes" | while IFS="$(printf '\037')" read -r file id said number word proof name; do
        [ -n "$file" ] || continue
        if [ -z "$proof" ] || [ -z "$name" ]; then
            echo "$file: $id says $said $word, and its proof names no file or no test"
            continue
        fi
        # The body of the test: from its line to the brace that closes it, no deeper than that line. A brace in a string of
        # more than one line closes nothing; a quote in a character or a comment starts no string.
        awk -v start="^[ \t]*(pub )?(async )?fn ${name}[(<]" '
            # What is left open at the end of a line: "plain" for a string, else the text that closes it.
            function scan(line, token, before) {
                while (line != "") {
                    if (quote == "plain") {
                        if (!match(line, /[\\"]/)) return
                        token = substr(line, RSTART, 1)
                        line = substr(line, RSTART + (token == "\\" ? 2 : 1))
                        if (token == "\"") quote = ""
                    } else if (quote != "") {
                        if (!index(line, quote)) return
                        line = substr(line, index(line, quote) + length(quote))
                        quote = ""
                    } else {
                        if (!match(line, /\/\/|\/[*]|"|\047/)) return
                        token = substr(line, RSTART, RLENGTH)
                        before = substr(line, 1, RSTART - 1)
                        line = substr(line, RSTART)
                        if (token == "//") return
                        if (token == "/*") {
                            quote = "*/"
                            line = substr(line, 3)
                        } else if (token == "\"") {
                            line = substr(line, 2)
                            quote = "plain"
                            if (match(before, /(^|[^A-Za-z0-9_])[bc]?r#*$/)) {
                                quote = substr(before, RSTART)
                                gsub(/[^#]/, "", quote)
                                quote = "\"" quote
                            }
                        } else if (match(line, /^\047(\\.[^\047]*|[^ -~]+|[^\047\\])\047/)) {
                            line = substr(line, RLENGTH + 1)
                        } else {
                            line = substr(line, 2)
                        }
                    }
                }
            }
            !on && $0 ~ start {
                on = 1
                match($0, /^[ \t]*/)
                deep = RLENGTH
                whole = /[{].*[}][ \t]*$/
                sub(start, "")
                print
                if (whole) exit
                scan($0)
                next
            }
            on {
                print
                inside = quote
                scan($0)
                if (inside == "" && match($0, /^[ \t]*[}]/) && RLENGTH - 1 <= deep) exit
            }' "$proof" 2>/dev/null | sed -e :again -e 's/\([0-9]\)[,_]\([0-9]\)/\1\2/' -e 't again' |
            grep -qE "(^|[^0-9])$number([^0-9]|\$)" ||
            echo "$file: $id says $said $word, and its test $proof::$name holds no $number"
    done)
    if [ -n "$wrong$unheld" ]; then
        printf '%s\n' "$wrong" "$unheld" | grep . >&2
        echo "gate: a plan names what this version does not hold. Write this version, or assert the number in the test." >&2
        exit 1
    fi
}

# Runs the tests in $names. A test gives one answer: when the run fails with at most three failed tests, each of them runs
# once more alone, and one that passes then is named. The run stays red either way; with more, the break is a real one.
steady() {
    # In the build folder, as the scripts of the tests, since a folder for temporary files may not run programs.
    mkdir -p "${CARGO_TARGET_DIR:-$PWD/target}/tmp"
    said=$(mktemp -d "${CARGO_TARGET_DIR:-$PWD/target}/tmp/steady.XXXXXX")
    trap 'rm -rf -- "$said"; exit 130' INT
    trap 'rm -rf -- "$said"; exit 143' TERM
    # Stands in for the program of the tests, so the lines of gate.sh that start it stay as they are: it becomes that
    # program, which also writes the result of each test to a log file of its own. What the tests print goes out as it is.
    cat >"$said/all" <<'END'
#!/bin/sh
exec "$GATE_PROGRAM" "$@" --logfile "${0%/*}/log.$$"
END
    chmod +x "$said/all"
    set +e
    (if [ "${2:-}" = strict ]; then set -e; fi; export GATE_PROGRAM="$1/all"; guarded run_named "$said/all")
    ran=$?
    set -e
    failed=
    # A result starts with ok, failed or ignored and ends with the name of its test, on the same line or, after a long
    # reason, on a later one. Only a name of a test that ran counts.
    [ "$ran" = 0 ] || failed=$(cat "$said"/log.* 2>/dev/null | awk '
        function named() { if (bad) print name; bad = 0 }
        /^(ok|failed|ignored)([ :]|$)/ { named(); bad = /^failed/ }
        NF { name = $NF }
        END { named() }' | LC_ALL=C sort -u | grep -Fx -- "$names" || :)
    rm -rf -- "$said"
    # The log is gone, so an interrupt from here on only ends the gate.
    trap 'exit 130' INT
    trap 'exit 143' TERM
    [ "$ran" != 0 ] || return 0
    if [ "$(printf '%s\n' "$failed" | grep -c .)" -le 3 ]; then
        for name in $failed; do
            # Alone as in the run, but with a folder of its own, so the folder of the failed run stays as it was.
            ! (names=$name && export aside=alone. && guarded run_named "$1/all") >/dev/null 2>&1 ||
                printf 'gate: unsteady: %s failed with the others and passed alone. Repair the test; this part stays red.\n' "$name" >&2
        done
    fi
    exit "$ran"
}
