# Release 4 step 1: cheaper scans, tool calls, Stop, pushes and reviewer order

Status: Ready
Parent: features/speed-release-4/PLAN.md

## Outcome + scope

Security gates load only the speed rules for their languages; the root scan stops rescanning Dart packages that scan themselves; the Dart tool config is read once per package check; Stop stops blocking behind the agent's own covering check on hosts with exit notices; a push reuses a pass from an earlier branch point; a failing reviewer moves down the order for a short time; an update push that changes nothing is skipped. Non-goals: the thread share (step 2), any reuse whose inputs changed, any weaker check.

## Sources + coverage

Sources: N/A — this step covers the parent plan's step 1 rows; the parent lists the sources.

## Repository context

Owners: see the parent plan.
Same cause: see the parent plan.
Single source: see the parent plan.

## Decisions + authorization

Blockers: None
Handoff: None
Decisions: the parent plan's Decisions apply in full. Builder notes:
- Every new test fails on develop for the right reason before the fix.
- Each reuse or skip has a matching test that a changed input still reruns.
- Count pins: scanner starts, Dart tool starts, git calls and the Stop path's git starts are pinned in the named tests; existing pins in `tests/test_gate_speed.py` pass unchanged.
- No new tracked file in installed projects; no new module-level import or `re.compile` in a module that session start or a clean Stop loads.
- The findings harness lives in the coordinator's scratch folder, not in the repository; its results go in the parent plan's Verification.
Authority: see the parent plan.

## Acceptance + steps

- [ ] A security gate loads only the speed rules for the languages in its files → `tests/test_hot_paths.py::test_a_security_gate_loads_only_the_speed_rules_for_the_languages_in_its_files`.
- [ ] A new language file in a package adds its speed rules at once → `tests/test_hot_paths.py::test_a_new_language_file_adds_its_speed_rules_at_once`.
- [ ] Every speed rule keeps its id and its languages after the filter → `tests/test_hot_paths.py::test_every_speed_rule_keeps_its_id_and_languages_after_the_filter`.
- [ ] The root scan skips a Dart package that scans itself and keeps its web files → `tests/test_ci_speed.py::test_the_root_scan_skips_a_dart_package_that_scans_itself_and_keeps_its_web_files`.
- [ ] The root scan keeps a Dart package that a base check did not select → `tests/test_ci_speed.py::test_the_root_scan_keeps_a_dart_package_that_a_base_check_did_not_select`.
- [ ] One package check reads the Dart tool config once → `tests/test_decimate_settings.py::test_one_package_check_reads_the_dart_tool_config_once`.
- [ ] A changed Dart tool settings file reads the config again → `tests/test_decimate_settings.py::test_a_changed_dart_tool_settings_file_reads_the_config_again`.
- [ ] A package whose copies hold no workspace skips the second workspace listing → `tests/test_proven_copy_judged_once.py::test_a_package_whose_copies_hold_no_workspace_skips_the_second_workspace_listing`.
- [ ] Stop ends the turn when the agent's own full check covers this tree on a host with exit notices → `tests/test_stop_reuse.py::test_stop_ends_the_turn_when_the_agents_own_full_check_covers_this_tree`.
- [ ] Stop blocks when the tree changed after the running check started → `tests/test_stop_reuse.py::test_stop_blocks_when_the_tree_changed_after_the_running_check_started`.
- [ ] Stop on a host without exit notices blocks behind a running check → `tests/test_stop_reuse.py::test_stop_on_a_host_without_exit_notices_blocks_behind_a_running_check`.
- [ ] A Stop with a free lock starts no more git commands → `tests/test_gate_speed.py::test_stop_after_an_edit_with_a_free_lock_starts_no_more_git_commands`.
- [ ] A push to an existing branch reuses a pass from its earlier branch point → `tests/test_push_check.py::test_a_push_to_an_existing_branch_reuses_a_pass_from_its_earlier_branch_point`.
- [ ] A reused push still checks debt against the push base → `tests/test_push_check.py::test_a_reused_push_still_checks_debt_against_the_push_base`.
- [ ] A pass whose base is not an ancestor of the push base runs the full check → `tests/test_push_check.py::test_a_pass_whose_base_is_not_an_ancestor_of_the_push_base_runs_the_full_check`.
- [ ] A quota failure moves the next review to another independent reviewer first → `tests/test_challenge.py::test_a_quota_failure_moves_the_next_review_to_another_independent_reviewer_first`.
- [ ] An expired or changed reviewer record restores the configured order → `tests/test_challenge.py::test_an_expired_or_changed_reviewer_record_restores_the_configured_order`.
- [ ] A timed-out screen reviewer falls back to the next reviewer → `tests/test_look.py::test_a_timed_out_screen_reviewer_falls_back_to_the_next_reviewer`.
- [ ] An update whose remote branch already holds the head skips the push → `tests/test_update_pr.py::test_an_update_whose_remote_branch_already_holds_the_head_skips_the_push`.
- [ ] A stale fetch never skips the update push → `tests/test_update_pr.py::test_a_stale_fetch_never_skips_the_update_push`.

## Baseline + execution

Result: Passed
Evidence: see the parent plan (`origin/develop` 22c086181 green).
Execution: one builder, failing tests first, focused test files only while client threads load the Mac.

## Risks + recovery

See the parent plan.

## ux_reference

N/A — no visible change in Hard Eng.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user-facing journey.
Real service: N/A — no outside service.

Delivery target: Merge
Delivery: Pending — required remote proof.
