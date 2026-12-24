#!/bin/sh
# Usage: try.sh <program> <folder of a TypeScript project>
# Walks one change of a copy of the project through the program: a planted fault is refused, the repaired change passes.
set -eu
umask 022
# The walk is the one of a person's machine. In a job, the program takes records of the workflow ci.yml only.
unset GITHUB_ACTIONS

if [ "$#" -ne 2 ]; then
    echo "usage: try.sh <program> <folder of a TypeScript project>" >&2
    exit 2
fi
program=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
trap 'exit 1' HUP INT TERM
cp -R "$2" "$work/project"
cd "$work/project"

fail() {
    echo "try: $1" >&2
    cat "$work/said" >&2
    exit 1
}

# <name> <expected exit> <expected text> <command>...
step() {
    name=$1 expected=$2 text=$3
    shift 3
    code=0
    "$@" >"$work/said" 2>&1 || code=$?
    [ "$code" -eq "$expected" ] || fail "$name ended with exit $code, not $expected."
    grep -q -- "$text" "$work/said" || fail "$name did not say '$text'."
    echo "try: $name: exit $code, as expected"
}

git init -q -b main
git config user.name fixture
git config user.email fixture@example.invalid
git config commit.gpgsign false
"$("$program" tools path bun)" install --frozen-lockfile --ignore-scripts
step install 0 "wrote AGENTS.md" "$program" install
git add -A
git commit -qm base

source=packages/shared/src/count.ts
printf 'export function count(items: readonly string[]): number {\n  return items.join("");\n}\n' >"$source"
step "check of a type error" 1 "$source:2 TS2322" "$program" check --base HEAD
printf 'export function count(items: readonly string[]): number {\n  return items.length;\n}\n' >"$source"
step "check of a file that nothing uses" 1 "$source:1 fallow/unused-file" "$program" check --base HEAD
step "verify of a file with no test" 1 "$source:1 no test loads this file" "$program" verify --base HEAD
test_of() {
    printf 'import { expect, test } from "bun:test";\nimport { count } from "./count";\n\ntest("each item counts one time", () => {\n  expect(count(["a", "b"])).toBe(%s);\n});\n' "$1" >packages/shared/src/count.test.ts
}
test_of 3
step "verify of a failing test" 1 "each item counts one time" "$program" verify --base HEAD
test_of 2
step "check of the tested change" 0 "0 failed" "$program" check --base HEAD
step "verify of the tested change" 0 "0 failed, 0 owed" "$program" verify --base HEAD
