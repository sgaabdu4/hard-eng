# Same-part check: name every drifted part at once

Status: Ready
Hotfix: "fix all issues and prioritise 873" — the person, 2026-12-07 session, standing request covering #1034
Follow-up: None — the cause, an early return after the first drifted part, is fixed at its one owner; the failing tests are the prevention.

## Outcome + scope

`ui_drift.drift_problem` returned only the first part that two captures at one width draw with different lengths, so `look prepare`, the local UI proof and ship stopped on one clash per round (#1034). Now it gives one line for each drifted part at each width, in a stable order, and each caller prints every line and stops once. Matching, the 1 px tolerance and the line text stay the same. Non-goals: how parts match; a second drifted length inside one part (it still shows after the first is fixed).
Journeys: N/A — no product user journey; this is an agent tool command.

## Sources + coverage

Sources: hard-eng issue #1034, read in full; the task owner's brief for #1034, read in full.
Reviewer: Pending
Deliverables: None

- #1034 two drifted parts at one width give one line, for part A only: In scope — Two drifted parts at one width give two lines, in a stable order
- #1034 suggestion 1, every drifted part at each width, one line each, stable order, same matching and tolerance: In scope — Two drifted parts at one width give two lines, in a stable order
- #1034 suggestion 2, `look prepare` prints all the lines, then stops once: In scope — Each caller gives every line and stops once
- #1034 suggestion 3, keep the work the same size: In scope — Logic: no drift takes the same time
- #1034 suggestion 4, two drifted parts give two lines, one gives one, none gives none: In scope — One drifted part gives one line, and no drift gives none
- Brief, a rule sentence that says the check names "the first" part: In scope — Rule text: no sentence to change
- Brief, no real-project run, no push, no PR: Later — task owner — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); the task owner ships the hotfix

## Repository context

Owners: `.hooks/ui_drift.py` (`drift_problem` and `screens_problem`); `.hooks/ui_proof.py` (`measure_verdict`, one rule line in the look record). `look prepare` (`.hooks/look_prepare.py`), `needs_problem` (`.hooks/ui_needs.py`) and ship (`.hooks/ui_proof.py` `evidence_problem`) read the text of `screens_problem` and need no change.
Same cause: `drift_problem` is the one place that compares parts across captures; `screens_problem` and `measure_verdict` are its only callers.
Single source: the loops, `slot_drift`, `part_at` and the line text are reused; nothing is copied.

## Decisions + authorization

Blockers: None
Decision: one line for each part at each width, from the first two images that differ; three screens where one differs give one line, not one for each pair.
Decision: `measure_verdict` joins the lines with "; ", because a look record holds one line for each rule; the other callers join them with new lines.
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Acceptance + steps

- [ ] Two drifted parts at one width give two lines, in a stable order → `tests/test_ui_drift.py::test_two_drifted_parts_at_one_width_give_two_lines`; the fix is in `.hooks/ui_drift.py`.
- [ ] Three screens where one draws a part differently give one line for that part → `tests/test_ui_drift.py::test_three_screens_where_one_differs_give_one_line_for_the_part`.
- [ ] One drifted part gives one line, and no drift gives none → the existing tests in `tests/test_ui_drift.py`.
- [ ] Each caller gives every line and stops once → `tests/test_ui_drift.py::test_ship_refuses_drift_between_two_captured_screens` (new lines, through `screens_problem`) and `tests/test_ui_drift.py::test_the_measured_verdict_fails_on_drift_and_names_both_images` (one line, `.hooks/ui_proof.py`), each with two drifted parts.
- [ ] Rule text: no sentence to change → N/A — a search of `.agents/skills` and `docs` for "first part", "same part" and "drift" found no sentence that says the check names the first part; `part-drift` in craft.md is the in-page rule.
- [ ] Logic: no drift takes the same time → N/A — timed, not a test.

## Baseline + execution

Result: Pending
Evidence: Base develop `38e253f67`.
Execution: one builder; plan, then the failing tests, then the fix.

## Risks + recovery

A page with many drifted parts now prints many lines at once. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; the check changes only what it reports.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — agent tool command with no user journey; the tests drive the real check functions.
Real service: N/A — no outside service.
AI calls: N/A — no AI call.
Retro: N/A — a one-off early return, fixed at its one owner; no repeat failure or lasting decision.

Delivery target: Merge
Delivery: Pending — required remote proof.
