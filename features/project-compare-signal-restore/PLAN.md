# Restore signal handlers after in-process runs, accept a shared-ref fetch race, run the red-first check locally

Status: Complete

## Outcome + scope

A test run in one process keeps its SIGALRM and SIGTERM handlers, so a time limit or a job cancel still stops it. `project_compare.main`, `hook_work.main` and `release_canary.time_limit` put the earlier handlers back when they end. A fetch of a base branch that loses a ref-lock race to another worktree counts as done when the tracking ref holds the commit the remote advertises. A local full check that leaves the tests gate to CI still runs the `Regression:` row tests on each pre-fix tree, and a second check on the same head replays no python row that the first one proved. Non-goals: the handlers that a hook process keeps until it exits.

## Sources + coverage

Sources: N/A — the request is two faults found on 14 Dec, no user source. A time limit of 6,600 seconds fired inside an update test, and the run went on for 27 more minutes. The red-first check never ran in a local full check, so two PRs lost a CI round. Two `ship --stage merge` runs failed with "unable to update local ref" right after a good merge.

## Repository context

Owners: `project_compare.py`, `hook_work.py`, `release_canary.py` (SIGALRM, SIGTERM, SIGHUP handlers); `.hooks/shipping.py` `_fetch_remote_base` (fetch of the base); `tests/conftest.py` (test isolation); `.hooks/regression_red.py` and `.hooks/reports.py` (the red-first check and the gates left to CI).
Same cause: handlers: `signal.signal(` found in `project_compare.py`, `hook_work.py`, `release_canary.py`, `.hooks/process_group.py`, `.hooks/update_runner.py`, `.hooks/agent_hooks.py`, `.hooks/join_merge.py`. `agent_hooks.run_check` and `join_merge` already restore in `finally`. `process_group.exit_when_stopped` and `update_runner` keep their handler until the hook process exits on purpose; a restore inside them would open a gap before exit, so the test run restores them (row 4). Same cause: fetch: `ship_actions` line 104 fetches into no ref, so it holds no ref lock. `update_runner.fetch_base` held a second copy that wrote the base tracking ref under `--force` and failed the same way; it now calls `shipping._fetch_remote_base`, which forces the ref update; `update_pr.fetch_update_branch` fails closed. CI-only duties of `process_group.finish_check`: `plans.plan_skips` and the plan stage run in every full check; `ci_duties` (gate edits) runs only in CI because its gates ran there, and a gate that edits files locally leaves the edit in the working tree to commit; the red-first check was the one gap.
Single source: the check that a tracking ref holds the advertised commit lives once, in `shipping._fetch_remote_base`.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator asked for all three fixes in one PR.

Review declined: .hooks/shipping.py:795 the recovery also accepts a fetch that failed for another reason, such as a timeout, while the ref is current :: the callers need the postcondition that every requested tracking ref holds the commit that `ls-remote` advertises now, and the fetch error text varies between git versions, so a match on its text would miss real races.
Review declined: release_canary.py:761 a lookup that starts with less time left on the run deadline than on its own limit can outlast that deadline :: the lookup keeps its own 120 second limit, the run deadline is put back when it ends, and the plan only needs the deadline to survive the lookup; arming the shorter of the two would add a mode to a file at its line limit.
Review declined: .hooks/shipping.py:800 .hooks/regression_red.py:241 .hooks/regression_red.py:249 a fetch whose remote advertises two refs for the name, a test that a same-file base class supplies or overrides, and a leaf that two classes declare are not resolved locally :: each case ends in the old result (the fetch error is raised, or the row is not replayed here), never in a false pass or a false failure, and CI replays every row; resolving class bases and overrides would copy pytest's collection rules into the owner.
Review declined: .hooks/regression_red.py:242 an abstract `TestCase` that declares a test its concrete subclass implements is skipped :: the replay fails safe, because CI replays every row the local check leaves.
Review declined: .hooks/regression_red.py:254 .hooks/regression_red.py:257 a package with disjoint tests gates is left to CI, and a single ranked gate can replay a test that its selectors exclude :: the local replay is a limited copy of CI that fails safe: a row with several owner gates is not replayed, and CI replays every row; reading the selectors of each runner would add a new mode to the owner.
Review declined: tests/conftest.py:259 project_compare.py:930 hook_work.py:931 a signal that arrives while a test runs a hook in this process is still handled by that hook :: the plan names the leak after the call, which the hook now removes; a hook that keeps its handler until its process ends is by design, and the coordinator asked that a signal during `main` still ends it through the same SystemExit path.
Review declined: .hooks/reports.py:55 the omitted tests gates are held in a module list, not in the check scope :: `finish_check` sits in a file at its 1,000 line limit, and the list follows `CI_LEAVES`, which the same function chain already sets for the same check.
Review declined: project_compare.py:130 project_compare.py:134 project_compare.py:137 each sealed-copy shim wrapper takes its captured callable as a keyword-only argument :: the wrappers keep the positional call shape that the callers use, and the capture argument replaces a separate assignment line, which keeps the single-script command under the line limit that its plan sets.
Review declined: .hooks/update_runner.py:507 .hooks/shipping.py:163 .hooks/shipping.py:799 the shared fetch keeps only the last git error line, and a failed lookup replaces the fetch error :: `git` in `shipping.py` words every failure the same way for all its callers, the file is at its 1,000 line limit, and the update commands print the error and stop in both cases; on an HTTPS remote the last line names the cause.
Review declined: .hooks/regression_red.py:790 .hooks/regression_red.py:789 the proof ignores files that git ignores and the permission bits of a checkout with `core.fileMode` off :: the replay copies only files that git tracks, and a file that git ignores or a permission that git does not record is outside the branch that the check judges; the head tree and the uncommitted changes name all the rest, and a repeat replay needs only a commit or a staged change.
Review declined: tests/test_regression_red_local.py:361 the Bun read-count test builds its target from a real python replay :: the helper that builds a real row is the one source of a valid target in this file, and the replay costs about one second; a hand-built target would copy its fields.
Review declined: .hooks/gate_memory.py:120 the clear of the wake event sits under the lock beside the read of the gates :: the coordinator ruled that the event is cleared only there or in `watch`, so no order of unwatch and sample can lose a wake; both places keep the wake, and the cost is the same.
Review declined: tests/test_project_compare.py:573 the added failure message and the split assertion change nothing in the table case :: the coordinator asked for the sides to print in the message, so the next failure shows its cause.

## Acceptance + steps

- [x] Regression: `project_compare.main` leaves SIGTERM, SIGHUP and SIGALRM changed; `project_compare.py` → `tests/test_signal_restore.py::test_project_compare_main_puts_the_signal_handlers_back`
- [x] Regression: `hook_work.main` leaves the same three signals changed; `hook_work.py` → `tests/test_signal_restore.py::test_hook_work_main_puts_the_signal_handlers_back`
- [x] Regression: the lookup time limit leaves SIGALRM on its own handler; `release_canary.py` → `tests/test_signal_restore.py::test_the_lookup_time_limit_puts_the_alarm_handler_back`
- [x] Regression: the lookup time limit cancels the alarm that the run set before it; `release_canary.py` → `tests/test_signal_restore.py::test_the_lookup_time_limit_keeps_the_deadline_of_the_run`
- [x] Regression: a test that installs the hook stop handlers leaves them for the next test; `tests/conftest.py` → `tests/test_signal_restore.py::test_the_hook_that_ends_each_test_puts_the_handlers_back`
- [x] The same hook restores the handlers when the test raises → `tests/test_signal_restore.py::test_the_hook_that_ends_each_test_puts_the_handlers_back_when_the_test_raises`
- [x] Regression: a fetch that loses the ref-lock race fails although the tracking ref holds the advertised commit; `.hooks/shipping.py` → `tests/test_shipping_fetch.py::test_a_fetch_that_loses_the_ref_lock_race_passes_when_the_ref_holds_the_advertised_commit`
- [x] A failed fetch with the tracking ref at an older commit still raises → `tests/test_shipping_fetch.py::test_a_fetch_that_fails_with_the_ref_at_an_older_commit_still_raises`
- [x] A stale ref below the wanted name does not stand in for it → `tests/test_shipping_fetch.py::test_a_stale_ref_below_the_wanted_name_does_not_stand_in_for_it`
- [x] A fetch of a branch that the remote lacks keeps the fetch error, not a lookup error → `tests/test_shipping_fetch.py::test_a_fetch_of_a_missing_remote_branch_keeps_its_own_error`
- [x] A ref whose name only ends in the wanted name does not stand in for it → `tests/test_shipping_fetch.py::test_a_ref_that_ends_in_the_wanted_name_does_not_stand_in_for_it`
- [x] Regression: a local full check that leaves the tests gate to CI never runs the red-first check, so a Regression test that cannot load on the pre-fix tree passes it; `.hooks/regression_red.py` and `.hooks/reports.py` → `tests/test_regression_red_local.py::test_a_regression_test_that_cannot_load_on_the_pre_fix_tree_fails_the_local_check`
- [x] The same local check passes a Regression test that fails by assertion on the pre-fix tree, and replays only that test → `tests/test_regression_red_local.py::test_a_regression_test_that_fails_by_assertion_on_the_pre_fix_tree_passes_the_local_check`
- [x] A test in a class is replayed with its class, as CI reads it from the report → `tests/test_regression_red_local.py::test_a_regression_test_in_a_class_is_replayed_with_its_class`
- [x] The node of a plan row is read from the test file: a method of a `Test` class or a `TestCase` takes its class, also with a parameter, and a test base that another class extends is left to CI → `tests/test_regression_red_local.py::test_the_node_of_a_plan_row_is_read_from_the_test_file`
- [x] A test that two tests gates of one package could own is left to CI → `tests/test_regression_red_local.py::test_a_test_that_two_tests_gates_could_own_is_left_to_ci`
- [x] Regression: the update base fetch fails when it loses the ref-lock race; `.hooks/update_runner.py` → `tests/test_shipping_fetch.py::test_the_update_base_fetch_accepts_a_lost_ref_lock_race_the_same_way`
- [x] A second local check on the same head replays no red row that the first one proved: each result is recorded by the pre-fix tree, the fix, the test node, and the head tree with its uncommitted and new files, which hold every input of the replay → `tests/test_regression_red_local.py::test_a_second_local_check_replays_no_row_that_the_first_one_proved`
- [x] A changed test file or test input replays the row again → `tests/test_regression_red_local.py::test_a_changed_test_file_or_test_input_is_replayed_again`
- [x] A row that failed the red check is never recorded → `tests/test_regression_red_local.py::test_a_row_that_failed_the_red_check_is_replayed_every_time`
- [x] A proof is named by the node, so a sibling case is replayed, and a lost execute bit is replayed → `tests/test_regression_red_local.py::test_a_proof_is_named_by_the_node_and_the_mode_of_each_test_input`
- [x] A check that leaves no tests gate to CI never trusts the record → `tests/test_regression_red_local.py::test_a_check_that_leaves_no_gate_to_ci_never_trusts_the_record`
- [x] A proof holds only for the head and the uncommitted changes it was made at → `tests/test_regression_red_local.py::test_a_proof_holds_only_for_the_head_and_the_changes_it_was_made_at`
- [x] A file that is not yet in git changes the proof → `tests/test_regression_red_local.py::test_a_file_that_is_not_yet_in_git_changes_the_proof`
- [x] A new file that vanishes while the proof is named gives no proof → `tests/test_regression_red_local.py::test_a_new_file_that_vanishes_while_the_proof_is_named_gives_no_proof`
- [x] The checkout is read once for all the rows of a check → `tests/test_regression_red_local.py::test_the_checkout_is_read_once_for_all_the_rows_of_a_check`
- [x] A check with no python row reads nothing for the record → `tests/test_regression_red_local.py::test_a_check_with_no_python_row_reads_nothing_for_the_record`
- [x] The capture test names the threads that the capture started and left alive, so an unrelated thread that ends cannot fail it → `tests/test_thread_leaks.py::test_an_unrelated_thread_that_ends_during_the_run_is_not_a_leak`
- [x] A thread that the run starts is a leak even when another thread ends → `tests/test_thread_leaks.py::test_a_thread_that_the_run_starts_is_a_leak_even_when_another_thread_ends`
- [x] A page server request handler that the run starts is not a leak → `tests/test_thread_leaks.py::test_a_request_handler_that_the_run_starts_is_not_a_leak`
- [x] The sampler thread of a gate ends with the test that started it, which was the thread that ended during a later capture → `tests/test_thread_leaks.py::test_the_sampler_thread_of_a_gate_ends_with_the_test_that_started_it`
- [x] The sampler thread ends at once after the last gate, whatever its interval → `tests/test_gate_memory.py::test_the_sampler_thread_ends_at_once_after_the_last_gate_whatever_its_interval`
- [x] The sampler thread still ends at once when the last gate unwatches while a sample runs, so no wake is lost → `tests/test_gate_memory.py::test_the_sampler_thread_ends_at_once_when_the_last_gate_unwatches_during_a_sample`
- [x] The project compare table case that needs an incomplete run does not depend on a short time limit: a side that times out under load gave a complete run and failed it once in a full suite → `tests/test_project_compare.py::test_each_project_lands_in_one_row_of_the_fixed_table`
- [x] N/A — reason: `update_pr.fetch_update_branch` keeps its own fetch; it returns False on a failed fetch, so its caller keeps the safe path

## Baseline + execution

Result: Passed
Evidence: 2026-12-14, develop 75f8c3b57: the coordinator read both faults in a full run and in two merge runs; no test of this change failed before it.
Execution: One builder, this session.

## Risks + recovery

A fetch that fails for another reason while the ref already holds the commit now passes; the ref then holds the advertised commit, so the next step reads the right tree. A revert restores the old behavior.

## ux_reference

N/A — no visible UI.

## Verification

Result: Passed
Evidence: 2026-12-14. Before the fix, each Regression test failed by assertion, and the fetch test failed with the shipping error: 4 signal tests, 1 fetch test and 2 local red-first tests. After it: the signal, fetch, update base, shipping, canary, project compare, hook work, regression red, report, process group and tidy test files pass (619 passed in one run on the final head; the 12 fetch caller files also pass, 216 tests). Local time of the red-first step on this branch with 8 rows, measured twice on the final head: with no record 29.7 s and 25.0 s (about 3.5 s for each row; before the change it ran 0 s locally; an earlier run of the same step took 78 s on a busier Mac); with every row recorded for that head 1.5 s and 1.7 s, the time to read the plan and name each row's key. A new commit replays the rows once.
E2E: N/A — no user journey changes.
Real service: N/A — the change calls no outside service.
Retro: (1) Escaped bug: a hook or script that a test runs in this process kept its signal handlers, so a time limit could not stop a test run; the shipping fetch failed on a shared-ref lock race that wrote the same commit; the red-first check did not run in a local full check, so a Regression test that cannot load on the pre-fix tree failed only in CI → the gates that should have caught them are `tests` (a test of the handlers after a run) and the local Complete check (the red-first check), and the Regression rows above are those proofs. (2) The first push check refused three files over 1,000 lines, one test import order and a banned `Any` → None — each message named the file.
Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to develop.
