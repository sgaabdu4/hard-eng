#!/bin/sh
set -eu

here=$(cd "$(dirname "$0")/.." && pwd)
hard_eng=${HARD_ENG:-$here/target/debug/hard-eng}
fixture=$here/tests/fixtures/ts-workspace
user=$(id -un)

if ! sudo -n true 2>/dev/null; then
    echo "net-closed: this trial needs passwordless sudo for 'unshare -n'." >&2
    exit 2
fi
if [ ! -x "$hard_eng" ]; then
    echo "net-closed: build the program first: cargo build --locked" >&2
    exit 2
fi
bun=$("$hard_eng" tools path bun)
if [ ! -d "$fixture/node_modules" ]; then
    echo "net-closed: run hard-eng tools install, then bun install --frozen-lockfile in $fixture" >&2
    exit 2
fi

strace_bin=$(command -v strace || true)
work=$(mktemp -d)
if [ -z "${KEEP_WORK:-}" ]; then
    trap 'rm -rf "$work"' EXIT
fi
cp -a "$fixture" "$work/ws"
ws=$work/ws
local_vars=$(git rev-parse --local-env-vars)
unset $local_vars
git -C "$ws" init -q
git -C "$ws" add .gitignore bun.lock bunfig.toml hard-eng.json package.json tsconfig.base.json expected.json packages
git -C "$ws" -c user.name=trial -c user.email=trial@example.invalid commit -q -m base
base=$(git -C "$ws" rev-parse HEAD)

rows=$work/rows
: >"$rows"

quiet_vars="DO_NOT_TRACK=1 BUN_ENABLE_CRASH_REPORTING=0"
vars=$quiet_vars

closed() {
    out=$1
    shift
    if [ -n "$strace_bin" ]; then
        sudo -n unshare -n sudo -n -u "$user" env -u DO_NOT_TRACK -u BUN_ENABLE_CRASH_REPORTING ${vars} NO_COLOR=1 XDG_DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}" \
            "$strace_bin" -f -qq -e trace=connect -o "$out.trace" "$@" >"$out" 2>"$out.err"
    else
        sudo -n unshare -n sudo -n -u "$user" env -u DO_NOT_TRACK -u BUN_ENABLE_CRASH_REPORTING ${vars} NO_COLOR=1 XDG_DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}" \
            "$@" >"$out" 2>"$out.err"
    fi
}

attempts() {
    if [ -z "$strace_bin" ]; then
        echo "not measured (strace is not installed)"
        return
    fi
    grep 'connect(' "$1.trace" 2>/dev/null | grep -v 'AF_UNIX' | grep -v '127\.0\.0\.1' | grep -vc '::1' || true
}

trial() {
    name=$1
    run=$2
    shift 2
    set +e
    (cd "$ws" && closed "$work/$name-$run.out" "$@")
    code=$?
    set -e
    printf '%s\t%s\t%s\t%s\n' "$name" "$run" "$code" "$(attempts "$work/$name-$run.out")" >>"$rows"
}

each_tool() {
    run=$1
    trial "bun test" "$run" "$bun" test --no-install
    trial "bun lint" "$run" "$bun" --config=/dev/null lint --no-script --no-config-lookup --no-inline-config \
        --no-ignore -c "$here/src/lint-settings.json" --format json -- packages
    trial "bun fmt" "$run" "$bun" --config=/dev/null fmt --no-script --no-config --no-editorconfig \
        --ignore-path /dev/null --print-width 100 --end-of-line lf --check -- packages
    trial "bun check" "$run" "$bun" --config=/dev/null check --no-script --no-pretty --all -p packages/shared/tsconfig.json \
        --noEmit --incremental false --composite false --noUnusedLocals --noUnusedParameters --listFiles
    trial "hard-eng check" "$run" "$hard_eng" check --base "$base" --root "$ws" --records "$work/records-$run"
    trial "hard-eng verify" "$run" "$hard_eng" verify --base "$base" --root "$ws" --records "$work/verify-$run"
}

printf '\nexport const negativeOne = -1;\n' >>"$ws/packages/shared/src/money.ts"
each_tool clean
each_tool second
vars=
each_tool plain
vars=$quiet_vars

printf 'var   wrong:number = "text";\nexport { wrong };\n' >"$ws/packages/shared/src/planted.ts"
printf 'import { expect, test } from "bun:test";\n\ntest("planted", () => {\n  expect(1).toBe(2);\n});\n' >"$ws/packages/shared/src/planted.test.ts"
each_tool failing

[ -z "${KEEP_WORK:-}" ] || echo "net-closed: files kept in $work"
printf '%-16s %-8s %-10s %s\n' tool run exit_code connection_attempts
while IFS="$(printf '\t')" read -r name run code count; do
    printf '%-16s %-8s %-10s %s\n' "$name" "$run" "$code" "$count"
done <"$rows"
echo "In the plain rows the caller sets neither DO_NOT_TRACK nor BUN_ENABLE_CRASH_REPORTING. hard-eng sets both for the tools itself, so only the direct tool rows show a difference."
if [ -z "$strace_bin" ]; then
    echo "strace is not installed, so connection attempts were not counted. A tool that called out would have failed the call, because the network was closed."
fi
