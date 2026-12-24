# Measure geometry: title-block actions and content at a visible line (#1254 #1309)

Status: Ready

## Outcome + scope

`browser measure` finds the first row under the page title from the drawn boxes, so four title-block layouts get the right far fact; and it reports text or a drawn button that touches a visible border or a pane divider, and a tab bar that lines up with nothing in the frame under it. Non-goals: a new option, setting or dependency, a check of a picture that has no page, and a rule for tinted boxes.
Journeys: N/A — no person uses a screen or a message channel here; an agent reads the findings of a measure run.

## Sources + coverage

Sources: issue #1254, read in full; issue #1309, read in full; the coordinator's builder brief and start message of this branch, read in full; the two entries of the batch plan, read in full.
Reviewer: A second reader compared the plan with both sources, and the points that it found are repaired.
Deliverables: None

- #1254, form 1, "`<main>` directly wraps a `<header>` that holds the title, and a count-and-action row follows": In scope — an action in the first row under the title has no far claim
- #1254, form 2, "An empty `display: contents` wrapper, left by conditional rendering, sits before the row": In scope — an action in the first row under the title has no far claim
- #1254, form 2, "A grid with a full-width title and separate count and action cells on the next row": In scope — an action in the first row under the title has no far claim
- #1254, form 3, "A page-action row painted the same colour as its wrapper keeps its `[far]` fact": In scope — an action in the first row under the title has no far claim
- #1254, form 3, "A plain `div` card painted with a gradient, with no border or shadow, loses its `[far]` fact": In scope — an action in a card or a later row keeps its far claim
- #1254, form 4, "A button-only toolbar followed by a label-and-action row inside the same sibling": In scope — an action in a card or a later row keeps its far claim
- #1254, "keep the result for a bare heading": In scope — an action in a card or a later row keeps its far claim
- #1309, part 1, "Headings, body text, metadata strips, nested tinted/bordered cards, and buttons" (text and drawn buttons, at the left and right side): In scope — text or a drawn button that touches a visible line fails
- #1309, part 1, "or top/side card border" (a heading at the top of a frame): In scope — text or a drawn button that touches a visible line fails
- #1309, part 1, "excluding intentional full-bleed media, hairline dividers, and edge-to-edge list rows": In scope — content that meets a line on purpose passes
- #1309, part 1, nested tinted or bordered boxes at a line: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the coordinator limits this change to parts that are safe from false findings. A pane, a progress fill, a selected row, a chat bubble and a label at an edge have the same geometry as a fault. The text in the box is still judged.
- #1309, part 1, "sitting `<= 4px`" (above 2 px): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); not safe from false findings. 4 px is the usual inset of menus, day cells and grouped buttons, so the limit is 2 px.
- #1309, part 1, "contrasting card edge" with no border: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); not safe from false findings. A tight fill behind text is common on purpose, as in marked text and rows.
- #1309, part 1, body text at the top line, and any content at the bottom line: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); not safe from false findings. A dense list of one-line rows has the same geometry, and a tab bar or a picture meets the bottom line on purpose.
- #1309, part 2, "one pane can have normal horizontal padding (for example `16px`) while the adjacent detail pane has `0px`" (a pane whose text or drawn button touches a line): In scope — text or a drawn button that touches a visible line fails
- #1309, part 2, a rule that compares the padding of two panes, and "a selected row highlight can sit asymmetrically": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); not safe from false findings. A list pane with edge-to-edge rows beside a padded detail pane is a common good layout, and its padding values are the same as in the fault.
- #1309, part 3, "verify section tab bars/headers against the framed card/pane content edge directly below" (an element with the tablist role): In scope — a tab bar lines up with the frame under it or its content
- #1309, part 3, headers and bars without the tablist role: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); not safe from false findings. Without the role, code cannot tell a bar from a title row or a menu that is moved in on purpose.
- #1309, part 3, "run `ui_measure` on mockup captures used during design review": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); one mode is left. A mockup that is a served page is measured by `browser capture` like each page, and `.agents/skills/he-plan/references/branch-checks.md` already asks, for a `Proposed:` image of web files in Autonomous mode, for a measured capture with no finding. In the other mode a mock image with no measure record is not held to the measured rules (`lacks_record` in `.hooks/look_records.py`).
- #1254, Suggestion 5, "one fixture and one test for each form": In scope — an action in the first row under the title has no far claim
- #1254, Suggestion 5, "no hook gets slower": In scope — no hook gets slower

No issue holds the parts marked Later yet. #1309 stays open until one does, or until they are built.

## Repository context

Owners: `.hooks/ui_reach.py` (new; the reach facts, moved out of `.hooks/ui_measure.py`, which is at 1,000 lines); `.hooks/ui_flush.py` (new; the two rules at a visible line); `.hooks/ui_shape.py` (`GEOMETRY_RULES`, `geometry_script`); `.hooks/capture_fresh.py` (`TAKING_FILES`, the list of files that take a capture).
Same cause: `titleRow` and `underTitle` are the only readers of the page title for reach facts; searched `.hooks` for `pageHead`. `shared-edge` and `near-edge` compare edges inside one container, `touching-blocks` compares two stacked blocks and `edge-text` reads the window edge, so none reads the distance to a line around the content.
Single source: the shared element pass of `ui_shape` gives each box; the new rules read it and copy nothing.

## Decisions + authorization

Blockers: None
Authority: Autonomous — the coordinator's start message and builder brief authorize local commits and checks on this branch; the coordinator owns review, push and delivery.

### #1254: is the action in the first row under the title

The title block is the largest part that holds the title and not the action. All must hold; else the far fact stays. All other tests of the base stay as they are.

| Fact | Holds when |
| --- | --- |
| Parent of the title block | not `body`, `form` or `dialog`; `main` only when the block is a `header` |
| Parts between the block and the action's part | each takes no row, or all its boxes share the action's row. A part takes no row when it is placed out of the flow or clipped, or has no box of more than 1 px in width and height, such as an empty live region or a visually hidden line |
| A list under a `header` in `main` | the part that holds the action holds no later row of the same element and class with a control; else the first row of the list keeps its far fact, as on the base |
| Boxes around the action, up to that parent | none has a border, a gradient, a ring or a colour other than its parent's |
| Text and controls of these parts | none ends above the action |

### #1309: content at a visible line

A line is a border of 1 px or more, or an element of at most 4 px wide between two panes, that shows on the fill beside it. The box at the line is at least 120 px wide and 60 px high. The gap is from the text itself, or from the edge of a button with a fill or border. A blocking rule that is not sure gives no finding.

| Content | Result at a gap of 2 px or less |
| --- | --- |
| text at the left or right line of its nearest box, or at the divider of the pane beside it | fails |
| a heading at the top of a box with four lines | fails |
| a drawn button at the left or right line | fails, except the next rows |
| text or a button with a gap of 0.5 to 2 px in one of three or more boxes of one size side by side, such as day cells | passes |
| a button over 80% or more of its pane or scroll area, joined to the next button, as high as its pane, or at a top or bottom line too | passes |
| a button as high as its row, when the row has a fill or border of its own or holds another part as high as the row that is no button; or a button beside a picture at least as high as it | passes |
| a button with square corners at the line and round corners on the other side | passes |
| a control with no text that a picture fills; a control with no text within 16 px of the next control | passes |
| content of a table (also by role), grid, tree, menu, toolbar, tab list, group, code block, editor or field; a chip or badge | passes |
| content placed out of the flow, moved by a transform, cut off, in vertical writing, or in an area that scrolls sideways | passes |

One finding per box and side.

### #1309: a tab bar over a frame

The tab bar and the first box with four lines below it, at 2 to 48 px, are compared. An empty `div` or `span` with no paint between them is skipped. The start side follows `direction`, so a right-to-left page is judged mirrored. It passes when the start edge of the bar (only when it is drawn), of its first tab or of the tab text is within 2 px of the frame, its padding edge or the start of its first content. These are not judged: a bar with its tabs in the middle or at the far side of the frame, of the row under it or of the part that holds both; a frame in the middle of that row or part; a bar after another part of its row or that scrolls; a frame with an automatic start margin; and a frame that the tabs touch.

## Acceptance + steps

- [x] Regression: an action in the first row under the title has no far claim (#1254, Reproduction) → `tests/test_look_reach_title_forms.py::test_an_action_in_the_first_row_under_the_title_has_no_far_claim`; fix in `.hooks/ui_reach.py`
- [x] Regression: an action in a card or a later row keeps its far claim (#1254, Reproduction) → `tests/test_look_reach_title_forms.py::test_an_action_in_a_card_or_a_later_row_keeps_its_far_claim`; fix in `.hooks/ui_reach.py`
- [x] Regression: text or a drawn button that touches a visible line fails (#1309, Reproduction) → `tests/test_ui_flush_browser.py::test_text_or_a_drawn_button_that_touches_a_visible_line_fails`; fix in `.hooks/ui_flush.py`
- [x] Logic: content that meets a line on purpose passes (#1309, Suggestion 1) → `tests/test_ui_flush_browser.py::test_content_that_meets_a_line_on_purpose_passes`
- [x] Regression: a tab bar lines up with the frame under it or its content (#1309, Reproduction) → `tests/test_ui_flush_browser.py::test_a_tab_bar_lines_up_with_the_frame_under_it_or_its_content`; fix in `.hooks/ui_flush.py`
- [x] Logic: a finding names the content, the line and the frame → `tests/test_ui_flush_browser.py::test_a_flush_finding_names_the_line_and_a_tab_bar_finding_names_the_frame`
- [x] Logic: no hook gets slower → N/A — the changed scripts run only in `browser measure` and `browser capture`; no hook starts a new process or reads a new file
- [x] Logic: the move of the reach facts changes no character of the page script → N/A — a one-time comparison; Verification gives its result

## Baseline + execution

Result: Passed
Evidence: On the base `719023980`, before an edit: `tests/test_look_reach_browser.py` gave 11 passed. The four forms of #1254 gave six wrong results of 13 test pages at 390, 768 and 1280 px. The split of #1309 gave no finding for its text, its button or its tab bar at any of four offsets.
Execution: One builder; all failing tests come first, then the move, then the fixes.

## Risks + recovery

The two rules of #1309 can stop work in an installed project: a capture that passed before can have a new finding. A finding that the base capture has too is old, as for each measured rule. A comparison on real projects is owed before the release. Recovery: revert the fix commit of #1309.
Existing tests: no expected value changes.
Hooks: the changed scripts run only in `browser measure` and `browser capture`. A capture taken before this change is stale after an update when the new files are in the change, as for each file that takes a capture.
Stated limits, each open because code cannot tell it from a good layout, or does not read it:
- A row in the colour of the page inside a wrapper with no colour of its own still counts as a card (#1254), as on the base.
- Under a `header` in `main`, list rows that are direct children of `main` look like form 1 of #1254, so the first has no far fact. The first row of a list in any other wrapper has none either, as on the base.
- A frame drawn by a ring (`box-shadow: 0 0 0 1px`) is no line for `flush-content`.
- `role=group` on a whole pane switches `flush-content` off for its content.
- Each pass of the two tables can hide a real fault of the same shape, such as a wide button with no padding, or a shifted tab bar that happens to end where its row ends.

## ux_reference

N/A — no screen changes; only what a measure run finds.

## Verification

Result: Passed
Evidence: On 24 Dec 2026: the two new test files gave 20 failed and 52 passed on the old code. 50 test files that measure a page or read its record gave 1,882 passed and 0 failed, with no changed expectation. The page script is the same, character for character, before and after the move of the reach facts.
Repairs: the cases added to `test_content_that_meets_a_line_on_purpose_passes`, `test_a_tab_bar_lines_up_with_the_frame_under_it_or_its_content`, `test_an_action_in_the_first_row_under_the_title_has_no_far_claim` and `test_an_action_in_a_card_or_a_later_row_keeps_its_far_claim` gave 21 failed before the repair; the two files now give 97 passed. One case more guards a button in a `display: contents` wrapper.
Existing pages (measured before the repairs of the second reading, not repeated after them): 1,429 page texts that the tests write were measured at 390, 768 and 1280 px, 4,235 of 4,287 runs with a result; the other 52 runs left the page or did not end in time. Apart from the pages of the new tests, the new rules report on 19 of them, all with text at 0 px from the border of a card, in the tests of alignment, motion and spacing; none is a false finding. 87 other pages, among them one with a mail list, a calendar, columns of cards, a menu, a code difference and a reply box, gave none.
E2E: N/A — no user journey.
Real service: N/A — no outside service is called.
AI calls: N/A — no model call.
Retro: Two faults on the base branch, each with a failing test now: the wrong far fact (#1254) → `tests/test_look_reach_title_forms.py::test_an_action_in_the_first_row_under_the_title_has_no_far_claim`; content at a line that no rule reads (#1309) → `tests/test_ui_flush_browser.py::test_text_or_a_drawn_button_that_touches_a_visible_line_fails`. No other prevention is needed.

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the PR, runs the ship stages and lands it.
