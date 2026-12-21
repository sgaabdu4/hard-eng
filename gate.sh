#!/bin/sh
set -eu
cd "$(dirname "$0")"
unset RULE_VARIANTS

cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings

if git ls-files -co --exclude-standard -z -- '*.rs' |
    xargs -0 -r grep -nE '#!?\[(allow|expect|ignore|rustfmt::skip)|cfg_attr\([^)]*(allow|expect|ignore)'; then
    echo "gate: a switch-off attribute is refused. Fix the code." >&2
    exit 1
fi

listed=$(cargo test --locked -- --list --format terse | grep -c ': test$' || true)
if [ "$listed" -eq 0 ]; then
    echo "gate: no test is listed. At least one real test must run." >&2
    exit 1
fi
guard=$(mktemp -d)
trap 'rm -f "$guard/accessed"; rmdir "$guard"' EXIT
export HARD_ENG_TEST_DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
export HARD_ENG_TEST_GUARD="$guard"
export XDG_DATA_HOME="$guard"
status=0
cargo test --locked || status=$?
if [ -e "$guard/accessed" ]; then
    echo "gate: a test used the caller's data folder. Give it a private XDG_DATA_HOME." >&2
    exit 1
fi
exit "$status"
