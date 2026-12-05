# The measure checks the fill of a page-marked list row

Status: Complete

## Outcome + scope

A list row that the page marks as chosen, whose fill misses one of the row's controls or whose divider lines touch the fill, now gives the new `chosen-row` finding. The rule judges page-marked rows only (maintainer, 2026-12-05: deterministic checks, no guessing). Non-goals: a hovered row, because the page does not mark it; a row marked only through one of two or more buttons or links; a row with a fill that the check cannot tell from the rows' own fill (a list with one row, or a striped list); ARIA grid rows; a fill on any box except the row and its single button or link.

## Sources + coverage

Sources: issue 859, read in full
Reviewer: N/A — one small source, read in full by the builder; the independent review runs later through challenge.
Deliverables: None

- Fill covers the row's controls: In scope — A chosen row whose fill is on the button only, beside a checkbox, gives `chosen-row`, at 390, 768 and 1280 px; a filled row that holds its checkbox does not
- No divider touches a filled row: In scope — A divider line of the chosen row, of the row above or below it, or a rule between the rows, that touches the fill gives `chosen-row`
- Chosen marks: In scope — A row that the page marks with `aria-pressed`, `aria-selected` or `aria-current` on the row or on its single button or link is checked

## Repository context

Owners: `.hooks/ui_measure.py` owns the page script and `FINDING_RULES` (the judged rule that each finding fails; finding names have no rule text in `.agents`). The new block is `CHOSEN_ROW_JS` in `.hooks/ui_rows.py`, put into the page script in front of the press-style block as `ui_flash.py` is; `ui_measure.py` alone would pass the 1000-line limit. It reads the existing `controls`, `visible`, `opaque` and `name`. `TAKING_FILES` in `.hooks/capture_fresh.py` and `known_first_party` in `pyproject.toml` list the module, as they list `ui_flash`.
Reproduction: the issue was never run alone, so the test page is built from its description: each `<li>` holds a checkbox and a `<button aria-pressed>`, the chosen background is on the button only, and every `<li>` has a top border. It failed before the fix (`[0, 0, 0]` against `[1, 1, 1]`).
Rule: a row (`li`, `listitem`, `option` or `treeitem`; not a grid `row`) counts as chosen only when the page marks it: a visible `aria-pressed="true"`, `aria-selected="true"` or an `aria-current` that is neither `false` nor empty, on the row itself or on its single button or link (the one `button`, `a[href]` or `role=button` that belongs to the row and not to a nested row). A mark on one of two or more buttons or links, such as a pressed Pin toggle, does not mark the row. The check reads two boxes of a marked row: the row and its single button or link. A box has a state fill when its background is opaque and differs from the same box of every other unmarked row in the same list (the row against their rows, the action against their single actions, or their rows when they have none). So a permanent row fill, a white row on a grey panel and a stripe are not a state fill. With no other row to compare, the row gets no finding. The fill covers the row when one state fill holds every control that belongs to the row (not to a nested row). Divider lines are the row's own top and bottom borders, the bottom border of the nearest rendered row above, the top border of the nearest rendered row below (a row with `display:none` is skipped), and a neighbouring `hr` or separator that draws a line. A line counts only when it is drawn: not `display:none`, not `visibility:hidden`, not `opacity:0`, and a border has a width, a style and an opaque colour. The line touches when it overlaps a state fill or lies within 1 px of it. The finding names the element that holds the mark.
Judged rule: Alignment, because both faults are the fill box edge against the row's edges and controls. Code can only fail it; the reviewer's line stands otherwise.
Cost: the controls are grouped by their row once, and the unmarked rows of each list are read once into two sets of backgrounds. A marked row then reads two boxes and its own controls, so the work is linear in the rows and controls of the page. No test measures a page with a very large number of marked rows.
Same cause: the earlier checks read each element alone and never a row's fill against its controls and neighbours. The fill, the controls and the divider lines are now compared in one block; no other check holds a copy of a row test.
Single source: one `ROWS` list of row selectors, one `MARKED` list of marks, one `FINDING_RULES` entry. The limit `row_fill_share` and the code that paired boxes by position, read hover and inferred a row from inner fills are removed, not kept. Searched `.hooks` and `tests` for other row or mark lists: none.
Review declined: .hooks/ui_measure.py:534 pressed Pin toggles before the main action mark every row, so a partial fill goes unseen :: no longer judged; a mark counts only on the row or on its single button or link, so a row with a Pin toggle and a main action is judged by a mark on the row itself (maintainer, 2026-12-05: deterministic checks, no guessing); `mark-on-one-of-two-buttons-is-not-the-row-mark` holds the result.
Review declined: .hooks/ui_measure.py:547 a status badge before the main button shifts its position, so the button fill is missed :: no longer reported as a miss; boxes are no longer paired by position (maintainer, 2026-12-05: deterministic checks, no guessing), the row and its single action are read, and `status-badge-before-the-selected-action` shows the fill fault is found.
Review declined: .hooks/ui_measure.py:549 a pressed Pin toggle on a row with a permanent tint gives a false divider finding :: no longer reported; the toggle does not mark the row, and a fill is not inferred from it (maintainer, 2026-12-05: deterministic checks, no guessing); see `pressed-toggle-in-a-row-with-a-permanent-tint`.
Review declined: .hooks/ui_measure.py:560 a rule hidden with `opacity:0` still counts as a divider :: no longer reported; a separator or row edge counts only when it is drawn (display, visibility, opacity and border width are read), as the maintainer asked (2026-12-05: deterministic checks, no guessing); see `hidden-rule-between-rows-with-zero-opacity` and `hidden-rule-between-rows-with-hidden-visibility`.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: The coordinator task named issue 859 and its fix; this builder does not push, open a PR or merge. The issue's second suggestion, to ask for a row-chosen capture beside the resting one, is rule text for a list change and is left to the owner of `requirements.md` and the review reference, which this task may not edit.

## Acceptance + steps

- [x] A chosen row whose fill is on the button only, beside a checkbox, gives `chosen-row`, at 390, 768 and 1280 px; a filled row that holds its checkbox does not → `tests/test_ui_chosen_row.py::test_a_chosen_row_is_filled_whole_and_no_divider_touches_the_fill`
- [x] A divider line of the chosen row, of the row above or below it, or a rule between the rows, that touches the fill gives `chosen-row`, each edge tested alone, and also past a hidden row; clear dividers and rules, a painted divider across a gap and unchosen rows do not → `tests/test_ui_chosen_row.py::test_a_chosen_row_is_filled_whole_and_no_divider_touches_the_fill`
- [x] A row that the page marks with `aria-pressed`, `aria-selected` or `aria-current` on the row or on its single button or link is checked, also when the mark is on the row and the fill on its button, and when a status badge comes before the selected action; a mark set to false or empty, a mark on one of two buttons, a small pressed toggle, a pressed toggle in a row with a permanent tint, a rule hidden by `opacity` or `visibility`, a permanent row fill, a stripe, a one-row list, a selected parent whose nested links lie outside its header, or a selected grid row is not → `tests/test_ui_chosen_row.py::test_a_chosen_row_is_filled_whole_and_no_divider_touches_the_fill`
- [x] A hovered row with a fill on its button only gives no `chosen-row` finding, because the page does not mark it → `tests/test_ui_chosen_row.py::test_a_hovered_row_is_not_a_chosen_row`
- [x] A code Fail of `chosen-row` fails the Alignment line → `tests/test_look_proof_kinds.py::test_a_measure_finding_fails_its_judged_rule_in_code`

## Baseline + execution

Result: Passed
Evidence: Review round 3, on the round 2 code: all 6 new or changed cases failed for the stated reasons (a mark on one of two buttons counted 1, expected 0; a status badge before the action counted 0, expected 1; a pressed toggle in a tinted row counted 1, expected 0; a rule with `opacity:0` and one with `visibility:hidden` counted 1, expected 0; the hovered row counted 1, expected 0); the 25 other cases passed. Round 0, before the first edit, 9 of the 18 new cases failed for the stated reason (`[0, 0, 0]` against `[1, 1, 1]` for the capture cases, and a count of 0 against 1 for the hovered button-only case, rerun with the page's hover rule made to win over the inline style); the 9 near misses passed. Review round 1, on the committed code: 12 of the 30 reworked cases failed for the stated reasons (a selected row with a painted button, a pin before the selected action, a white row on a grey panel, a hidden row before the next divider, an empty `aria-current`, a permanent fill with a narrow toggle, a clear rule, a selected parent with nested links, a selected grid row, a stripe, a one-row list, and a hover over the checkbox); the divider edge cases now test each edge alone and passed on the old code, so they guard it and are not a fix.
Execution: One builder, test first, one commit, after the commit of issue 858 on the same branch.

## Risks + recovery

A list whose page-marked item is a navigation link with a fill on the link only, beside a control that the fill misses, or with a divider that touches the fill, now gets a finding. A hovered row, a list of one row, a striped list and a row marked through one of two buttons are not checked. Recovery: revert the commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: After the round 3 rewrite, `tests/test_ui_chosen_row.py` passed all 31 cases (30 capture cases at 390, 768 and 1280 px, 1 hover case); `chosen-row` is in `LAYOUT_RULES` of the saved-page test, so the three saved public pages show it absent. Final run on the final code, in batches under the 1800 s limit (`uv run --frozen pytest -q -p no:cacheprovider`): all 43 test files that name `ui_measure`, `ux.md`, `browser.md`, `look_facts` or `ui_capture`, or read the skill links, passed: 276, 257, 316 and 197 tests. `tests/test_capture_freshness.py` passed, so `ui_rows.py` is counted as a taking file. Static gates (`all_static.py`: format, lint, complexity, annotations, types, dead code, duplicates, declarations, actionlint, zizmor, shellcheck, shipped-format, vulnerabilities): 16 passed. `hot-paths` on `ui_measure.py`, `ui_rows.py` and `capture_fresh.py`: 0 findings. Performance semgrep (1.187.0) on the same three files: 0 findings. `check --base origin/develop --plan-stage Complete --quick`: passed. Not run: the full test suite, the security gate, the Writing Great Skills Reader and the `agent_checks.py --judge` cases.
E2E: N/A — the tests drive the real measure script in a real browser session on pages with the failing layouts, and no other user journey changes.
Real service: N/A — no service is called.
Retro: Escaped bug: the gate that should have caught it is the tests gate and the `look` review: no measured check compared a chosen row's fill with the row's controls and neighbouring dividers, and the reviewer reads a still picture. Fix: one block in the page script compares the state fill of the row with the controls and divider lines of the row, for a row that the page marks as chosen.

Delivery target: Merge
Delivery: Pending — required remote proof.
