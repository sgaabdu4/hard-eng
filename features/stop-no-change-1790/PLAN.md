# Stop hook: a session with no change is told that no check ran, and where (#1790)

Status: Ready

## Outcome + scope

When no file changed in the checkout of a session, the Stop hook names that folder and says that no check ran there. It does not call the turn planning. A waiting plan that the session did not change adds one short count, not its question. Non-goals: which turns are held, which turns run a check, and a check of files in another clone.
Journeys: N/A — no person uses a screen here; the text goes to an agent and its session log.

## Sources + coverage

Sources: issue #1790, read in full; the owner's handover of 23 Dec 2026, its rules and its row for #1790, read in full
Reviewer: [TODO]
Deliverables: None

- #1790 suggestion 1, name the folder and say that no check ran because Hard Eng saw no change there: In scope — a Stop with no changed file names the checkout, says that no check ran, and does not say "Planning-only"
- #1790 suggestion 2, the `waiting for` line only for a changed plan, or one short line with the count of the others: In scope — waiting plans that the session did not change give one count with the first path, and no question text
- #1790, "a plan that the branch changed": In scope — a plan that the session changed keeps its `waiting for` line and the words "Planning-only"
- Handover, no hook gets slower: In scope — the hook cost comparison shows no more work than the base for each hook entry

## Repository context

Owners: `.hooks/agent_hooks.py` (`unchanged_notice`, `checked_session`: the words of a Stop that runs no check); `.hooks/plans.py` (`planning_feedback`: the notice of the Draft plans)
Same cause: N/A — no earlier fix of these words. #999 (a branch judged by plans that it did not touch) has its own change; it holds back a check and does not change these two functions.
Single source: the text of a Stop with no change has one owner, `unchanged_notice`; the second place in `checked_session` that printed "Planning-only" for an empty change now uses it. Paths searched for other copies: `.hooks`, `.agents`, `docs`, `tests`, `README.md`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's handover of 23 Dec 2026 orders the fix of #1790, its review and its merge into `develop`, and says "Decide design questions yourself".
Decision: the count is about the session and not about the branch. To know what the branch changed takes four more Git starts at each Stop, and no hook may get slower. The count gives the path of the first waiting plan, so the question of the branch's own plan stays one step away.
Decision: a Draft plan that holds the turn keeps its full notice, also when the session did not change it. That text says what to repair.

## Acceptance + steps

- [ ] Regression: in a session that changed nothing in its checkout and edited a second clone, the Stop text names the checkout and says that no check ran → `tests/test_stop_no_change.py::test_a_stop_with_no_changed_file_names_the_folder_and_no_planning`; fixed files `.hooks/agent_hooks.py` and `.hooks/plans.py`
- [ ] Logic: a Stop with no changed file names the checkout, says that no check ran, and does not say "Planning-only" (#1790) → `tests/test_stop_no_change.py::test_a_stop_with_no_changed_file_names_the_folder_and_no_planning`
- [ ] Logic: waiting plans that the session did not change give one count with the first path, and no question text (#1790) → `tests/test_stop_no_change.py::test_a_stop_with_no_changed_file_names_the_folder_and_no_planning`
- [ ] Logic: a plan that the session changed keeps its `waiting for` line and the words "Planning-only" (#1790) → `tests/test_stop_no_change.py::test_a_plan_that_the_session_changed_keeps_its_question`
- [ ] The hook cost comparison shows no more work than the base for each hook entry → N/A — `hook_work.py` measures it, outside the suite

## Baseline + execution

Result: Pending
Evidence: Pending
Execution: One builder. Order: this plan, the red test, the fix, the record of the results. A new session with no context reviews through `challenge`. This change lands after the change for #999, which edits the same two files in other functions.

## Risks + recovery

- No turn is held less: `unfinished` is computed as before, and a check runs in the same cases as before.
- Existing tests: one expected value changes, the row `unchanged-question` of `tests/test_plans.py::test_native_stop_reports_incomplete_visual_planning`. The session there did not change the plan, so it gets the count.
- Shared reach: `planning_feedback` has one caller, `checked_session`.
- Recovery: revert the fix commit. No stored file changes its form.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Pending — the build has not run.
E2E: N/A — no user journey; the test runs the Stop command in a real Git repository.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — the product calls no model.

Delivery target: Merge
Delivery: Pending — the CI run of the pull request.
