# The measure treats a button-styled link as a button

Status: Complete

## Outcome + scope

A filled or bordered `<a href>` that is not inside a sentence now keeps the 44 px tap floor on a desktop width, joins the button groups of `competing-buttons` and `duplicate-buttons`, and is compared with its sibling action buttons by the new `unequal-buttons` finding. Non-goals: a plain text link (it keeps the 24 px desktop floor); role-only links; a fix to the near-black fill gap of `isFilled`.

## Sources + coverage

Sources: issue 858, read in full
Reviewer: N/A — one small source, read in full by the builder; the independent review runs later through challenge.
Deliverables: None

- Desktop tap floor of a button-styled link: In scope — "A filled link and a bordered link, both 28 px tall, fail `tap-size` at 1280 px; a plain text link of the same height and a 44 px filled link do not".
- Button group rules for a button-styled link: In scope — "A filled link beside a filled button gives `competing-buttons`, and two bordered links with one label give `duplicate-buttons`, at 390, 768 and 1280 px".
- Sibling size check: In scope — "The issue's action bar (28 px link, 12 px text, 8 px radius, beside 44 px, 14 px, 12 px buttons) gives `unequal-buttons`".

## Repository context

Owners: `.hooks/ui_measure.py` owns the page script: the tap-size loop, the `groups` and `seats` maps, `chip` (a filled or bordered box), `cornersOf` and `FINDING_RULES` (the judged rule that each finding fails). Finding names have no rule text in `.agents`, so `FINDING_RULES` is their one owner.
Same cause: the page script told a button from a link by the tag name alone. The fix is one set, `buttonLinks`, built once in the tap-size loop from `chip` and the existing `inSentence`, and read by the floor and by the group filter. `chip` moved up, unchanged, so the wrapped-label rule keeps its meaning. No other copy of the tag test decides a button group.
Single source: one `buttonLinks` set; one `chip`; one `cornersOf` (moved up, not copied); the new height limit is `LIMITS.button_height_px`. The finding maps to the judged rule Design system in `FINDING_RULES`; nothing else lists finding names.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: The coordinator task named issue 858 and its fix; this builder does not push, open a PR or merge.

## Acceptance + steps

- [x] A filled link and a bordered link, both 28 px tall, fail `tap-size` at 1280 px; a plain text link of the same height and a 44 px filled link do not → `tests/test_ui_button_links.py::test_a_button_styled_link_keeps_the_button_tap_floor_on_a_desktop_width`
- [x] A filled link beside a filled button gives `competing-buttons`, and two bordered links with one label give `duplicate-buttons`, at 390, 768 and 1280 px; a filled link beside an outlined button, a plain link beside a filled button and two plain links with one label stay clean → `tests/test_ui_button_links.py::test_a_button_styled_link_joins_the_button_group_rules`
- [x] The issue's action bar (28 px link, 12 px text, 8 px radius, beside 44 px, 14 px, 12 px buttons) gives `unequal-buttons`; a link that differs only in radius, or only in font size, also gives it; equal siblings, a height within 4 px, an icon-only link and a plain text link do not → `tests/test_ui_button_links.py::test_sibling_action_buttons_share_a_size_font_and_radius`
- [x] A code Fail of `unequal-buttons` fails the Design system line → `tests/test_look_proof_kinds.py::test_a_measure_finding_fails_its_judged_rule_in_code`

## Baseline + execution

Result: Passed
Evidence: Before the edit, 7 of the 17 new cases failed for the stated reasons: both desktop tap cases counted 0 (expected 1), the filled-link competing case and the two-bordered-links duplicate case counted `[0, 0, 0]` (expected `[1, 1, 1]`), and the three sibling cases counted `[0, 0, 0]` (expected `[1, 1, 1]`). The 10 near misses passed.
Execution: One builder, test first, one commit.

## Risks + recovery

A page with a filled or bordered link beside buttons with other sizes now gets a finding it did not get before, and a bordered or filled link that is not in a sentence now needs 44 px on a desktop width. A button with a default browser border counts as a styled button for the sibling check. Recovery: revert the commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: After the fix, `tests/test_ui_button_links.py` passed all 17 cases. All 25 test files that name `ui_measure`, with the new file, passed: 626 passed, exit 0 (`uv run --frozen pytest -q -p no:cacheprovider`). The saved public pages, the variants, the quality and the missed-faults files showed no regression from the group change or the new finding.
E2E: N/A — the tests drive the real measure script in a real browser session on pages with the failing layouts, and no other user journey changes.
Real service: N/A — no service is called.
Retro: Escaped bug: the gate that should have caught it is the tests gate, `tests/test_ui_audit_guards.py` and `tests/test_ui_quality.py`: their button fixtures used `<button>` only, so a styled link was never in a group. Fix: the page script builds one `buttonLinks` set and every button rule reads it; the new test file holds styled links beside buttons.

Delivery target: Merge
Delivery: Pending — required remote proof.
