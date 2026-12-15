# Fold adjacent commits under the branch limit

Status: Ready

## Outcome + scope

Fold an over-limit branch in order and preserve the final tree, the history rules and commit subjects used by update checks. Judge an edited fix plan by when it was first added.
Journeys: N/A — command-line Git operation with no screen or messages to other people.

## Sources + coverage

Sources: Hard Eng issue #1341, read in full; Hard Eng issue #1342, read in full; settled implementation briefs, read in full.
Reviewer: The source reader asked for exact join barriers, all subject readers, rollout checks, the old-plan date source, and the long-branch proof. Added each item below.
Deliverables: None.

- Adjacent joins and the commit cap: In scope — Fold adjacent code and test commits in order and stop at the requested count
- Plan, Regression and Pin barriers: In scope — Join plan-only commits only with plan-only commits, keep mixed commits alone, and keep the first row-file change alone across all plans
- Subjects and history rollback: In scope — Keep reader-sensitive subjects at the start of a group, and undo a fold that adds problem text even when the same rule already failed
- Real branch proof: In scope — Prove the count, final tree and history results on the long branch over develop and main, in full and push modes
- Old fix plans: In scope — Accept an edit to a fix plan written before the Regression rule and still require a Regression row for a new fix plan

## Repository context

Owners: `.hooks/fold.py` owns the join and rollback. `.hooks/plan_order.py` owns the shared Regression age check. Git fixtures exercise both.
Same cause: #1029 introduced file-subset joins and a barrier for every Regression-row file touch. Both join behavior and rollback live in `.hooks/fold.py`. Both Regression modes use `_older_than_rule`, which mistook the date of an edit for the date an existing plan was added.
Single source: `plans` owns plan path and capture classification. `plan_order_full` owns full Regression and Pin row parsing. `update_runner` owns update subjects. `change_size._history` owns the history rules. `plan_order._older_than_rule` serves both Regression modes.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous implementation and local commits on `fix/fold-barriers` from `origin/develop` under the settled #1341 and #1342 briefs. The coordinator owns review and delivery.

## Acceptance + steps

- [ ] Regression: Fold adjacent code and test commits in order and stop at the requested count (#1341) → `tests/test_fold.py::test_neighbours_with_different_code_files_join`, `tests/test_fold.py::test_a_long_branch_folds_under_the_limit_with_the_same_tree`, `.hooks/fold.py`.
- [ ] Join plan-only commits only with plan-only commits, keep mixed commits alone, and keep the first row-file change alone across all plans (#1341). Use `_full_judged` and the inline-test handling in `first_change` → `tests/test_fold.py::test_the_first_row_file_change_of_an_unchanged_plan_stays_alone`, `tests/test_fold.py::test_an_inline_regression_keeps_the_first_fix_and_its_parent_tree` and the plan boundary tests.
- [ ] Keep reader-sensitive subjects at the start of a group, and undo a fold that adds problem text even when the same rule already failed (#1341). Audit `change_size`, `challenge_carry`, `challenge_bundle`, `delivered_wait`, `update_runner` and `update` → `tests/test_fold.py::test_an_update_subject_stays_first_in_its_group`, `tests/test_fold.py::test_a_fold_that_adds_a_history_problem_is_refused`.
- [ ] Prove the count, final tree and history results on the long branch over develop and main, in full and push modes (#1341) → `tests/test_fold.py::test_a_long_branch_folds_under_the_limit_with_the_same_tree` for the controlled case and eight history reads in separate processes around the real CLI run. Delete the scratch clone after recording results.
- [ ] Regression: Accept an edit to a fix plan written before the Regression rule and still require a Regression row for a new fix plan (#1342). Use the oldest adding commit from `git log --diff-filter=A`, or use the branch commit date for a plan the branch adds → `tests/test_plan_order.py::test_an_edit_to_a_fix_plan_written_before_the_rule_is_not_judged`, `tests/test_plan_order.py::test_a_fix_plan_added_after_the_rule_needs_a_regression_row`, `.hooks/plan_order.py`. Both tests run in full and push modes. Recheck slice 6 with its original Same cause line once the workaround is removed.

## Baseline + execution

Result: Passed
Evidence: `uv run python .hooks/hard-eng.py check --plan-stage Draft` reused passing develop CI and passed both local secret scans. `uv run pytest tests/test_fold.py` passed all 14 existing cases. The three plan-order suites passed all 75 existing cases.
Execution: Observe each new repro fail before its test-only commit. Implement each fix in a separate commit. Retain valid fold cases and record the replacement proof for changed cases. Use the HE Learn escaped-bug step for both bugs. The coordinator reviews the verified local result.

## Risks + recovery

A join that changes the tree fails before moving the branch. A new history problem restores the original head.

## ux_reference

N/A — the command has no visual interface.

## Verification

Result: Pending
Evidence: Run `tests/test_fold.py`, the fold caller tests, the plan-order cases, Ruff, Pyrefly, Semgrep performance rules, the hook work comparison and local Complete. Record both counts, equal-tree result and the full and push-mode history output from both merge bases in the slice 6 clone.
E2E: Required — run the real command in the disposable clone, inspect its commit count and tree, and compare the history checks.
Real service: N/A — no changed code calls an outside service.
AI calls: N/A — no AI calls.

Delivery target: PR
Delivery: Pending — required remote proof.
