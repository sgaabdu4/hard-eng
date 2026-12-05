# The measure treats a button-styled link as a button

Status: Complete

## Outcome + scope

A filled or bordered `<a href>` that is not inside a sentence now keeps the 44 px tap floor on a desktop width, joins the button groups of `competing-buttons` and `duplicate-buttons`, and is compared with its sibling action buttons: the record lists how their height, font size and radius differ, as evidence for the reviewer. Non-goals: a plain text link (it keeps the 24 px desktop floor); role-only links; a link in a page bar; a native `<input type=submit>` beside a link; a gradient fill in `competing-buttons`; a code Fail of the Design system rule (that rule needs a quote of the project's design text, which code does not hold).

## Sources + coverage

Sources: issue 858, read in full
Reviewer: N/A — one small source, read in full by the builder; the independent review runs later through challenge.
Deliverables: None

- Desktop tap floor of a button-styled link: In scope — A filled link and a bordered link, both 28 px tall, fail `tap-size` at 1280 px; a plain text link of the same height and a 44 px filled link do not
- Button group rules for a button-styled link: In scope — A filled link beside a filled button gives `competing-buttons`, and two bordered links with one label give `duplicate-buttons`, at 390, 768 and 1280 px
- Sibling size check: In scope — The issue's action bar (28 px link, 12 px text, 8 px radius, beside 44 px, 14 px, 12 px buttons) is recorded with height, font size and radius as the differences

## Repository context

Owners: `.hooks/ui_measure.py` owns the page script: the tap-size loop, the `groups`, `linked` and `seats` maps, `boxed`, `textOnLine`, `grouped` (page bars, moved up, not copied), `cornersOf`, the `measured.siblings` record and `FINDING_RULES` (the judged rule that each finding fails). Finding names have no rule text in `.agents`, so `FINDING_RULES` is their one owner. The 44 px wording is in `.agents/skills/he-plan/references/ux.md` and `.agents/skills/e2e/references/browser.md`, and the reviewer prompt text in `.hooks/look_facts.py`.
Same cause: the page script told a button from a link by the tag name alone. The fix is one set, `buttonLinks`, built once in the tap-size loop. A link joins it when it is an `<a href>`, has a drawn border, a fill or a gradient, is not in a page bar, and is not in a sentence line (`textOnLine` ends a line at a `<br>`). The floor, `seats` (competing buttons) and `linked` (duplicate buttons and the sibling record) read it. `groups`, which the accent colour and shared edge rules read, keeps its old members, because the issue names only the floor, the two button group rules and the sibling comparison. `chip`, `inSentence`, `fields`, `inField` and `isFilled` are unchanged, so every other caller keeps its result.
Single source: one `buttonLinks` set; one `boxed` test; one `cornersOf` (moved up, not copied); one `grouped`; the new height limit is `LIMITS.button_height_px`. Finding names are listed only in `FINDING_RULES`; the sibling comparison is a record entry, not a finding, so it fails no judged rule.
Evidence, not a Fail: a sibling mismatch is a project design question. A Design system Fail must quote the project's design text or token (`ux.md`, Design system), and code does not read `DESIGN.md`, so the comparison goes to the record and the reviewer, who already receives each button's size, text size and radius as facts, can Fail it with a quote. Any `findings` entry in a record fails the measured rules in `measure_verdict`, so the comparison is not a finding.
Review declined: .hooks/ui_measure.py:322 a styled link beside an `<input type=submit>` skips the sibling record because the input is not in a group :: the issue names `<button>` siblings; a submit input is also left out of `competing-buttons` and `duplicate-buttons` today, and adding it would widen every native form row.
Review declined: .hooks/ui_measure.py:344 a gradient CTA link is not counted as filled by `competing-buttons` :: `isFilled` reads the fill colour for every native button too, so a gradient rule changes native buttons; the link gets the floor, the duplicate rule and the sibling record, which is what the issue asks.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: The coordinator task named issue 858 and its fix; this builder does not push, open a PR or merge.

## Acceptance + steps

- [x] A filled link and a bordered link, both 28 px tall, fail `tap-size` at 1280 px; a plain text link of the same height and a 44 px filled link do not; a link with a gradient fill fails it, and so does a styled link alone on its line after a `<br>`; a link with a transparent border, a styled link in a page bar and a styled link in a sentence line do not → `tests/test_ui_button_links.py::test_a_button_styled_link_keeps_the_button_tap_floor_on_a_desktop_width`
- [x] A filled link beside a filled button gives `competing-buttons`, and two bordered links with one label give `duplicate-buttons`, at 390, 768 and 1280 px; a filled link beside an outlined button, a plain link beside a filled button and two plain links with one label stay clean → `tests/test_ui_button_links.py::test_a_button_styled_link_joins_the_button_group_rules`
- [x] The issue's action bar (28 px link, 12 px text, 8 px radius, beside 44 px, 14 px, 12 px buttons) is recorded with height, font size and radius as the differences; a link that differs only in radius, only in font size or only in height by more than 4 px is recorded with that one difference, per corner for the radius; equal siblings and a height within 4 px are recorded with none; an icon-only link, an icon-font link, a plain text link and a group of native buttons are not compared → `tests/test_ui_button_links.py::test_a_button_styled_link_is_compared_with_its_sibling_buttons_in_the_record`
- [x] A styled link beside one native button does not start the accent colour rule, and a lone styled link under a left-aligned heading does not start the shared edge rule → `tests/test_ui_button_links.py::test_a_styled_link_does_not_join_the_accent_and_edge_rules`
- [x] A duplicate label and a reach text that hold an email are masked in the record, for links and for buttons → `tests/test_ui_label_masks.py::test_a_duplicate_label_that_holds_an_email_is_masked_in_the_record`
- [x] The reviewer prompt names the 24 px floor for a plain link only → `tests/test_look_facts.py::test_the_prompt_says_what_each_check_covered`

## Baseline + execution

Result: Passed
Evidence: Round 0, before the first edit, 7 of the 17 new cases failed for the stated reasons: both desktop tap cases counted 0 (expected 1), the filled-link competing case and the two-bordered-links duplicate case counted `[0, 0, 0]` (expected `[1, 1, 1]`), and the three sibling cases counted `[0, 0, 0]` (expected `[1, 1, 1]`). The 10 near misses passed. Review round 1, on the committed code: 18 of the 29 reworked cases failed for the stated reasons (a gradient link and a link after a `<br>` counted 0 tap findings; a transparent border link counted 1; every sibling case lacked the record entry; the email stayed in the duplicate label and in the reach text, for buttons too; a styled link started the accent and edge rules); the near misses passed.
Execution: One builder, test first, one commit for each part: the email mask (a fault already on the base branch, for native buttons), the narrowed 858 change, and the rule text.

## Risks + recovery

A bordered or filled link that is not in a sentence line or a page bar now needs 44 px on a desktop width, and a filled link beside a filled button now gives `competing-buttons`. A button with a default browser border counts as a styled button for the sibling record. A filled link in a page bar keeps the 24 px floor. Recovery: revert the commits.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: After the fixes, `tests/test_ui_button_links.py` passed all 28 cases and `tests/test_ui_label_masks.py` both. The three saved public pages give the same finding lists on `origin/develop` and here, once a filled logo link in a page bar keeps the 24 px floor (found by comparing them: the first version gave one more `tap-size` on the home page). Round 1 final run, in batches under the 1800 s limit (`uv run --frozen pytest -q -p no:cacheprovider`): all 46 test files that name `ui_measure`, `ux.md`, `browser.md`, `look_facts`, or use the capture helpers, plus `tests/test_skill_links.py`, passed (batch one 350, batch two 442, batch three 109 and 150, agent doc cases 57), and after the last edit to `.hooks/ui_rows.py` `tests/test_capture_freshness.py` and the three new files passed again (103 passed). Static gates (`all_static.py`: format, lint, complexity, annotations, types, dead code, duplicates, declarations, actionlint, zizmor, shellcheck, shipped-format, vulnerabilities): 16 passed. `hot-paths` on `.hooks/ui_measure.py`: 0 findings. Performance semgrep (1.187.0) on the four changed hook files: 0 findings. `check --base origin/develop --plan-stage Complete --quick`: passed. Not run: the full test suite, the security gate, the Writing Great Skills Reader and the `agent_checks.py --judge` cases.
E2E: N/A — the tests drive the real measure script in a real browser session on pages with the failing layouts, and no other user journey changes.
Real service: N/A — no service is called.
Retro: Escaped bug: the gate that should have caught it is the tests gate, `tests/test_ui_audit_guards.py` and `tests/test_ui_quality.py`: their button fixtures used `<button>` only, so a styled link was never in a group. Fix: the page script builds one `buttonLinks` set and the floor and two group rules read it; the new test file holds styled links beside buttons. Escaped bug on the base branch: an email in a duplicate button label, and in the text before a link, reached the record unmasked, because no test read the record text for a label with an email. Fix: both texts go through `hide`, and `tests/test_ui_label_masks.py` reads the record text.

Delivery target: Merge
Delivery: Pending — required remote proof.
