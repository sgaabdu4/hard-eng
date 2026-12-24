# Screen review: an old item on the page behind a modal dialog can be left not counted (#1485)

Status: Ready

## Outcome + scope

A capture with an open modal dialog also records the boxes of the page behind it, marked as behind. `look` uses them only to compare that screen with its base capture. A `[judgement]` item behind the dialog is `not counted, same on the base` when its element looks the same and no part of it is under the dialog. Non-goals: an item on the dialog, the measured rules, the reviewer facts, and a fault that a new element elsewhere causes.
Journeys: N/A — no person uses a screen here; the text goes to an agent and its pull request.

## Sources + coverage

Sources: issue #1485 with its comments, read in full; the two rows for #1485 in the open-parts table, read in full; the builder brief and its open-parts addition, read in full; the plan of batch 75, read in full
Reviewer: a second reader still reads it; the coordinator thread does that at the end.
Deliverables: None

- #1485, items on the page behind an open modal dialog still count: In scope — an old item behind a modal dialog, with equal box, equal pixels and an equal dialog area, is not counted
- Open-parts row, record the boxes marked as behind and use them only for this compare: In scope — the boxes behind a dialog reach no measured rule, no finding and no reviewer fact
- A record with no mark is judged as before: In scope — a capture with no mark is judged as before
- The rule text says that the capture does not measure the page behind a dialog: In scope — the agent case of the region rule passes only the right answers, with the page behind a dialog
- #1485, a fault that a new element elsewhere causes, when the item names only the old element: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)

## Repository context

Owners: `.hooks/look_region.py` (the compare with the base capture); `.hooks/ui_view.py` (`view_script`: the view facts of a capture; it has 1,000 lines, so the new script is its own module); `.hooks/ui_view_behind.py` (new: the boxes behind a dialog); `.hooks/capture_fresh.py` (`TAKING_FILES`: each hook file that a capture runs); `.hooks/ui_measure.py` (`SHOWN_JS`: which dialog is modal; not changed)
Same cause: `features/screen-review-scope-1485-1448/PLAN.md` added the compare and named this gap as `Later`. It helped for pages with no dialog. No other compare reads the view boxes: `ui_regress` reads `view.items` only, which does not change.
Single source: "which dialog is modal" → `modals` and `modal` of `SHOWN_JS`, used again. "The name of an element" → `name` of the measure script, used again. "An inner box cuts it" → `roomOf` of the view script, used again. "Does this item count" → `look_ends.Ends.reason`, not changed. Paths searched for other copies: `.hooks`, `tests`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's handover of 23 Dec 2026 orders the fix of #1485, its review and its merge into `develop`, and says "Decide design questions yourself".
Decision: the boxes behind a dialog are in `measured.view.behind`, and the dialog areas in `measured.view.dialog`. Only `look_region` reads them. `view.items` does not change.
Decision: the boxes behind are used only when the head capture and the base capture both have the mark. Else the item is judged as before, so an old record loses nothing.
Decision: the area of a dialog is the smallest rectangle around it and each element that it draws, with the parts that an inner scroll box cuts left out. So a part that hangs out of the dialog counts as dialog. The areas of all open modal dialogs must be equal in both captures.
Decision: a box behind is partly under a dialog when it overlaps an area where the window has it, or where the full-page picture can draw it, in the last window of the head or of the base page. When unsure, it counts.
Decision: when the element of an item is on the dialog, a box behind that lies wholly under the dialog is left out. No pixel of it shows, so the item cannot be about it, and the answer for the dialog item stays as before.
Decision: each other box behind with the name of the element, or with a name that the note holds, must pass too. So a changed element behind, with the same name as one on the dialog, now counts.
Decision: each painted text, control and picture outside the dialog is recorded, also with `inert` or `aria-hidden`. A dialog library sets those on the page behind it, and the elements are still in the picture.
Decision: a box must be wholly clear of the dialog. So a row or paragraph as wide as the page, partly under a side panel, still counts.

## Acceptance + steps

Cases of an item behind a dialog:

| Case | Result |
| --- | --- |
| Same box, equal pixels, same dialog area, box not under the dialog | not counted |
| The box touches the dialog area at its edge and does not overlap it | not counted |
| A dialog item whose name is also on a box wholly under the dialog | not counted, as before |
| Pixels of the box differ | counts |
| The dialog covers another area than on the base, or the base has no dialog | counts |
| A part of the box is under the dialog, or all of it | counts |
| The dialog can be drawn over the box in the last window of the full page | counts |
| The box moved, or an inner box cuts it | counts |
| Only one of the two captures has the mark | counts |
| A changed element behind has the name of a dialog element, or the note names it | counts |

- [ ] Regression: an old item on the page behind a modal dialog counted on every changed picture (#1485) → `tests/test_look_region.py::test_an_old_item_behind_a_dialog_is_not_counted`; fixed files `.hooks/look_region.py`, `.hooks/ui_view.py`, `.hooks/ui_view_behind.py` and `.hooks/capture_fresh.py`
- [ ] Logic: an old item behind a modal dialog, with equal box, equal pixels and an equal dialog area, is not counted → `tests/test_look_region.py::test_an_old_item_behind_a_dialog_is_not_counted`
- [ ] Logic: each case of the table above gives its result, and a capture with no mark is judged as before → `tests/test_look_region.py::test_an_item_that_the_rule_cannot_place_in_equal_pixels_counts`
- [ ] With two real captures of a page behind a modal panel and behind a `dialog` element, `look` leaves the unchanged element behind not counted and counts the changed one and the one partly under the dialog; the boxes behind a dialog reach no measured rule, no finding and no reviewer fact → `tests/test_look_region_browser.py::test_look_compares_the_page_behind_a_real_dialog`
- [ ] Logic: the agent case of the region rule passes only the right answers, with the page behind a dialog → `tests/test_agent_rule_cases.py::test_the_same_on_base_case_passes_only_the_right_answers`

## Baseline + execution

Result: Passed
Evidence: On `136512ab1`, the base of this branch, `tests/test_look_region.py` and `tests/test_look_region_browser.py` gave 74 passed.
Execution: One builder. Order: this plan; the failing tests; the fix; the rule text with its agent case; the record of the results. A new session with no context reviews through `challenge`.

## Risks + recovery

- A block as wide as the page is partly under a side panel or a centred dialog, so its items still count. Only elements clear of the dialog gain.
- A dialog whose own element covers the whole window, with the panel inside it, covers each element behind. Then each item behind counts, as before.
- A part that a dialog draws with a pseudo-element, outside its own box, is not in the dialog area. Its pixels must still be equal, as for each box.
- A change behind a dialog that the backdrop hides from the picture is not seen. The capture of the same page with no dialog shows it.
- A change of a measure tool file makes each capture stale, so the project captures again one time.
- The record of a page with a dialog grows by one row for each element behind it. Its image key changes, so `look` reads that picture again one time.
- Cost: only a capture with an open modal dialog runs the new script. No hook run loads the new module.
- Recovery: revert the fix commit. A record with the new keys is still read by the older code, which ignores them.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Pending.
E2E: N/A — no user journey of a product; the browser test runs real captures.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — no model call is added or changed.
Retro: Pending.

Delivery target: Merge
Delivery: Pending — the CI run of the pull request.
