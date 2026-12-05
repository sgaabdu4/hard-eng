# The measure treats a button-styled link as a button

Status: Complete

## Outcome + scope

A filled or bordered `<a href>` that is not inside a sentence now keeps the 44 px tap floor on a desktop width, joins the button groups of `competing-buttons` and `duplicate-buttons`, and is compared with its sibling buttons by the new `unequal-buttons` finding. A link joins the group rules only in a group that also holds a `<button>` or `role=button` control. Non-goals: a group of links only, such as tag pills or tiles; a plain text link (it keeps the 24 px desktop floor); role-only links; a link in a header or navigation page bar (it keeps the 24 px floor); a native `<input type=submit>` beside a link; a gradient fill in `competing-buttons`.

## Sources + coverage

Sources: issue 858, read in full
Reviewer: N/A — one small source, read in full by the builder; the independent review runs later through challenge.
Deliverables: None

- Desktop tap floor of a button-styled link: In scope — A filled link and a bordered link, both 28 px tall, fail `tap-size` at 1280 px; a plain text link of the same height and a 44 px filled link do not
- Button group rules for a button-styled link: In scope — A filled link beside a filled button gives `competing-buttons`, and two bordered links with one label beside a button give `duplicate-buttons`, at 390, 768 and 1280 px
- Sibling size check: In scope — The issue's action bar (28 px link, 12 px text, 8 px radius, beside 44 px, 14 px, 12 px buttons) gives `unequal-buttons`

## Repository context

Owners: `.hooks/ui_measure.py` owns the page script: the tap-size loop, the `groups`, `linked` and `seats` maps, `boxed`, `textOnLine`, `inNavBar` (a header or navigation page bar, with `BARS` and `pageBar` moved up, not copied), `cornersOf` and `FINDING_RULES` (the judged rule that each finding fails). Finding names have no rule text in `.agents`, so `FINDING_RULES` is their one owner. The wording is in `.agents/skills/he-plan/references/ux.md` (the 44 px floor, and the Button group row of Standard patterns, which holds the rule that `unequal-buttons` measures) and `.agents/skills/e2e/references/browser.md`.
Same cause: the page script told a button from a link by the tag name alone. The fix is one set, `buttonLinks`, built once in the tap-size loop. A link joins it when it is an `<a href>`, has a drawn border, a fill or a gradient, is not in a header or navigation page bar, and is not in a sentence line (`textOnLine` ends a line at a `<br>` and at each block element, by computed `display`). `unequal-buttons` reads a control's label from its drawn text only (`labelText`: not clipped, not 1 px or less, not `aria-hidden`), so a control with no drawn text counts as icon-only. The floor, `seats` (competing buttons) and `linked` (duplicate buttons and `unequal-buttons`) read it; `seats` and `linked` drop a group that holds no native button, so a group of pill links or tiles gets none of these findings. `groups`, which the accent colour and shared edge rules read, keeps its old members, because the issue names only the floor, the two button group rules and the sibling comparison. `chip`, `inSentence`, `fields`, `inField` and `isFilled` are unchanged, so every other caller keeps its result.
Single source: one `buttonLinks` set; one `boxed` test; one `cornersOf` (moved up, not copied); one `inNavBar`; the new height limit is `LIMITS.button_height_px`. Finding names are listed only in `FINDING_RULES`. `unequal-buttons` fails Hierarchy in code, as `competing-buttons` does, because both measure the Button group row of Standard patterns in `ux.md`; the row now says "Its buttons share one height, radius and text size; icon-only excepted." (the sentence is short so that the table keeps its column width and the formatter leaves the other rows alone). So the Fail rests on that row, not on project text; `ux.md` already says that a row the measure checks cannot differ.
Review declined: .hooks/ui_measure.py:322 a styled link beside an `<input type=submit>` skips `unequal-buttons` because the input is not in a group :: the issue names `<button>` siblings; a submit input is also left out of `competing-buttons` and `duplicate-buttons` today, and adding it would widen every native form row.
Review declined: .hooks/ui_measure.py:344 a gradient CTA link is not counted as filled by `competing-buttons` :: `isFilled` reads the fill colour for every native button too, so a gradient rule changes native buttons; the link gets the floor, the duplicate rule and `unequal-buttons`, which is what the issue asks.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: The coordinator task named issue 858 and its fix; this builder does not push, open a PR or merge.

## Acceptance + steps

- [x] A filled link and a bordered link, both 28 px tall, fail `tap-size` at 1280 px; a plain text link of the same height and a 44 px filled link do not; a link with a gradient fill fails it, and so does a styled link alone on its line after a `<br>` or before a block element; a styled link before an inline span on its line does not; a link with a transparent border, a styled link in a header page bar and a styled link in a sentence line do not; a styled link in a toolbar or in a sticky footer is held to 44 px → `tests/test_ui_button_links.py::test_a_button_styled_link_keeps_the_button_tap_floor_on_a_desktop_width`
- [x] A filled link beside a filled button gives `competing-buttons`, and two bordered links with one label beside a button give `duplicate-buttons`, at 390, 768 and 1280 px, also in a sticky footer; a filled link beside an outlined button, a plain link beside a filled button, two plain links with one label, and a group of pill links with no button (competing fills, a repeated label, unequal sizes) stay clean → `tests/test_ui_button_links.py::test_a_button_styled_link_joins_the_button_group_rules`
- [x] The issue's action bar (28 px link, 12 px text, 8 px radius, beside 44 px, 14 px, 12 px buttons) gives `unequal-buttons`, with height, font size and radius as the differences; a link that differs only in radius (per corner), only in font size or only in height by more than 4 px also gives it; equal siblings and a height within 4 px do not; an icon-only link, an icon-font link, a round link whose only label is visually hidden (clipped or `aria-hidden`), a plain text link, a group of native buttons and a group of pill links do not → `tests/test_ui_button_links.py::test_the_buttons_of_one_group_share_a_height_radius_and_text_size`
- [x] The finding of the issue's action bar names height, font size and radius → `tests/test_ui_button_links.py::test_the_finding_names_what_differs_in_the_issue_action_bar`
- [x] A code Fail of `unequal-buttons` fails the Hierarchy line → `tests/test_look_proof_kinds.py::test_a_measure_finding_fails_its_judged_rule_in_code`
- [x] A styled link beside one native button does not start the accent colour rule, and a lone styled link under a left-aligned heading does not start the shared edge rule → `tests/test_ui_button_links.py::test_a_styled_link_does_not_join_the_accent_and_edge_rules`
- [x] A duplicate label and a reach text that hold an email are masked in the record, for links and for buttons → `tests/test_ui_label_masks.py::test_a_duplicate_label_that_holds_an_email_is_masked_in_the_record`

## Baseline + execution

Result: Passed
Evidence: Review round 3, on the round 2 code: 3 of the 5 new cases failed for the stated reasons (a filled link before an Office hours block counted 0 tap findings, expected 1; a round link with a clipped label and one with an `aria-hidden` label counted 1 `unequal-buttons` finding, expected 0); the inline span and visible label near misses passed. Round 0, before the first edit, 7 of the 17 new cases failed for the stated reasons: both desktop tap cases counted 0 (expected 1), the filled-link competing case and the two-bordered-links duplicate case counted `[0, 0, 0]` (expected `[1, 1, 1]`), and the three sibling cases counted `[0, 0, 0]` (expected `[1, 1, 1]`). The 10 near misses passed. Review round 2, on the round 1 code: 9 of 26 changed or new cases failed for the stated reasons (the issue's action bar and four one-difference cases counted 0 `unequal-buttons` findings, expected 1; the pill group counted a `competing-buttons` and a `duplicate-buttons` finding, expected none; the judged-rule case had no `unequal-buttons` entry); the near misses passed. Review round 1, on the committed code: 18 of the 29 reworked cases failed for the stated reasons (a gradient link and a link after a `<br>` counted 0 tap findings; a transparent border link counted 1; every sibling case lacked the record entry; the email stayed in the duplicate label and in the reach text, for buttons too; a styled link started the accent and edge rules); the near misses passed.
Execution: One builder, test first. The narrowed 858 change, the email mask (a fault already on the base branch, for native buttons) and the rule text are one commit; the 859 rework is the commit before it.

## Risks + recovery

A bordered or filled link that is not in a sentence line or a page bar now needs 44 px on a desktop width, and a filled link beside a filled button now gives `competing-buttons`. A button with a default browser border counts as a styled button for `unequal-buttons`, and a page whose group holds a link of another size beside a button now gets that finding. A filled link in a header or navigation page bar keeps the 24 px floor; the saved public pages gave the same finding lists on `origin/develop` and here, which is why: the first version took a filled logo link in a header for a button. Recovery: revert the commits.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: After the round 2 change, `tests/test_ui_button_links.py` passed all 35 cases and `tests/test_ui_label_masks.py` both. The three saved public pages give the same finding lists, counted by rule and width, on `origin/develop` and on the final script, so `unequal-buttons` adds no finding on them and none needs a ruling. Final run on the final code, in batches under the 1800 s limit (`uv run --frozen pytest -q -p no:cacheprovider`): all 45 test files that name `ui_measure`, `ux.md`, `browser.md` or `look_facts`, use the capture helpers, or read the skill links passed: 351, 450, 108 and 185 tests. One case of the email test failed once, because its page held two links and no button, which no longer join the duplicate rule; the page now holds a button, and the file passed alone (2 passed). Static gates (`all_static.py`: format, lint, complexity, annotations, types, dead code, duplicates, declarations, actionlint, zizmor, shellcheck, shipped-format, vulnerabilities): 16 passed. `hot-paths` on `.hooks/ui_measure.py`: 0 findings. Performance semgrep (1.187.0) on the same file: 0 findings. `check --base origin/develop --plan-stage Complete --quick`: passed. Not run: the full test suite, the security gate, the Writing Great Skills Reader and the `agent_checks.py --judge` cases.
E2E: N/A — the tests drive the real measure script in a real browser session on pages with the failing layouts, and no other user journey changes.
Real service: N/A — no service is called.
Retro: Escaped bug: the gate that should have caught it is the tests gate, `tests/test_ui_audit_guards.py` and `tests/test_ui_quality.py`: their button fixtures used `<button>` only, so a styled link was never in a group. Fix: the page script builds one `buttonLinks` set and the floor and two group rules read it; the new test file holds styled links beside buttons. Escaped bug on the base branch: an email in a duplicate button label, and in the text before a link, reached the record unmasked, because no test read the record text for a label with an email. Fix: both texts go through `hide`, and `tests/test_ui_label_masks.py` reads the record text.

Delivery target: Merge
Delivery: Pending — required remote proof.
