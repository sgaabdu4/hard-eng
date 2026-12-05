# The measure checks the fill of a chosen or hovered list row

Status: Complete

## Outcome + scope

A chosen or hovered list row whose fill misses one of the row's controls, or whose divider lines touch the fill, now gives the new `chosen-row` finding. Non-goals: a row split into two fill boxes by a second open item; a hover that a capture did not hold; a list with no fill on the chosen row; a fill narrower than half the row.

## Sources + coverage

Sources: issue 859, read in full
Reviewer: N/A — one small source, read in full by the builder; the independent review runs later through challenge.
Deliverables: None

- Fill covers the row's controls: In scope — A chosen row whose fill is on the button only, beside a checkbox, gives `chosen-row`, at 390, 768 and 1280 px; a filled row that holds its checkbox does not
- No divider touches a filled row: In scope — A divider line of the chosen row, of the row above or below it, or a rule between the rows, that touches the fill gives `chosen-row`; clear dividers, gaps and unchosen rows do not
- Chosen marks: In scope — A row chosen by `aria-pressed`, `aria-selected` or `aria-current` is checked; a mark set to false, or a small pressed toggle, is not
- Hovered row: In scope — A hovered row with a fill on its button only gives `chosen-row`; a hovered row filled whole, or a pointer away from the page, does not

## Repository context

Owners: `.hooks/ui_measure.py` owns the page script and `FINDING_RULES` (the judged rule that each finding fails; finding names have no rule text in `.agents`). The new block sits before the press-style block, reads the existing `controls`, `visible`, `opaque` and `name`, and adds the limit `LIMITS.row_fill_share`.
Reproduction: the issue was never run alone, so the test page is built from its description: each `<li>` holds a checkbox and a `<button aria-pressed>`, the chosen background is on the button only, and every `<li>` has a top border. It failed before the fix (`[0, 0, 0]` against `[1, 1, 1]`).
Rule: a row counts as chosen when it holds a visible `aria-pressed="true"`, `aria-selected="true"` or `aria-current` that is not `false`, or when it holds the deepest hovered element. The fill is the outermost box with an opaque background, from that element up to the row. A box narrower than half the row (`row_fill_share`) is a small toggle, not a row fill, and is left out. Divider lines are the row's own top and bottom borders, the bottom border of the row above, the top border of the row below, and a neighbouring `hr` or separator; a border counts only when it is drawn (width, style and an opaque colour). The line touches when it overlaps the fill or lies within 1 px of it.
Judged rule: Alignment, because both faults are the fill box edge against the row's edges and controls. Code can only fail it; the reviewer's line stands otherwise.
Linear: one pass over the marked elements, and one scan of `controls` for each chosen row; a page has a few chosen rows.
Same cause: the earlier checks read each element alone and never a row's fill against its controls and neighbours. The fill, the controls and the divider lines are now compared in one block; no other check holds a copy of a row test.
Single source: one `ROWS` list of row selectors, one `MARKED` list of marks, one `row_fill_share` limit, one `FINDING_RULES` entry. Searched `.hooks` and `tests` for other row or mark lists: none.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: The coordinator task named issue 859 and its fix; this builder does not push, open a PR or merge. The issue's second suggestion, to ask for a row-chosen capture beside the resting one, is rule text for a list change and is left to the owner of `requirements.md` and the review reference, which this task may not edit.

## Acceptance + steps

- [x] A chosen row whose fill is on the button only, beside a checkbox, gives `chosen-row`, at 390, 768 and 1280 px; a filled row that holds its checkbox does not → `tests/test_ui_chosen_row.py::test_a_chosen_row_is_filled_whole_and_no_divider_touches_the_fill`
- [x] A divider line of the chosen row, of the row above or below it, or a rule between the rows, that touches the fill gives `chosen-row`; clear dividers, gaps and unchosen rows do not → `tests/test_ui_chosen_row.py::test_a_chosen_row_is_filled_whole_and_no_divider_touches_the_fill`
- [x] A row chosen by `aria-pressed`, `aria-selected` or `aria-current` is checked; a mark set to false, or a small pressed toggle, is not → `tests/test_ui_chosen_row.py::test_a_chosen_row_is_filled_whole_and_no_divider_touches_the_fill`
- [x] A hovered row with a fill on its button only gives `chosen-row`; a hovered row filled whole, or a pointer away from the page, does not → `tests/test_ui_chosen_row.py::test_a_hovered_row_is_filled_whole_like_a_chosen_row`
- [x] A code Fail of `chosen-row` fails the Alignment line → `tests/test_look_proof_kinds.py::test_a_measure_finding_fails_its_judged_rule_in_code`

## Baseline + execution

Result: Passed
Evidence: Before the edit, 9 of the 18 new cases failed for the stated reason (`[0, 0, 0]` against `[1, 1, 1]` for the capture cases, and a count of 0 against 1 for the hovered button-only case, rerun with the page's hover rule made to win over the inline style); the 9 near misses passed. The existing tests passed before the edit.
Execution: One builder, test first, one commit, after the commit of issue 858 on the same branch.

## Risks + recovery

A list whose chosen item is a navigation link or tab, with a fill on the link only and a divider beside it, now gets a finding. A page where the chosen fill is a narrow part of the row is not checked. Recovery: revert the commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: After the fix, `tests/test_ui_chosen_row.py` passed all 18 cases (15 capture cases at 390, 768 and 1280 px, 3 hover cases). All 25 test files that name `ui_measure`, with the two new files, passed: 646 passed, exit 0 (`uv run --frozen pytest -q -p no:cacheprovider`); the saved public pages and the other ui files show no misfire from the new rule. The performance scan (`semgrep` 1.187.0, `performance.yaml`) on `.hooks/ui_measure.py` found 0 findings, exit 0.
E2E: N/A — the tests drive the real measure script in a real browser session on pages with the failing layouts, and no other user journey changes.
Real service: N/A — no service is called.
Retro: Escaped bug: the gate that should have caught it is the tests gate and the `look` review: no measured check compared a chosen row's fill with the row's controls and neighbouring dividers, and the reviewer reads a still picture. Fix: one block in the page script compares the fill box with the controls and divider lines of the row, for a chosen or hovered row.

Delivery target: Merge
Delivery: Pending — required remote proof.
