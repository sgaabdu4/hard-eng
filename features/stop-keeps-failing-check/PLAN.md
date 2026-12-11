# The Stop hook keeps a failing check's gate findings for a turn with no new edit

Status: Complete

## Outcome + scope

A Stop after a failing check, with no new edit, blocks with the saved gate findings and does not run the gates again. It uses the key that a passing check already uses (the base, the file states and the build stage). Only output with failed gates is kept; a tool error or a plan refusal runs again on the next turn. A kept turn adds no failure sighting. Non-goals: a change to which gates run, and a change to the passing path.

## Sources + coverage

Sources: hard-eng issue #1058, read in full (it has no comments).
Reviewer: N/A — one source; its five suggestion points are the acceptance lines below.
Deliverables: None

- Keep the last failing output under the passing key: In scope — A Stop with no new edit after a failing check blocks with the kept findings and runs no gate
- Block with the saved output and one line that says it was not rerun: In scope — A Stop with no new edit after a failing check blocks with the kept findings and runs no gate
- Keep only check findings, not a tool error: In scope — A tool error is not kept, so the next Stop runs the check again
- An unchanged turn adds no sighting: In scope — A kept turn adds no failure sighting
- An edit runs the gates again: In scope — An edit after a failing check runs the check again

## Repository context

Owners: `agent_hooks.checked_changes` runs the Stop check and already keeps the last pass in the session state file; the failure is kept in the same file.
Same cause: N/A — no earlier fix of this cause.
Single source: one reader of the session state gives both the kept pass and the kept failure.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the owner's standing goal of 10 Dec: fix the open issues and stop spending tokens and time where a deterministic answer exists.

## Acceptance + steps

- [ ] A Stop with no new edit after a failing check blocks with the kept findings and runs no gate → `tests/test_stop_checks.py::test_a_stop_with_no_new_edit_after_a_failing_check_reuses_its_gate_findings`
- [ ] A tool error is not kept, so the next Stop runs the check again → `tests/test_stop_checks.py::test_a_stop_with_no_new_edit_after_a_failing_check_reuses_its_gate_findings`
- [ ] An edit after a failing check runs the check again → `tests/test_stop_checks.py::test_a_stop_with_no_new_edit_after_a_failing_check_reuses_its_gate_findings`
- [ ] A kept turn adds no failure sighting → `tests/test_stop_checks.py::test_a_stop_with_no_new_edit_after_a_failing_check_reuses_its_gate_findings`

## Baseline + execution

Result: Pending
Evidence: Pending
Execution: The task owner, this session.

## Risks + recovery

A gate whose result changes with time, such as freshness, keeps its old answer until the next edit; the next edit runs it again. Undo: revert the commits.

## ux_reference

N/A — no visible UI; a hook's reply changes.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — an agent hook with no product user journey; the test drives the real Stop entry.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: Pending
Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to develop.
