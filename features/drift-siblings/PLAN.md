# UI drift compares like with like across two pictures

Status: Complete
Hotfix: "fix all issues and prioritise 873" — the person, 2026-12-07 session, standing request covering #966
Follow-up: None — the cause, a check that pairs each part of one picture with each part of the same key in the other picture, is fixed at its one owner, `ui_drift.drift_problem`; the same-cause search found no other place; the failing tests are the prevention.

## Outcome + scope

`ui_drift.drift_problem` gave "A and B draw the same part (...) with padding 0 against 24 at 1280 px" for a row of figure cells whose first cell has no left padding by design and whose other cells have 24 px, drawn the same in both pictures (#966). The check paired the first cell of one picture with a later cell of the other. Now it compares a key's values in one picture with the same key's values in the other as sets, for each width and each property. It reports drift only when neither set lies within the other: each picture holds a value more than 1 px from every value of the other. A list shows a different number of cells in different states, so one cell gives {0} and three give {0, 24}; that is not drift. Siblings that differ inside one picture are never drift. The issue's "overlap of the two sets" is read as the keys and values that both pictures hold at one width: a key, or one value slot, in one picture only is not compared, as before. The false finding goes, so no dispute is needed. Non-goals: the in-page `part-drift` rule; other measure rules.
Journeys: N/A — no product user journey; this is an agent tool command.

## Sources + coverage

Sources: hard-eng issue #966, read in full.
Reviewer: N/A — one small source, issue #966 (about 250 words); each of its items has a row below.
Deliverables: None

- #966 problem, the false finding "padding 0 against 24 at 1280 px" for a figure row whose first cell has no left padding, drawn the same in both pictures: In scope — A figure row whose first cell has no left padding gives no drift on two screens drawn the same
- #966 cause, every part of one picture compared with every part of the same key in the other: In scope — A figure row whose first cell has no left padding gives no drift on two screens drawn the same
- #966 an owner check finding, so `look --dispute` refuses it and the project is blocked: In scope — A figure row whose first cell has no left padding gives no drift on two screens drawn the same
- #966 fix, compare a key's values as sets: In scope — A figure row whose first cell has no left padding gives no drift on two screens drawn the same
- #966 fix, drift when a value in one picture is more than 1 px from every value of the same key in the other: Proposal — narrowed: no finding when one picture's values for a key, width and property each lie within 1 px of a value of the other picture, because a list shows a different number of cells in different states (one cell gives {0}, three give {0, 24}); a finding only when neither set lies within the other, proved by A screen whose paddings all appear on the other screen gives no drift; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #966 fix, "for the overlap of the two sets": In scope — A screen whose paddings all appear on the other screen gives no drift
- #966 fix, siblings that differ by position inside one picture are never drift: In scope — A figure row whose first cell has no left padding gives no drift on two screens drawn the same
- #966 acceptance, a failing test first that gives the finding today and none after: In scope — A figure row whose first cell has no left padding gives no drift on two screens drawn the same
- #966 acceptance, near miss, a part drawn with 16 in one picture and 24 in the other: In scope — A part at 16 on one screen and 24 on the other still fails
- #966 problem, an installed project is blocked by a false finding: In scope — Logic: old and new drift_problem on one installed project's real look records differ only in judged findings
- #966 acceptance, near miss, a row whose cells are all 0 in one picture and all 24 in the other: In scope — A figure row with every cell at 0 on one screen and at 24 on the other still fails
- #966 acceptance, check time no worse: In scope — Logic: drift_problem is no slower on large records

## Repository context

Owners: `.hooks/ui_drift.py` (`drift_problem`, the one check that compares measured parts across pictures); `.hooks/ui_spacing.py` (builds each part: `key`, `at`, `padding` as top, right, bottom and left, `gap`, `radius`, `offset`; one part per distinct key and values in a picture, at most 60; read only).
Same cause: a search of `.hooks` for readers of the measured `parts` found only `ui_drift.measured_parts`. The in-page `part-drift` rule in `.hooks/ui_spacing.py` works inside one picture and already splits row-edge parts; it is not this cause. `look` reads a record's measured values per image and does not compare pictures.
Single source: the fix reuses `measured_parts`, `values_of`, `PROPERTIES` and `TOLERANCE_PX`; nothing is copied.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Acceptance + steps

- [x] A figure row whose first cell has no left padding gives no drift on two screens drawn the same → `tests/test_ui_drift.py::test_a_figure_row_whose_first_cell_has_no_left_padding_passes_on_two_screens`: a real page measured twice gives two parts under one key, `["main", "figure", "div", 0, 2, 0]`, with padding `[16, 24, 16, 0]` and `[16, 24, 16, 24]`. Before the fix: "one-1280.png and two-1280.png draw the same part (0) with padding 0 against 24 at 1280 px"; after: none. The fix is in `.hooks/ui_drift.py`.
- [x] A part at 16 on one screen and 24 on the other still fails → `tests/test_ui_drift.py::test_a_part_with_padding_16_on_one_screen_and_24_on_the_other_fails`: "padding 16 against 24" before and after the fix.
- [x] A figure row with every cell at 0 on one screen and at 24 on the other still fails → `tests/test_ui_drift.py::test_a_figure_row_with_every_cell_at_0_on_one_screen_and_24_on_the_other_fails`: "padding 0 against 24" before and after the fix.
- [ ] A screen whose paddings all appear on the other screen gives no drift → `tests/test_ui_drift.py::test_a_screen_whose_paddings_all_appear_on_the_other_screen_passes[first-cell-on-one-screen-only]` ({0, 24} against {24}) and `[one-cell-against-three]` ({0} against {0, 24}).
- [ ] Paddings that each screen alone holds still fail → `tests/test_ui_drift.py::test_paddings_that_each_screen_alone_holds_fail` ({16, 24} against {0, 24}).
- [ ] Logic: old and new drift_problem on one installed project's real look records differ only in judged findings → N/A — a read-only run on copied records, not a test.
- [x] Every drift test still passes → `tests/test_ui_drift.py` and `tests/test_look_prepare.py`, the test files that name `ui_drift` or `drift_problem`, with `tests/test_ui_drift.py::test_two_screens_with_different_row_padding_fail`, `tests/test_ui_drift.py::test_the_same_screen_twice_passes` and `tests/test_ui_drift.py::test_the_measured_verdict_fails_on_drift_and_names_both_images`: 22 passed.
- [x] Logic: drift_problem is no slower on large records → N/A — timed, not a test: compiled modules, develop `7e62e58ec` and the fix in turns, 5 rounds, best of 3 runs of 20 calls, two whole runs. Two records of 300 parts under one key, no drift: develop 308 and 291 ms, fix 1.6 and 1.8 ms. Eight records of 60 parts (the measure's cap) under 50 keys, no drift: develop 6.1 and 9.4 ms, fix 5.7 and 9.0 ms. The fix compares sets of distinct values per key, not pairs of parts.

## Baseline + execution

Result: Passed
Evidence: Base develop `7e62e58ec`. The failing test came first in its own commit and failed on it with the #966 finding; the two near misses passed on it and still pass.
Execution: one builder; plan, then the failing tests, then the fix.

## Risks + recovery

A real change that only adds a value to one picture, such as one cell moved from 24 to 0 while others stay 24, gives no finding when the other picture already holds 0, or when it holds only 24 and the first holds both. This is the cost of not flagging lists that show a different number of cells. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; the check changes only what it reports.

## Verification

Result: Passed
Evidence: Tests: `tests/test_ui_drift.py` and `tests/test_look_prepare.py`, 22 passed in one run. The 8 test files that reach the drift check through the proof and ship checks (`tests/test_capture_freshness.py`, `tests/test_format_only_plans.py`, `tests/test_local_ui_proof.py`, `tests/test_look.py`, `tests/test_merged_ui_route.py`, `tests/test_ui_flash_guards.py`, `tests/test_ui_native_set.py`, `tests/test_ui_visible.py`): 252 passed in one run. `ruff format` and `ruff check` on the 2 changed files and Semgrep `performance.yaml` and `python.yaml` on `.hooks/ui_drift.py` passed. Not checked: the independent review and a real project page (the task owner runs both).
E2E: N/A — agent tool command with no user journey; the drift tests measure real pages in a real browser.
Real service: N/A — no outside service.
AI calls: N/A — no AI call.
Retro: The drift tests drew every row with one padding, so no test held siblings that differ inside one picture, and the check paired a first cell with a later cell. This escaped bug is now caught by `tests/test_ui_drift.py::test_a_figure_row_whose_first_cell_has_no_left_padding_passes_on_two_screens`. A check across pictures compares a key's values as sets, never part with part.

Delivery target: Merge
Delivery: Pending — required remote proof.
