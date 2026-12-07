# Near-edge text after lead icons of unequal width

Status: Complete

## Outcome + scope

`browser measure` judges the first text of a box by its lead when the text follows a lead icon, a wrapped icon or a painted tile with no text, at any depth inside the box. A dialog header after a 44 px avatar tile and a bordered card list after a 20 px phone icon no longer give a near-edge text pair at 390 and 768 px (#933). The lead of a full-width box lines up with box edges, not with text inside padded boxes. Non-goals: other measure rules; a separate rule that never pairs a sticky header with a card.
Journeys: N/A — no product user journey; this is an agent tool command.

## Sources + coverage

Sources: hard-eng issue #933, read in full; the task owner's review round 1 on `f1f642949`, read in full; the task owner's real-page run report on `f1f642949`, read in full; the task owner's real-page round 2 report on `be40084b2` with its header width and trace logs, read in full.
Reviewer: second reader (a separate agent), 2026-12-07, given only the three sources and this plan: no private names; it found 4 unlinked requests, 3 narrowed rows, 5 partial proofs and 2 claims a source contradicts. Fixed: the `[322, 335]` guard, the test file search, the narrowed like-with-like rule with its proof, the deferral claim, the sticky header and bordered card in the test page, and the proof that a padded card's lead still meets inner text. Declined: empty grid cell, border-only and shadow-only lead cases, because they take the same code path as the empty slot and the painted tile; a three-line case, because the four-line case fails the first-line check by more. Round 2, the same reader given source 4 and this plan: no private names; it found 4 gaps, 2 narrowed lines, 3 partial proofs and 1 claim to correct. Fixed: a near miss 3 px short of the area inside the border, a scrolling dialog case, the search terms for other full-width tests, and the wording of the full-width and padded-card proof lines. Declined: a second border width for each shape at one screen width, because each border width is covered at both screen widths; acceptance lines for the gate runs and for the dead width check, because the gates are reported under Verification and the dead check has no behaviour; lead against lead across a header and a card, because #933 asks that those blocks are not paired (stated limit below).
Deliverables: None

- #933 false pair after leads of unequal width: In scope — Text after a lead icon or a painted tile is judged by its lead, so the header and card texts at 390 and 768 give no pair
- #933 near miss, plain labels: In scope — Two plain left-aligned labels 7 px apart in one list are still found
- #933 rerun every near-edge test file: In scope — Every test file that runs the measure script passes
- Real-page run, a header lead tile paired with text inside a select or bordered buttons: In scope — The lead of a full-width box lines up with box edges, not with text inside padded boxes
- Real-page round 2, a header that fills the area inside a bordered dialog is not full width: In scope — A box that fills the area inside its container's border is full width
- Real-page round 2, other full-width tests with the same border fault: In scope — Every rule that reads full width judges it inside the container's border
- Real-page run, a 6 px text offset after a mail icon beside checkbox rows whose leads line up at one x is no longer found: Proposal — accepted as the rule working, because the leads line up; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- Real-page run, like with like for every lead: Proposal — only a full-width box's lead moves to the box edges; a padded card's lead still pairs with text inside boxes, because the wider form gave a false `[[16, 29]]` for like icon cards (see Risks); yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #933 unrelated blocks never paired: Proposal — deferred; this change judges text by its lead and adds no rule for unrelated blocks; a full-width header's lead still pairs with the box edges below it, as in the `[tile-7px-off-the-box-edge]` near miss; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Repository context

Owners: `.hooks/ui_alignment.py` (`labelStart`, the text value of a box in the near-edge pairs, and the loop that puts each value in the box or text group); `.hooks/ui_shape.py` (`fullBleed`, the one full-width test).
Same cause: `labelStart` looked only two levels up from the text and only at `svg`, `img`, `picture`, `canvas` and `role=img` kids. An icon in a wrapper three levels away and a painted tile were missed, so both sides were judged by their text start. The fix is in `labelStart`, the one owner of this value.
Single source: The lead bounds reuse `AL.lead_max` (96 px) from the leading-align rule and the memoized `firstTextOf`; nothing is copied.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Acceptance + steps

- [x] Text after a lead icon or a painted tile is judged by its lead, so the header and card texts at 390 and 768 give no pair → `tests/test_ui_alignment_pairs_browser.py::test_text_after_lead_icons_of_unequal_width_in_a_header_and_a_card_is_not_paired` `[390]` (a sticky header after a 44 px tile and a bordered card list after a wrapped 20 px icon) gave `[[88, 95]]` and `[768]` gave `[[232, 239]]` before the fix, the same edges as the report; both give no pair after. Near miss `tests/test_ui_alignment_pairs_browser.py::test_like_cards_are_judged_by_their_leads[leads-7px-apart]`: two like cards in one list, one after a wrapped icon and one after a painted tile, leads 7 px apart: no pair before the fix, `[[33, 40]]` after. Bound `[wide-image-is-no-lead]`: text after a 120 px image, 7 px off a plain card's text, gives `[[165, 172]]`; it failed with the first fix, which left icons unbounded, and passes with the bound. Review round 1 cases of the same test, each failed on `f1f642949` and passes after: `[leads-centred-beside-four-lines]` (a 20 px icon and a 44 px tile centred beside four text lines miss the first line; gave no pair, now `[[33, 40]]`), `[wrapped-icon-in-a-tall-stretched-row]` (a stretched wrapper over 96 px high around a 20 px icon; gave no pair, now `[[33, 40]]`) and `[empty-slot-is-no-lead]` (an empty unpainted 20 px slot before the text; gave no pair, now `[[64, 71]]` against a plain card's text). Like-card cases with icons 12 px inside the box: `[icon-cards-at-one-box-edge]` and `[icon-card-beside-plain-card]` give no finding, and `[plain-text-7px-off-the-icon]` gives `[[29, 36]]`; each failed with a first, wider form of the box-edge fix (a false `[16, 29]`) and passes after.
- [x] The lead of a full-width box lines up with box edges, not with text inside padded boxes → `tests/test_ui_alignment_pairs_browser.py::test_a_lead_tile_lines_up_with_box_edges_not_with_text_inside_boxes`: `[select-and-buttons-390]`, `[select-and-buttons-768]`, `[question-and-buttons-390]` and `[question-and-buttons-768]` gave `[[39, 52]]` or `[[183, 196]]` on `dffb08794`, the same pairs as the real-page run, and give no finding after; near miss `[tile-7px-off-the-box-edge]` gave `[[46, 52]]` before and gives `[[39, 46]]` after. `tests/test_ui_alignment_pairs_browser.py::test_a_label_after_an_icon_is_judged_from_its_icon` is unchanged and still gives `[[36, 44]]` for its bar that is not full width. A padded card's lead still meets inner text: in `[plain-text-7px-off-the-icon]` the partner is the text inside a padded bordered card, and the pair is `[[29, 36]]`.
- [x] A full-width box's lead pairs with box edges; a padded card's lead still pairs with text inside boxes → `tests/test_ui_alignment_pairs_browser.py::test_like_cards_are_judged_by_their_leads[icon-cards-at-one-box-edge]` and `[icon-card-beside-plain-card]` give no finding; with every lead moved to the box edges they gave a false `[[16, 29]]`.
- [x] A box that fills the area inside its container's border is full width → `tests/test_ui_alignment_pairs_browser.py::test_a_lead_tile_lines_up_with_box_edges_not_with_text_inside_boxes` `[select-and-buttons-390-1px-border]`, `[select-and-buttons-768-2px-border]`, `[question-and-buttons-390-2px-border]` and `[question-and-buttons-768-1px-border]` gave `[[39, 52]]` or `[[183, 196]]` on `be40084b2`, the pairs of the real-page round 2, and give no finding after; near miss `[tile-7px-off-the-box-edge-1px-border]` gave `[[46, 52]]` before and gives `[[39, 46]]` after. `[scrolling-dialog-390-1px-border]` (the dialog scrolls 1569 px of content in 760 px) gave `[[39, 52]]` before and no finding after.
- [x] Every rule that reads full width judges it inside the container's border → `fullBleed` in `.hooks/ui_shape.py` is the only full-width test in the measure (a search of `.hooks/ui_*.py` for `fullBleed`, `spans(`, `edge_min`, `full`, `wide`, `.right >=`, `b.left <=` and `clientWidth`, and of all `.hooks/*.py` for `bleed` and `covers`; the `covers` check in `.hooks/ui_measure.py` asks whether a shape lies behind an element, not full width). Its two readers: the near-edge rule, proved above, and the stacked-card band check, proved by `tests/test_ui_alignment_pairs_browser.py::test_a_band_across_a_bordered_card_is_not_stacked_with_the_card_below_it`: `[1px-border]` and `[2px-border]` reported the band and the padded card below it as a stack on `be40084b2` and give none after; near misses `[band-24px-short]` and `[band-3px-short]` (1 px border, the band 3 px short of the area inside it) are still `[("Inner card", "Band")]`.
- [x] Two plain left-aligned labels 7 px apart in one list are still found → `tests/test_ui_alignment_pairs_browser.py::test_two_plain_labels_7px_apart_in_one_list_are_still_found` gives `[[16, 23]]` before and after the fix.
- [x] Every test file that runs the measure script passes (found by a search of `tests/*.py` for `measure_pages` or `"measure"`; the search for `ui_alignment` found `tests/test_capture_freshness.py` and `tests/test_ui_alignment_browser.py`, both in the list) → `tests/test_browser.py`, `tests/test_browser_documents.py`, `tests/test_browser_hover.py`, `tests/test_capture_freshness.py`, `tests/test_capture_notes.py`, `tests/test_look_proof_kinds.py`, `tests/test_look_reach_browser.py`, `tests/test_tool_environment.py`, `tests/test_ui_alignment_browser.py`, `tests/test_ui_alignment_pairs_browser.py`, `tests/test_ui_audit_guards.py`, `tests/test_ui_chosen_row.py`, `tests/test_ui_drift.py`, `tests/test_ui_measure_repairs_browser.py`, `tests/test_ui_motion_browser.py`, `tests/test_ui_row_buttons_browser.py`, `tests/test_ui_shape_browser.py`, `tests/test_ui_spacing_browser.py`, `tests/test_ui_sprawl_browser.py` and `tests/test_ui_variants.py`, including `tests/test_ui_row_buttons_browser.py::test_a_label_at_the_select_edge_above_text_led_rows_is_no_finding` (the guard against the earlier false `[322, 335]` finding) and `tests/test_ui_alignment_pairs_browser.py::test_a_label_after_an_icon_is_judged_from_its_icon`.

## Baseline + execution

Result: Passed
Evidence: Base `04746196d` on develop.
Execution: One builder in its own checkout from develop; the test commit comes first, then the fix.

## Risks + recovery

A lead is bounded: it is an icon or an in-flow kid with no text, measured by its first icon or painted part; that part ends before the text, overlaps the text block and is at most 96 px wide and high. So a badge with text, a placed icon, an empty slot or a wide image column does not move the card's value. A thin painted stripe up to 96 px high beside the text block does count as a lead; not checked on a real page.
Review round 1: four points, all fixed. The overlap now uses the text block, not only its first line. A wrapper is measured by its icon or painted part, not its stretched box. A lead must show an icon, an image, a fill, a border or a shadow. The width check that `drawn` already covers is gone.
Real-page round: the run on `f1f642949` found two new false pairs, a full-width header's lead tile against text inside a select or bordered buttons whose boxes start at the tile. A full-width box's lead now joins the box edges. A first, wider form moved every box's lead there; it gave a false `[16, 29]` for like icon cards at one box edge, so only a full-width box moves. A padded card's lead stays with inner text, as before. This narrows the task owner's rule "a lead edge lines up against box edges (and other lead edges), not against text inside a box" to full-width boxes; the wider rule's false pair is the proof.
Real-page round 2: the run on `be40084b2` still gave `[39, 52]` and `[183, 196]` on both dialogs. The dialogs have a 1 px border, and the header fills the area inside it, but `fullBleed` compared it with the dialog's outer edge, so the full-width step never ran. `fullBleed` now compares with the area inside the container's border, from the computed border widths. The same fix reaches the stacked-card band check, its only other reader. A scroll bar is not taken off: in the measure's browser a scrolling dialog's scroll bar takes no width, even when styled (offset width 360, client width 358, the 2 px of border only), so the computed border widths are enough.
Stated limit: a full-width header's lead and a card's lead are in different groups, so they are never compared; the header's lead is compared with box edges and plain text starts. A full-width row with an icon is no longer compared with field or box text; not checked on a real page.
Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; measure rules change only what they report.

## Verification

Result: Passed
Evidence: the tests in the 20 files of the test-file acceptance line passed (the search for `ui_shape` found only `tests/test_capture_freshness.py`, in the list); `ruff format`, `ruff check` and the Semgrep performance and python rules on the changed files passed; `check --base origin/develop --plan-stage Complete` passed 18 gates, with performance, tests and security left to CI. Not checked: the independent review (the task owner runs it), the real pages on the final commit (the task owner reruns them), and the measure's run time on a large page.
E2E: N/A — agent tool command with no user journey; the measure tests drive the real hook and a real browser.
Real service: N/A — no outside service.
AI calls: N/A — no AI call.
Retro: N/A — no repeat failure or lasting decision.

Delivery target: Merge
Delivery: Pending — required remote proof.
