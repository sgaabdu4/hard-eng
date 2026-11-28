# Give a wrong judgement Fail a way out

Status: Complete

## Outcome + scope

Two kinds of `[judgement]` Fail blocked a project's screen change, although the project's written design contradicted each one and the measured findings were 0 at every width. (1) A `Design system` Fail item must now cite its source: it quotes, in double quotes, the exact `DESIGN.md` words it breaks, or the token or component it names (8 characters or more, found in the design text after folding case, spaces, `*` and backticks). An item of a judgement kind with no such quote is refused like other malformed answers, so the reviewer drops it or cites. A verified quote is taken out of the line before the number rule and the claim rule run, so an honest quote that holds `8px` or `centred` stands. An item of a measured kind needs no quote, because code decides it. (2) "Far from its text" is decided by code. The page measure records, for each named control, the horizontal gap to the nearest text before it on the same line and the width of the block that holds both (`reach`). A new item kind `far` is decided from it: far means a row wider than `wide_row_px` (768, the middle capture width) and a gap over `far_gap_share` (half) of the row. A `[judgement]` item that claims a control is far from its text is refused and must be written as `[far]`; code disproves the claim in a narrow strip and keeps it in a wide row. The prompt, the `ux.md` Alignment and Design system lines say both rules. Non-goals: new check rows, changed existing limits, a cite rule for any other rule.

## Sources + coverage

Sources: N/A — the maintainer's agent brief of 2026-11-28 with two sample items; each rule was proved red first.

## Repository context

Owners: `.hooks/look_answer.py` (`cite_problem`, `without_cites`, `rule_refusal`, `CLAIM_NOTES`), `.hooks/look_facts.py` (`reach_facts`, `TRIGGER`, `FACTS`), `.hooks/ui_measure.py` (`LIMITS`, `ITEM_KINDS`, the measure script), `.hooks/look.py` (`PROMPT`, `DESIGN_ADDENDUM`), `.agents/skills/he-plan/references/ux.md`.
Same cause: the Design system and Alignment Fails were two cases of one fault: a rule line that a project's own written design contradicts, with words the reviewer applied with no measure and no citation. Other `[judgement]` rules with the same shape: Mistake-proof, Least effort, Observe, Undo, Spacing, Messages, and the judgement part of No clutter and Hierarchy. They stay judgement: each rests on meaning (what a person misses, what a message says, which things form a group) that no measure of the page shows, and no report said a written project line contradicts them. Messages names the tone in `PRODUCT.md`, so it is the first candidate for the same cite rule if a false Fail appears; it stays out of this change. The Alignment rows that code can measure were already measured (`align`, `shared-edge`); `far` was the one left.
Single source: `LIMITS` holds the two new numbers; `ux.md` quotes them and a test ties the text to the table; `wide_row_px` equals `WIDTHS[1]` of the capture widths. `look_answer.judge` takes the design text, so the not-applicable rule and the cite rule share one owner. The measure script has one `CONTROLS` selector for the control list that three loops used.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous. The coordinator merges through ship. Hard Eng design calls are the maintainer's agent's (AGENTS.md); no check row and no existing limit changes.

## Acceptance + steps

- [x] A `Design system` Fail item with no quote or token is refused, in the sample wording and in loose wordings; with no design text nothing changes → `tests/test_look_cite.py::test_a_design_system_fail_with_no_source_is_refused`.
- [x] An item that quotes a real DESIGN.md line, or names a real token or component, still fails the screen → `tests/test_look_cite.py::test_a_fail_that_quotes_a_design_line_or_names_a_token_still_fails_the_screen`.
- [x] A quote that the design text lacks, a short quote, and words with no double quotes are no source → `tests/test_look_cite.py::test_a_quote_the_design_text_lacks_is_no_source`.
- [x] A verified quote may hold a size or a claim word beside a key; the same words outside a quote are still refused → `tests/test_look_cite.py::test_a_verified_quote_may_hold_a_size_and_a_claim_word_beside_a_key`.
- [x] Only a Design system item of a judgement kind needs a source → `tests/test_look_cite.py::test_only_a_design_system_item_of_a_judgement_kind_needs_a_source`.
- [x] A quote is removed on the Design system line only, so a quoted phrase never hides a claim about a keyed element on another rule → `tests/test_look_cite.py::test_a_quote_on_another_rule_never_hides_a_claim_about_a_keyed_element`.
- [x] An item with a measured tag needs a source unless code gives a Pass or a Fail for it in both directions (`[size]`, `[tap]`, `[far]` and `[align]` with no claim need none; `[radius]`, `[gap]`, `[weight]` and a `centred` claim do, because a true claim stays with the reviewer) → `tests/test_look_cite.py::test_an_item_tagged_with_a_measured_kind_needs_a_source_unless_code_decides_it`.
- [x] The file heading that `look` adds to the design text is no source → `tests/test_look_cite.py::test_the_file_heading_that_look_adds_is_no_cite`.
- [x] An old record with an uncited Design system Fail still reads → `tests/test_look_cite.py::test_an_old_record_with_an_uncited_design_fail_still_reads`.
- [x] The page measure records the gap and the row of a control and its text, in a 340 px strip, a 1200 px flex row, a table row whose text is a link, a grid row in a `display: contents` wrapper and a sentence; a first control has none → `tests/test_look_reach_browser.py::test_the_measure_records_the_gap_and_row_of_a_control_and_its_text`.
- [x] Far means a row over 768 px and a gap over half of it, at the edge too → `tests/test_look_reach.py::test_a_control_is_far_from_its_text_only_in_a_wide_row_and_past_half_of_it`.
- [x] The wide-row limit is the middle capture width, and `ux.md` states both numbers → `tests/test_look_reach.py::test_the_wide_row_limit_is_the_middle_capture_width` and `tests/test_ui_text_rows.py::test_ux_text_states_the_measured_limits`.
- [x] A far claim is disproved in a narrow strip and stands in a wide row → `tests/test_look_reach.py::test_a_far_claim_is_disproved_in_a_narrow_strip_and_stands_in_a_wide_row`.
- [x] The sample judgement item is refused and names the `[far]` form → `tests/test_look_reach.py::test_a_far_claim_written_as_a_judgement_is_refused_with_the_form_to_write`.
- [x] A note that is no distance claim stays a judgement → `tests/test_look_reach.py::test_a_note_that_is_no_distance_claim_stays_a_judgement`.
- [x] An old record with no reach facts leaves the claim to the reviewer → `tests/test_look_reach.py::test_an_unnamed_control_or_an_old_record_leaves_the_claim_to_the_reviewer`.

## Baseline + execution

Result: Passed
Evidence: 2026-11-28, the branch rebased on develop 7d3c8830 (PR 753 merged); `tests/test_ui_corner_facts.py` passed there before any edit. Before each fix its new test failed: the sample item stood with no quote; the quote holding `8px` was refused by the number rule; `reach_facts` and the `reach` record did not exist; after review, three cite tests failed on the old code (checked by reversing the patch) and the browser test raised a `KeyError` for a row whose text is a link.
Execution: One builder, this session.

## Risks + recovery

A project's `Design system` Fail now needs a quote of 8 or more characters that the design text holds exactly (after folding case, spaces, `*` and backticks); a quote that holds `;` is cut by the item parser and counts as no source, so the reviewer quotes a shorter part. A name of fewer than 8 characters is quoted with the words next to it. The reviewer may quote a common word of 8 or more characters that the design text holds; the quote then passes, and the dispute route still judges the claim. A code-confirmed `far` on a control that `DESIGN.md` places at the end of a wide row is a Fail that code decides, so the dispute command refuses it (`— code:`); the project changes the layout or the row. The pairing takes the nearest text before the control on the same line, with the nearest shared block, and the text of a link counts as text, so a row title that is a link is found, and a neighbouring action link can stand between the control and its title; a control whose text sits after it, or an icon control with no name, has no fact and stays with the reviewer. A record made before this change has no `reach` rows, and the capture notes join the image key, so `look` runs again once for a screen that was reviewed before. The measure script adds one pass over the text and the controls of the page. Undo: revert the PR's commits.

## ux_reference

N/A — check messages and reviewer rules only; no visible UI.

## Verification

Result: Passed
Evidence: The focused look, measure, dispute and skill link tests pass, with the six new cite tests, the six new far tests and the browser test that runs the real measure script. Static gates pass: format, lint, complexity, annotations, types, dead-code, Semgrep. The challenge of the last code commit, `375da7b6`, is clean; the commits after it change only this plan, and `ship ready` reviews the head. The Complete gate ran once on this head against `origin/develop`; its result is in the PR text.
Review: three fresh reviews found eight items. Fixed: a verified quote hid a claim on another rule (the quote is now removed on the Design system line only); a heading that `look` adds counted as a source; a measured tag exempted an item from the source rule (now only when code gives a Pass or a Fail in both directions); a row title that is a link was not found; a `display: contents` wrapper gave a zero row width; the baseline line cited a revision that predates the new tests.
Review declined: An action link beside the control counts as its text, so a `[far]` claim passes when `Edit` stands between `Unit 6` and `Pay rent` :: the rule is the nearest text before the control on its line, as the plan says; the two other readings lose a case that is as common (a row title that is a link is then never found, and a control then has no text to measure from); code only passes a claim here, and a reader sees `Pay rent` next to `Edit`, so a pass is a fair reading of "next to their text"; the Fail the project may still hold is a reviewer one, which the dispute command handles.
Retro: (1) a rule that exempts items by tag and a quote strip that ran on every rule were found only by review; each exemption now rests on what code decides in both directions, and the strip runs on one rule → `tests/test_look_cite.py::test_an_item_tagged_with_a_measured_kind_needs_a_source_unless_code_decides_it` and `tests/test_look_cite.py::test_a_quote_on_another_rule_never_hides_a_claim_about_a_keyed_element`.
E2E: N/A — no user journey changes; the browser test drives a real browser through `browser measure`.
Real service: N/A — the change calls no outside service.
Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to develop.
