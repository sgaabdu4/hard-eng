# The measure checks the fill of a chosen or hovered list row

Status: Complete

## Outcome + scope

A chosen or hovered list row whose fill misses one of the row's controls, or whose divider lines touch the fill, now gives the new `chosen-row` finding. Non-goals: a row split into two fill boxes by a second open item; a hover that a capture did not hold; a list with one row, or a striped list, where the state fill cannot be told from the rows' own fill; ARIA grid rows; a fill narrower than half the row.

## Sources + coverage

Sources: issue 859, read in full
Reviewer: N/A — one small source, read in full by the builder; the independent review runs later through challenge.
Deliverables: None

- Fill covers the row's controls: In scope — A chosen row whose fill is on the button only, beside a checkbox, gives `chosen-row`, at 390, 768 and 1280 px; a filled row that holds its checkbox does not
- No divider touches a filled row: In scope — A divider line of the chosen row, of the row above or below it, or a rule between the rows, that touches the fill gives `chosen-row`
- Chosen marks: In scope — A row chosen by `aria-pressed`, `aria-selected` or `aria-current` is checked
- Hovered row: In scope — A hovered row with a fill on its button only gives `chosen-row`

## Repository context

Owners: `.hooks/ui_measure.py` owns the page script and `FINDING_RULES` (the judged rule that each finding fails; finding names have no rule text in `.agents`). The new block is `CHOSEN_ROW_JS` in `.hooks/ui_rows.py`, put into the page script in front of the press-style block as `ui_flash.py` is; `ui_measure.py` alone would pass the 1000-line limit. It reads the existing `controls`, `visible`, `opaque` and `name`, and adds the limit `LIMITS.row_fill_share`. `TAKING_FILES` in `.hooks/capture_fresh.py` and `known_first_party` in `pyproject.toml` list the module, as they list `ui_flash`.
Reproduction: the issue was never run alone, so the test page is built from its description: each `<li>` holds a checkbox and a `<button aria-pressed>`, the chosen background is on the button only, and every `<li>` has a top border. It failed before the fix (`[0, 0, 0]` against `[1, 1, 1]`).
Rule: a row (`li`, `listitem`, `option` or `treeitem`; not a grid `row`) counts as chosen when it holds a visible `aria-pressed="true"`, `aria-selected="true"` or an `aria-current` that is neither `false` nor empty, or when it holds the deepest hovered element. The state fill is each box of the row, not of a nested row, that has an opaque background and is at least half the row wide (`row_fill_share`), and whose background differs from the box at the same place in up to four nearest other rows of the list, those rows all agreeing with each other. So a permanent row fill, a white row on a grey panel and a stripe are not a state fill, and a narrow pin or toggle is left out. With no other row to compare, or rows that disagree, the row gets no finding. The fill covers the row when one state fill holds every control that belongs to the row (not to a nested row). Divider lines are the row's own top and bottom borders, the bottom border of the nearest rendered row above, the top border of the nearest rendered row below (a row with `display:none` is skipped), and a neighbouring `hr` or separator that draws a line; a border counts only when it is drawn (width, style and an opaque colour). The line touches when it overlaps a state fill or lies within 1 px of it.
Judged rule: Alignment, because both faults are the fill box edge against the row's edges and controls. Code can only fail it; the reviewer's line stands otherwise.
Cost: the controls are grouped by their row once. For each chosen row the script visits each element of that row once for up to four other rows, and reads at most 20 siblings on each side; a page has a few chosen rows. A page with a very large number of chosen rows is not measured by a test.
Same cause: the earlier checks read each element alone and never a row's fill against its controls and neighbours. The fill, the controls and the divider lines are now compared in one block; no other check holds a copy of a row test.
Single source: one `ROWS` list of row selectors, one `MARKED` list of marks, one `row_fill_share` limit, one `FINDING_RULES` entry. Searched `.hooks` and `tests` for other row or mark lists: none.
Review declined: .hooks/ui_measure.py:547 a one-row list with a partial fill is not judged :: with one row there is no other row to tell the state fill from the row's own fill; the same holds for a three-row stripe whose two neighbours agree. The plan states this limit and a test holds the one-row case.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: The coordinator task named issue 859 and its fix; this builder does not push, open a PR or merge. The issue's second suggestion, to ask for a row-chosen capture beside the resting one, is rule text for a list change and is left to the owner of `requirements.md` and the review reference, which this task may not edit.

## Acceptance + steps

- [x] A chosen row whose fill is on the button only, beside a checkbox, gives `chosen-row`, at 390, 768 and 1280 px; a filled row that holds its checkbox does not → `tests/test_ui_chosen_row.py::test_a_chosen_row_is_filled_whole_and_no_divider_touches_the_fill`
- [x] A divider line of the chosen row, of the row above or below it, or a rule between the rows, that touches the fill gives `chosen-row`, each edge tested alone, and also past a hidden row; clear dividers and rules, a painted divider across a gap and unchosen rows do not → `tests/test_ui_chosen_row.py::test_a_chosen_row_is_filled_whole_and_no_divider_touches_the_fill`
- [x] A row chosen by `aria-pressed`, `aria-selected` or `aria-current` is checked, also when the mark is on the row and the fill on its button, and when a pin toggle comes before the selected action; a mark set to false or empty, or a small pressed toggle, is not; nor is a permanent row fill, a stripe, a one-row list, a selected parent whose nested links lie outside its header, or a selected grid row → `tests/test_ui_chosen_row.py::test_a_chosen_row_is_filled_whole_and_no_divider_touches_the_fill`
- [x] A hovered row with a fill on its button only gives `chosen-row`, also when the pointer is over the checkbox; a hovered row filled whole, or a pointer away from the page, does not → `tests/test_ui_chosen_row.py::test_a_hovered_row_is_filled_whole_like_a_chosen_row`
- [x] A code Fail of `chosen-row` fails the Alignment line → `tests/test_look_proof_kinds.py::test_a_measure_finding_fails_its_judged_rule_in_code`

## Baseline + execution

Result: Passed
Evidence: Round 0, before the first edit, 9 of the 18 new cases failed for the stated reason (`[0, 0, 0]` against `[1, 1, 1]` for the capture cases, and a count of 0 against 1 for the hovered button-only case, rerun with the page's hover rule made to win over the inline style); the 9 near misses passed. Review round 1, on the committed code: 12 of the 30 reworked cases failed for the stated reasons (a selected row with a painted button, a pin before the selected action, a white row on a grey panel, a hidden row before the next divider, an empty `aria-current`, a permanent fill with a narrow toggle, a clear rule, a selected parent with nested links, a selected grid row, a stripe, a one-row list, and a hover over the checkbox); the divider edge cases now test each edge alone and passed on the old code, so they guard it and are not a fix.
Execution: One builder, test first, one commit, after the commit of issue 858 on the same branch.

## Risks + recovery

A list whose chosen item is a navigation link with a fill on the link only, beside a control that the fill misses, or with a divider that touches the fill, now gets a finding. A list of one row, a striped list and a fill narrower than half the row are not checked. Recovery: revert the commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: After the fixes, `tests/test_ui_chosen_row.py` passed all 30 cases (26 capture cases at 390, 768 and 1280 px, 4 hover cases); `chosen-row` is now in `LAYOUT_RULES` of the saved-page test, so the three saved public pages show it absent. Round 1 final run, in batches under the 1800 s limit (`uv run --frozen pytest -q -p no:cacheprovider`): all 46 test files that name `ui_measure`, `ux.md`, `browser.md`, `look_facts`, or use the capture helpers, plus `tests/test_skill_links.py`, passed (batch one 350, batch two 442, batch three 109 and 150, agent doc cases 57), and after the last edit to `.hooks/ui_rows.py` `tests/test_capture_freshness.py` and the three new files passed again (103 passed). Static gates (`all_static.py`: format, lint, complexity, annotations, types, dead code, duplicates, declarations, actionlint, zizmor, shellcheck, shipped-format, vulnerabilities): 16 passed. `hot-paths` on `.hooks/ui_measure.py`: 0 findings. Performance semgrep (1.187.0) on the four changed hook files: 0 findings. `check --base origin/develop --plan-stage Complete --quick`: passed. Not run: the full test suite, the security gate, the Writing Great Skills Reader and the `agent_checks.py --judge` cases.
E2E: N/A — the tests drive the real measure script in a real browser session on pages with the failing layouts, and no other user journey changes.
Real service: N/A — no service is called.
Retro: Escaped bug: the gate that should have caught it is the tests gate and the `look` review: no measured check compared a chosen row's fill with the row's controls and neighbouring dividers, and the reviewer reads a still picture. Fix: one block in the page script compares the state fill of the row with the controls and divider lines of the row, for a chosen or hovered row.

Delivery target: Merge
Delivery: Pending — required remote proof.
