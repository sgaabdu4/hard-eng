# A join judges no row, mock or merge that the default branch landed

Status: Complete

## Outcome + scope

A branch that joins the default branch passes the commit order checks in the four cases that the fix for #1807 left open: a landed `Pin:` row whose file moved, a landed row whose test got a new name, a landed Autonomous mock whose plan the branch ticks, and a branch that starts from the default branch and merges the other way. Non-goals: the order rules, the review of a join, the size limits of a hotfix, and a pull request straight from a default branch that has no merge commit.
Journeys: N/A — Hard Eng has no app screens; the change is inside one check.

## Sources + coverage

Sources: issue #1810, read in full
Reviewer: N/A — one short source.
Deliverables: None

- Case 1, a landed Pin row of a moved file: In scope — a join passes for a landed Pin row whose file the default branch moved
- Case 2, a landed Regression row of a renamed test: In scope — a join passes for a landed row whose test the default branch renamed
- Case 3, the mock of a landed plan: In scope — a ticked row of a landed plan asks no records for its landed mock
- Case 4, a join in the other direction: In scope — a join that starts from the default branch passes
- "A join passes in cases 1 to 4, in the push hook and in the full check": In scope — a join passes for a landed Pin row whose file the default branch moved
- "Own late work in the same joins still fails": In scope — own late work beside a landed Pin row of a moved file still fails
- "An ordinary branch starts no more Git processes than before": In scope — an ordinary branch asks Git nothing about the default branch

## Repository context

Owners: `.hooks/plan_order.py` (the history read, the mock order, the hook run), `.hooks/plan_order_full.py` (the full check, the only one that judges Pin rows and missing tests), `.hooks/plan_hotfix.py` (which commits and plans landed).
Same cause: the fix for #1807 left out landed commits, but three readers did not ask it: the row faults that depend on the files of today, `_redrawn`, and the search for a merge. Searched `.hooks/` for `_landed(`, `_redrawn(`, `unresolved_param_problem(`, `read_history(` and `show-pulls`: these are all the readers.
Single source: "which work landed" gets one owner, `.hooks/plan_hotfix.py`, beside `carried` and `unlanded_commits`; `.hooks/plan_order.py` has no room and gives its part to it.

## Decisions + authorization

Blockers: None
Authority: Autonomous — the maintainer ordered the open issues of this repository to be fixed and left design choices to the builder. The merge has its own yes.

- Decision: a fault of a landed plan is excused only when the merged default-branch commit has the same fault. So the row of a file that the branch itself moves, and of a test that the branch itself renames, still fails. A missing test is not excused when the branch point holds it and the merge base of the branch point and that commit lacks it: the default branch never had it, so the join dropped it. The simple form of the issue, no landed plan in the second look, would also hide an own late test under a landed plan.
- Decision: a landed Pin row whose test got a new name has the same cause as case 2 and gets the same answer.
- Decision: with a join, an Autonomous mock needs its records on this machine only when an own commit puts in the image or the approval.
- Decision: path simplification hides a merge that equals its first parent, and it also shortens the parents that a format such as `%P` prints. Only `--pretty=raw` names each parent. The one history read therefore uses `--sparse --pretty=raw`, keeps the same commits as before, and lists each merge of the walk. A second Git call would break the third "Done when" line.
- Decision: `_landed` moves to `.hooks/plan_hotfix.py`, which each check already loads before the order check, so no hook entry loads one more module.

## Acceptance + steps

- [x] Regression: a join passes for a landed Pin row whose file the default branch moved; `.hooks/plan_order_full.py` → `tests/test_plan_order_join.py::test_a_join_does_not_judge_a_landed_pin_row_whose_file_the_default_branch_moved`
- [x] Regression: a join passes for a landed row whose test the default branch renamed; `.hooks/plan_order_full.py` → `tests/test_plan_order_join.py::test_a_join_does_not_judge_a_landed_row_whose_test_the_default_branch_renamed`
- [x] Regression: a ticked row of a landed plan asks no records for its landed mock; `.hooks/plan_order.py` → `tests/test_plan_order_join.py::test_a_ticked_row_of_a_landed_plan_asks_no_records_for_its_landed_mock`
- [x] Regression: a join that starts from the default branch passes; `.hooks/plan_order.py` → `tests/test_plan_order_join.py::test_a_join_that_starts_from_the_default_branch_does_not_judge_its_history`
- [x] Logic: own late work beside a landed Pin row of a moved file still fails, and so does own work against such a row: an own move of the file, and an own refactor before its pin → `tests/test_plan_order_join.py::test_own_late_work_beside_a_landed_pin_row_of_a_moved_file_is_still_judged`, `tests/test_plan_order_join.py::test_own_work_against_a_landed_pin_row_is_still_judged`
- [x] Logic: an own late test with the old name of a landed row still fails, and so does an own rename of that test → `tests/test_plan_order_join.py::test_an_own_late_test_with_the_old_name_of_a_landed_row_is_still_judged`, `tests/test_plan_order_join.py::test_an_own_rename_of_the_test_of_a_landed_row_is_still_judged`
- [x] Logic: a join that drops the test that the branch point added for an open row still fails in the full check → `tests/test_plan_order_join.py::test_a_join_that_drops_the_own_test_of_an_open_row_is_still_judged`
- [x] Logic: a test that an earlier join brought and that the default branch renamed later stays excused → `tests/test_plan_order_join.py::test_a_join_does_not_judge_a_renamed_test_that_an_earlier_join_brought`
- [x] Logic: an own new image in a landed plan still needs its records → `tests/test_plan_order_join.py::test_a_ticked_row_of_a_landed_plan_asks_no_records_for_its_landed_mock`
- [x] Logic: own late work after a join that starts from the default branch still fails, and the landed test is not named → `tests/test_plan_order_join.py::test_own_late_work_after_a_join_that_starts_from_the_default_branch_is_still_judged`
- [x] Logic: an ordinary branch asks Git nothing about the default branch, also when its first commit is other work → `tests/test_plan_order_join.py::test_an_ordinary_late_test_branch_skips_hotfix_git_lookups`
- [x] Logic: the history read takes no fact from the text of a commit message → `tests/test_plan_order_join.py::test_the_history_read_takes_no_fact_from_a_commit_message`

## Baseline + execution

Result: Passed
Evidence: `uv run --no-sync pytest tests/test_plan_order_join.py tests/test_plan_order.py tests/test_plan_order_pin.py` on the starting code: 119 passed. All four cases were run on it with a small repository: cases 1 and 2 fail in the full check, cases 3 and 4 fail in the push hook and in the full check.
Execution: one builder. Order: this plan, the failing tests, the move of `_landed` with no change of behaviour, then one fix for each cause.

## Risks + recovery

- Existing tests: no expected value changes.
- Risk: the new form of the history read lists other commits. The old and the new form are compared on random merge histories, with both object formats.
- Cost: no more modules, processes or regex compiles on a passing run. A join with a finding reads the landed text of a faulty row with one `git cat-file` for each faulty row; when that row would be excused, it asks for the merge base once and reads the test file of the row at the branch point and at that base.
- Limit: an own move of a file that a landed Pin row names is refused as before.
- Limit: a join that deletes the whole test file of an open row, or the file that a Pin row names, passes the full check. The full check judges a test only in a file that exists, and keeps only the files of a Pin row that exist or that the branch changes. The code before the fix for this issue does the same.
- Limit: a join that drops the test of an open row passes when no own commit after it changes a file of the row, and in the push hook, which judges no missing test. The code before the fix for this issue does the same.
- Limit: a test that the branch point got from the default branch by a squash or a cherry-pick, and that the default branch then renamed, is refused, because the merge base does not hold it. No test covers this.
- Recovery: revert the fix commits; no state is stored.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On the commit with only the tests, 13 cases of `tests/test_plan_order_join.py` failed: the four joins, and own late work whose message also named the landed plan or its test. All 77 cases pass after the fixes. The 58 test files that use the order code gave 3,010 passed and 2 failed; those two, in `tests/test_push_text_checks.py`, count the commits of a clone and fail on the starting code too. The old and the new history read gave the same commits, changes and dates in 1,620 comparisons on random merge histories, 270 of them with SHA-256; in 270 of the 1,620 the new read also lists a merge that the old one hid. Static and quick pass. Each Regression row fails on the code before the fixes. The hook cost comparison gives no more calls, imports, file opens, process starts or regex compiles for each of the five entries, and the CPU times are inside the control band. A later repair added cases to `tests/test_plan_order_join.py`: `test_a_join_that_drops_the_own_test_of_an_open_row_is_still_judged` and the lone return case of `test_the_history_read_takes_no_fact_from_a_commit_message` fail on the code before that repair; `test_a_join_does_not_judge_a_renamed_test_that_an_earlier_join_brought` passes before and after. The history comparison and the hook cost comparison were not run again after that repair.
E2E: N/A — a check with no user journey.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: The fix for #1807 left out landed commits where it looked at commits, and three readers looked at files or at the merge itself → the four Regression tests above. The first static check refused the form of this plan and a copied test block → None — the existing gates caught both.

Delivery target: Merge
Delivery: Pending — required remote proof.
