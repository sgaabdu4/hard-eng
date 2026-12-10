# Replace a stale update branch whose extra commits sit on another remote branch

Status: Complete

## Outcome + scope

`update-pr` replaces the remote update branch when each of its commits that is not a generated update commit also sits on another current remote branch. When commits sit on no other branch, the refusal gives their count, the first three short SHAs with subjects, and the step to push them to their own branch from the fetched tip. Non-goals: patch-equivalent matching, and the lease checks that exist already (ancestor, generated commits, landed on the base).

## Sources + coverage

Sources: issue #1139 (the request), read in full.
Reviewer: N/A — one small source; its cases are the acceptance lines below.
Deliverables: None

- A stale update branch whose extra commits sit on another remote branch is replaced: In scope — A stale update branch whose extra commits sit on another remote branch is replaced
- The refusal names the commits that sit on no other branch and drops the "put those commits on" advice: In scope — One commit on no other branch keeps the branch; the refusal names it and gives the new step
- Patch-equivalent matching on another remote branch: Later — user, the task brief for #1139 limits the match to commits that sit on another remote branch

## Repository context

Owners: `update_lease` in `.hooks/update_pr.py` (the lease and its refusal); `generated_commits` and `REPAIR_SUBJECT` are reused. Tests live in `tests/test_update_pr_refusal.py`, which holds the other refusal cases of `update-pr`.
Same cause: N/A — no earlier fix of this cause. `update_lease` read only the base branch (`--cherry-pick`) and `landed`, which also reads only the base.
Single source: N/A — the list of other remote branches comes from one `ls-remote` call in `on_no_other_branch`; no value gains a second copy.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the task brief of the coordinator thread for issue #1139.

## Acceptance + steps

- [x] A stale update branch whose extra commits sit on another remote branch is replaced → `tests/test_update_pr_refusal.py::test_update_pr_replaces_an_update_branch_built_on_commits_another_remote_branch_holds`: failed before the fix, passes after it.
- [x] One commit on no other branch keeps the branch; the refusal names it and gives the new step → `tests/test_update_pr_refusal.py::test_update_pr_names_the_commits_that_sit_on_no_other_branch_and_keeps_them`: failed before the fix, passes after it.
- [x] A branch deleted on the remote after a fetch is no safe home → `tests/test_update_pr_refusal.py::test_update_pr_does_not_trust_a_remote_branch_that_was_deleted_after_a_fetch`: passes on the fix and fails when the check reads `--remotes=origin` instead of the current heads.
- [x] A fix pushed to the update branch itself is still kept → `tests/test_update_pr.py::test_update_pr_does_not_overwrite_a_fix_pushed_to_the_remote_branch` passes.

## Baseline + execution

Result: Passed
Evidence: 2026-12-10, develop ba4eca586: before the fix, the first and second tests above failed with exit 1 (the builder log `red2.log`). The failed behavior is the reproduction in issue #1139.
Execution: One builder, this session.

## Risks + recovery

The new path runs only inside `update-pr` and only when a commit that is not generated remains after the base checks: one `git ls-remote --heads origin` call and one `git rev-list` call. No hook that runs on commit, push or check gets slower. Matching is by commit hash against the current remote heads that this checkout has the objects of, so a feature branch that was rebase-merged and then deleted, or that moved on after the last fetch, still refuses; the message tells the person to run `git fetch origin` first, and otherwise to push the commits to their own branch. A revert restores the old refusal.

## ux_reference

N/A — command-line text only; no visible UI.

## Verification

Result: Passed
Evidence: the three new tests pass; the focused update tests and the checks are listed in the handback of this branch.
Review declined: .hooks/update_pr.py:333 a feature branch that moved on after the last fetch makes the refusal say the commits sit on no other branch :: the refusal keeps the branch, so no data is lost; a fetch before the check is a new call that the owner's order for #1139 rules out (one `ls-remote` and one `rev-list`); the message now tells the person to run `git fetch origin` first.
Review declined: .hooks/update_pr.py:389 a merge commit that resolves a conflict on the update branch is hidden by `--no-merges` :: this log already ran with `--no-merges` before this change, and a person who merges a feature branch into the update branch is outside the cases of #1139.
Review declined: .hooks/update_pr.py:327 .hooks/update_pr.py:565 a mirror with more than one push URL may hold the update tip but no feature branch :: that setup is outside the cases of #1139; the existing check of the push destination is unchanged.
Review declined: .hooks/update_pr.py:392 .hooks/update_pr.py:405 the failed-comparison branch repeats the `landed` fallback :: a failed log has no commit list to name in the refusal, so that case needs its own line; it is the old fall-through path, kept as it was.
E2E: N/A — no user journey changes; the tests run `update-pr` against a local origin.
Real service: N/A — the change calls no outside service; the test origin is a local bare repository.
Retro: (1) Escaped bug: `update_lease` checked the base branch only, so a stale update branch built on a long-lived feature branch passed the gates and refused by hand-check → the gate that should have caught it is `tests`; the first two acceptance lines are cases that fail on the base revision. (2) The static check refused `tests/test_update_pr.py` at 1052 lines → the tests moved to `tests/test_update_pr_refusal.py`; None beyond the existing HE-FILE-LENGTH gate. (3) The duplicates gate refused tests that copied lines of two older tests → the setup moved into the helpers `stacked_update` and `publish_second_update`; None beyond the existing duplicates gate. (4) The Complete check refused a branch whose plan rows came after the tests they name → the plan commit now comes first; None beyond the existing plan-first gate. (5) The owner asked for the smallest change, so an extra fetch of the other heads and its test case were removed → the limit is in Risks + recovery.
Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to develop.
