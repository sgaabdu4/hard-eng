#!/bin/sh
# Usage: green.sh <commit> <file of the runs of ci.yml that the host lists for the commit>
# Passes only when a push run of ci.yml on main finished with success for the commit. The host's own filter of success can leave such a run out, so the list is read whole.
set -eu
export LC_ALL=C
[ "$#" -eq 2 ] || { echo "green: usage: green.sh <commit> <file>" >&2; exit 2; }
found=$(jq -r --arg commit "$1" '[.workflow_runs[]
    | select(.path == ".github/workflows/ci.yml" and .head_sha == $commit and .event == "push"
        and .head_branch == "main" and .status == "completed" and .conclusion == "success")] | length' "$2")
[ "$found" -gt 0 ] || { echo "green: no push run of ci.yml on main passed for $1" >&2; exit 1; }
