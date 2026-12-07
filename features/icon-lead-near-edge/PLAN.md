# Near-edge text after lead icons of unequal width

Status: Complete

## Outcome + scope

`browser measure` judges the first text of a box by its lead when the text follows a lead icon, a wrapped icon or a painted tile with no text, at any depth inside the box. A dialog header after a 44 px avatar tile and a bordered card list after a 20 px phone icon no longer give a near-edge text pair at 390 and 768 px (#933). Non-goals: other measure rules; a separate rule that never pairs a sticky header with a card.
Journeys: N/A — no product user journey; this is an agent tool command.

## Sources + coverage

Sources: hard-eng issue #933, read in full.
Reviewer: N/A — the task owner runs the review after the build.
Deliverables: None

- #933 false pair after leads of unequal width: In scope — Text after a lead icon or a painted tile is judged by its lead, so the header and card texts at 390 and 768 give no pair
- #933 near miss, plain labels: In scope — Two plain left-aligned labels 7 px apart in one list are still found
- #933 rerun every near-edge test file: In scope — Every test file that runs the measure script passes
- #933 unrelated blocks never paired: Proposal — no block rule in this change; leads now decide, and two leads 7 px apart across a header and a card are still a real near miss; a block rule follows only if a real page shows a false pair with leads under 16 px apart; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Repository context

Owners: `.hooks/ui_alignment.py` (`labelStart`, the text value of a box in the near-edge pairs).
Same cause: `labelStart` looked only two levels up from the text and only at `svg`, `img`, `picture`, `canvas` and `role=img` kids. An icon in a wrapper three levels away and a painted tile were missed, so both sides were judged by their text start. The fix is in `labelStart`, the one owner of this value.
Single source: The lead bounds reuse `AL.lead_max` (96 px) from the leading-align rule and the memoized `firstTextOf`; nothing is copied.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Acceptance + steps

- [x] Text after a lead icon or a painted tile is judged by its lead, so the header and card texts at 390 and 768 give no pair → `tests/test_ui_alignment_pairs_browser.py::test_text_after_a_lead_icon_is_judged_by_its_lead` `[icons-of-unequal-width-390]` gave `[[88, 95]]` and `[icons-of-unequal-width-768]` gave `[[232, 239]]` before the fix, the same edges as the report; both give no pair after. Near miss `[leads-7px-apart]`: the card icon 7 px right of the header tile gave no pair before the fix and gives `[[39, 46]]` after.
- [x] Two plain left-aligned labels 7 px apart in one list are still found → `tests/test_ui_alignment_pairs_browser.py::test_two_plain_labels_7px_apart_in_one_list_are_still_found` gives `[[16, 23]]` before and after the fix.
- [x] Every test file that runs the measure script passes → the 20 files listed under Verification, including `tests/test_ui_row_buttons_browser.py::test_a_label_at_the_select_edge_above_text_led_rows_is_no_finding` and `tests/test_ui_alignment_pairs_browser.py::test_a_label_after_an_icon_is_judged_from_its_icon`.

## Baseline + execution

Result: Passed
Evidence: Base `04746196d` on develop.
Execution: One builder in its own checkout from develop; the test commit comes first, then the fix.

## Risks + recovery

A lead is bounded: it ends before the text, overlaps the first text line, has a size above zero, and is an icon or an in-flow kid with no text and at most 96 px wide and high. So an accent stripe beside a whole card, a badge with text or a wide image column does not move the card's value.
Stated limit: the real shape passes by 2 px (leads at 39 and 57, limit 16). A header and a card whose leads are under 16 px apart are still paired; that is the near-edge contract.
Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; measure rules change only what they report.

## Verification

Result: Passed
Evidence: 602 tests in the 20 files that run the measure script or name `ui_alignment` passed (4 workers, 494 s); `ruff format`, `ruff check` and the Semgrep performance and python rules on the changed files passed; the Complete check runs on the final commit; independent review not run yet, the task owner runs it; the real page was not measured again (its scratch clone is gone), not checked.
E2E: N/A — agent tool command with no user journey; the measure tests drive the real hook and a real browser.
Real service: N/A — no outside service.
AI calls: N/A — no AI call.
Retro: N/A — no repeat failure or lasting decision.

Delivery target: Merge
Delivery: Pending — required remote proof.
