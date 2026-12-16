# Keep structural findings across label renames

Status: Complete

## Outcome + scope

Compare nested cards, touching blocks and long-line findings at the same DOM position when a label changes. Keep the existing comparison for findings without a recorded position.
Journeys: N/A — the change affects page proof results.

## Sources + coverage

Sources: [Issue #1347](https://github.com/sgaabdu4/hard-eng/issues/1347), read in full.
Reviewer: N/A — one short issue.
Deliverables: None

- Label rename: In scope — Keep a finding on the same element after a label rename.
- New element: In scope — Report a finding on a new element.
- Identity: In scope — Report a new finding when two elements swap labels.

## Repository context

Owners: [ui_faults.py](../../.hooks/ui_faults.py) emits structural findings. [ui_shape.py](../../.hooks/ui_shape.py) supplies the DOM path. [ui_proof.py](../../.hooks/ui_proof.py) compares findings through [ui_regress.py](../../.hooks/ui_regress.py).
Same cause: #1184 and #1188 added view facts and page faults. The old-finding comparison keyed the finding by its display label. View facts omit containers such as the card that emits the finding. Searched the look, regression and unchanged-capture callers. They share the finding comparison.
Single source: The existing path helper supplies positions. The shared comparison owns finding identity and consumption.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous. Add #1347 to the local #1345 branch in its own commits.

## Acceptance + steps

- [x] Regression: Keep a finding on the same element after a label rename. Use `tests/test_ui_faults_browser.py::test_a_label_rename_keeps_a_structural_finding_old` and fix `.hooks/ui_faults.py`, `.hooks/ui_regress.py` and `.hooks/ui_proof.py`.
- [x] Report a finding on a new element. Use `tests/test_ui_faults_browser.py::test_a_new_nested_card_with_the_same_label_is_new`.
- [x] Report a new finding when two elements swap labels. Use `tests/test_ui_faults_browser.py::test_swapping_labels_does_not_hide_a_new_structural_finding`.
- [x] Keep a finding old when the label changes an anchor ID at the same DOM position. Use `tests/test_ui_faults_browser.py::test_a_rename_that_changes_the_heading_anchor_keeps_the_old_finding`.
- [x] Report a new touching neighbour on the same lower block. Use `tests/test_ui_faults_browser.py::test_a_new_touching_neighbour_counts_as_a_new_finding`.
- [x] Keep a finding new when only another route has a matching position and an identical loaded image, in both the picture shortcut and the unchanged-pair check. Use `tests/test_ui_regress.py::test_an_identical_image_cannot_carry_findings_between_routes`.
- [x] Keep findings from different tabs new when manual interaction records contain only the same click verb. Use `tests/test_ui_faults_browser.py::test_manual_interactions_do_not_match_findings_between_tabs`.
- [x] Keep positional findings from different replay start routes separate even when the landing route and action are identical. Preserve other findings' comparison by landing route and action. Use `tests/test_browser_capture_states.py::test_positional_findings_keep_the_replay_route_after_the_page_strips_its_filter`.
- [x] Give matching replay capture steps when manual screen evidence cannot prove a structural finding. Use `tests/test_ui_regress.py::test_manual_structural_findings_get_matching_state_capture_steps`.
- [x] Treat both spellings of a server's root URL as the same replay route. Use `tests/test_browser_capture_states.py::test_replay_root_url_spellings_keep_the_same_positional_finding`.
- [x] Require matching state evidence after a hover or focus or when a capture omits its replay URL. Use `tests/test_ui_faults_browser.py::test_manual_interactions_do_not_match_findings_between_tabs` and `tests/test_browser_capture_states.py::test_withheld_start_route_cannot_prove_a_positional_finding`.
- [x] Prefer a positional capture that measured the required state. Preserve the base choice for other findings. Use `tests/test_ui_regress.py::test_a_positional_finding_uses_its_own_base_capture` and `tests/test_ui_regress.py::test_the_base_capture_of_the_required_state_takes_priority`.
- [x] Keep positional findings new after manual input navigates to a new document without matching replay. Use `tests/test_ui_faults_browser.py::test_a_manual_navigation_needs_replay_for_positional_proof`.
- [x] Keep the safe starting route of manual opens and retain matching replay evidence for delivery. Use `tests/test_ui_faults_browser.py::test_a_manual_navigation_needs_replay_for_positional_proof` and `tests/test_ui_regress.py::test_the_kept_captures_pick_the_same_base_capture_as_ready`.
- [x] Keep manual tab navigation, reloads, viewport resizes, media changes and history navigation from sharing positional findings. Require known opening history and retain safe replay routes for `--again`. Use `tests/test_ui_faults_browser.py::test_a_manual_navigation_needs_replay_for_positional_proof`, `tests/test_ui_faults_browser.py::test_an_adjusted_page_cannot_prove_a_direct_open_state` and `tests/test_browser_capture_states.py::test_batch_replay_proves_only_fresh_openings`.
- [x] Keep positional evidence separate from logged input. Record manual eval and drag steps, allow a direct deep link to prove its opening state and preserve the measured height in recovery guidance. Use `tests/test_ui_faults_browser.py::test_manual_interactions_do_not_match_findings_between_tabs`, `tests/test_ui_faults_browser.py::test_a_deep_link_can_prove_an_existing_structural_finding` and `tests/test_ui_drag_probe.py::test_a_real_mouse_drag_is_judged_frame_by_frame`.
- [x] Regression: Keep a state finding at the same position after a rename. Use `tests/test_ui_loading_browser.py::test_an_existing_state_finding_keeps_its_position_after_a_rename` and fix `.hooks/ui_load_frames.py`.
- [x] Track hover and open steps with supported options on either side of the session flag. Keep signed tokens in paths, fragments and nested redirects out of browser evidence. Use `tests/test_browser_hover.py::test_a_plain_flag_beside_the_step_is_read_past`, `tests/test_browser_capture_states.py::test_a_signed_path_is_removed_from_browser_evidence` and `tests/test_browser_capture_states.py::test_redacted_landing_route_cannot_prove_a_positional_finding`.
- [x] Keep nested URL credentials out of replay, including destinations encoded in a path segment. Distinguish the preliminary opens in a fresh plain batch from a direct opening and from prior session use. Use `tests/test_browser_capture_states.py::test_a_url_with_a_password_or_a_secret_keeps_its_steps_but_no_url` and `tests/test_browser_capture_states.py::test_batch_replay_proves_only_fresh_openings`.
- [x] Keep signed hash paths out of positional evidence. Withhold positional proof after media overrides or custom init scripts. Recover a direct manual capture with a direct base measurement at the same size. Use `tests/test_browser_capture_states.py::test_a_signed_path_is_removed_from_browser_evidence`, `tests/test_ui_faults_browser.py::test_an_adjusted_page_cannot_prove_a_direct_open_state`, `tests/test_browser_init_scripts.py::test_the_environment_init_script_marks_a_manual_open` and `tests/test_ui_regress.py::test_positional_manual_recovery_uses_a_direct_measurement`.
- [x] Require opening history for captures with empty replay steps. Record request and device overrides before opening. Preserve empty query markers in safe nested URLs. Use `tests/test_browser_capture_states.py::test_batch_replay_proves_only_fresh_openings`, `tests/test_browser_capture_states.py::test_setup_overrides_before_open_withhold_positional_proof` and `tests/test_browser_capture_states.py::test_a_safe_nested_redirect_keeps_its_empty_query`.
- [x] Redact credentials and webhook destinations embedded in preview routes. Parse options after the open verb and record header, proxy and user-agent overrides without retaining their values. Use `tests/test_browser_capture_states.py::test_a_url_with_a_password_or_a_secret_keeps_its_steps_but_no_url`, `tests/test_browser_capture_states.py::test_a_webhook_is_removed_from_a_preview_path`, `tests/test_browser_capture_states.py::test_an_open_option_does_not_replace_its_route` and `tests/test_browser_capture_states.py::test_open_with_options_records_an_override_without_the_value`.
- [x] Require positive evidence for replay openings and specify fresh sessions for baseline measurements and captures. Use `tests/test_browser_capture_states.py::test_batch_replay_proves_only_fresh_openings` and `tests/test_ui_regress.py::test_positional_manual_recovery_uses_a_direct_measurement`.
- [x] Keep literal webhook credentials out of browser evidence, note custom browser flags, and give recapture guidance when two opening methods differ. Use `tests/test_browser_capture_states.py::test_a_webhook_is_removed_from_a_preview_path`, `tests/test_browser_capture_states.py::test_open_with_options_records_an_override_without_the_value` and `tests/test_ui_regress.py::test_an_unchanged_pair_with_different_openings_gets_recovery_steps`.
- [x] Recognise scheme-relative webhook destinations and environment launch overrides. Use `tests/test_browser_capture_states.py::test_a_webhook_is_removed_from_a_preview_path` and `tests/test_browser_capture_states.py::test_launch_arguments_from_the_environment_mark_the_opening`.
- [x] Compare saved starting routes in older replay records and require known opening evidence for the current capture. Mark a manual opening with custom browser configuration. Use `tests/test_ui_regress.py::test_legacy_replay_does_not_prove_a_different_opening` and `tests/test_browser_capture_states.py::test_open_with_options_records_an_override_without_the_value`.
- [x] Remove email addresses from nested preview destinations. Use `tests/test_browser_capture_states.py::test_an_encoded_destination_does_not_keep_an_email`.
- [x] Redact credentials in decoded callback fragments. Keep old batch replay separate from direct measurements and mark browser profile overrides. Use `tests/test_browser_capture_states.py::test_a_signed_path_is_removed_from_browser_evidence`, `tests/test_browser_capture_states.py::test_open_with_options_records_an_override_without_the_value` and `tests/test_ui_regress.py::test_legacy_replay_does_not_prove_a_different_opening`.
- [x] Treat an existing session without recorded setup as unknown and redact form-encoded credential values. Use `tests/test_browser_capture_states.py::test_open_in_an_unknown_existing_session_cannot_prove_the_route`, `tests/test_browser_capture_states.py::test_a_signed_path_is_removed_from_browser_evidence` and `tests/test_ui_faults_browser.py::test_a_deep_link_can_prove_an_existing_structural_finding`.
- [x] Compare positional findings within their measured state routes. Remove email addresses from nested relative URLs. Use `tests/test_ui_faults_browser.py::test_a_state_finding_on_a_different_route_stays_new` and `tests/test_browser_capture_states.py::test_an_encoded_destination_does_not_keep_an_email`.
- [x] Capture the structural finding and route in one browser evaluation, prefer the matching route when selecting a base state and require replay after a manual wait. Exclude multiply encoded email addresses from saved query values. Use `tests/test_ui_faults_browser.py::test_a_structural_finding_keeps_the_route_at_measurement`, `tests/test_ui_faults_browser.py::test_a_manual_wait_requires_replay_for_positional_proof`, `tests/test_ui_regress.py::test_the_base_capture_of_the_required_state_takes_priority` and `tests/test_browser_capture_states.py::test_a_double_encoded_query_email_is_left_out_of_capture_evidence`.
- [x] Check webhook URLs before dropping the hostname, require a recapture for legacy manual evidence with unknown opening history and keep replay waits in replay steps. Use `tests/test_browser_capture_states.py::test_a_webhook_open_does_not_save_its_path`, `tests/test_browser_capture_states.py::test_old_manual_measurement_cannot_prove_a_positional_finding` and `tests/test_browser_capture_states.py::test_batch_replay_wait_does_not_change_position_history`.
- [x] Keep signed tokens with filename prefixes out of capture evidence. Use `tests/test_browser_capture_states.py::test_a_signed_path_is_removed_from_browser_evidence`.
- [x] Redact signed path segments before an embedded webhook and omit an unknown manual opening while retaining navigation evidence. Use `tests/test_browser_capture_states.py::test_a_signed_path_is_removed_from_browser_evidence` and `tests/test_ui_faults_browser.py::test_a_manual_navigation_needs_replay_for_positional_proof`.
- [x] Check full fragments for URL credentials before parsing form fields. Withhold direct-open proof for browser attachments. Use `tests/test_browser_capture_states.py::test_padded_password_in_preview_fragment_is_not_saved` and `tests/test_browser_capture_states.py::test_open_attached_browser_cannot_prove_a_direct_open`.
- [x] Exercise the capture retry with the process result returned by a browser close. Use `tests/test_browser_capture_retry.py::test_one_no_reply_error_retries_the_capture_once_with_one_line`, `tests/test_browser_capture_retry.py::test_a_no_reply_error_on_a_wait_only_state_is_retried` and `tests/test_browser_capture_retry.py::test_a_second_no_reply_error_exits_one`.

## Baseline + execution

Result: Passed
Evidence: At the starting revision, the Complete check against origin/develop passed. The two affected baseline suites passed 104 tests. The branch-order check needs the planned repro in the test file before it can validate Ready on this branch.
Execution: One builder. Reproduce with the existing real-browser tests. Measure DOM-path cost in the browser and review through challenge.

## Risks + recovery

A DOM path identifies a position in the tree. A touching pair uses both block positions. A record replaced in the same DOM slot with identical markup can occupy the same position. ID values can change with headings and can contain private data, so the recorded paths use tags and sibling positions. Position-backed findings keep their state even when the loaded page reports the same finding. Rules that record no path continue to match by label. After a manual interaction, a click verb alone cannot establish that a structural finding was already present. Use a states-file capture with matching steps and an unredacted starting and landing route. The record marks a redacted landing route so replay cannot use it to prove position. The route check recognises signed tokens and the repository's existing credential patterns. If the base uses an older Hard Eng that cannot record comparable opening and position evidence, update the base and capture both revisions again.

Review declined: .hooks/ui_regress.py:72 .hooks/ui_faults.py:16 Older captures merged identical findings :: The old single finding cannot prove another element already held the same finding. A current capture of the base can prove each occurrence. Keeping the unmatched finding new preserves the issue's new-element rule.
Review declined: .hooks/ui_proof.py:238 .hooks/ui_regress.py:62 The existing entry point now calls the comparison owner :: The public entry point keeps its existing consumers. Moving the comparison back into ui_proof.py would exceed the file-length limit.
Review declined: .hooks/ui_faults.py:18 A replaced outer row can contain an identical inner DOM subtree :: Position is the identity this issue requests. Distinguishing reused positions from renames requires a stable key supplied by the application. An HTML ID can change on a rename and may contain private data.
Review declined: .hooks/ui_regress.py:225 .hooks/browser_states.py:256 Positional comparison can cross signed-in roles :: Base and head captures require the same page data and signed-in role. Site-specific roles cannot be inferred from a DOM path or browser storage. Recording browser credentials or account identifiers would add private data to shareable capture evidence. The comparison relies on the same-role capture prerequisite.
Review declined: .hooks/ui_regress.py:224 .hooks/ui_regress.py:226 .hooks/browser_notes.py:179 Require matching origins for positional evidence :: Before and After are two revisions of the same application, which can be served from separate local origins. Origin equality cannot establish application identity, and requiring it would discard valid captures from separate instances. The same application, page data and signed-in role are capture prerequisites.

Plain batch captures open the page for frame and loading probes before measuring every width. A batch that starts with a fresh session can prove an existing finding in a comparable batch. A direct manual opening uses a different history. A session that was already open before capture has an unknown history and cannot provide positional proof.

## ux_reference

N/A — the existing application screens stay the same.

## Verification

Result: Passed
Evidence: The real-browser cases failed before the fix and passed after it. In Chromium, 30 paired measurements on 40 nested cards had medians of 18.25 ms before and 18.05 ms after. The recorded DOM paths added 4,191 bytes. On 39 touching pairs, 30 paired measurements had medians of 11.20 ms before and 11.35 ms after. The paired positions added 6,613 bytes.
E2E: N/A — the real-browser tests exercise page measure and the shared comparison.
Real service: N/A — test pages are served locally.
AI calls: N/A — comparisons are deterministic.
Retro: The existing checks matched finding labels without proving element identity. The new real-browser cases exercise a rename, a duplicate label on a new element and swapped labels. Select affected capture tests through the browser command as well as the files that changed. The CI retry cases exposed a fake that omitted the close result.

Removed test: tests/test_ui_regress.py :: test_a_legacy_base_can_prove_a_matching_finding_on_its_route :: Older captures never recorded the explicit redaction status this test supplied.
Removed test: tests/test_ui_regress.py :: test_a_legacy_state_match_needs_evidence_from_that_state :: Real captures exercise different measured states in `tests/test_ui_faults_browser.py::test_a_state_finding_on_a_different_route_stays_new`.

Delivery target: PR
Delivery: Pending — the handoff now covers #1345 and #1347.
