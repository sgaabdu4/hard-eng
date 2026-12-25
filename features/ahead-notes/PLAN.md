# Show every open point at once, and early (#1893)

Status: Complete
Delivery target: Merge

## Outcome + scope

One static run names every rule finding and every gate failure that it can find. While a plan is Draft or Ready, a full or static run lists the changed calls to outside services that need a real run, with file and line, before the push. A clean `look` and the Ready check name the changed screens that still have no judged picture. No check refuses less, and the check at the end of a turn stays as it is.
Non-goals: a new refusal for a missing real run, a call through a client that no name shows, the early stops of the full check (#1789).
Journeys: N/A — no person uses a screen here.

## Sources + coverage

Sources: issue #1893 with its two comments, read in full
Reviewer: Findings repaired — a separate session read the issue, its two comments and the finished change; it found one test stand-in that did not know the new argument, one row of this plan that was not exact and calls that the list missed.
Deliverables: None

- #1893 "runs every rule and reports all open points together": In scope — Regression: a static run names a rule fault and a gate fault
- #1893 "one of them in the plan": In scope — Regression: a static run names each rule group
- #1893 "A rule that cannot run yet is listed as": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md). A static run runs no test gate. Its last line says that the full check runs the tests, but only when the run passes; a run that fails names no test gate as not run.
- #1893 "Hard Eng lists the changed calls to outside services that will need a real run": In scope — Logic: a plan that is not Complete lists the outside calls
- #1893 "A change without outside calls gets no such list": In scope — Logic: no list without an open real run
- #1893 first comment "name the changed routes that still have no judged picture": In scope — Regression: a clean look names the changed screens with no judged picture
- #1893 first comment "The Ready check can print the same list": In scope — Logic: a plan that is not Complete lists the outside calls
- #1893 second comment "gets both named in one": In scope — Regression: a static run names a rule fault and a gate fault
- #1893 second comment "its time needs a measurement before it changes too": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md). The check at the end of a turn does not change.

## Repository context

Owners: `.hooks/static_rules.py` holds the findings of a static run; `late_checks` in `.hooks/comments.py` runs the rule groups; `.hooks/ahead_notes.py` makes both lists; `group_keys` in `.hooks/ui_needs.py` groups the routes as the Complete check does.
Same cause: a point that Hard Eng could know early was shown only after the points before it were repaired.
Single source: the rules, the route groups and the clean `look` records are read by the code that refuses later. Paths searched: `.hooks`, `tests`, `.agents`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner asked for this repair on 25 Dec 2026.
Decision (which run holds rule findings), table. Full: held, as before. Static, also with quick: held, new. Quick alone: stops at the first group, as before, since it runs at the end of each turn.
Decision (which calls are listed), table. Facts: a plan of the change is Draft or Ready; its real run is not finished and the user skipped none; a changed line lies in a call of a product file whose name is a web request or a known client. All hold: listed. The note says that other calls need the run too.

## Acceptance + steps

- [x] Regression: a static run names a rule fault and a gate fault → `tests/test_ahead_notes.py::test_a_static_run_names_a_rule_fault_and_a_gate_fault`; fixed files `.hooks/gate_runner.py`, `.hooks/static_rules.py` and `.hooks/comments.py`
- [x] Regression: a static run names each rule group → `tests/test_ahead_notes.py::test_a_static_run_names_each_rule_group`; fixed files `.hooks/gate_runner.py`, `.hooks/static_rules.py` and `.hooks/comments.py`
- [x] Regression: a clean look names the changed screens with no judged picture → `tests/test_ahead_notes.py::test_a_clean_look_names_the_changed_screens_with_no_judged_picture`; fixed files `.hooks/look.py` and `.hooks/ahead_notes.py`
- [x] Logic: a plan that is not Complete lists the outside calls → `tests/test_ahead_notes.py::test_a_plan_that_is_not_complete_lists_the_outside_calls`
- [x] Logic: a changed line inside an outside call names the call → `tests/test_ahead_notes.py::test_a_changed_line_inside_an_outside_call_names_the_call`
- [x] Logic: no list without an open real run → `tests/test_ahead_notes.py::test_no_list_without_an_open_real_run`
- [x] Logic: a change with no look names each changed screen → `tests/test_ahead_notes.py::test_a_change_with_no_look_names_each_changed_screen`
- [x] Logic: a note that cannot be made refuses nothing → `tests/test_ahead_notes.py::test_a_note_that_cannot_be_made_refuses_nothing`

## Baseline + execution

Result: Passed
Evidence: before the change a static run ended at the first rule finding and started no gate.
Execution: One builder. This plan first, then the failing tests, then the fix.

## Risks + recovery

- A static run with a rule finding takes longer, since its gates now run too. A run with no finding takes the same time.
- The list of calls goes by names, so it can miss a call or name one of the project's own. It refuses nothing.
- One commit holds the fix; revert it to take it out.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: the new test file and the test files that name a changed module passed.
E2E: N/A — no user journey; the tests run `check` and `look` on temporary repositories.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI or paid call is added.
Retro: None — no check of this repository was missing for a fault found here.

Delivery target: Merge
Delivery: Pending — required remote proof.
