# `ship --stage delivered` passes over a failed later commit (#1864)

Status: Complete

## Outcome + scope

`ship --stage delivered` no longer stops for good at a failed later develop commit when a newer commit holds the merge and its required checks passed. Non-goals: a change to what counts as a passed check, and a new option.
Journeys: N/A — no person uses a screen; a person or an agent runs a command and reads its lines.

## Sources + coverage

Sources: issue #1864 (`1864.md`), read in full
Reviewer: N/A — one short source, read by the builder; no second reader checked the coverage.
Deliverables: None

- #1864, "judge the later commits in order, and pass on the first one whose required checks pass and that `later_base_problem` accepts, while the failure on an earlier one is printed": In scope — a failed later commit is passed over for the newest newer commit that passes

## Repository context

Owner: `.hooks/delivered_wait.py`.
Same cause: GitHub and GitLab both use `wait_for_delivered_checks`, so one change serves both.
Single source: `_judge` stays the one place that accepts a commit. Paths searched: `.hooks`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner gave full authority for this backlog on 23 Dec 2026. Scope: local commits and checks on this branch; the coordinator owns review, push and delivery.
Decision: after a failed later commit the newest newer commit that passed is judged first. Before that, the newer commits that are on the base at that moment are read for a revert of the merge, whatever their checks say; a revert there refuses the stage.

Closed table. "Passed" means every required check of that commit passed. A later commit holds the merge and is on the base branch.

| Merge commit run | Later: none | Later: failed | Later: passed after failed | Later: running (after failed) |
| --- | --- | --- | --- | --- |
| passed | delivered | delivered | delivered | delivered |
| failed, PR head passed on the same tree | wait, then the failure | refused, names the last failed commit | delivered on the newest later commit that passed | wait for it |
| failed, else | the failure at once | the failure at once | the failure at once | the failure at once |
| cancelled | wait, then refused | refused, names the last failed commit | delivered on the newest later commit that passed | wait for it |
| running | wait on the merge commit | wait on the merge commit | wait on the merge commit | wait on the merge commit |

Attacks, each a test row: a passing commit that does not hold the merge; a newer commit where only one of two required checks passed; a skipped check on a later commit; a reverted merge, where the newest pass comes after the revert; a reverted merge where the revert itself failed or still runs, after a passing commit.

## Acceptance + steps

- [x] Regression: a failed later commit ended the delivered stage → `tests/test_delivered_newer.py::test_delivered_passes_over_a_failed_later_commit_for_the_newest_pass`. The fix changes `.hooks/delivered_wait.py`.
- [x] Logic: a failed later commit is passed over for the newest newer commit that passes → `tests/test_delivered_newer.py::test_delivered_passes_over_a_failed_later_commit_for_the_newest_pass`
- [x] Logic: with no newer pass, a running newer commit is waited for → `tests/test_delivered_newer.py::test_delivered_waits_for_a_newer_commit_that_is_running`
- [x] Logic: each cell of the delivered table has its result → `tests/test_delivered_newer.py::test_each_cell_of_the_delivered_table`
- [x] Logic: a newer commit with one of two required checks passed does not count → `tests/test_delivered_newer.py::test_a_pass_of_only_some_required_checks_is_no_delivery`
- [x] Logic: a skipped check on a later commit still stops the stage → `tests/test_delivered_newer.py::test_a_skipped_check_on_a_later_commit_still_refuses`
- [x] Logic: a passing commit that does not hold the merge and a reverted merge do not count → `tests/test_delivered_newer.py::test_a_newer_pass_that_cannot_prove_the_merge_is_refused`
- [x] Logic: a later revert that failed or still runs refuses the newer pass before it → `tests/test_delivered_newer.py::test_a_later_revert_refuses_the_newer_pass_before_it`

## Baseline + execution

Result: Passed
Evidence: On the base commit `e983fbaba`, `pytest` on seven test files of the changed functions of this branch: 198 passed, exit 0.
Execution: One builder: this plan, a test commit that fails on the unchanged code, then the fix. The coordinator runs the code review through `challenge`.

## Risks + recovery

- After a failure each newer commit is read once before the wait, so the stage makes one more check read for each. The reads stop at the time limit.
- With no failed later commit before it, a later commit that passed still counts when a still later commit reverts the merge, as on the base. A revert that reaches the base after the stage has read the newer commits is not seen.
- Cost: no new import, file read or process start on a path that Stop, pre-push, session or guard runs.
- Recovery: revert the commits of this issue; no stored state stays behind.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: The 20 cells of the table and the attacks pass, each as a test row. On this branch, `pytest` on the 10 test files of the changed functions: 546 passed, exit 0.
E2E: N/A — no user journey; the named tests run the command path.
Real service: N/A — no outside service is called in the tests.
AI calls: N/A — none.
Retro: Escaped bug on the base branch: a failed later commit ended the stage → `tests/test_delivered_newer.py::test_delivered_passes_over_a_failed_later_commit_for_the_newest_pass`.

Delivery target: Merge
Delivery: Pending — required remote proof.
