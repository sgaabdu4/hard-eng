# Near-edge: a painted square inside a row button is not its own box

Status: Draft
Hotfix: "fix all issues and prioritise 873" — the person, 2026-12-07 session, standing request covering #949
Follow-up: None — the cause, a painted shape inside a wide row button added as its own box item, is fixed in the one loop that builds near-edge items; the same-cause search found no other place; the failing tests are the prevention.

## Outcome + scope

`browser measure` gave a false near-edge pair `[322, 335]` when full-width row buttons with 12 px padding sit under a select, and each row's second line starts with a 22 px painted square (#949). Text inside such a row button is already never judged as its own item; the row button is judged by its lead or its text. Now a painted shape inside the row button is treated the same way: it is not a separate box item, so a control's outer edge is not paired with content inside a different padded control. A painted square that leads the row's first line still judges the row by that lead. Non-goals: other measure rules; leads outside row buttons.
Journeys: N/A — no product user journey; this is an agent tool command.

## Sources + coverage

Sources: hard-eng issue #949, read in full.
Deliverables: None

- #949 false pair `[322, 335]` at 1280, 768 and 390 for rows whose second line starts with a 22 px painted square: In scope — A painted square on a row button's second line under a select gives no near-edge pair at 1280, 768 and 390
- #949 fix, judge a painted-shape lead inside a padded row button like a text lead in that row: In scope — A painted square on a row button's second line under a select gives no near-edge pair at 1280, 768 and 390
- #949 a failing test first, then no finding: In scope — A painted square on a row button's second line under a select gives no near-edge pair at 1280, 768 and 390
- #949 keep the #933 tests green, a full-width header's lead still pairs with box edges: In scope — Every near-edge test file still passes
- #949 measure time no worse: In scope — Logic: the measure takes no more time on the new test page

## Repository context

Owners: `.hooks/ui_alignment.py` (the loop that builds near-edge items, and `labelStart`); `.hooks/ui_shape.py` (`box`, `cont` and `painted`, read only).
Same cause: the item loop in `.hooks/ui_alignment.py` skipped a text item under a wide row button (`under`), but still added a painted shape under it as a box item in the outer container, so the shape paired with the select's outer edge. A probe on develop `c5dd2c07c` found the pair at "span", the square itself, at all three widths; a text-only second line gives none. This loop is the one place that adds near-edge items, so no other place has this cause.
Single source: the fix reuses the existing `under` flag; nothing is copied.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Acceptance + steps

- [ ] A painted square on a row button's second line under a select gives no near-edge pair at 1280, 768 and 390 → `tests/test_ui_row_buttons_browser.py::test_a_label_at_the_select_edge_above_rows_with_a_painted_square_on_the_second_line_is_no_finding` `[1280]`, `[768]` and `[390]`: `[[322, 335]]` before the fix, `[]` after. Near miss `tests/test_ui_row_buttons_browser.py::test_text_in_a_transparent_row_button_lines_up_with_the_field_text[tile-led-row]`: a 22 px painted square before the first line's text still judges the row by the square, `[[322, 335]]` once; before the fix the square also paired on its own, two pairs. The fix is in `.hooks/ui_alignment.py`.
- [ ] Every near-edge test file still passes → `tests/test_ui_row_buttons_browser.py`, `tests/test_ui_alignment_pairs_browser.py` (the #933 cases, including `test_a_lead_tile_lines_up_with_box_edges_not_with_text_inside_boxes`), `tests/test_ui_alignment_browser.py` and each other test file that names `ui_alignment`.
- [ ] Logic: the measure takes no more time on the new test page → N/A — timed, not a test: the time of the new test at three widths, before and after.

## Baseline + execution

Result: Pending
Evidence: Base develop `c5dd2c07c`.
Execution: one builder; plan, then the failing tests, then the fix.

## Risks + recovery

A painted part inside a wide row button is no longer judged on its own; the row button is still judged by its lead or text, as text inside it already was. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; measure rules change only what they report.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — agent tool command with no user journey; the measure tests drive the real hook and a real browser.
Real service: N/A — no outside service.
AI calls: N/A — no AI call.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
