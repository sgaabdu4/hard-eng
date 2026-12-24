# Screen review: an old item on the page behind a modal dialog can be left not counted (#1485)

Status: Complete

## Outcome + scope

A capture with an open modal dialog also records the boxes of the page behind it, marked as behind. `look` uses them only to compare that screen with its base capture. A `[judgement]` item behind the dialog is `not counted, same on the base` when its element looks the same and no part of it is under the dialog. Non-goals: an item on the dialog, the measured rules, the reviewer facts, and a fault that a new element elsewhere causes.
Journeys: N/A — no person uses a screen here; the text goes to an agent and its pull request.

## Sources + coverage

Sources: issue #1485 with its comments, read in full; the two rows for #1485 in the open-parts table, read in full; the builder brief and its open-parts addition, read in full; the plan of batch 75, read in full
Reviewer: a second reader still reads it; the coordinator thread does that at the end.
Reader: a second hostile reader found five ways in which this branch left an item not counted that the base counted (a full name with a number, SVG text, shadow roots and frames, a lower modal, a typed value) and two false sentences; all are repaired here.
Deliverables: None

- #1485, items on the page behind an open modal dialog still count: In scope — an old item behind a modal dialog, with equal box, equal pixels and an equal dialog area, is not counted
- Open-parts row, record the boxes marked as behind and use them only for this compare: In scope — the boxes behind a dialog reach no measured rule, no finding and no reviewer fact
- A record with no mark is judged as before: In scope — a capture with no mark is judged as before
- The rule text says that the capture does not measure the page behind a dialog (new text and agent case in the rule-text branch): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1485, a fault that a new element elsewhere causes, when the item names only the old element: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)

## Repository context

Owners: `.hooks/look_region.py` (the compare with the base capture); `.hooks/ui_view.py` (`view_script`: the view facts of a capture; it has 1,000 lines, so the new script is its own module); `.hooks/ui_view_behind.py` (new: the boxes behind a dialog); `.hooks/capture_fresh.py` (`TAKING_FILES`: each hook file that a capture runs); `.hooks/ui_measure.py` (`SHOWN_JS`: which dialog is modal; not changed)
Same cause: `features/screen-review-scope-1485-1448/PLAN.md` added the compare and named this gap as `Later`. It helped for pages with no dialog. No other compare reads the view boxes: `ui_regress` reads `view.items` only, which does not change.
Single source: "which dialog is modal" → `modals` and `modal` of `SHOWN_JS`, used again. "The name of an element" → `name` of the measure script, used again. "An inner box cuts it" → `roomOf` of the view script, used again. "Does this item count" → `look_ends.Ends.reason`, not changed. Paths searched for other copies: `.hooks`, `tests`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's handover of 23 Dec 2026 orders the fix of #1485, its review and its merge into `develop`, and says "Decide design questions yourself".
Decision: the boxes behind a dialog are in `measured.view.behind`, the dialog areas in `measured.view.dialog` and the names on each open modal dialog in `measured.view.dialogNames`. Only `look_region` reads them. `view.items` does not change.
Decision: the boxes behind are used only when the head capture and the base capture both have the mark. Else the item is judged as before, so an old record loses nothing.
Decision: the area of a dialog is the smallest rectangle around it and each element that it draws, with the parts that an inner scroll box cuts left out. So a part that hangs out of the dialog counts as dialog. The areas of all open modal dialogs must be equal in both captures.
Decision: a box behind is partly under a dialog when it overlaps an area where the window has it, or where the full-page picture can draw it, in the last window of the head or of the base page. When unsure, it counts.
Decision: for a name that has a box on the dialog, two kinds of box behind are left out: one that lies wholly within a dialog area, which is taken as hidden by the dialog although a translucent one still shows it, and one that both captures record alike and that has equal pixels, also when it is cut or partly under the dialog. Before this branch no box behind was compared, so such a box must not make an old dialog item count.
Decision: each other box behind with the name of the element, or with a name that the note holds, must pass too. So a changed element behind, with the same name as one on the dialog, counts, unless it lies wholly within a dialog area.
Decision: a name on an open modal dialog that has no box on the top one counts when a box behind has it, with or without a ` #N` number, and also when the name itself ends in such a number. The capture records the name of each of its elements and their `aria-label`, `aria-labelledby`, `placeholder`, `title` and `alt` texts, the text content of an element with no rendered text, such as SVG text, and the text of an input that is a button. Without this, an item on the dialog was judged by the element of that name behind it.
Decision: the whole text that an element draws, with the parts of a style sheet before and after it and the parts that an SVG `use` takes, is compared with the names of the boxes behind, without spaces and hidden signs. Only the name that a box behind already has is recorded. When a drawn text cannot be read exactly (a CSS counter, a spoken form in `content`, a list mark of its own, a `use` of a part that the page does not name), no box behind is recorded.
Decision: the value of a textarea or a text field is not recorded. The page compares it with the names of the boxes behind and records only the name that a box behind already has.
Decision: when an open modal dialog holds an element with an open shadow root, a custom element (its root can be closed), an `iframe`, `frame`, `object` or `embed`, its names cannot all be read, so no box behind is recorded and each item is judged as before this change.
Decision: each painted text, control, `img`, `video`, `canvas` and outer `svg` outside the top dialog is recorded, also with `inert` or `aria-hidden`, but not one inside a frame. A dialog library sets those attributes on the page behind it, and the elements are still in the picture.
Decision: a box must be wholly clear of the dialog. So a row or paragraph as wide as the page, partly under a side panel, still counts.

## Acceptance + steps

Cases of an item behind a dialog:

| Case | Result |
| --- | --- |
| Same box, equal pixels, same dialog area, box not under the dialog | not counted |
| The box touches the dialog area at its edge and does not overlap it | not counted |
| A dialog item whose name is also on a box wholly under the dialog | not counted, as before |
| A dialog item whose name is also on an unchanged box behind that is cut or partly under the dialog | not counted, as before |
| A dialog item whose name is also on a changed or moved box partly under the dialog | counts |
| The item or its note names something on an open modal dialog that has no box on the top one, and a box behind has that name | counts |
| The full name ends in a number, has no box on the dialog, and the name without the number is behind | counts |
| The dialog holds a shadow root, a custom element, a frame, an object or an embed | counts |
| A filled text field on a dialog holds the name of a box behind | counts |
| Pixels of the box differ | counts |
| The dialog covers another area than on the base, or the base has no dialog | counts |
| A part of the box is under the dialog, or all of it | counts |
| The dialog can be drawn over the box in the last window of the full page | counts |
| The box moved, or an inner box cuts it | counts |
| Only one of the two captures has the mark | counts |
| A changed element behind has the name of a dialog element, or the note names it | counts |

- [x] Regression: an old item on the page behind a modal dialog counted on every changed picture (#1485) → `tests/test_look_region.py::test_an_old_item_behind_a_dialog_is_not_counted`; fixed files `.hooks/look_region.py`, `.hooks/ui_view.py`, `.hooks/ui_view_behind.py` and `.hooks/capture_fresh.py`
- [x] Logic: an old item behind a modal dialog, with equal box, equal pixels and an equal dialog area, is not counted → `tests/test_look_region.py::test_an_old_item_behind_a_dialog_is_not_counted`
- [x] Logic: each case of the table above gives its result, and a capture with no mark is judged as before → `tests/test_look_region.py::test_an_item_that_the_rule_cannot_place_in_equal_pixels_counts`
- [x] With two real captures of a page behind a modal panel and behind a `dialog` element, `look` leaves the unchanged element behind not counted and counts the changed one and the one partly under the dialog; the boxes behind a dialog reach no measured rule, no finding and no reviewer fact → `tests/test_look_region_browser.py::test_look_compares_the_page_behind_a_real_dialog`
- [x] Logic: a changed element on a dialog, whose name a box behind also has, counts for SVG text and title, shadow roots, frames, objects, embeds, a lower modal and filled fields → `tests/test_look_region_browser.py::test_a_changed_dialog_element_is_not_judged_by_one_of_its_name_behind`
- [x] Logic: the record does not hold the value of a text field or textarea on a dialog → `tests/test_look_region_browser.py::test_the_record_does_not_hold_the_value_of_a_text_field_on_a_dialog`

## Baseline + execution

Result: Passed
Evidence: On the base of this change, the base of this branch, `tests/test_look_region.py` and `tests/test_look_region_browser.py` gave 74 passed.
Execution: One builder. Order: this plan; the failing tests; the fix; the record of the results. A new session with no context reviews through `challenge`.

## Risks + recovery

- A block as wide as the page is partly under a side panel or a centred dialog, so its items still count. Only elements clear of the dialog gain.
- A full-window dialog, or a dialog with a full-window backdrop as its child, has the whole window as its area. Then each box behind that lies in the first or the last window of the page overlaps it, and an item on it counts, as before. A box of a long page between those two windows does not overlap.
- A dialog element is found by its recorded names only. An item that calls it by another text, such as a shorter form of it (`Pay now` for `Pay now (3)`) or a part of a typed value, can still be judged by the element of that name behind.
- A closed shadow root on an element whose name has no dash cannot be seen, so a name inside it can still be judged by an element behind.
- With a translucent full-window dialog, or a full-window backdrop inside it, an element behind still shows but lies within the dialog area. For a name that the dialog has, a change to such an element does not make the item count; the dialog's own box decides. The base did the same.
- When one name has a box on the dialog and also belongs to a dialog element with no box, the item is judged by the box.
- An element from outside the dialog that is drawn over it, wholly inside its area, is read as under it for a name that the dialog has.
- A cut box behind that reaches outside the picture is not equal pixels, so its name counts.
- A part that a dialog draws with a pseudo-element, outside its own box, is not in the dialog area. Its pixels must still be equal, as for each box.
- A change behind a dialog that the backdrop hides from the picture is not seen. A capture of the same page with no dialog shows it, when the project takes one.
- A change of a measure tool file makes each capture stale, so the project captures again one time.
- The record of a page with a dialog grows by one row for each recorded element behind it and by the names on the dialog. Its image key changes, so `look` reads that picture again one time. With a table of 1,500 rows behind the dialog, the record grew from 2 KB to 540 KB and the capture from 16.8 s to 19.9 s.
- Cost: only a capture with an open modal dialog runs the new script. No hook run loads the new module.
- Recovery: revert the fix commit. A record with the new keys is still read by the older code, which ignores them.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On the branch over the base of this change, on a shared cloud machine of 4 cores. The unit tests of the first fix failed before it for four rows, and its two real-capture tests failed for a missing record key. The rows for the second reader's points failed before the repair: 13 failed and 99 passed in the two region test files; with the repair all 112 passed. The 13 test files that name a changed module gave 550 passed. `ruff` format and check and `pyrefly` passed. `check --static` and `check --quick` on its base passed. `red_proof.py` with base the base of this change gave `order: None` and `bad: 0`. A last reader with no context attacked the four joined changes: each earlier hole is closed, and what it found new is repaired with a test row or named under Risks. `hook_work.py` on the joined branch: for stop, pre-push, session, guard and guard-sibling the counts are not above the base.
Not checked: the independent review through `challenge` is still owed; no run of a real reviewer model, so the agent case `look-same-on-base` is owed a live run; `check --shard rest` and `hook_work.py` were not run on this base, and the coordinator thread runs them; the full test suite runs in CI; no screen of a real project; the case where the full page draws the dialog in its last window is proved with made-up pictures only.
E2E: N/A — no user journey of a product; the browser test runs real captures.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — no model call is added or changed.
Retro: Escaped bug — `look` counted old items on the page behind a modal dialog; prevention `tests/test_look_region.py::test_an_old_item_behind_a_dialog_is_not_counted`. A new capture module with an import at module level was not seen as a file of a capture — found by `tests/test_capture_freshness.py::test_the_taking_files_are_the_hook_files_that_run_in_a_capture`, which holds it.

Delivery target: Merge
Delivery: Pending — the CI run of the pull request.
