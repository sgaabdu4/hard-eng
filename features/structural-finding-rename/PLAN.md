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
- [x] Keep findings from different tabs new when manual interaction records contain only the same click verb. Use `tests/test_ui_faults_browser.py::test_manual_click_verbs_do_not_match_findings_between_tabs`.
- [x] Keep positional findings from different replay start routes separate even when the landing route and action are identical. Preserve other findings' comparison by landing route and action. Use `tests/test_browser_capture_states.py::test_positional_findings_keep_the_replay_route_after_the_page_strips_its_filter`.
- [x] Give matching replay capture steps when manual screen evidence cannot prove a structural finding. Use `tests/test_ui_regress.py::test_manual_structural_findings_get_matching_state_capture_steps`.
- [x] Treat both spellings of a server's root URL as the same replay route. Use `tests/test_browser_capture_states.py::test_replay_root_url_spellings_keep_the_same_positional_finding`.
- [x] Require matching state evidence after a hover or when a capture omits its replay URL. Use `tests/test_ui_faults_browser.py::test_manual_click_verbs_do_not_match_findings_between_tabs` and `tests/test_browser_capture_states.py::test_withheld_start_route_cannot_prove_a_positional_finding`.
- [x] Select a positional capture without changing the base choice for other findings. Use `tests/test_ui_regress.py::test_a_positional_finding_uses_its_own_base_capture`.
- [x] Keep positional findings new after manual input navigates to a new document without matching replay. Use `tests/test_ui_faults_browser.py::test_a_manual_navigation_needs_replay_for_positional_proof`.
- [x] Keep the safe starting route of manual opens and retain matching replay evidence for delivery. Use `tests/test_ui_faults_browser.py::test_a_manual_navigation_needs_replay_for_positional_proof` and `tests/test_ui_regress.py::test_the_kept_captures_pick_the_same_base_capture_as_ready`.
- [x] Keep manual tab navigation from sharing positional findings. Read the start route after supported global options and guide label-based captures to the landing page. Use `tests/test_ui_faults_browser.py::test_a_manual_navigation_needs_replay_for_positional_proof` and `tests/test_browser_capture_states.py::test_two_states_of_one_route_with_other_steps_are_not_one_screen`.
- [x] Keep positional evidence separate from logged input. Preserve evidence of a manual scroll or a same-document open, and preserve the measured height in manual recovery guidance. Use `tests/test_ui_faults_browser.py::test_a_manual_navigation_needs_replay_for_positional_proof`, `tests/test_ui_audit_guards.py::test_an_eval_step_and_the_page_cannot_add_an_action` and `tests/test_ui_regress.py::test_manual_structural_findings_get_matching_state_capture_steps`.
- [x] Regression: Keep a state finding at the same position after a rename. Use `tests/test_ui_loading_browser.py::test_an_existing_state_finding_keeps_its_position_after_a_rename` and fix `.hooks/ui_load_frames.py`.
- [x] Keep a legacy state finding new when the older capture does not record the finding in that state. Use `tests/test_ui_loading_browser.py::test_a_legacy_state_match_needs_evidence_from_that_state`.

## Baseline + execution

Result: Passed
Evidence: At the starting revision, the Complete check against origin/develop passed. The two affected baseline suites passed 104 tests. The branch-order check needs the planned repro in the test file before it can validate Ready on this branch.
Execution: One builder. Reproduce with the existing real-browser tests. Measure DOM-path cost in the browser and review through challenge.

## Risks + recovery

A DOM path identifies a position in the tree. A touching pair uses both block positions. A record replaced in the same DOM slot with identical markup can occupy the same position. ID values can change with headings and can contain private data, so the recorded paths use tags and sibling positions. Position-backed findings keep their state even when the loaded page reports the same finding. When a capture has no path for a rule, the comparison uses the existing keys. After a manual interaction, a click verb alone cannot establish that a structural finding was already present. Use a states-file capture with matching steps and starting route. Starting query and fragment values participate in the match when the capture retains them. A legacy base capture needs to record that finding in the same state. Recapture the base when its old record omitted the state copy.

Review declined: .hooks/ui_regress.py:72 .hooks/ui_faults.py:16 Older captures merged identical findings :: The old single finding cannot prove another element already held the same finding. A current capture of the base can prove each occurrence. Keeping the unmatched finding new preserves the issue's new-element rule.
Review declined: .hooks/ui_proof.py:238 .hooks/ui_regress.py:62 The existing entry point now calls the comparison owner :: The public entry point keeps its existing consumers. Moving the comparison back into ui_proof.py would exceed the file-length limit.
Review declined: .hooks/ui_faults.py:18 A replaced outer row can contain an identical inner DOM subtree :: Position is the identity this issue requests. Distinguishing reused positions from renames requires a stable key supplied by the application. An HTML ID can change on a rename and may contain private data.
Review declined: .hooks/ui_regress.py:225 .hooks/browser_states.py:256 Positional comparison can cross signed-in roles :: Base and head captures require the same page data and signed-in role. Site-specific roles cannot be inferred from a DOM path or browser storage. Recording browser credentials or account identifiers would add private data to shareable capture evidence. The comparison relies on the same-role capture prerequisite.

## ux_reference

N/A — the existing application screens stay the same.

## Verification

Result: Passed
Evidence: The real-browser cases failed before the fix and passed after it. In Chromium, 30 paired measurements on 40 nested cards had medians of 18.25 ms before and 18.05 ms after. The recorded DOM paths added 4,191 bytes. On 39 touching pairs, 30 paired measurements had medians of 11.20 ms before and 11.35 ms after. The paired positions added 6,613 bytes.
E2E: N/A — the real-browser tests exercise page measure and the shared comparison.
Real service: N/A — test pages are served locally.
AI calls: N/A — comparisons are deterministic.
Retro: The existing checks matched finding labels without proving element identity. The new real-browser cases exercise a rename, a duplicate label on a new element and swapped labels.

Delivery target: PR
Delivery: Pending — the handoff now covers #1345 and #1347.
