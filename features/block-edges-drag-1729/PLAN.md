# Table sections and undrawn fields do not touch; a drag keeps the other items in place (#1729, #1521, #1202)

Status: Ready

## Outcome + scope

`touching-blocks` gives no finding between the sections of one table, or between stacked form fields that draw no edge. `browser drag` fails when another item changes place for a reason other than making room, and its record names the page's host. Non-goals: no new rule, option, module or dependency; no touch drag; no new paint effect as a drawn edge.
Journeys: N/A — no person uses a screen or a message here; an agent reads the findings of `browser measure` and `browser drag`.

## Sources + coverage

Sources: issue #1729, read in full; issue #1521 and its comment of 21 Dec 2026, read in full; issue #1202 and its comment of 12 Dec 2026, read in full; the coordinator's builder brief, read in full.
Reviewer: Pending
Deliverables: None

- #1729, "Leave out a pair of siblings when both are `thead`, `tbody` or `tfoot` of one table.": In scope — the header, body and footer of one table give no `touching-blocks` finding
- #1729, "Keep the rule for a table against the block before it or after it.": In scope — a table with a filled header under a filled block still touches
- #1729, "two `div` blocks that are not table sections and touch still give the finding.": In scope — two filled blocks that are not table sections and touch still give the finding
- #1521 comment, "File and image inputs, and form fields whose visible text is a value, are not decided.", the fields: In scope — two stacked fields that draw no edge give no `touching-blocks` finding
- #1521 comment, the same line, file inputs: In scope — a file input that draws no edge starts at its own inner button, not at its box
- #1521 comment, the same line, image inputs: In scope — an image input draws its picture and stays a firm edge
- #1521, "a transparent button directly under a filled block when its text edge touches.": In scope — a field that draws no edge still touches a filled block when its text does
- #1521 comment, "Other paint effects are not decided.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator brief: "other paint effects become a stated limit"
- #1521 comment, "A small picture with no repeat, or a `contain` picture with no repeat, gives no cover finding.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator brief: "other paint effects become a stated limit"
- #1202, rule 6, "Items that are still uploading or loading do not shift the order or the slots during a drag.": In scope — the drag probe fails when another item changes place for a reason other than making room
- #1202, "Nobody dragged on the deployed test site": In scope — the drag record holds the page's host
- #1202, "a touch drag with long press": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator brief: "touch drag stays a stated tool limit"
- #1202, the other rules and checks of the issue and its comment: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator brief: "the drag probe must fail when an item other than the dragged one changes place for another reason than making room"

## Repository context

Owners: `FAULTS_JS` in `.hooks/ui_faults.py` holds `touching-blocks`; `.hooks/ui_drag_probe.py` holds the drag log, its judge and its record; `.agents/skills/e2e/references/browser.md` describes the record. `tests/test_ui_faults_browser.py` has 996 of 1,000 lines, so the new rows go to `tests/test_ui_touching_browser.py`.
Same cause: the control test `hard` treats each control as a firm edge; #1670 repaired buttons and links, and this change repairs form fields. Searched `.hooks/` for `drawsSide` and `textLines`: no other caller.
Single source: `drawsSide` stays the one test of a drawn side.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief authorizes local commits and checks on this branch; the coordinator owns review, push and delivery.

- Decision: the text of a one-line field is centred in its content box, one line high; a text area, a multiple select and a file input start at the top of the content box.
- Decision: checkboxes, radios, ranges, colour and image inputs draw their own widget or picture and keep their box.
- Decision: a sibling may move only between its own slot and the next slot toward the dragged item's start; after the drop, a sibling outside the start-to-target range keeps its slot. The tolerance is the 8 px of the pointer check.
- Decision: the record holds `location.host`, port included.

## Acceptance + steps

- [ ] Regression: the header, body and footer of one table give no `touching-blocks` finding → `tests/test_ui_touching_browser.py::test_table_sections_and_undrawn_fields_touch_only_where_ink_meets`; fixed file `.hooks/ui_faults.py`
- [ ] Logic: a table with a filled header under a filled block still touches → `tests/test_ui_touching_browser.py::test_table_sections_and_undrawn_fields_touch_only_where_ink_meets`
- [ ] Logic: two filled blocks that are not table sections and touch still give the finding → `tests/test_ui_touching_browser.py::test_table_sections_and_undrawn_fields_touch_only_where_ink_meets`
- [ ] Regression: two stacked fields that draw no edge give no `touching-blocks` finding → `tests/test_ui_touching_browser.py::test_table_sections_and_undrawn_fields_touch_only_where_ink_meets`; fixed file `.hooks/ui_faults.py`
- [ ] Logic: a file input that draws no edge starts at its own inner button, not at its box → `tests/test_ui_touching_browser.py::test_table_sections_and_undrawn_fields_touch_only_where_ink_meets`
- [ ] Logic: an image input draws its picture and stays a firm edge → `tests/test_ui_missed_faults.py::test_a_field_or_a_drawn_button_under_a_filled_block_still_touches`
- [ ] Logic: a field that draws no edge still touches a filled block when its text does → `tests/test_ui_touching_browser.py::test_table_sections_and_undrawn_fields_touch_only_where_ink_meets`
- [ ] Regression: the drag probe fails when another item changes place for a reason other than making room → `tests/test_ui_drag_moves.py::test_an_item_that_moves_for_another_reason_is_a_fault`; fixed file `.hooks/ui_drag_probe.py`
- [ ] Logic: the drag record holds the page's host → `tests/test_ui_drag_moves.py::test_the_drag_record_holds_the_host_and_a_loading_list_fails`

## Baseline + execution

Result: Passed
Evidence: Base `6f497914e`. The faults were proved by the new tests on the tests commit, before the change.
Execution: One builder. Order: this plan, the failing tests, the change, the guide text, the record of the results.

## Risks + recovery

- A field whose ink sits elsewhere than one centred line, for example with a custom `vertical-align`, can give a wrong edge.
- A drop marker thicker than 8 px that pushes items past their own slot reads as a move.
- A sibling that the page replaces during the drag is not judged, and a move that ends before the drop and stays toward the start reads as making room.
- Recovery: revert the change commit.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Pending.
E2E: N/A — no user journey changes; the tests drive a real browser on local pages.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: Pending.

Delivery target: Merge
Delivery: Pending — required remote proof.
