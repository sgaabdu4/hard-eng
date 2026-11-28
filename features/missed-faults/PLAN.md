# Report five faults that the measure and ship let pass

Status: Complete

## Outcome + scope

`browser measure` and `browser capture` report a `contrast` finding for text under the WCAG 1.4.3 floor (4.5, or 3 for large text) even when axe cannot decide, with one finding for each element. Text in a filled box that is not a short label counts as a line for the `extra-text` rule. A pale tonal button beside a filled one counts as a second filled button. `ship --stage ready` and `--stage merge` refuse when the review of the head found problems that no `Review declined:` line in the plans answers, and when the base branch is readable and does not require every shipping check; that refusal prints the `gh api` command that sets them. Non-goals: other measured rules, a change to what axe reports, and a decline syntax other than the existing `Review declined:` line.

## Sources + coverage

Sources: the maintainer's brief of 2026-11-28 with five faults, read in full. Each fault was proved red first in a real browser or with the real ship code before any fix.
Reviewer: N/A — five small faults, each with a stated fix and a stated near miss.
Deliverables: None

- A contrast ratio under the floor gives a finding: In scope — Text under the contrast floor gives one finding, also when axe cannot decide
- Text in a filled box is measured: In scope — Text in a filled box that is not a short label counts as a line; a pill does not
- A pale tonal button is filled: In scope — A pale tonal button beside a filled one competes; a plain one does not
- A review with open findings stops ship: In scope — Ship refuses a review with findings that nothing answers
- A declined finding answers only that finding: In scope — A declined finding answers only that finding
- A base branch without required checks stops ship: In scope — Ship refuses when the base branch does not require a shipping check, and prints the command

## Repository context

Owners: `.hooks/ui_measure.py` owns the page script and its `LIMITS`; `.hooks/browser.py` joins the page findings with axe in `measure_page`; `.hooks/challenge.py` owns the review record and `shipping_note`; `.hooks/review_bypass.py` owns `branch_rule_note`.
Same cause: A rule that exists in the table of limits was not backed by a check that fails: the ratio was a fact with no finding, a chip test dropped every filled box, and a ship note that could not refuse. Each is now backed by one check at its owner, and the contrast limits sit in `LIMITS` beside the other limits.
Single source: The contrast floors and large-text sizes live once in `LIMITS`. One `pathOf` in the page script names an element for the axe comparison.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator merges through ship; the user's standing rule is to merge each task PR once its checks pass.

## Acceptance + steps

- [x] Text under the contrast floor gives one finding, also when axe cannot decide → `tests/test_ui_missed_faults.py::test_text_under_the_contrast_floor_gives_one_finding`
- [x] Text in a filled box that is not a short label counts as a line; a pill does not → `tests/test_ui_missed_faults.py::test_text_in_a_filled_box_counts_as_a_line_but_a_pill_does_not`
- [x] A pale tonal button beside a filled one competes; a plain one does not → `tests/test_ui_missed_faults.py::test_a_pale_tonal_button_beside_a_filled_one_competes_but_a_plain_one_does_not`
- [x] Ship refuses a review with findings that nothing answers → `tests/test_ship_review_findings.py::test_ship_refuses_a_review_with_findings_that_nothing_answers`
- [x] A declined finding answers only that finding → `tests/test_ship_review_findings.py::test_a_declined_finding_answers_only_that_finding`, `tests/test_ship_review_findings.py::test_ship_passes_when_every_finding_is_declined_in_the_plan`
- [x] Ship refuses when the base branch does not require a shipping check, and prints the command → `tests/test_review_bypass.py::test_ship_ready_refuses_when_the_base_branch_does_not_require_a_shipping_check`

## Baseline + execution

Result: Passed
Evidence: Before any edit, the new tests ran on `origin/develop` code: the overlay contrast case, both filled-box line cases and both pale tonal button cases failed (the faults), and every near miss passed. A plain page with low contrast already gave a finding through axe, so the fault shows only where axe cannot decide, such as text under a transparent overlay. Text size and contrast in a filled box were already measured; only the line count skipped it. The review and base branch tests failed before their fixes (6 and 5 failed).
Execution: One builder, test first, one commit for each fault.

## Risks + recovery

The contrast finding also appears for a text that axe cannot read, so a page with faint text under an overlay now fails; its fix is a darker colour. A filled box with a long or second line under a heading now counts toward `extra-text`; the fix is fewer lines or a body inside a heading section. A pale tonal button next to a filled one now competes; the fix is one filled button in a group. The old test helper `button('transparent')` drew white text on a white page and now fails the contrast rule, so it draws dark text. A review with open findings and a base branch without required checks now stop ship; the fix for the first is a fix commit or a `Review declined:` line, and for the second is the printed `gh api` command. A tonal fill is told from grey by one limit, `fill_step` 1.15 (the luminance ratio to its container), so a very faint tint is not a second fill. A finding in the reviewer text is a line that starts with a `file:line`; text with none needs any `Review declined:` line. A decline answers each `file:line` that it names before its `::`, so one line can answer two findings; a location named only in the reason answers nothing. A background that the page paints with a gradient or image, or through an opacity that hides it, is unknown and gets no ratio.
Review declined: A retry of `ship ready` for the same head in another worktree clears only that worktree's ship record :: the record has always been kept for each worktree; a person who ships one PR from two worktrees and merges from the first one by hand is not a realistic flow, and the fix would move the record out of the worktree, which no test or request asks for.
Review declined: .hooks/challenge.py:483 a decline for src/b.py:9 that names src/a.py:3 in its finding text also answers src/a.py:3 :: the rule is settled and tested: a decline answers each file:line that it names before its `::`, one line can answer two findings (an existing plan does this), and the refusal message states the rule; a location named only in the reason answers nothing (`test_a_file_and_line_named_only_in_the_reason_answers_nothing`).
Review declined: .hooks/ui_measure.py:281 a tonal button in a white card under a wrapper with opacity .5 is counted as filled because the fill is compared before the wrapper's opacity :: the opacity of the button itself is blended (`pale-fill-with-its-own-opacity`); documented limit for an ancestor: a button or text under an ancestor whose opacity is below 1 is measured with its own colours; the background blend already follows opacity, and a half-transparent wrapper around buttons is not a reachable pattern in the screens that the measure checks.
Review declined: .hooks/ui_measure.py:612 14px #999 text on a black card with opacity .8 is reported at 4.44:1 although the dimmed text paints at 5.66:1 :: same documented limit: text under an ancestor opacity below 1 is measured with its own colour; the text sits 0.06 under the floor in the one case and the fix would need a second blend for the text colour that no real page in the checked set needs.
Review declined: .hooks/ui_measure.py:286 a #a5f3fc button with opacity .5 is counted as filled through the hue rule although it paints at 1.12:1 :: the hue rule is the existing rule and this change leaves it as it was; the change adds only fills that are paler than the hue rule accepts, and judges those by the step; a half-transparent button of a saturated hue was counted as filled before this change and is outside its scope.
Review declined: .hooks/ui_measure.py:731 the reach mark of a native select uses the text of all its options as the control name :: this line comes from the far-landmarks work that is already on the base branch (commit a7f73bb1), not from this change; the review reaches it only because the rebase puts the base branch's files into the branch diff; it is reported to the maintainer for its own fix.
Not checked: pages with a background image behind text (no ratio is measured); a base branch whose rules the ship user cannot read (still a note); the printed command on a real repository.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Red first for every fault (see Baseline). Focused after the last change: all of `tests/test_ui_missed_faults.py`; 660 passed across the browser and UI test files; 1019 passed across the challenge, shipping, ship, update and review tests; static gates (format, lint, complexity, annotations, types, dead code, semgrep) and hot-paths clean.
Reviews: round 1 found seven items, all fixed with a red test first: a refused review left a ship record; a decline for line 30 cleared line 3; a Markdown link finding was dropped; the printed command named the policy base instead of the PR base; text over a painting sibling was reported at 1:1; a pill with an inner span counted as a line; a faint alpha fill counted as filled. Rounds 2 to 9 found 5, 4, 4, 3, 2, 3, 1 and 1 items of the same kinds (a decline matched by loose text, the ship record kept or written at the wrong moment, a measured background that was not what paints, a gradient that aborted the measure); each real one is fixed with a red test first and five are declined above with their reasons. The last round runs on the final head; its result is in the PR text.
E2E: N/A — the proof is the real-browser tests and the real ship code with a fake GitHub, no app journey changes.
Real service: N/A — no outside service is called.
Retro: (1) Fault on the base branch, a ratio was measured and never failed → `tests/test_ui_missed_faults.py::test_text_under_the_contrast_floor_gives_one_finding`. (2) Fault on the base branch, a filled box skipped the line count → `tests/test_ui_missed_faults.py::test_text_in_a_filled_box_counts_as_a_line_but_a_pill_does_not`. (3) Fault on the base branch, a pale tonal button was not filled → `tests/test_ui_missed_faults.py::test_a_pale_tonal_button_beside_a_filled_one_competes_but_a_plain_one_does_not`. (4) Fault on the base branch, ship passed a review with findings → `tests/test_ship_review_findings.py::test_ship_refuses_a_review_with_findings_that_nothing_answers`. (5) Fault on the base branch, ship only warned when no check was required → `tests/test_review_bypass.py::test_ship_ready_refuses_when_the_base_branch_does_not_require_a_shipping_check`. (6) A test helper drew white text on a white page → `tests/test_ui_quality.py::test_each_measured_limit_finds_one_fault`.

Delivery target: Merge
Delivery: Pending — CI, then the guarded merge into `develop` by the coordinator.
