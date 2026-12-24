#!/bin/sh
# Its only output line is proved=yes when the merged request of this push passed the gate on the same tree. Each doubt gives proved=no. The reason goes to standard error.
set -u
repo=repos/$GITHUB_REPOSITORY
workflow=ci.yml

no() {
    echo "gate parts run: $1" >&2
    echo proved=no
    exit 0
}

# The last word of `ask` is the jq filter. Each filter first refuses a reply that is not exactly one JSON document.
ask() {
    path=$1
    shift
    reply=$(gh api "$path") || no "no answer for $path"
    answer=$(printf '%s' "$reply" | jq -ers "$@") || no "$why"
}

why="the push has not exactly one merged request into this branch"
ask "$repo/commits/$GITHUB_SHA/pulls?per_page=100" --arg repo "$GITHUB_REPOSITORY" --arg branch "$GITHUB_REF_NAME" '
    select(length == 1) | .[0] | [.[] | select(.merged_at != null)]
    | select(length == 1) | .[0]
    | select(.base.ref == $branch and .base.repo.full_name == $repo and .head.repo.full_name == $repo)
    | .head.sha | strings'
head=$answer

why="a commit names no tree"
ask "$repo/git/commits/$GITHUB_SHA" 'select(length == 1) | .[0] | .tree.sha | strings'
tree=$answer
ask "$repo/git/commits/$head" 'select(length == 1) | .[0] | .tree.sha | strings'
[ "$answer" = "$tree" ] || no "the pushed tree is not the tree of the request"

why="the request did not hold the base before the push"
ask "$repo/compare/$BEFORE...$head?per_page=1" --arg before "$BEFORE" '
    select(length == 1) | .[0] | select(.status == "ahead" and .merge_base_commit.sha == $before) | .status'

why="the newest run of the request did not pass"
ask "$repo/actions/workflows/$workflow/runs?event=pull_request&head_sha=$head&per_page=100" \
    --arg repo "$GITHUB_REPOSITORY" --arg head "$head" --arg path ".github/workflows/$workflow" '
    select(length == 1) | .[0] | select(.total_count == (.workflow_runs | length)) | .workflow_runs
    | select(all(.[]; .run_number | type == "number"))
    | max_by(.run_number).run_number as $newest | map(select(.run_number == $newest)) | select(length == 1) | .[0]
    | select(.event == "pull_request" and .status == "completed" and .conclusion == "success")
    | select(.head_sha == $head and .path == $path and .head_repository.full_name == $repo)
    | .id | numbers'
run=$answer
note=gate-tree-$tree-$BEFORE

why="run $run did not judge this tree on this base"
ask "$repo/actions/runs/$run/artifacts?name=$note&per_page=100" --arg name "$note" '
    select(length == 1) | .[0] | any(.artifacts[]; .name == $name and .expired == false)'

named=0
for key in $CACHES; do
    why="the base branch has no cache $key"
    ask "$repo/actions/caches?ref=refs/heads/$GITHUB_REF_NAME&key=$key&per_page=100" --arg key "$key" '
        select(length == 1) | .[0] | any(.actions_caches[]; .key == $key)'
    named=$((named + 1))
done
[ "$named" -gt 0 ] || no "no cache is named"

echo "gate parts left out: run $run passed on tree $tree" >&2
echo proved=yes
