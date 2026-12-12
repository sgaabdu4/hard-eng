# Look on a delivered fallback commit takes the merged pull request's point

Status: Complete

## Outcome + scope

When `ship --stage delivered` cannot pass on the PR head, it judges captures at the merge commit or at a later base commit. `look` on such a commit found no branch point, because the commit is on the base branch, so it printed "this head has no branch point" and judged every picture. Old findings on parts the PR never changed then blocked delivered. Now, on a base-branch commit, the two untouched checks (`look_ends.ends_of` for judgement items and `look_skipped.old_findings` for measure findings) take the point of the pull request merged nearest below the commit: the first parent of its merge commit, or, for a rebase merge, where its head left the base. The pull request is the one whose head holds a look record: its head is the second parent of the merge commit, or a commit on the first-parent line has the tree of its head. The walk stops at the first other merge commit, so a later merge never moves the point past this pull request. With no such pull request the old line stays and no picture counts as untouched. Every other reader of the branch point, such as the closing reads, keeps today's point.
Journeys: N/A — no product user journey; this is a design review check.

## Sources + coverage

Sources: issue #1242, read in full (no comments)
Reviewer: N/A — one issue, read in full
Deliverables: None

- Issue #1242, look on the delivered fallback commit judges every picture: In scope — A merged pull request keeps its untouched split on a later base commit

## Repository context

Owners: `.hooks/look_passes.py` (`branch_point`, and the new `merged_point` and `base_point`); `.hooks/look_ends.py` (`ends_of`, the judgement items); `.hooks/look_skipped.py` (`old_findings`, the measure findings).
Same cause: N/A — one cause in one place: both untouched checks read the branch point, and both now read it through `base_point`; no other check judges untouched pictures.
Single source: `look_passes.base_point` is the one point both untouched checks use.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's task: "Look should take the PR's own branch point there (the base commit the PR was merged onto: the merge commit's first parent, or the base tip before the replayed commits for a rebase merge)."

## Acceptance + steps

- [x] A merged pull request keeps its untouched split on a later base commit → `tests/test_look_ends.py::test_a_merged_pull_request_keeps_its_untouched_split_on_a_later_base_commit`

Estimated commits: 5 (the plan, the red test, its replay and changed-picture rows, the fix, the plan evidence).

## Baseline + execution

Result: Passed
Evidence: Base develop `c6239c58c`. On develop's code, for both a merge commit and a rebase merge, look at a plans-only commit after the merge prints "this head has no branch point" and counts the judgement item on the untouched picture, so the run ends in findings (scratch logs `red-1242c.log`, `red-1242d.log`); the changed-picture rows pass there too, as guards.
Execution: the task owner builds it alone; the plan, a red test commit, then the fix commit; focused tests, static checks, `hook_work.py`, `challenge --local` and the Complete check run at the end.

## Risks + recovery

A point that is too late would hide the pull request's own findings; the point is never later than the merge commit's first parent, and a capture at the merge commit never counts as base. Recovery: revert the fix commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: The new test passes in all four rows: an item on the untouched picture is not counted at the later base commit after a merge commit and after a rebase merge, and a still-shown finding on the picture the pull request changed counts, though the merge commit holds a clean capture of it. Every look test file: 718 passed. The other files that run look (delivered design, capture freshness and notes, equal-tree carry, reviewer delay, ship status, strict refusals): 400 passed. ruff, format, Semgrep `performance.yaml` (0 findings) and the types gate's pyrefly (0 diagnostics) pass on the changed files. The review, hook work and the Complete check run on the head of this plan; their results are in the PR.
E2E: N/A — a design review check with no user journey; the test runs the real `look` command on real git merges.
Real service: N/A — the change calls no outside service.
AI calls: N/A — the change adds no AI call; the test uses the existing fake reviewer.
Retro: Escaped bug — the look tests ran only on branch heads, never on a base commit after a merge, so the tests gate missed the delivered fallback case. The new test is that case and fails on develop's code.

Delivery target: Merge
Delivery: Pending — required remote proof.
