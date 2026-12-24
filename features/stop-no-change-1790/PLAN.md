# Stop hook: a session with no change is told that no check ran, and where (#1790)

Status: Complete

## Outcome + scope

"No change" means: Hard Eng finds no file in the checkout that differs from the state it recorded for the session; edits from before the session do not count. Then the Stop hook names the folder and says that it saw no change there, so no check runs. It does not call the turn planning. Waiting plans outside the session's open changes add one short count with paths, not their questions. An open change is one that the session made and that the default branch does not hold yet; a push to the session's own branch does not end it. Non-goals: which turns are held, which turns run a check, and a check of files in another clone.
Journeys: N/A — no person uses a screen here; the text goes to an agent and its session log.

## Sources + coverage

Sources: issue #1790, read in full; the owner's handover of 23 Dec 2026, its rules and its row for #1790, read in full
Reviewer: a second reader read only the issue and this plan and gave 17 points. Repaired: the row that said "branch" where the change says "session" now states the difference and its lost case; the count now shows up to three paths, because one path could be of another task; the reason "saw no change" is in the rows; "no change" is defined; the exception for a plan that holds the turn has a row; the hook cost row says what is measured; unclear sentences.
Deliverables: None

- #1790 suggestion 1, name the folder and say that no check ran because Hard Eng saw no change there: In scope — a Stop with no change says that it saw none in the named checkout, so no check runs, and does not say "Planning-only"
- #1790 suggestion 2, the `waiting for` line only for a changed plan, or one short line with the count of the others: In scope — waiting plans outside the session's open changes give one count with up to three paths, and no question text
- #1790 says "only when the branch changed that plan"; this change goes by the session, see the first Decision: In scope — a plan that the session changed keeps its `waiting for` line and the words "Planning-only"
- #1790, the same after a push, found by a later reader: In scope — a plan of the session's own pushed commits keeps its `waiting for` line
- #1790, "the open points of every plan": the exception for a Draft plan with faults: In scope — a Draft plan that holds the turn keeps its full notice and still holds it
- Handover, no hook gets slower: In scope — The hook cost comparison shows no more work than the base for each hook entry

## Repository context

Owners: `.hooks/agent_hooks.py` (`unchanged_notice`, `checked_session`: the words of a Stop that runs no check); `.hooks/plans.py` (`planning_feedback`: the notice of the Draft plans)
Same cause: no earlier fix of these words was found. The same words stood in a second place, the branch of `checked_session` for a session with no record; this change covers both. #999 (a branch judged by plans that it did not touch) has its own change; it changes other functions of these files.
Single source: the text of a Stop with no change has one owner, `unchanged_notice`; the second place in `checked_session` that printed "Planning-only" for an empty change uses it too. Paths searched for other copies: `.hooks`, `.agents`, `docs`, `tests`, `README.md`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's handover of 23 Dec 2026 orders the fix of #1790, its review and its merge into `develop`, and says "Decide design questions yourself".
Decision: the count is about the session and not about the branch. To know what the branch changed takes four more Git starts at each Stop, and no hook may get slower. The lost case: a new session on a branch whose plan already waits gets the path of that plan and not its question. To read the question, open the plan.
Decision: after a push the hook asks Git one time for the files of the session's own commits, and the check of the Decision lines uses the same answer. A Stop with no push asks nothing more. A plan that the session put on the default branch is only counted, because Git cannot tell there whose commit it is.
Decision: a Draft plan that holds the turn keeps its full notice, also when the session did not change it. That text says what to repair, and the turn is blocked, so the words about no change do not apply. A Draft plan with faults that a remote base holds and the branch did not change stays silent, as before.

## Acceptance + steps

- [x] Regression: in a session that changed nothing in its checkout and edited a second clone, the Stop text says that it saw no change in the named checkout, so no check runs → `tests/test_stop_no_change.py::test_a_stop_with_no_changed_file_names_the_folder_and_no_planning`; fixed files `.hooks/agent_hooks.py` and `.hooks/plans.py`
- [x] Logic: a Stop with no change says that it saw none in the named checkout, so no check runs, and does not say "Planning-only" (#1790) → `tests/test_stop_no_change.py::test_a_stop_with_no_changed_file_names_the_folder_and_no_planning`
- [x] Logic: waiting plans outside the session's open changes give one count with up to three paths, and no question text (#1790) → `tests/test_stop_no_change.py::test_a_stop_with_no_changed_file_names_the_folder_and_no_planning`
- [x] Logic: a plan that the session changed keeps its `waiting for` line and the words "Planning-only" (#1790) → `tests/test_stop_no_change.py::test_a_plan_that_the_session_changed_keeps_its_question`
- [x] Logic: a plan of the session's own pushed commits keeps its `waiting for` line (#1790) → `tests/test_stop_no_change.py::test_a_plan_that_the_session_pushed_keeps_its_question`
- [x] Logic: a pushed plan with a fault never holds the turn when the session has another plan open, as before (#1790) → `tests/test_stop_no_change.py::test_a_pushed_plan_never_holds_the_turn_of_another_plan`
- [x] Logic: a Stop asks Git for the pushed commits one time, and only after a push → `tests/test_stop_no_change.py::test_a_stop_reads_the_pushed_commits_once_and_only_after_a_push`
- [x] Logic: a Draft plan that holds the turn keeps its full notice and still holds it → `tests/test_plans.py::test_native_stop_reports_incomplete_visual_planning`
- [x] The hook cost comparison shows no more work than the base for each hook entry → N/A — `hook_work.py` measures it, outside the suite: Git starts, file reads and CPU time of the stop, pre-push, session and guard entries against `origin/develop`; the new code starts no process and opens no file

## Baseline + execution

Result: Passed
Evidence: On `adc93c13c`, `tests/test_plans.py`, `tests/test_planning_handoffs.py`, `tests/test_stop_checks.py` and `tests/test_gate_speed.py` gave 269 passed, 2 failed and 1 error. One failure, `test_stop_with_nothing_changed_starts_no_more_git_commands_than_before`, counts 22 Git starts and not 6 on this cloud machine, with and without the change. The other failure and the error came only in that bare copy, which had no submodules and no environment of its own; both tests pass on the branch.
Execution: One builder. Order: this plan, the red test, the fix, the record of the results. A new session with no context reviews through `challenge`. This change lands after the change for #999, which edits the same two files in other functions.

## Risks + recovery

- Every turn that was held before is still held, and a check runs in the same cases as before. The existing tests of `tests/test_plans.py`, `tests/test_planning_handoffs.py` and `tests/test_stop_checks.py` prove it.
- When the session changed one plan, waiting plans that it did not change stay out of the text, as before.
- Existing tests: two expected values change: the row `unchanged-question` of `tests/test_plans.py::test_native_stop_reports_incomplete_visual_planning`, and `tests/test_planning_handoffs.py::test_unchanged_draft_session_gets_a_freshness_note_without_blocking`. The session there did not change the plan, so it gets the count.
- Shared reach: `planning_feedback` has one caller, `checked_session`.
- Recovery: revert the fix commit. No stored file changes its form.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On the branch over `adc93c13c`. The Regression test failed for both cases before the fix and passes after it; the local copy of the CI red-test proof gives the same. Seven related test files gave 704 passed and 4 failed: one is the Git count above, one expected the old text and was changed (see Risks), and two expected the words "no code checks run", which the text now keeps. After that repair the new test file and the three files with those tests gave 235 passed. `check --static`: no gate failed. `check --quick --base origin/develop`: no gate failed. `check --shard rest`: the gates passed but for three that this change does not reach: `source-freshness` (this machine may not read other repositories), `freshness` (a newer `types-pyyaml`, repaired in its own branch) and `secrets-history` (a commit of another branch in the same Git folder). The hook cost comparison with `origin/develop`: for stop, pre-push, session, guard and guard-sibling, the counts are not above the base and the CPU difference is inside the control band. A trial merge with the branch for #999 had no conflict.
After a later reader found that a push hid the question of the session's own plan, two new tests failed and then passed with the repair. On the joined group of fixes, 49 related test files gave 2,711 passed and 5 failed: `swiftc` is not on this machine, a root user can write a read-only file, the Git count above, and two cases of one test, because `.hooks/plans.py` was three lines too long for it; the file is shorter now and that test passes. There `check --static` and `check --quick` gave no failed gate, and `check --shard rest` failed only for `source-freshness`. The cost comparison with the group before the repair gives the same counts for each hook entry.
One more reader found that a pushed plan with a fault held the turn while the session worked on another plan, which the base did not do. One new test failed and then passed with the repair. On `develop` with only the changes for #1788, #1391, #1684 and #1790, 63 related test files gave 3,595 passed and 3 failed before that repair: a root user can write a read-only file, the Git count above, and a test that signs a commit; the last two fail on `develop` on this machine too.
Not checked: the independent review through `challenge` is still owed; the full test suite runs in CI; the cost comparison has no case with waiting plans, where the new code only counts plans that the hook read before; the cost of the one Git call after a push was counted by a test and not timed.
E2E: N/A — no user journey; the test runs the Stop command in a real Git repository.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — the product calls no model.
Retro: Escaped bug — `develop` called a turn planning when no file changed; prevention `tests/test_stop_no_change.py::test_a_stop_with_no_changed_file_names_the_folder_and_no_planning`. Two tests failed on a needless change of known words — the related tests found it and the words came back. A coverage row pointed to no acceptance line — HE-SOURCE-COVERAGE.

Delivery target: Merge
Delivery: Pending — the CI run of the pull request.
