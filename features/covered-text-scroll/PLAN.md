# Text under a bottom bar

Status: Complete

## Outcome + scope

Report text under a fixed or sticky bottom bar when scrolling cannot clear it. Use the same result for the comparison with the base capture.
Journeys: N/A — the change is to existing command results.

## Sources + coverage

Sources: [Issue #1345](https://github.com/sgaabdu4/hard-eng/issues/1345), read in full.
Reviewer: N/A — one short issue.
Deliverables: None

- Page measurement: In scope — Omit a bottom-bar cover that scrolling clears.
- Last band: In scope — Report a bottom-bar cover that scrolling cannot clear.
- Top bar: In scope — Report a fixed top bar covering the first text.
- Base comparison: In scope — Pass when extra rows move visible text beneath a bottom bar that scrolling clears.

## Repository context

Owners: [ui_view.py](../../.hooks/ui_view.py) records covers. [ui_regress.py](../../.hooks/ui_regress.py) compares view facts. [ui_proof.py](../../.hooks/ui_proof.py) checks whether saved findings already existed.
Same cause: #1184 added centre hits for comparison. #1188 reused them for covered text and required a painted layer. Both treated a hit in the current view as a cover without checking the available scroll. Searched the other hit tests in ui_fold.py and ui_drag_probe.py. They need the hit at the current position to decide whether a tap or drag can land.
Single source: ui_view.py owns cover detection. Searched ui_regress.py and ui_shape.py. Both use the view script's result.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous, within the issue implementation brief and its local branch and verification steps.

## Acceptance + steps

- [x] Regression: Omit a bottom-bar cover that scrolling clears. Use `tests/test_ui_view_browser.py::test_scrolling_can_clear_text_under_a_bottom_bar` and fix `.hooks/ui_view.py`.
- [x] Report a bottom-bar cover that scrolling cannot clear. Use `tests/test_ui_view_browser.py::test_bottom_bar_still_covers_text_in_the_last_band`.
- [x] Report a fixed top bar covering the first text. Use `tests/test_ui_view_browser.py::test_top_bar_still_covers_the_first_text`.
- [x] Regression: Pass when extra rows move visible text beneath a bottom bar that scrolling clears. Use `tests/test_ui_view_browser.py::test_rows_moved_under_a_scroll_clearable_bottom_bar_pass` and fix `.hooks/ui_view.py`.
- [x] Report a cover when an inner scroll box cannot move the text. Use `tests/test_ui_view_browser.py::test_inner_bottom_bar_still_covers_text_anchored_outside_the_scroll_box`.
- [x] Use the pane or body that can scroll the text. Use `tests/test_ui_view_browser.py::test_scrolling_can_clear_text_beneath_the_bar_in_other_layouts`.
- [x] Compare base and head only with matching cover rules. Use `tests/test_ui_regress.py::test_a_base_capture_with_an_older_cover_rule_is_refused` and `tests/test_ui_regress.py::test_an_old_cover_rule_cannot_excuse_a_new_covered_text_finding`.
- [x] Report a cover if a line stays beneath the bar. Use `tests/test_ui_view_browser.py::test_permanent_bottom_covers_in_other_layouts`.
- [x] Treat legacy covered-text findings as incompatible across screen evidence checks. Use `tests/test_ui_regress.py::test_a_legacy_cover_finding_does_not_excuse_matching_image_evidence`.
- [x] Allow text that scrolls exactly to the bar edge and preserve the view cover of a labelled control. Use `tests/test_ui_view_browser.py::test_scrolling_can_clear_the_text_exactly_to_the_bar_edge` and `tests/test_ui_view_browser.py::test_the_view_still_reports_a_covered_button_with_a_text_label`.
- [x] Match the approved mock's capture set by name and digest. A renamed copy can use an unambiguous digest across one capture set, even when widths share an image. Use `tests/test_ui_regress.py::test_only_the_approved_mock_set_matches_the_plan_image`.
- [x] Check flex gaps, boxless text and generated inline markers. Use `tests/test_ui_view_browser.py::test_scrolling_can_clear_text_beneath_the_bar_in_other_layouts`, `tests/test_ui_view_browser.py::test_rendered_text_in_a_boxless_wrapper_stays_covered` and `tests/test_ui_view_browser.py::test_the_bar_can_clear_an_inline_marker_without_clearing_empty_padding`.
- [x] Check protruding bar surfaces and covered editable controls. Use `tests/test_ui_view_browser.py::test_scrolling_can_clear_text_past_the_bar_surface` and `tests/test_ui_view_browser.py::test_a_covered_control_still_counts_for_comparison`.
- [x] Check clips inside text boxes and sticky travel past translated or boxless siblings. Use `tests/test_ui_view_browser.py::test_the_bar_can_clear_the_visible_lines_of_clipped_text`, `tests/test_ui_view_browser.py::test_a_translated_sibling_does_not_increase_sticky_bar_travel` and `tests/test_ui_view_browser.py::test_scrolling_can_clear_text_beneath_the_bar_in_other_layouts`.
- [x] Count generated text and connected bar paint when they have measurable bounds. Use `tests/test_ui_view_browser.py::test_generated_content_can_keep_text_covered`.
- [x] Report raised paint behind other bar elements and ignore paint hidden by clipping or opacity. Use `tests/test_ui_view_browser.py::test_raised_bar_paint_keeps_a_cover_when_it_crosses_the_text_column` and `tests/test_ui_view_browser.py::test_generated_content_without_visible_extension_does_not_keep_a_cover`.
- [x] Detect click-through paint that meets the footer and use the visible bounds of scrollable text. Use `tests/test_ui_view_browser.py::test_raised_bar_paint_keeps_a_cover_when_it_crosses_the_text_column`, `tests/test_ui_view_browser.py::test_scrolling_can_clear_a_painted_strip_that_meets_the_footer` and `tests/test_ui_view_browser.py::test_the_bar_can_clear_the_visible_lines_of_clipped_text`.
- [x] Check clipping wrappers, text in its own scroll box and clipped paint. Use `tests/test_ui_view_browser.py::test_the_bar_can_clear_text_inside_a_clipping_wrapper`, `tests/test_ui_view_browser.py::test_text_can_scroll_inside_its_own_box` and `tests/test_ui_view_browser.py::test_generated_content_without_visible_extension_does_not_keep_a_cover`.
- [x] Respect footer order, root overflow, delegated clicks and independently positioned paint. Use `tests/test_ui_view_browser.py::test_scrolling_can_clear_text_beneath_the_bar_in_other_layouts`, `tests/test_ui_view_browser.py::test_generated_content_can_keep_text_covered` and `tests/test_ui_view_browser.py::test_static_wrapper_does_not_clip_paint_positioned_against_the_bar`.
- [x] Use the visible paint and line rectangles, and calculate flex travel with the available content space. Use `tests/test_ui_view_browser.py::test_generated_content_without_visible_extension_does_not_keep_a_cover`, `tests/test_ui_view_browser.py::test_text_uses_only_the_lines_inside_horizontal_clipping` and `tests/test_ui_view_browser.py::test_sticky_bar_travel_uses_the_flex_content_box`.
- [x] Check the whole line when its own box scrolls, and preserve covers from standalone controls in semantic footers. Use `tests/test_ui_view_browser.py::test_a_scrollport_must_be_able_to_clear_the_whole_line` and `tests/test_ui_view_browser.py::test_a_transparent_positioning_wrapper_keeps_its_button_cover`.
- [x] Require enough visible room above the bar, keep the last line's full bounds for page scrolling, and distinguish a bar backdrop from a sole control. Use `tests/test_ui_view_browser.py::test_a_clipped_scrollport_needs_room_above_the_bar`, `tests/test_ui_view_browser.py::test_propagated_body_overflow_keeps_the_last_line_covered` and `tests/test_ui_view_browser.py::test_scrolling_can_clear_a_bar_with_a_backdrop_and_one_control`.
- [x] Preserve the backdrop bounds for raised and translucent footer paint. Use `tests/test_ui_view_browser.py::test_a_small_badge_does_not_turn_a_standalone_control_into_a_bar`, `tests/test_ui_view_browser.py::test_a_raised_tray_can_clear_text_beside_a_compact_footer` and `tests/test_ui_view_browser.py::test_the_same_translucent_fill_can_extend_a_bar_cover`.
- [x] Keep detached surfaces outside the footer exception and account for clips on the visible scrollport and paint. Use `tests/test_ui_view_browser.py::test_a_detached_toast_keeps_its_cover_next_to_a_footer`, `tests/test_ui_view_browser.py::test_a_scrollport_own_clip_limits_clearance` and `tests/test_ui_view_browser.py::test_half_clipped_raised_paint_can_keep_text_covered`.
- [x] Check the contained body's scroll box, relative flow offsets, explicit control labels and SVG paint. Use `tests/test_ui_view_browser.py::test_scrolling_can_clear_text_beneath_the_bar_in_other_layouts`, `tests/test_ui_view_browser.py::test_a_transparent_positioning_wrapper_keeps_its_button_cover` and `tests/test_ui_view_browser.py::test_raised_bar_paint_keeps_a_cover_when_it_crosses_the_text_column`.
- [x] Keep covers in inverted scrollports and use the clipped edge of a footer. Use `tests/test_ui_view_browser.py::test_an_inverted_scrollport_does_not_clear_a_cover_in_the_wrong_direction` and `tests/test_ui_view_browser.py::test_scrolling_can_clear_the_visible_edge_of_a_clipped_footer`.
- [x] Prefer a compatible base recapture and require a compatible mock for a text cover. Use `tests/test_ui_regress.py::test_a_compatible_base_recapture_takes_priority_over_the_named_base` and `tests/test_ui_view_browser.py::test_a_legacy_mock_cannot_excuse_a_text_cover_by_a_blurred_toolbar`.
- [x] Use the visible footer paint under ancestor clips and calculate sticky travel with collapsed margins and bounded flex gaps. Use `tests/test_ui_view_browser.py::test_a_host_can_clip_footer_paint` and `tests/test_ui_view_browser.py::test_sticky_bar_travel_uses_the_flex_content_box`.
- [x] Retain permanent covers from text anchored outside the moving pane, a sole control beneath a spinner and a blurred bar. Use `tests/test_ui_view_browser.py::test_permanent_bottom_covers_in_other_layouts` and `tests/test_ui_view_browser.py::test_a_small_badge_does_not_turn_a_standalone_control_into_a_bar`.
- [x] Calculate clearance against visible paint in the text's rendered columns. Use `tests/test_ui_view_browser.py::test_raised_bar_paint_keeps_a_cover_when_it_crosses_the_text_column` and `tests/test_ui_view_browser.py::test_generated_content_without_visible_extension_does_not_keep_a_cover`.
- [x] Check each line against the paint in its own column and allow clearance past a connected tray beside a compact footer. Use `tests/test_ui_view_browser.py::test_each_line_can_clear_the_paint_in_its_column` and `tests/test_ui_view_browser.py::test_a_raised_tray_can_clear_text_beside_a_compact_footer`.
- [x] Retain covers from detached paint, footer dividers and attached status notices, including when only the line's edge meets that paint. Keep a standalone control's cover under a transparent loading shield and account for generated flex items and raised paint. Use `tests/test_ui_view_browser.py::test_permanent_bottom_covers_in_other_layouts`.
- [x] Preserve covers from a visible tray, a detached toast inside a transparent footer, and text fragments anchored outside the scrolling pane. Use `tests/test_ui_view_browser.py::test_permanent_bottom_covers_in_other_layouts`.
- [x] Keep a permanent cover behind an invisible hit, and let visible text clear a toolbar divider even when the toolbar has one button. A fragment already above the paint can stay still. Use `tests/test_ui_view_browser.py::test_permanent_bottom_covers_in_other_layouts` and `tests/test_ui_view_browser.py::test_generated_content_without_visible_extension_does_not_keep_a_cover`.
- [x] Measure translucent fills and calculated paint translations. Text fixed to the scrolling pane's own containing block can move with the pane. Use `tests/test_ui_view_browser.py::test_permanent_bottom_covers_in_other_layouts` and the generated content cases.
- [x] Allow each line to clear at a reachable scroll offset. Respect the background paint box, inset shadows and grouped SVG rectangles. Use `tests/test_ui_view_browser.py::test_each_line_can_clear_the_paint_in_its_column`, `tests/test_ui_view_browser.py::test_permanent_bottom_covers_in_other_layouts` and `tests/test_ui_view_browser.py::test_raised_bar_paint_keeps_a_cover_when_it_crosses_the_text_column`.
- [x] Use layout coordinates and line height for a sticky bar's release point. Apply that release limit to paint that moves with the bar. Use `tests/test_ui_view_browser.py::test_sticky_bar_travel_uses_the_flex_content_box`, `tests/test_ui_view_browser.py::test_permanent_bottom_covers_in_other_layouts` and `tests/test_ui_view_browser.py::test_generated_content_without_visible_extension_does_not_keep_a_cover`.
- [x] Keep detached click-through paint and inert painted trays visible to the cover check. Count trailing text when measuring how far sticky bars can travel. Use `tests/test_ui_view_browser.py::test_permanent_bottom_covers_in_other_layouts`.
- [x] Count outer shadow paint and retain the original cover if transformed generated paint or anonymous flex items prevent a reliable estimate. Use `tests/test_ui_view_browser.py::test_permanent_bottom_covers_in_other_layouts`.
- [x] Keep status overlays and standalone controls reportable. Check the actual line against the paint and account for preceding text in sticky travel. Use `tests/test_ui_view_browser.py::test_permanent_bottom_covers_in_other_layouts`, `tests/test_ui_view_browser.py::test_generated_content_without_visible_extension_does_not_keep_a_cover` and `tests/test_ui_view_browser.py::test_sticky_bar_travel_uses_the_flex_content_box`.

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --plan-stage Draft --base origin/develop` passed. `uv run --locked pytest -q tests/test_ui_view_browser.py tests/test_ui_faults_browser.py tests/test_ui_regress.py` passed 110 tests on origin/develop.
Execution: One builder. Reproduce with the existing browser test runner before editing the shared view script. Review through challenge.

## Risks + recovery

The check examines covers hit in the measured view. One scroll box must move every measured text fragment above the connected paint in its column. A preceding in-flow box or measurable text line bounds sticky travel before release. The check recognises horizontal landmarks and unlabelled strips at least half as wide as the scroll box. Fixed bars with a local containing block keep the existing result. Vertical scroll snap, reverse flow along the scroll axis, scaled scroll boxes and active bottom-pinned text keep the cover because the remaining scroll distance alone cannot prove clearance. Generated text can require clearance of the whole element when the browser exposes no separate box for it. Paint uses rectangles for inset clips, positive axis-aligned scales and a single nonrepeating background image with measurable size and position. Other background images use the background paint box. Visible SVG artwork with strokes or nonrectangular shapes uses the SVG bounds. A blurred shadow must meet the midpoint before its approximate paint bounds can establish a cover.

Review declined: .hooks/ui_view.py:61 The edge check excludes an inset bottom bar :: The issue specifies a bar at the window edge. An inset overlay leaves a visible gap and is outside the edge rule.
Review declined: .hooks/ui_view.py:81 A full-width standalone checkout button keeps its cover :: The exception is for bars. A standalone control remains a control at any width.
Review declined: .hooks/ui_view.py:51 A separate notice could cover text at a different scroll offset :: The issue concerns a cover hit in the measured view. Finding separate overlays at a later scroll position would need a scan of additional scroll states.
Review declined: .hooks/look_skipped.py:40 .hooks/look_records.py:761 The generic look verdict omits the target update instructions :: The capture comparison refuses the incompatible evidence. The unchanged-pair and regression checks give the upgrade and recapture steps. This issue leaves the generic look summary in its existing format.
Review declined: .hooks/ui_regress.py:250 A replacement at the same approved capture stem can change its evidence :: The responsive mock contract on develop uses one approved image to name its capture set. This branch binds that choice to the approved image name and digest. Authenticating every width across replacement runs needs a separate change to how an approval records its capture set.
Review declined: .hooks/ui_view.py:130 Inline generated text in a tall block can keep a cover after the line clears :: Chromium does not expose the marker's line bounds. The check keeps the cover when the surrounding box is the only available bound for generated text.
Review declined: .hooks/ui_view.py:263 Click-through paint can hide text outside the footer hit box :: The original finding begins with a centre hit on the cover. This fix tests whether an existing bottom-bar cover can clear. Finding paint behind a successful hit on the text requires a separate paint rule.
Review declined: .hooks/ui_view.py:125 Sticky bars in grid areas need a different travel calculation :: The estimate uses block or column flex flow where it can locate the preceding box. A grid item can span tracks and align anywhere in its area. The check preserves the original finding when it cannot prove the bar's travel from the measured layout.

## ux_reference

N/A — the existing pages and controls stay the same.

## Verification

Result: Passed
Evidence: Four real-browser cases failed on the original code and passed with the fix. The top bar and last-band cases passed both times. The affected suite passed 2,495 tests across 86 files before the latest review fixes. The latest 145-case focused run passed, including line height, independent fixed paint and relative generated backdrops. See [the related finding-key fix](../structural-finding-rename/PLAN.md).
E2E: N/A — the existing real-browser command tests exercise the changed measurement and comparison contract.
Real service: N/A — the browser fixtures are served locally and no outside app service is called.
AI calls: N/A — the measurement and comparison are deterministic.
Retro: `tests/test_ui_view_browser.py` now checks transient and permanent covers, including independent scrolling boxes. `tests/test_ui_regress.py` catches mixed cover rules and head captures with a shared mock image. The test layout fixtures moved to `tests/view_pages.py` after the file-length check. The plan and format checks caught field and test formatting, including the required delivery target.

Delivery target: PR
Delivery: Pending — push and CI proof belong to the PR handoff.
