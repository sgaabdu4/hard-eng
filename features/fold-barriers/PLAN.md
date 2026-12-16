# Fold adjacent commits under the branch limit

Status: Complete

## Outcome + scope

Fold an over-limit branch in order and preserve the final tree, history rules, Regression replay trees and commit subjects used by update checks. Preserve the exemption for old fix plans only when the branch leaves their `Same cause:` line unchanged.
Journeys: N/A — command-line Git operation with no screen or messages to other people.

## Sources + coverage

Sources: Hard Eng issue #1341, read in full; Hard Eng issue #1342, read in full; settled implementation briefs, read in full.
Reviewer: The source reader asked for exact join barriers, all subject readers, rollout checks, the old-plan date source, and the long-branch proof. Its follow-up asked for separate Rust test and fix commits, a comparison for every replay candidate, and the exact slice 6 pass conditions. Added those to Acceptance and Verification.
Deliverables: None.

- Adjacent joins and the commit cap: In scope — Fold adjacent code and test commits in order and stop at the requested count
- Plan, Regression and Pin barriers: In scope — Join plan-only commits only with plan-only commits, keep mixed commits alone, and keep each row's first test and first fix commit alone across all plans
- Subjects and history rollback: In scope — Keep reader-sensitive subjects at the start of a group, and undo a fold that adds problem text even when the same rule already failed
- Regression replay: In scope — Undo a fold that changes a Regression replay's fix tree or parent tree
- Real branch proof: In scope — Prove the count, final tree and history results on the long branch over develop and main, in full and push modes
- Old fix plans: In scope — Accept an edit to a fix plan written before the Regression rule with its Same cause line unchanged, and still require a Regression row for a new fix
- Hook work: In scope — Remove per-line Python calls from the pre-push comment pre-scan while preserving its candidate selection

## Repository context

Owners: `.hooks/fold.py` owns the join and rollback. `.hooks/plan_order.py` owns the shared Regression age check. Git fixtures exercise both.
Same cause: #1029 introduced file-subset joins and a barrier for every Regression-row file touch. Both join behavior and rollback live in `.hooks/fold.py`. Both Regression modes use `_older_than_rule`, which mistook the date of an edit for the date an existing plan was added.
Single source: `plans` owns plan path and capture classification. `plan_order_full` owns full Regression and Pin row parsing. `update_runner` owns update subjects. `update_pr.generated` owns generated commit classification. `change_size._history` owns the history rules. `plan_order.old_fix_plans` serves both Regression modes.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous implementation and local commits on `fix/fold-barriers` from `origin/develop` under the settled #1341 and #1342 briefs. The coordinator owns review and delivery.

## Acceptance + steps

- [x] Regression: Fold adjacent code and test commits in order and stop at the requested count (#1341) → `tests/test_fold.py::test_neighbours_with_different_code_files_join`, `tests/test_fold.py::test_a_long_branch_folds_under_the_limit_with_the_same_tree`, `.hooks/fold.py`.
- [x] Join plan-only commits only with plan-only commits, keep mixed commits alone, and keep each row's first test and first fix commit alone across all plans (#1341 correction). Use `_full_judged`, `first_test_commit` and `first_change`. The Rust fixture must keep the real fix separate from its inline test → `tests/test_fold.py::test_the_first_row_file_change_of_an_unchanged_plan_stays_alone`, `tests/test_fold.py::test_an_inline_regression_keeps_the_first_fix_and_its_parent_tree` and the plan boundary tests.
- [x] Keep reader-sensitive subjects at the start of a group, and undo a fold that adds problem text even when the same rule already failed (#1341). Generated updates and debt records stay alone so the updater still sees separate project work. Audit `change_size`, `challenge_carry`, `challenge_bundle`, `delivered_wait`, `update_runner` and `update` → `tests/test_fold.py::test_an_update_subject_stays_first_in_its_group`, `tests/test_fold.py::test_a_fold_that_adds_a_history_problem_is_refused`.
- [x] Undo a fold that changes a Regression replay's fix tree or parent tree (#1341 correction). Compare both trees before and after for every candidate → `tests/test_fold.py::test_a_fold_that_moves_the_regression_replay_parent_is_refused`.
- [x] Prove the count, final tree and history results on the long branch over develop and main, in full and push modes (#1341) → `tests/test_fold.py::test_a_long_branch_folds_under_the_limit_with_the_same_tree` for the controlled case. Run the real CLI on a disposable clone of `speed/slice-6`. Read `_broken` before and after for each range and mode, in eight separate processes. Delete the clone after recording results.
- [x] Regression: Accept an edit to a fix plan written before the Regression rule with its Same cause line unchanged, and still require a Regression row for a new fix (#1342 correction). Read the current cause's origin with the rule's date in one Git history query → `tests/test_plan_order.py::test_an_edit_to_a_fix_plan_written_before_the_rule_is_not_judged`, `.hooks/plan_order.py`. The test runs in full and push modes. Slice 6 must pass its develop history check in both modes with its original Same cause line.
- [x] A later cause or a newer plan still needs a Regression row → `tests/test_plan_order.py::test_a_fix_plan_added_after_the_rule_needs_a_regression_row`, `tests/test_plan_order.py::test_a_new_same_cause_line_in_an_old_plan_needs_a_regression_row`. Both tests run in full and push modes.
- [x] Keep a deleted Pin target's first deletion separate, and keep a new fix cause from inheriting the date of a folded draft → `tests/test_fold.py::test_a_pin_row_keeps_its_first_file_deletion_separate`, `tests/test_fold.py::test_folding_an_old_plan_draft_does_not_exempt_a_new_fix`.
- [x] Still refuse deletion of the Regression row for a newer fix on an older plan → `tests/test_plan_order.py::test_removing_the_regression_row_for_a_later_fix_is_refused`.
- [x] Remove per-line Python calls from the pre-push comment pre-scan while preserving its candidate selection → `tests/test_comments_compiles.py::test_the_comment_block_prescan_makes_no_extra_calls_per_line`, `tests/test_comments.py::test_pre_push_rejects_a_pushed_comment_block`.

## Baseline + execution

Result: Passed
Evidence: `uv run python .hooks/hard-eng.py check --plan-stage Draft` reused passing develop CI and passed both local secret scans. `uv run pytest tests/test_fold.py` passed all 14 existing cases. The three plan-order suites passed all 75 existing cases.
Execution: Observe each new repro fail before its test-only commit. Implement each fix in a separate commit. Retain valid fold cases and record the replacement proof for changed cases. Use the HE Learn escaped-bug step for both bugs. The coordinator reviews the verified local result.

## Risks + recovery

A join that changes the tree fails before moving the branch. A new history problem or a different replay tree restores the original head.

## ux_reference

N/A — the command has no visual interface.

## Verification

Result: Passed
Evidence: Initial red runs found 9 fold failures and 2 old-plan failures. The correction tests then found 2 fold failures and 4 failures for a new or rewritten Same cause line. Green runs passed 20 fold tests, 35 fold caller tests, and 83 plan-order and Pin tests. Changed-file Ruff format, lint, complexity and annotations passed. Pyrefly reported zero diagnostics. The Semgrep performance rules and changed-file duplication scan found zero issues. `check --plan-stage Complete --base origin/develop` passed. The base policy leaves the full test, security and performance gates to PR CI.
E2E: Passed — The real fold CLI on both slice 6 snapshots reached 79 commits with the same final tree and identical history output in each range and mode. The scratch clone was deleted after recording the results.
Real service: N/A — no changed code calls an outside service.
AI calls: N/A — no AI calls.
Retro: The test gate missed the old fold cap and the edited old plan → `tests/test_fold.py::test_neighbours_with_different_code_files_join`, `tests/test_plan_order.py::test_an_edit_to_a_fix_plan_written_before_the_rule_is_not_judged`. The corrections exposed missing inline and replay guards plus a newly added Same cause line → `tests/test_fold.py::test_an_inline_regression_keeps_the_first_fix_and_its_parent_tree`, `tests/test_fold.py::test_a_fold_that_moves_the_regression_replay_parent_is_refused`, `tests/test_plan_order.py::test_a_new_same_cause_line_in_an_old_plan_needs_a_regression_row`. Ready caught source-coverage wording and stale test references in `features/commit-fold/PLAN.md`; updated the source rows and the old plan's links. Ruff caught one wrapped test call; formatted it.

### History facts checked

- The plan-order checks compare plans against named tests, screen changes and feature code. Keeping plan commits apart from code and keeping mixed commits alone preserves those boundaries.
- `first_test_commit` and `first_change` distinguish an inline Rust test from its first fix. Both commits stay alone. The replay guard compares the fix and parent trees, including the parent used by `regression_red`.
- `hotfix_problem` inspects commit order to find the start of stacked work. The guard still runs it and refuses new problem text. `progress_check` reads the changed paths and current plan text.
- `change_size` and `update_runner` match the exact repair subject. `update` checks repair membership or the subject set for a repair-only diff. The update PR and notice code also checks the release update prefix.
- `challenge_carry` compares full message lists for rebase carry and uses the equal-tree path after a fold. `challenge_bundle` presents subjects and bodies to the reviewer. `delivered_wait` searches complete messages for revert text.
- The release marker and the debt-record subject also mark generated work. Keeping those commits separate preserves the updater's detection of follow-up work, including a release-marker commit with a reworded subject.

### Review

- The initial review used a fresh Codex session after the Claude CLI failed and Antigravity reported an exhausted quota. Its findings led to separate update and debt records, barriers for deleted Pin paths and later fix causes, stricter cause dating with one history query, and removal of the detached push fallback.
- The independent Claude closing review found one duplicate predicate. Fold now uses the generated update marker or repair subject, and the exact debt-record subject. The updater writes the release marker on every commit with its update prefix.
- The original installed pre-push benchmark refused the same Fallow configuration on all three copies. The `dead-code-duplicates` gate selected `dead-code,dupes` without `health`. The local remote worked, and the check refused the gate configuration before launching Fallow.
- After #1344, all three copies exited zero. The first pre-push count run found 104 more calls than base against a noise allowance of 84. The profile found 105 extra generator calls in the comment pre-scan, matching the 105 lines added across the four hook files. A single pass removes those calls. Candidate selection matched on 936 tracked source files and 6,248 tabulated inputs. The deterministic test found 999 additional calls for 999 added lines before the change and zero after it.
- PR #1349 shard 5 passed all 2,040 tests, then the red replay refused the two cases that already passed before #1342. The plan now lists those cases as acceptance evidence. The old-plan edit remains the red replay for #1342.

Review declined: .hooks/fold.py:274 Existing diagnostics can change their rendered commit IDs after a fold :: The coordinator required rollback for any new problem text. Comparing complete rendered diagnostics can therefore refuse a fold when the existing problem's text changes. The slice 6 release-range proof also verifies the result on a branch with existing diagnostics.

### Changed fold tests

- Removed test: tests/test_fold.py :: test_a_fix_never_moves_ahead_of_its_test_commit :: The replacement verifies that a test outside a Regression or Pin row can join code and that all messages stay in order. The row barrier and Rust fixtures protect actual test and fix boundaries.
- Removed test: tests/test_fold.py :: test_a_regression_row_file_never_joins_or_lets_a_commit_pass :: The replacement protects the first test and first fix on both sides, including plans unchanged on the branch and an inline Rust test. It also proves a later edit to the same code file can join.
- The unreachable-limit case now uses a mixed plan and code commit as the barrier. Disjoint code files can join. The CLI case still proves both arguments and now checks adjacent group subjects. The rollback case still proves refusal when a passing rule breaks and also covers a rule that already failed.

### Slice 6 results

- Original snapshot `d3204ed4632e`: the old fold reached only 152 toward 79 and left all 169 commits. The new fold reached 79 over develop and reduced the main range from 542 to 452. The tree stayed `b3c467bb449be9d142890dc4b9d3558d77915db1`.
- Develop merge base `21f1407061b550ec07ec6b03852790ace20a5200`: full and push `_broken` each returned `{}` before and after. Main merge base `55199eccc4ac61a5032abfd738fed12e39b4581b`: full and push each returned the same 15 existing Regression-order diagnostics before and after. The raw outputs matched byte for byte for each range and mode.
- Updated snapshot `9f6cbcd11122` has the original Same cause line. The plan dates to 5 Dec and the Regression rule to 12 Dec. The old check asked for a Regression row in both modes. The fixed check returned `{}` over develop in both modes before and after fold. The ranges again fell from 169 to 79 over develop and from 542 to 452 over main. The tree stayed `c6e275b0f6fd6955d2457a675990792d6a9751c9`, and main's 15 existing diagnostics matched byte for byte in both modes.

Delivery target: Merge
Delivery: Pending — CI on the PR into `develop`, then its rebase merge after release #1348, per the coordinator's ruling of 15 Dec 2026.
