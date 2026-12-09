# Near-edge: a painted square inside a row button is not its own box

Status: Complete
Hotfix: "fix all issues and prioritise 873" — the person, 2026-12-07 session, standing request covering #949
Follow-up: None — the cause, a painted shape inside a wide row button added as its own box item, is fixed in the one loop that builds near-edge items; the same-cause search found no other place; the failing tests are the prevention.

## Outcome + scope

`browser measure` gave a false near-edge pair `[322, 335]` when full-width row buttons with 12 px padding sit under a select, and each row's second line starts with a 22 px painted square (#949). Text inside such a row button is already never judged as its own item; the row button is judged by its lead or its text. Now a painted shape inside the row button is treated the same way: it is not a separate box item, so a control's outer edge is not paired with content inside a different padded control. Only parts on a later line change; a painted shape or icon that leads the row's first line, at any depth, still judges the row by that lead, as on develop. Non-goals: other measure rules; leads outside row buttons.
Journeys: N/A — no product user journey; this is an agent tool command.

## Sources + coverage

Sources: hard-eng issue #949, read in full.
Reviewer: N/A — one small source, issue #949 (about 250 words); each of its items has a row below. Review round 1 on `e98fe8783`: fixed, a row led by an initials tile lost its tile pair (row below). Review round 2 on `7dcb0bb00`: fixed, a first-line square or initials tile inside a padded row wrapper lost its pair (row below).
Deliverables: None

- #949 false pair `[322, 335]` at 1280, 768 and 390 for rows whose second line starts with a 22 px painted square: In scope — A painted square on a row button's second line under a select gives no near-edge pair at 1280, 768 and 390
- #949 fix, judge a painted-shape lead inside a padded row button like a text lead in that row: In scope — A painted square on a row button's second line under a select gives no near-edge pair at 1280, 768 and 390
- #949 a failing test first, then no finding: In scope — A painted square on a row button's second line under a select gives no near-edge pair at 1280, 768 and 390
- #949 keep the #933 tests green, a full-width header's lead still pairs with box edges: In scope — Every near-edge test file still passes
- #949 measure time no worse: In scope — Logic: the measure takes no more time on the new test page

## Repository context

Owners: `.hooks/ui_alignment.py` (the loop that builds near-edge items, and `labelStart`); `.hooks/ui_shape.py` (`box`, `cont` and `painted`, read only).
Same cause: the item loop in `.hooks/ui_alignment.py` skipped a text item under a wide row button (`under`), but still added a painted shape under it as a box item in the outer container, so the shape paired with the select's outer edge. A probe on develop `c5dd2c07c` found the pair at "span", the square itself, at all three widths; a text-only second line gives none. This loop is the one place that adds near-edge items, so no other place has this cause.
Single source: the fix reuses the existing `under` flag, `box` and `ICONS`; nothing is copied.

## Decisions + authorization

Blockers: None
Decision: first-line leads inside a wide row button keep develop's behavior; this hotfix changes only parts on a later line. Issue #957 decides whether any first-line lead may pair with another control's outer edge.
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Acceptance + steps

- [x] A painted square on a row button's second line under a select gives no near-edge pair at 1280, 768 and 390 → `tests/test_ui_row_buttons_browser.py::test_a_label_at_the_select_edge_above_rows_with_a_painted_square_on_the_second_line_is_no_finding` `[1280]`, `[768]` and `[390]`: `[[322, 335]]` before the fix, `[]` after. Near miss `tests/test_ui_row_buttons_browser.py::test_text_in_a_transparent_row_button_lines_up_with_the_field_text[tile-led-row]`: a 22 px painted square before the first line's text leads the row and (batch C, #957) is not paired with the select's outer edge, so the result is `[]`; before the fix the square also paired on its own, two pairs. The fix is in `.hooks/ui_alignment.py`.
- [x] A row button led by a painted tile that holds text is still judged by the tile, as a lead among leads, and (batch C, #957) not paired with a select's outer edge → `tests/test_ui_row_buttons_browser.py::test_rows_led_by_an_initials_tile_are_not_paired_with_the_select_edge` `[1280]`, `[768]` and `[390]`, and `test_initials_tiles_that_do_not_line_up_with_a_neighbouring_list_still_give_a_finding` for the lead-to-lead pair that stays.
- [x] A first-line square or initials tile inside a padded row wrapper leads the row, as on develop → `tests/test_ui_row_buttons_browser.py::test_text_in_a_transparent_row_button_lines_up_with_the_field_text[tile-in-a-padded-wrapper]` and `[initials-tile-in-a-padded-wrapper]`: a zero-padding row button whose inner wrapper has 12 px padding; develop `c5dd2c07c` gave `[[322, 335]]`, `7dcb0bb00` gave `[]`, and the fix gave `[[322, 335]]`; batch C (#957) now gives `[]` for these, since a painted lead is not paired with another control's outer edge. The row button's lead is now its first icon or painted part on the first text line at any depth, not its first child's outer edge.
- [x] Every near-edge test file still passes → `tests/test_ui_alignment_pairs_browser.py::test_a_lead_tile_lines_up_with_box_edges_not_with_text_inside_boxes` (the #933 cases: a full-width header's lead still pairs with box edges) and `tests/test_ui_row_buttons_browser.py::test_a_label_at_the_select_edge_above_text_led_rows_is_no_finding` pass, with every test in `tests/test_ui_row_buttons_browser.py`, `tests/test_ui_alignment_pairs_browser.py`, `tests/test_ui_alignment_browser.py` and `tests/test_capture_freshness.py` (a search of `tests/` for `ui_alignment` found the last two): 217 passed.
- [x] Logic: the measure takes no more time on the new test page → N/A — timed, not a test: the whole `browser measure` command on the new test page, median of 7 runs, two runs each side, at 1280, 768 and 390: before 968, 937, 1,014 ms and 850, 865, 1,063 ms; after 742, 660, 629 ms and 945, 907, 747 ms. The change only skips items, so the pair search gets fewer items. After review round 2, develop `c5dd2c07c` against `19c3a86f6`, sides in turns (develop, head, develop, head), median of 7 at 1280, 768 and 390 in ms: the #949 square page, develop 731, 753, 661 and 1,251, 1,225, 1,150; head 683, 816, 946 and 1,224, 909, 912. The initials tile in a padded wrapper page, develop 740, 653, 581 and 1,148, 1,311, 1,314; head 751, 849, 963 and 693, 772, 1,409. The sum of all 12 medians is 11,518 ms for develop and 10,927 ms for head. The two develop runs differ by up to 70 %, so machine noise is larger than any effect of the change; no slowdown is shown.

## Baseline + execution

Result: Passed
Evidence: Base develop `c5dd2c07c`. The failing tests came first in their own commit and failed on it: the three widths gave `[[322, 335]]` and `[tile-led-row]` gave `[[322, 335], [322, 335]]`.
Execution: one builder; plan, then the failing tests, then the fix.

## Risks + recovery

A painted part inside a wide row button is no longer judged on its own; the row button is still judged by its lead or text, as text inside it already was. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; measure rules change only what they report.

## Verification

Result: Passed
Evidence: Tests: the 4 files of the near-edge acceptance line, 212 passed on `e98fe8783` and 216 passed after review round 1 and 217 after review round 2, each in one run. `ruff format` and `ruff check` on the 2 changed files and Semgrep `performance.yaml` and `python.yaml` on `.hooks/ui_alignment.py` passed. `check --base origin/develop --plan-stage Complete` is reported by the task owner. Not checked: the independent review and the real page (the task owner runs both).
E2E: N/A — agent tool command with no user journey; the measure tests drive the real hook and a real browser.
Real service: N/A — no outside service.
AI calls: N/A — no AI call.
Retro: N/A — a one-off gap in the item loop, fixed at its one owner; no repeat failure or lasting decision.

Delivery target: Merge
Delivery: Pending — required remote proof.
