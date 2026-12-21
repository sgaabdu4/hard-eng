# Batch 25: independent regression proofs

Status: Complete

## Outcome + scope

Keep other proofs and skipped tests visible in a failed check. This covers S2 of #1634 on top of batch 16.
Journeys: N/A — only check output changes, with no screen or message journey.

## Sources + coverage

Sources: issue #1634 with its comment, batch 25 builder brief of 21 Dec 2026, all four repair briefs and reviews, the closing review and the exit for area A, all read in full.
Reviewer: The independent reader found an unsupported rule for existing stops, missing proof of a missing commit, and gaps in the final count, hook paths, stop list, S1 handoff, red evidence, edit limits, safety and report rows. Added those rows and kept existing owed reasons as preservation tests. The Later rows keep the standing authority required by HE-SOURCE-COVERAGE alongside the coordinator ruling.
Deliverables: None

- Exit A: In scope — For suites left to CI (`CI_LEAVES` set), `check_regressions` gives exactly develop's result at `6da43067b329`.
- Exit A: In scope — when a lockfile gate failed, every candidate is owed with the lockfile reason, no command is asked, and the tally reports as on develop.
- Exit A: In scope — The full local path keeps slice S2.
- Exit A: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026: "Under CI ownership a failed lock owes every proof, as on develop; a finer rule is its own issue."
- Repair 4, B: In scope — a Ready parent is progress-checked when its own file changed in any way (a tick-only change too) or when one of its steps changed.
- Repair 4, B: In scope — a fault in an unrelated plan does not stop the progress check of the others, and each independent fault is counted.
- Repair 3, N1: In scope — Each stored key keeps the form of `origin/develop`.
- Repair 3, N2: In scope — A moved plan with no `Status` is skipped
- Repair 3, N2: In scope — Two fault entries with the same text count one time.
- Repair 3, N3: In scope — Run each reviewer input on `origin/develop` first.
- Repair 2, ruling 1: In scope — A failed lock gate stops exactly the tests and generated gates of the groups whose install it is, and their proofs are owed. Every other group runs and its proof is judged.
- Repair 2, ruling 2: In scope — two languages in one folder, both installs pass, only the Bun tests fail: the Python proof is judged and proved; the Bun proof follows its own result.
- Repair 2, ruling 3: In scope — The recap count equals the number of planted faults, and each fault text appears one time.
- Repair 1, ruling 1: In scope — A failed lock gate stops only what uses that install.
- Repair 1, ruling 2: In scope — One fault, one entry, through every path.
- Repair 1, ruling 3: In scope — An old plan never stops candidate collection.
- Repair 1, ruling 4: In scope — The continuation runs only where its reports are used.

- Brief, end 1, "A deferred plan fault in plan A and a wrong row in plan B: both lines print, the proofs of the rows that the fault does not touch run, and the skipped-test report runs.": In scope — A deferred plan fault in plan A and a wrong row in plan B: both lines print, the proofs of the rows that the fault does not touch run, and the skipped-test report runs.
- Brief, end 2, "A malformed row and a good row in one plan: the form line prints, and the good row is a candidate that is proved, failed or owed.": In scope — A malformed row and a good row in one plan: the form line prints, and the good row is a candidate that is proved, failed or owed.
- Brief, end 3, "A failed lockfile gate owes only the proofs of the group or groups that it serves, with batch 16's owed words. The proofs of other groups run.": In scope — A failed lockfile gate owes only the proofs of the group or groups that it serves, with batch 16's owed words. The proofs of other groups run.
- Brief, end 4 and #1634, Wanted 8, "One run reports every failure that does not depend on another. Batch 16's end block lists each of them and its count is right.": In scope — One run reports every failure that does not depend on another. Batch 16's end block lists each of them and its count is right.
- Brief, end 5, "A run with none of these faults: same output, same exit code and same process starts as `origin/develop`.": In scope — A run with none of these faults: same output, same exit code and same process starts as `origin/develop`.
- #1634, Wanted 1, "Every candidate ends in one of three states that the run prints: proved, failed, or owed with its reason and the place that will run it. No candidate drops with no line.": In scope — Every candidate ends in one of three states that the run prints: proved, failed, or owed with its reason and the place that will run it. No candidate drops with no line.
- #1634, Wanted 2, "A deferred plan fault does not stop the skipped-test report or the proofs of other rows.": In scope — A deferred plan fault does not stop the skipped-test report or the proofs of other rows.
- #1634, Wanted 3, "One bad row does not hide the other rows of its plan.": In scope — One bad row does not hide the other rows of its plan.
- Brief, Closed rules, "A proof that this change lets run in a run that already failed cannot turn the run to passed.": In scope — A proof that this change lets run in a run that already failed cannot turn the run to passed.
- Brief, Closed rules, "its plan row must parse, its own group's install and lockfile gates must have passed, its fix commit must exist.": In scope — its plan row must parse, its own group's install and lockfile gates must have passed, its fix commit must exist.
- #1634, Wanted, "A real red proof stays required.": In scope — A real red proof stays required.
- Brief, Ends for every fix, "No check becomes weaker. Name the tests that prove the old stops still stop.": In scope — No check becomes weaker. Name the tests that prove the old stops still stop.
- Brief, Ends for every fix, "Every line that a fix prints has a test of its words.": In scope — Every line that a fix prints has a test of its words.
- Brief, Closed rules and #1634, "No new option, setting or dependency.": In scope — No new option, setting or dependency.
- #1634 comment: In scope — the final line counts the failures that are not gates.
- Closed rules: In scope — Nothing else stops a proof. List each stop that the code has today and say for each: kept (with the need), or removed.
- Closed rules: In scope — its fix commit must exist.
- Opening: In scope — keep your change inside `check_regressions` to the fewest lines, in one commit of its own, and say which lines they are
- Closed rules: In scope — No hook reaches this code. Prove it with `hook_work.py`
- Ends for every fix: In scope — Added work is allowed only when it is the fix itself and runs only in the fixed case
- Tests: In scope — Each end 1 to 3 as a test that fails on `origin/develop` with one line where two are owed.
- Ends for every fix: In scope — The smallest change at the owner of the fault. No new module unless a file would pass 1,000 lines
- Closed rules: In scope — If you need room, move one whole block to its owner in its own commit first.
- Ends for every fix: In scope — No new check, no new option, no new dependency.
- Ends for every fix: In scope — No suppression, no skip marker, no ignore comment, no allowlist entry, no baseline.
- Ends for every fix: In scope — list the forms and give each a test row or a row that says it is open.
- Ends for every fix: In scope — No code comment unless one terse line of "why" is needed. Never rewrite a whole file: small exact edits.
- Ends for every fix: In scope — No project, client or person name and no local path in a test, the plan, a commit message or a fixture.
- Ends for every fix: In scope — Remove dead old code only in the functions you touch, and only with proof that nothing calls it.
- Flow 4: In scope — A failing assertion must not print a mapping built from the process environment: assert on the one value.
- Flow 5: In scope — After each fix run only its focused tests: the test files that call the changed function
- Flow 3: In scope — If the skill asks for more than a test, name what it asks in your report and do not build it.
- Report: In scope — Say "partly fixed" where a part stays open.
- Brief, Closed rules and #1634, "No hook gets slower.": In scope — No hook gets slower.
- Brief, Closed rules, "add no line to either": In scope — add no line to either
- Brief, Where and Flow, "One issue, one test commit, one fix commit.": In scope — One issue, one test commit, one fix commit.
- Brief, Flow, "the regression test is the prevention.": In scope — the regression test is the prevention.
- Brief, Flow, "When every issue is done, once: static, then quick": In scope — When every issue is done, once: static, then quick
- Brief, Flow and Report, "Stop and report.": In scope — Stop and report.
- #1634, "A proof whose inputs changed runs before the push, also when tests are left to CI; or the push names it as missing.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "You build one slice (S2 of the prevention design)"
- #1634, "A proof result is stored by its real inputs and used again when none changed.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "You build one slice (S2 of the prevention design)"
- #1634, "Row faults that need no test run are reported at the first run after the row or its fix commit exists, at no added cost for a hook run with nothing to judge.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "You build one slice (S2 of the prevention design)"
- #1634, "A duplicate-code finding does not wait for CI when the tool can find it with no coverage file.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "You build one slice (S2 of the prevention design)"
- #1634, "The rebuild branch has no regression proof yet; its plan needs a row for it.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "You build one slice (S2 of the prevention design)"
- #1634, "as design work with measured cost on each language:": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "You build one slice (S2 of the prevention design)"

## Repository context

Owners: `process_group.finish_check` skips both reports on a deferred fault. `change_size.plan_tests` reads rejected plans again. `plan_order_full.full_regression_first` discards valid rows. `gate_schedule.run_checks` stops before independent tests can write reports. After the S1 join, `proof_owner.check_regressions` owns the decision to block every group.
Same cause: #1634 batch 16 helped show owed proofs and failure counts. Searched those owners, gate_runner, plans, branch_cache, plan_order and run_recap for stops before and after candidate selection. Keep narrow and push checks outside replay. S1 moves check_regressions separately.
Single source: Keep the form in plan_order, proof wording and recap in run_recap, and share lock ownership between scheduling and replay. Searched the owners above and dependency_graph. No other wording to merge.

## Decisions + authorization

Blockers: None
Authority: Autonomous work under the coordinator's batch 25 brief, local commits only. The coordinator authorizes the S1 join, reviews and delivers.
Repair 4 supersedes the validated-only parent rule. Compare with develop at 6da43067b329. The exit for area A limits the earlier independent proof rules to full local runs. Table A has 20 CI rows matching develop, including a pending workspace sync and a pending generate gate. Of 18 local rows only local-install-independent-passed and local-lockfile-independent-passed differ. The scheduler runs each prerequisite gate before the tests gate in those runs.
In table B keep the unrelated fault and also report the missing tick for removed and moved with any step flags, and none with either step changed. A new Ready step alone also checks an unchanged parent with a missing tick, even in a clean run. Develop missed that parent and stopped at the unrelated fault.
Repair 3: The coordinator withdrew the change to stored keys. Keep the identity of a failed gate in memory for this check only. Join S1 after the coordinator confirms it landed, within 44 commits.
Limit: A failed shared install stops the packages under it, also one with its own install.
Limit: A refused stage ends the plan checks of that run; the parent progress faults show on the next run.

## Acceptance + steps

- [x] Logic: For suites left to CI (`CI_LEAVES` set), `check_regressions` gives exactly develop's result at `6da43067b329`. (Exit A) → `tests/test_proof_owner.py::test_proof_prerequisites`, `tests/test_proof_owner.py::test_ci_stops_at_an_order_error_after_a_cached_push`, `tests/test_regression_owed.py::test_ci_reports_each_blocked_candidate_once`
- [x] Logic: when a lockfile gate failed, every candidate is owed with the lockfile reason, no command is asked, and the tally reports as on develop. (Exit A) → `tests/test_proof_owner.py::test_proof_prerequisites`
- [x] Logic: The full local path keeps slice S2. (Exit A) → `tests/test_proof_owner.py::test_proof_prerequisites`, `tests/test_failure_recap.py::test_a_failed_lock_keeps_independent_proofs`
- [x] Logic: a Ready parent is progress-checked when its own file changed in any way (a tick-only change too) or when one of its steps changed. (Repair 4, B) → `tests/test_plan_parent.py::test_changed_parent_progress`
- [x] Logic: a fault in an unrelated plan does not stop the progress check of the others, and each independent fault is counted. (Repair 4, B) → `tests/test_plan_parent.py::test_changed_parent_progress`

- [x] Logic: Each stored key keeps the form of `origin/develop`. (Repair 3, N1) → `tests/test_independent_failures.py::test_shared_lint_keeps_the_recorded_package_path`, `tests/test_independent_failures.py::test_same_folder_tests_keep_the_project_peak` and a comparison of the stored keys.
- [x] Logic: A moved plan with no `Status` is skipped (Repair 3, N2) → `tests/test_independent_failures.py::test_progress_skips_a_moved_historical_plan`
- [x] Logic: Two fault entries with the same text count one time. (Repair 3, N2) → `tests/test_independent_failures.py::test_two_rows_for_one_late_test_count_once`
- [x] Logic: Run each reviewer input on `origin/develop` first. (Repair 3, N3) → `tests/test_independent_failures.py::test_validated_install_grants` and compare the refused stage with the base.
- [x] Logic: A failed lock gate stops exactly the tests and generated gates of the groups whose install it is, and their proofs are owed. Every other group runs and its proof is judged. (Repair 2, ruling 1) → `tests/test_independent_failures.py::test_validated_install_grants`
- [x] Logic: two languages in one folder, both installs pass, only the Bun tests fail: the Python proof is judged and proved; the Bun proof follows its own result. (Repair 2, ruling 2) → `tests/test_independent_failures.py::test_only_the_broken_test_gate_owes_a_proof`
- [x] Logic: The recap count equals the number of planted faults, and each fault text appears one time. (Repair 2, ruling 3) → `tests/test_independent_failures.py::test_each_fault_has_one_entry`
- [x] Logic: A failed lock gate stops only what uses that install. (Repair 1, ruling 1) → `tests/test_failure_recap.py::test_only_the_failed_install_owes_its_proof`
- [x] Logic: One fault, one entry, through every path. (Repair 1, ruling 2) → `tests/test_failure_recap.py::test_a_cached_push_keeps_the_good_row_when_full_history_fails`, `tests/test_failure_recap.py::test_each_invalid_plan_prints_its_fault_once`
- [x] Logic: An old plan never stops candidate collection. (Repair 1, ruling 3) → `tests/test_failure_recap.py::test_an_old_fix_plan_keeps_the_new_proof`
- [x] Logic: The continuation runs only where its reports are used. (Repair 1, ruling 4) → `tests/test_failure_recap.py::test_adopt_stops_at_the_failed_install`

- [x] Regression: A deferred plan fault in plan A and a wrong row in plan B: both lines print, the proofs of the rows that the fault does not touch run, and the skipped-test report runs. (Brief, end 1) → `tests/test_failure_recap.py::test_a_deferred_fault_keeps_another_plans_skip_and_proof` in `.hooks/process_group.py` and `.hooks/change_size.py`, `.hooks/plans.py` and `.hooks/plan_order_full.py`
- [x] Regression: A malformed row and a good row in one plan: the form line prints, and the good row is a candidate that is proved, failed or owed. (Brief, end 2) → `tests/test_failure_recap.py::test_a_malformed_row_keeps_the_good_row` in `.hooks/plan_order_full.py` and `.hooks/plan_parent.py`
- [x] Regression: A deferred plan fault does not stop the skipped-test report or the proofs of other rows. (#1634, Wanted 2, cached push followed by full history) → `tests/test_failure_recap.py::test_a_cached_push_keeps_the_good_row_when_full_history_fails` in `.hooks/proof_owner.py`
- [x] Regression: A failed lockfile gate owes only the proofs of the group or groups that it serves, with batch 16's owed words. The proofs of other groups run. (Brief, end 3) → `tests/test_failure_recap.py::test_a_failed_lock_keeps_independent_proofs` in `.hooks/regression_red.py`, `.hooks/gate_schedule.py` and `.hooks/dependency_graph.py`
- [x] Logic: One run reports every failure that does not depend on another. Batch 16's end block lists each of them and its count is right. (Brief, end 4 and #1634, Wanted 8) → `tests/test_failure_recap.py::test_a_deferred_fault_keeps_another_plans_skip_and_proof`, `tests/test_failure_recap.py::test_a_malformed_row_keeps_the_good_row`, `tests/test_failure_recap.py::test_a_failed_lock_keeps_independent_proofs`
- [x] Logic: A run with none of these faults: same output, same exit code and same process starts as `origin/develop`. (Brief, end 5) → `tests/test_failure_recap.py::test_a_clean_run_keeps_its_output_and_starts`
- [x] Logic: Every candidate ends in one of three states that the run prints: proved, failed, or owed with its reason and the place that will run it. No candidate drops with no line. (#1634, Wanted 1) → `tests/test_regression_owed.py::test_the_count_line_counts_proved_failed_and_owed_once`, `tests/test_failure_recap.py::test_a_failed_lock_keeps_independent_proofs`
- [x] Logic: A deferred plan fault does not stop the skipped-test report or the proofs of other rows. (#1634, Wanted 2) → `tests/test_failure_recap.py::test_a_deferred_fault_keeps_another_plans_skip_and_proof`
- [x] Logic: One bad row does not hide the other rows of its plan. (#1634, Wanted 3) → `tests/test_failure_recap.py::test_a_malformed_row_keeps_the_good_row`
- [x] Logic: A proof that this change lets run in a run that already failed cannot turn the run to passed. (Brief, Closed rules) → `tests/test_failure_recap.py::test_a_deferred_fault_keeps_another_plans_skip_and_proof`, `tests/test_failure_recap.py::test_a_failed_lock_keeps_independent_proofs`
- [x] Logic: its plan row must parse, its own group's install and lockfile gates must have passed, its fix commit must exist. (Brief, Closed rules) → `tests/test_failure_recap.py::test_a_malformed_row_keeps_the_good_row`, `tests/test_failure_recap.py::test_a_failed_lock_keeps_independent_proofs`, `tests/test_regression_owed.py::test_a_failed_install_owes_the_proof`, `tests/test_regression_owed.py::test_a_fix_with_no_parent_owes_the_proof`
- [x] Logic: A real red proof stays required. (#1634, Wanted) → `tests/test_regression_red.py::test_a_regression_test_that_passes_on_the_pre_fix_tree_fails`
- [x] Logic: No check becomes weaker. Name the tests that prove the old stops still stop. (Brief, Ends for every fix) → `tests/test_regression_red.py::test_pre_fix_red_check_runs_only_in_full_check_and_ci`, `tests/test_plan_acceptance.py::test_the_skip_rule_fails_a_plan_test_that_the_report_shows_skipped`, `tests/test_plan_order.py::test_a_regression_test_added_with_the_fix_fails`
- [x] Logic: Every line that a fix prints has a test of its words. (Brief, Ends for every fix) → `tests/test_failure_recap.py::test_a_deferred_fault_keeps_another_plans_skip_and_proof`, `tests/test_failure_recap.py::test_a_malformed_row_keeps_the_good_row`, `tests/test_failure_recap.py::test_a_failed_lock_keeps_independent_proofs`
- [x] Logic: No new option, setting or dependency. (Brief, Closed rules and #1634) → N/A — review the diff for these and for new checks, modules, comments, suppressions and private details.
- [x] Logic: the final line counts the failures that are not gates. (#1634 comment) → `tests/test_failure_recap.py::test_a_failed_lock_keeps_independent_proofs`, `tests/test_failure_recap.py::test_a_malformed_row_keeps_the_good_row`, `tests/test_failure_recap.py::test_a_deferred_fault_keeps_another_plans_skip_and_proof`
- [x] Logic: Nothing else stops a proof. List each stop that the code has today and say for each: kept (with the need), or removed. (Closed rules) → N/A — report the inventory, including stops before selection and the valid head result needed for red proof.
- [x] Logic: its fix commit must exist. (Closed rules) → `tests/test_regression_owed.py::test_a_missing_fix_owes_the_proof`
- [x] Logic: keep your change inside `check_regressions` to the fewest lines, in one commit of its own, and say which lines they are (Opening) → N/A — one fix commit for #1634, with the change in this function isolated to the global lock and cached order returns for S1.
- [x] Logic: No hook reaches this code. Prove it with `hook_work.py` (Closed rules) → N/A — trace proof entry and measure all hooks. Stop and pre-push do reach finish_check, so keep their narrow paths.
- [x] Logic: Added work is allowed only when it is the fix itself and runs only in the fixed case (Ends for every fix) → N/A — review the paths and compare process starts.
- [x] Logic: Each end 1 to 3 as a test that fails on `origin/develop` with one line where two are owed. (Tests) → N/A — retain the failing output for all three before editing code.
- [x] Logic: The smallest change at the owner of the fault. No new module unless a file would pass 1,000 lines (Ends for every fix) → N/A — no module planned. If needed, give the reason in a plan row and register the import.
- [x] Logic: If you need room, move one whole block to its owner in its own commit first. (Closed rules) → N/A — check file sizes before edits, use tests with room.
- [x] Logic: No new check, no new option, no new dependency. (Ends for every fix) → N/A — review the diff.
- [x] Logic: No suppression, no skip marker, no ignore comment, no allowlist entry, no baseline. (Ends for every fix) → N/A — review the diff and run static and quick.
- [x] Logic: list the forms and give each a test row or a row that says it is open. (Ends for every fix) → N/A — check both missing test and missing file forms and the issue's existing owed reasons.
- [x] Logic: No code comment unless one terse line of "why" is needed. Never rewrite a whole file: small exact edits. (Ends for every fix) → N/A — inspect the diff.
- [x] Logic: No project, client or person name and no local path in a test, the plan, a commit message or a fixture. (Ends for every fix) → N/A — inspect the diff and history.
- [x] Logic: Remove dead old code only in the functions you touch, and only with proof that nothing calls it. (Ends for every fix) → N/A — search callers before removing the global lockfile stop.
- [x] Logic: A failing assertion must not print a mapping built from the process environment: assert on the one value. (Flow 4) → N/A — inspect assertions and red output.
- [x] Logic: After each fix run only its focused tests: the test files that call the changed function (Flow 5) → N/A — search callers and guard an empty list.
- [x] Logic: If the skill asks for more than a test, name what it asks in your report and do not build it. (Flow 3) → N/A — record the tests gate and same-cause search.
- [x] Logic: Say "partly fixed" where a part stays open. (Report) → N/A — final message with head and count, red names and failure lines, fix and files, passes and hook paths, closed and open parts, reader corrections, static and quick exits and logs, order, omissions and unchecked work.
- [x] Logic: No hook gets slower. (Brief, Closed rules and #1634) → N/A — compare all entries of `hook_work.py` against develop and report which paths they reach.
- [x] Logic: add no line to either (Brief, Closed rules) → N/A — compare line counts for process_group.py and regression_red.py and check every edited file against 1,000 lines.
- [x] Logic: One issue, one test commit, one fix commit. (Brief, Where and Flow) → N/A — plan first, then the three red cases in one commit before the fix. Check commit order and the 16 commit limit.
- [x] Logic: the regression test is the prevention. (Brief, Flow) → N/A — Retro and focused logs, no new rule text or check.
- [x] Logic: When every issue is done, once: static, then quick (Brief, Flow) → N/A — run focused callers first and repair each finding in its own commit.
- [x] Logic: Stop and report. (Brief, Flow and Report) → N/A — keep the handover current and give the coordinator the stops, exact lines, test counts, hook counts, commits, log paths, review and gaps. Leave Ready, with no push, PR, challenge, full suite or rest shard.

## Baseline + execution

Result: Passed
Evidence: On develop `76821cd44`, focused pytest on 15 caller files passed 440 tests. No full suite per brief.
Execution: One builder and one independent source reader. Check this plan, commit it alone, run the red tests, then fix the stops together. The coordinator handles integration and challenge.
Repair 1: Append a red test commit and a fix commit per ruling, within 26 commits total. Exercise independent nested installs, workspace members and same-name gates, cached and uncached fault counts, an old fix beside a new proof and standalone adopt. Repeat the clean comparison and hook measurements against develop.
Repair 2: Keep validation as the one source for install grants. Track each failed gate with its group. Keep faults separate from validation to the recap and read progress only for plans that passed. Generate layout and fault tables in a separate test file because the recap tests lack room. Run all three red cases before editing the hooks. Keep within 30 commits total.

## Risks + recovery

A missed prerequisite can run a test without its install. Cover shared and separate groups. Revert the fix to restore the old stops.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: The builder's first run: focused pytest passed 845 tests; before the fix seven cases failed on assertions and two controls passed; the clean proof kept both lines, a passing exit and 11 process starts in finish_check. The coordinator's runs on the final code commit: 67 focused test files, 2,491 passed; the changed test files with `CI=true`, 779 passed; static 5, quick 7 and the rest shard 22 gates passed; the commit order check printed `order: None`; the red proof printed 4 `RED` lines and `bad: 0`; no changed file is above 1,000 lines. Hook work, measured by the coordinator on the final code commit against the base: for all five hook entries, counts not above the base and the CPU difference inside the control band. Review by another model family: three rounds, then three closed checks by the same reviewer. After the second closed check, the new proof order for suites left to CI left the branch (Exit A): there the result equals develop, and the full local path keeps the change. The record on the final code commit is clean.
E2E: N/A — no user journey.
Real service: N/A — local history and test reports only.
AI calls: N/A — the check calls no model.
Retro: Escaped bugs in the tests gate. The four Regression rows failed on the base and now pass. They cover plan structure, both missing row fields, cached history and a shared lock. Reader corrections → coverage rows and `tests/test_regression_owed.py::test_a_missing_fix_owes_the_proof`. The first clean comparison guessed five process starts before measuring eleven → capture the actual base count before repair. Lint and format findings → focused checks before the fix commit.

Repair 2 retro: Two reviews found gaps in the second install lookup and in repeated header checks. Compare scheduler and replay with the validator for each install, and count each planted pair of faults in cached and uncached checks.

Repair 3 retro: Check the keys read by existing projects against develop. Exercise moved plans, a repeated ordering fault and shared setup beside a separate install.

Delivery target: Merge
Delivery: Pending — coordinator review, hosted checks and merge.
