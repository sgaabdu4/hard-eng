#!/bin/sh
# Usage: day.sh <lock file> <archive> <folder of a TypeScript project or a Flutter app>
# Walks the everyday path of a person through a copy of the project: the pinned program, install, setup,
# the ends of two turns, a commit and the pushes. `hard-eng tools install` has to have run on the machine.
# A Flutter app takes the `flutter` on PATH.
set -eu
umask 022
# The walk is the one of a person's machine. In a job, the program keeps no results between two runs.
unset GITHUB_ACTIONS CI

if [ "$#" -ne 3 ]; then
    echo "usage: day.sh <lock file> <archive> <folder of a TypeScript project or a Flutter app>" >&2
    exit 2
fi
release=$(cd "$(dirname "$0")" && pwd)
lock=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
archive=$(cd "$(dirname "$2")" && pwd)/$(basename "$2")
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
trap 'exit 1' HUP INT TERM
# A space in the path, as in many folders of a Mac.
project="$work/my projects/project"
mkdir "$work/my projects"
cp -R "$3" "$project"

fail() {
    echo "day: $1" >&2
    cat "$work/said" >&2
    exit 1
}

# <name> <expected exit> <expected text> <command>...
step() {
    name=$1 expected=$2 text=$3
    shift 3
    code=0
    began=$(date +%s)
    "$@" >"$work/said" 2>&1 || code=$?
    [ "$code" -eq "$expected" ] || fail "$name ended with exit $code, not $expected."
    if [ -z "$text" ]; then
        [ ! -s "$work/said" ] || fail "$name said something."
    else
        grep -qF -- "$text" "$work/said" || fail "$name did not say '$text'."
    fi
    echo "day: $name: exit $code, as expected ($(($(date +%s) - began)) s)"
}

# <event> <more fields of the input>: the command that install wrote for the event, as Claude Code starts it.
hook() {
    started=$(jq -r --arg event "$1" '.hooks[$event][0].hooks[0].command' .claude/settings.json)
    jq -n --arg event "$1" --arg cwd "$project" --argjson more "$2" \
        '{session_id: "day", transcript_path: "/none.jsonl", cwd: $cwd, hook_event_name: $event} + $more' |
        CLAUDE_PROJECT_DIR=$project sh -c "$started"
}
turn_end() {
    hook Stop '{"permission_mode": "default", "stop_hook_active": false, "last_assistant_message": "Done.",
        "background_tasks": [], "session_crons": []}'
}
typescript() {
    resolve() { "$("$program" tools path bun)" install --frozen-lockfile --ignore-scripts; }
    set_up="1 file in one commit"
    fault=TS2322
    source=packages/shared/src/count.ts
    test_file=packages/shared/src/count.test.ts
    printf 'export const words = [ "a",\n  "b" ]\n' >packages/shared/src/words.ts
    wrong='export function count(items: readonly string[]): number {\n  return items.join("");\n}\n'
    right='export function count(items: readonly string[]): number {\n  return items.length;\n}\n'
    tested='import { expect, test } from "bun:test";\nimport { count } from "./count";\n\ntest("each item counts one time", () => {\n  expect(count(["a", "b"])).toBe(2);\n});\n'
}
flutter_app() {
    resolve() { flutter pub get --enforce-lockfile; }
    set_up="there is nothing for setup to do in a Dart app"
    fault=return_of_invalid_type
    source=lib/count.dart
    test_file=test/count_test.dart
    wrong="int count(List<String> items) => items.join();\n"
    right="int count(List<String> items) => items.length;\n"
    tested="import 'package:$(sed -n 's/^name: *//p' pubspec.yaml)/count.dart';\nimport 'package:flutter_test/flutter_test.dart';\n\nvoid main() {\n  test('each item counts one time', () {\n    expect(count(['a', 'b']), 2);\n  });\n}\n"
}
on_the_host() {
    git --git-dir="$work/host.git" rev-parse --verify --quiet "refs/heads/$1"
}

git init -q --bare -b main "$work/host.git"
cd "$project"
git init -q -b main
git config user.name fixture
git config user.email fixture@example.invalid
git config commit.gpgsign false
git remote add origin "$work/host.git"
if [ -f pubspec.yaml ]; then flutter_app; else typescript; fi
git add -A
git commit -qm base
git push -q origin main
git remote set-head origin main

# The project names its program. The release is not published in a job, so the archive comes from the folder.
git switch -qc add-hard-eng
mkdir .he
cp "$lock" .he/hard-eng.lock
sha256=$(sed -n "s/^$(sed -n '2s/ .*//p' "$lock") [0-9a-f]* \([0-9a-f]*\) .*/\1/p" "$lock")
program="${XDG_DATA_HOME:-$HOME/.local/share}/hard-eng/programs/$sha256/hard-eng"
step "fetch of the pinned program" 0 "" sh "$release/fetch.sh" "$lock" "$program" "$archive"
resolve
step install 0 "wrote AGENTS.md" "$program" install
git add -A
git commit -qm "Add Hard Eng"
step setup 0 "$set_up" .he/hard-eng setup
base=$(git rev-parse origin/main)
step "check of the added program" 0 "0 failed" .he/hard-eng check --base "$base"
step "verify of the added program" 0 "0 failed, 0 owed" .he/hard-eng verify --base "$base"
step "push of the added program" 0 "add-hard-eng" git push origin add-hard-eng
git --git-dir="$work/host.git" update-ref refs/heads/main add-hard-eng
git fetch -q origin

# One task: a turn that ends with a fault, one that ends with the repair, then the commit and the push.
git switch -q --no-track -c count origin/main
step "start of a session" 0 "additionalContext" hook SessionStart '{"source": "startup"}'
printf %b "$wrong" >"$source"
step "end of a turn with a fault" 0 "$fault" turn_end
grep -q '"decision": *"block"' "$work/said" || fail "The end of a turn with a fault was not refused."
printf %b "$right" >"$source"
printf %b "$tested" >"$test_file"
step "end of the repaired turn" 0 "hard-eng check passes" turn_end
step "a command that goes round the hook" 0 '"deny"' hook PreToolUse \
    '{"permission_mode": "default", "tool_name": "Bash", "tool_input": {"command": "git push --no-verify origin count"}}'
git add -A
step "commit" 0 "2 files changed" git commit -m "Count the items"
step "push with no proof of the tests" 1 "verify" git push origin count
[ -z "$(on_the_host count)" ] || fail "The refused push reached the host."
# The end of a turn leaves the slow jobs of a Dart app to this command.
step "check of the task" 0 "0 failed" .he/hard-eng check --base origin/main
step "verify of the task" 0 "0 failed, 0 owed" .he/hard-eng verify --base origin/main
step "push of the task" 0 "count" git push origin count
[ "$(on_the_host count)" = "$(git rev-parse HEAD)" ] || fail "The push did not reach the host."
