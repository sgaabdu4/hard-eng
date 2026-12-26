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

# On a Mac an app and the test browser start cut off from the internet, and reach this machine all the same.
if [ "$(uname)" = Darwin ]; then
    mkdir "$work/page"
    cd "$work/page"
    git init -q -b main
    git config user.name fixture
    git config user.email fixture@example.invalid
    git config commit.gpgsign false
    printf '{ "name": "page", "private": true }\n' >package.json
    cat >server.ts <<'END'
const call = (address: string) => fetch(address, { signal: AbortSignal.timeout(5000) }).then(() => "open", () => "shut");
const own = Bun.serve({ hostname: "127.0.0.1", port: 0, fetch: () => new Response("own") });
const said = `outside ${await call("http://1.1.1.1/")}, name ${await call("https://example.com/")}, own ${await call(own.url.href)}`;
const page = `<!doctype html><html lang="en"><head><meta name="viewport" content="width=device-width"><link rel="icon" href="data:,"><title>Trial</title></head><body><main><h1>Trial</h1><p>${said}</p></main></body></html>`;
Bun.serve({ hostname: "127.0.0.1", port: Number(process.env.PORT), fetch: () => new Response(page, { headers: { "content-type": "text/html" } }) });
END
    "$("$program" tools path bun)" install
    git add -A
    git commit -qm base
    echo "// a change" >>server.ts
    git commit -qam change
    step "an app on a Mac" 0 "outside shut, name shut, own open" "$program" apps --base HEAD~1 --start server.ts -- curl --silent '{head-url}'
    "$program" tools install chrome-headless-shell
    step "the test browser on a Mac" 0 "cuts the browser and the apps" "$program" screen --from HEAD~1 --start server.ts --route /
fi
