# Table sections and undrawn fields do not touch; a drag keeps the other items in place (#1729, #1521, #1202)

Status: Complete

## Outcome + scope

`touching-blocks` gives no finding between the sections of one table, or between stacked form fields that draw no edge. `browser drag` fails when another item changes place for a reason other than making room, and its record names the page's host. Non-goals: no new rule, option, module or dependency; no touch drag; no new paint effect as a drawn edge.
Journeys: N/A — no person uses a screen or a message here; an agent reads the findings of `browser measure` and `browser drag`.

## Sources + coverage

Sources: issue #1729, read in full; issue #1521 and its comment of 21 Dec 2026, read in full; issue #1202 and its comment of 12 Dec 2026, read in full; the coordinator's builder brief, read in full.
Reviewer: A fresh reader probed the branch and found nine faults: five in the drag judge (false faults for a taller last item, wrapped items, markers and swaps; a fault missed beside a child with no box) and four in `touching-blocks` (tall field lines, undrawn text areas and file inputs, other table parts, labels in a `span`). Each is repaired with a row below. A second fresh reader proved more faults: room only for added elements, a lost record for a log with no frames, and a false gap of 0 for undrawn buttons with icons or other inner elements. It also named three smaller points: the gap beside the dragged row, a reversed column and an empty field. All have rows below.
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
- #1202, rule 1, "Use a maintained drag library.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator brief: "split the catch-all Later row of #1202 into one row for each point" (the source check in `.hooks/ui_drag.py` already refuses a hand-written one)
- #1202, rule 2, "Starting a drag never scrolls the page.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator brief: "split the catch-all Later row of #1202 into one row for each point" (the drag probe already fails a page jump)
- #1202, rule 2, "speeds up with depth, and stops cleanly": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator brief: "split the catch-all Later row of #1202 into one row for each point" (open: nothing checks the auto-scroll speed or its stop)
- #1202, rule 2, "No `scroll-behavior: smooth` on the drag container.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator brief: "split the catch-all Later row of #1202 into one row for each point" (open in part: the source check refuses it on a list or item that its name shows, not on another container)
- #1202, rule 2, "`touch-action: none` only on the handle": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator brief: "split the catch-all Later row of #1202 into one row for each point" (the source check in `.hooks/ui_drag.py` already refuses it on a list or item)
- #1202, rule 3, "The item stays under the pointer.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator brief: "split the catch-all Later row of #1202 into one row for each point" (the drag probe already checks the pointer and the covered title)
- #1202, rule 4, "Siblings make room or a drop marker shows the slot.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator brief: "split the catch-all Later row of #1202 into one row for each point" (the drag probe already checks room and the drop animation)
- #1202, rule 4, "including the drop and a cancel": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator brief: "split the catch-all Later row of #1202 into one row for each point" (open: no check presses Escape to cancel a drag)
- #1202, rule 5, "Touch starts a drag after a long press": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator brief: "split the catch-all Later row of #1202 into one row for each point" (open: the tool has no touch move)
- #1202, rule 5, "A keyboard path exists": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator brief: "split the catch-all Later row of #1202 into one row for each point" (open: the source check only finds a `useSensors` list with no `KeyboardSensor`)
- #1202, rule 7, "A draggable item holds no form fields or long text inline": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator brief: "split the catch-all Later row of #1202 into one row for each point" (open in part: the source check refuses a field in an item that it finds; nothing checks long text or the running page)
- #1202, rule 7, "A drag item is small next to the screen": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator brief: "split the catch-all Later row of #1202 into one row for each point" (the drag probe already checks the item size and media width)
- #1202, check 3, "needs a frame recording (not stills)": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator brief: "split the catch-all Later row of #1202 into one row for each point" (`ship` already refuses stills for a drag, swipe or animation)
- #1202, "Nothing requires an interaction run on the deployed site.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator brief: "split the catch-all Later row of #1202 into one row for each point" (recorded, not enforced: the record names the host and the guide says to run again; this point stays open)
- Coordinator brief, fault 1: In scope — the step that makes room is the dragged item's own size plus gap
- Coordinator brief, fault 2: In scope — other items are judged only in a column, a row or a grid of equal sizes, and the record names another layout
- Coordinator brief, fault 3: In scope — a marker or placeholder that leaves the list by the drop may move items by its size plus gap
- Coordinator brief, fault 4: In scope — a child with no box holds no slot
- Coordinator brief, fault 5: In scope — a swap passes when only the target takes the dragged item's start slot
- Coordinator brief, fault 6: In scope — the ink of a one-line field is as high as its font
- Coordinator brief, fault 7: In scope — an undrawn text area or file input ends at its own text, not at its box
- Coordinator brief, fault 8: In scope — all parts of one table or grid are one block
- Coordinator brief, fault 9: In scope — a button reads the text of its inline labels
- Coordinator brief, second reader 1: In scope — room is given for what opens in the list during the drag and is gone after the drop
- Coordinator brief, second reader 2: In scope — a drag log with no frames keeps its record
- Coordinator brief, second reader 3: In scope — an undrawn button or link ends at its painted text and icons
- Coordinator brief, second reader 4: In scope — the step takes the wider gap beside the dragged item and follows the direction of the list
- Coordinator brief, second reader 4, empty field: In scope — an empty one-line field with no placeholder has no ink

## Repository context

Owners: `FAULTS_JS` in `.hooks/ui_faults.py` holds `touching-blocks`; `.hooks/ui_drag_probe.py` holds the drag log, its judge and its record; `.agents/skills/e2e/references/browser.md` describes the record. `tests/test_ui_faults_browser.py` has 996 of 1,000 lines, so the new rows go to `tests/test_ui_touching_browser.py`.
Same cause: the control test `hard` treats each control as a firm edge; #1670 repaired buttons and links, and this change repairs form fields. Searched `.hooks/` for `drawsSide` and `textLines`: no other caller.
Single source: `drawsSide` stays the one test of a drawn side.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief authorizes local commits and checks on this branch; the coordinator owns review, push and delivery.

- Decision: the text of a one-line field is centred in its content box, as high as its font; a text area, a multiple select and a file input start at the top of the content box and end after their own lines or button.
- Decision: an undrawn button or link ends at what it shows: its text, icons and drawn parts, whatever their display. Each is kept inside the button's box, so a label moved over an edge still gives that edge.
- Decision: a hidden part and text for screen readers only show nothing. A button that shows only a drawn `::before` or `::after` holds it in the middle of its content box.
- Decision: growth is room only while it is gone after the drop, so content that loads and stays is still a fault.
- Decision: checkboxes, radios, ranges, colour and image inputs draw their own widget or picture and keep their box.
- Decision: a sibling may move from its own slot to the next slot toward the dragged item's start, or in a column or row by the dragged item's size plus gap; after the drop, a sibling outside the start-to-target range keeps its slot. The tolerance is the 8 px of the pointer check.
- Decision: an added or hidden element gives room only when it is not shown after the drop, so a row that loads and stays is still a fault.
- Decision: the record holds `location.host`, port included.

## Acceptance + steps

- [x] Regression: the header, body and footer of one table give no `touching-blocks` finding → `tests/test_ui_touching_browser.py::test_table_sections_and_undrawn_fields_touch_only_where_ink_meets`; fixed file `.hooks/ui_faults.py`
- [x] Logic: a table with a filled header under a filled block still touches → `tests/test_ui_touching_browser.py::test_table_sections_and_undrawn_fields_touch_only_where_ink_meets`
- [x] Logic: two filled blocks that are not table sections and touch still give the finding → `tests/test_ui_touching_browser.py::test_table_sections_and_undrawn_fields_touch_only_where_ink_meets`
- [x] Regression: two stacked fields that draw no edge give no `touching-blocks` finding → `tests/test_ui_touching_browser.py::test_table_sections_and_undrawn_fields_touch_only_where_ink_meets`; fixed file `.hooks/ui_faults.py`
- [x] Logic: a file input that draws no edge starts at its own inner button, not at its box → `tests/test_ui_touching_browser.py::test_table_sections_and_undrawn_fields_touch_only_where_ink_meets`
- [x] Logic: an image input draws its picture and stays a firm edge → `tests/test_ui_missed_faults.py::test_a_field_or_a_drawn_button_under_a_filled_block_still_touches`
- [x] Logic: a field that draws no edge still touches a filled block when its text does → `tests/test_ui_touching_browser.py::test_table_sections_and_undrawn_fields_touch_only_where_ink_meets`
- [x] Regression: the drag probe fails when another item changes place for a reason other than making room → `tests/test_ui_drag_moves.py::test_an_item_that_moves_for_another_reason_is_a_fault`; fixed file `.hooks/ui_drag_probe.py`
- [x] Logic: the drag record holds the page's host → `tests/test_ui_drag_moves.py::test_the_drag_record_holds_the_host_and_a_loading_list_fails`
- [x] Logic: the step that makes room is the dragged item's own size plus gap → `tests/test_ui_drag_moves.py::test_room_made_for_any_item_marker_or_swap_is_no_fault`
- [x] Logic: other items are judged only in a column, a row or a grid of equal sizes, and the record names another layout → `tests/test_ui_drag_moves.py::test_wrapped_items_of_other_sizes_are_not_judged_and_named`
- [x] Logic: a marker or placeholder that leaves the list by the drop may move items by its size plus gap → `tests/test_ui_drag_moves.py::test_a_drop_line_is_allowed_and_a_row_that_stays_is_not`
- [x] Logic: a child with no box holds no slot → `tests/test_ui_drag_moves.py::test_a_move_past_the_room_is_a_fault`
- [x] Logic: a swap passes when only the target takes the dragged item's start slot → `tests/test_ui_drag_moves.py::test_room_made_for_any_item_marker_or_swap_is_no_fault`
- [x] Logic: the ink of a one-line field is as high as its font → `tests/test_ui_touching_browser.py::test_table_sections_and_undrawn_fields_touch_only_where_ink_meets`
- [x] Logic: an undrawn text area or file input ends at its own text, not at its box → `tests/test_ui_touching_browser.py::test_table_sections_and_undrawn_fields_touch_only_where_ink_meets`
- [x] Logic: all parts of one table or grid are one block → `tests/test_ui_touching_browser.py::test_table_sections_and_undrawn_fields_touch_only_where_ink_meets`
- [x] Logic: a button reads the text of its inline labels → `tests/test_ui_touching_browser.py::test_table_sections_and_undrawn_fields_touch_only_where_ink_meets`
- [x] Regression: room is given for what opens in the list during the drag and is gone after the drop → `tests/test_ui_drag_moves.py::test_a_drop_place_that_grows_is_room_only_when_it_closes`; fixed file `.hooks/ui_drag_probe.py`
- [x] Regression: a drag log with no frames keeps its record → `tests/test_ui_drag_moves.py::test_a_log_with_no_frames_keeps_its_record`; fixed file `.hooks/ui_drag_probe.py`
- [x] Regression: an undrawn button or link ends at its painted text and icons → `tests/test_ui_touching_browser.py::test_table_sections_and_undrawn_fields_touch_only_where_ink_meets`; fixed file `.hooks/ui_faults.py`
- [x] Logic: the step takes the wider gap beside the dragged item and follows the direction of the list → `tests/test_ui_drag_moves.py::test_the_step_takes_the_wider_gap_and_the_list_direction`
- [x] Logic: an empty one-line field with no placeholder has no ink → `tests/test_ui_touching_browser.py::test_table_sections_and_undrawn_fields_touch_only_where_ink_meets`
- [x] Logic: text or an image that a box in the button cuts off ends where that box ends → `tests/test_ui_touching_browser.py::test_table_sections_and_undrawn_fields_touch_only_where_ink_meets`

## Baseline + execution

Result: Passed
Evidence: Base `6f497914e`. The new tests on the tests commit showed each fault before the change.
Execution: One builder. Order: this plan, the failing tests, the change, the guide text, the record of the results.

## Risks + recovery

- A field whose ink sits elsewhere than one centred line, for example with a custom `vertical-align`, can give a wrong edge. The wrapped lines of a text area are counted from its text width, so long words can shift the count. A `::before` or `::after` glyph beside other content is not measured, and a button that shows only a glyph gives no edge. An icon picture with space inside it ends at its box.
- A layout that is neither a column, a row nor a grid of equal sizes is not judged for moved items. A column or row is read from shared left or top edges, so centred items of other sizes are not judged.
- A swap of items of unequal sizes that moves other items fails. An element that the page adds during a drag and removes by the drop, such as a loading row, is read as a marker. So is content that grows during the drag and shrinks again before the drop. A drop place that stays open after the drop fails.
- A sibling that the page replaces during the drag is not judged, and a move that ends before the drop and stays toward the start reads as making room.
- A box that cuts off the content of an undrawn button is used at its outer edge, also for a positioned part that escapes it.
- Recovery: revert the change commits.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: The first tests commit of the repairs: 22 of 62 tests of `tests/test_ui_touching_browser.py` and `tests/test_ui_drag_moves.py` fail. The second: 19 of 102 tests of the same files fail. After each change all pass. Every `tests/test_browser*.py`, `tests/test_ui_*browser.py`, `tests/test_ui_audit_guards.py`, `tests/test_capture_freshness.py` and each test file that names a changed module: 1965 tests passed, run with `-n 2`. `check --quick`, `--static` and `--shard rest` with the base: the first two pass; the rest shard passes each gate except `source-freshness`, which gets HTTP 403 on this machine. `hook_work.py` with the base: each of the five entries has counts at or under the base and a CPU difference inside the control band.
Not checked: the full test suite; the Reader and the judge case on the changed guide lines, because no model-based test ran; a drag with a real drag library; a reader of the second repairs.
E2E: N/A — no user journey changes; the tests drive a real browser on local pages.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Codex is not tested: the owner chose the Claude test only for changed rule text
Agent case: a new Claude agent answered 3 questions on the changed drag rules from the guide alone; 3 of 3 right against a rubric written first.
Retro: the first move check knew only one shape of list and refused good drags with taller items, wrapped items, markers and swaps; the first ink rule used line height and the content box; the second knew only added elements as room, and read only inline text of a button. No escaped bug.

Delivery target: Merge
Delivery: Pending — required remote proof.
