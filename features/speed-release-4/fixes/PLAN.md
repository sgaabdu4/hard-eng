# Release 4 step 1: cheaper scans, tool calls, pushes and reviewer order

Status: Complete
Parent: features/speed-release-4/PLAN.md

## Outcome + scope

Security gates load only the speed rules for their languages; the root scan stops rescanning Dart packages that scan themselves; the Dart tool config is read once per package check; a push reuses a pass from an earlier branch point that ran every gate the push needs; a failing reviewer moves down the order for a short time; an update push that changes nothing is skipped. Non-goals: the thread share (step 2), any reuse whose inputs changed, any weaker check.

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
- Count pins: scanner starts, Dart tool starts and git calls are pinned in the named tests; existing pins in `tests/test_gate_speed.py` pass unchanged.
- No new tracked file in installed projects; no new module-level import or `re.compile` in a module that session start or a clean Stop loads.
- The findings harness lives in the coordinator's scratch folder, not in the repository; its results go in the parent plan's Verification.
- Count pins compare with `develop` after release 3 merges; the config load count is taken on an installed fixture project.
Authority: see the parent plan.

## Acceptance + steps

- [x] Findings stay equal on real projects → N/A — a findings diff by (rule, path, line, message) of the old and new scan layouts on six real projects, 0 missed findings, recorded in Verification; Semgrep runs only on a quiet Mac.
- [x] A security gate loads only the speed rules for the languages in its files → `tests/test_hot_path_languages.py::test_a_security_gate_loads_only_the_speed_rules_for_the_languages_in_its_files`.
- [x] A new language file in a package adds its speed rules at once → `tests/test_hot_path_languages.py::test_a_new_language_file_adds_its_speed_rules_at_once`.
- [x] Every speed rule keeps its id and its languages after the filter → `tests/test_hot_path_languages.py::test_every_speed_rule_keeps_its_id_and_languages_after_the_filter`.
- [x] The language filter agrees with Semgrep's own language table → `tests/test_hot_path_languages.py::test_the_language_filter_agrees_with_semgreps_own_language_table`.
- [x] A gate the filter would leave with no rule keeps every speed rule → `tests/test_hot_path_languages.py::test_a_gate_the_filter_would_leave_with_no_rule_keeps_every_speed_rule`.
- [x] Each filtered rule copy passes Semgrep's own rule check → `tests/test_semgrep_rule_check.py::test_each_filtered_rule_copy_passes_semgreps_own_rule_check`.
- [x] The root scan skips a Dart package that scans itself and keeps its web files → `tests/test_root_scan_pass.py::test_the_root_scan_skips_a_dart_package_that_scans_itself_and_keeps_its_web_files`.
- [x] The root scan keeps a Dart package that a base check did not select → `tests/test_root_scan_pass.py::test_the_root_scan_keeps_a_dart_package_that_a_base_check_did_not_select`.
- [x] One package check reads the Dart tool config once → `tests/test_decimate_settings.py::test_one_package_check_reads_the_dart_tool_config_once`.
- [x] A changed Dart tool settings file reads the config again → `tests/test_decimate_settings.py::test_a_changed_dart_tool_settings_file_reads_the_config_again`.
- [x] The boundary check reads the config file a gate names → `tests/test_decimate_settings.py::test_the_boundary_check_reads_the_config_file_a_gate_names`.
- [x] A copy and its source package share one Dart tool config read → `tests/test_proven_copy_judged_once.py::test_a_copy_and_its_source_package_share_one_dart_tool_config_read`.
- [x] A second gate in the same folder reuses the workspace listing → `tests/test_proven_copy_judged_once.py::test_a_second_gate_in_the_same_folder_reuses_the_workspace_listing`.
- [x] A package whose copies hold no workspace skips the second workspace listing → `tests/test_proven_copy_judged_once.py::test_a_package_whose_copies_hold_no_workspace_skips_the_second_workspace_listing`.
- [x] A push to an existing branch reuses a pass from its earlier branch point → `tests/test_push_reuse.py::test_a_push_to_an_existing_branch_reuses_a_pass_from_its_earlier_branch_point`.
- [x] A reused push still checks debt against the push base → `tests/test_push_reuse.py::test_a_reused_push_still_checks_debt_against_the_push_base`.
- [x] A reused push still runs the comment rules against the push base → `tests/test_push_reuse.py::test_a_reused_push_still_runs_the_comment_rules_against_the_push_base`.
- [x] A pass whose base is not an ancestor of the push base runs the full check → `tests/test_push_reuse.py::test_a_pass_whose_base_is_not_an_ancestor_of_the_push_base_runs_the_full_check`.
- [x] A quota failure moves the next review to another independent reviewer first → `tests/test_reviewer_delay.py::test_a_quota_failure_moves_the_next_review_to_another_independent_reviewer_first`.
- [x] An expired or changed reviewer record restores the configured order → `tests/test_reviewer_delay.py::test_an_expired_or_changed_reviewer_record_restores_the_configured_order`.
- [x] A delayed reviewer is still tried when the others fail → `tests/test_reviewer_delay.py::test_a_delayed_reviewer_is_still_tried_when_the_others_fail`.
- [x] The same-agent session stays last in the reviewer order → `tests/test_reviewer_delay.py::test_the_same_agent_session_stays_last_in_the_reviewer_order`.
- [x] A timed-out screen reviewer falls back to the next reviewer → `tests/test_look.py::test_a_timed_out_screen_reviewer_falls_back_to_the_next_reviewer`.
- [x] An update whose remote branch already holds the head skips the push → `tests/test_update_push_skip.py::test_an_update_whose_remote_branch_already_holds_the_head_skips_the_push`.
- [x] A stale fetch never skips the update push → `tests/test_update_push_skip.py::test_a_stale_fetch_never_skips_the_update_push`.
Review fixes (independent review of 478f7f231):
- [x] An earlier-base pass covers a push only when it ran every gate the push selects → `tests/test_push_reuse.py::test_an_earlier_base_pass_covers_a_push_only_when_it_ran_every_gate_the_push_selects`.
- [x] The root scan keeps an extensionless executable that a missing pack scans → `tests/test_root_scan_pass.py::test_the_root_scan_keeps_an_extensionless_executable_that_a_missing_pack_scans`.
- [x] The root scan layout reads the file list and the shebang candidates once → `tests/test_root_scan_pass.py::test_the_root_scan_layout_reads_the_file_list_and_the_shebang_candidates_once`.
- [x] A gate that names a Git-ignored file keeps every speed rule → `tests/test_hot_path_languages.py::test_a_gate_that_names_a_git_ignored_file_keeps_every_speed_rule`.
- [x] A filtered gate reports the rule ids that the unfiltered gate reports → `tests/test_hot_path_languages.py::test_a_filtered_gate_reports_the_rule_ids_that_the_unfiltered_gate_reports`.
- [x] The findings command loads every speed rule and walks no ignored tree → `tests/test_hot_path_languages.py::test_the_findings_command_loads_every_speed_rule_and_walks_no_ignored_tree`.
- [x] A project type check before a code generation gate keeps its configured order → `tests/test_ci_speed.py::test_a_project_type_check_before_a_code_generation_gate_keeps_its_configured_order`.
- [x] A workspace name with a glob character keeps the second workspace listing → `tests/test_proven_copy_judged_once.py::test_a_workspace_name_with_a_glob_character_keeps_the_second_workspace_listing`.
- [x] The boundary check reads a named config in each accepted spelling of the scan (a `develop` bug) → `tests/test_decimate_settings.py::test_the_boundary_check_reads_a_named_config_in_each_accepted_spelling_of_the_scan`.
- [x] The Dart config modules import each other one way only → `tests/test_decimate_settings.py::test_the_dart_config_modules_import_each_other_one_way_only`.
- [x] An update never skips the push when origin pushes to another remote → `tests/test_update_push_skip.py::test_an_update_never_skips_the_push_when_origin_pushes_to_another_remote`.
- [x] The reviewer order and failure records have one owner that imports no caller → `tests/test_reviewer_delay.py::test_the_reviewer_order_and_failure_records_have_one_owner_that_imports_no_caller`.
Review fixes (closing review of 41b4fc228):
- [x] The root scan keeps a named Git-ignored file inside a Dart package → `tests/test_root_scan_pass.py::test_the_root_scan_keeps_a_named_git_ignored_file_inside_a_dart_package`.
- [x] The root scan keeps a named Git-ignored file inside a package that scans itself (a `develop` bug) → `tests/test_root_scan_pass.py::test_the_root_scan_keeps_a_named_git_ignored_file_inside_a_package_that_scans_itself`.
- [x] A session start config load makes no more calls than on develop → N/A — a count, not a time: Python calls of one `load_groups(root, starting=True)` on an installed fixture project, develop against the branch, recorded in Verification.

## Baseline + execution

Result: Passed
Evidence: `origin/develop` 98c65f05a (release 3 merged): GitHub runs `Hard Eng` and `Canary` on the push completed with success (read 2026-12-04 with `gh run list --commit 98c65f05a0c2c1846b683c426302a1b0818300b0`).
Execution: one builder, failing tests first, focused test files only while client threads load the Mac.

## Risks + recovery

See the parent plan.

## ux_reference

N/A — no visible change in Hard Eng.

## Verification

Result: Passed
Evidence: Tests: each new test failed on develop for the right reason before its change; the full suite runs in the Complete check on the final head; before the rebase, 9968 passed in 1240 s at the plan head. Findings: a findings diff by (rule name, path, line, message) of develop's and this step's scans on 8 real project copies, seeded with a shebang tool in each Dart package: 0 missed and 0 extra on all 8; release 3 changed none of the scan code. After that run `hot_paths.py` changed only for a scan that names a file Git does not list; no security gate of the 8 copies names one, so their scans take the same path. The harness seeded no named ignored file. That case ran on its own with real Semgrep: a root with one Dart package, the installed rules, and a Git-ignored Swift fixture named alone and with `.`. With the root holding only the Dart package, 41b4fc228 skipped the whole root gate and found nothing in the file. Develop 98c65f05a and this head report the same planted point in it, in both layouts and both target forms. Scan seconds, develop against this step: 20.9 → 20.2, 26.8 → 26.0, 24.4 → 24.1, 25.1 → 20.3, 41.4 → 37.0, 61.4 → 52.6, 60.1 → 53.6 and 187.6 → 149.6 on the largest project; develop scanned each Dart package twice there and reported its findings twice. Hook cost, on two fixture projects installed the same way from develop 98c65f05a and from this head, 3 runs each: a session start config load makes 20,289 calls on both sides (807 in hook code); a session start makes 229,239 calls and 4 process starts on both sides; a quiet Stop makes 35,702 calls and 4 process starts on both sides; the same 173 and 110 modules load; a direct profile of session start counts 238,262 calls against develop's 238,300. Timing, compiled, 41 alternating runs at load 15 to 35: quiet Stop median 70.1 against develop's 70.7 ms, session start 78.0 against 78.5 ms. The `develop` bug (a named Dart config skipped for `.`, `./`, `--root .` and `--root=.`) has its failing test first and its escaped-bug retro. Review: the independent review of 478f7f231 found 14 points; each is fixed with a failing-first test listed under Review fixes, or set aside (the TypeScript twin, a Proposal in the parent plan); the closing round rechecks those points only, so the proof for the later fixes and the rebase is the tests, the harness, the counts and the suite above. The closing round of 41b4fc228 found one point: a gate that names a Git-ignored file inside a package that scans itself lost that file from the root scan. Develop has the same gap for any such package; this step added it for Dart packages. Both tests under the second Review fixes list fail without the fix; a probe on develop 98c65f05a gives `--exclude=/web/` for the named file. The fix adds no scan and no Git call: the child skip reads the scan targets it already parsed. The closing round of 5967abbb2 is clean. Pyrefly 1.5.2 came out during the Complete check and found four empty or loose types, three in this step's code; each is typed now. Gates: every gate of `hard-eng.gates.json` except the suite, security, performance and the secret scans (which the Complete check runs), and `check --base origin/develop --plan-stage Ready --static`, pass at this head.
E2E: N/A — no user-facing journey.
Real service: N/A — no outside service.
Retro: The findings harness keyed only the last part of each rule id, so a changed id prefix was invisible, and its seeds held no shebang tool in a Dart package and no named ignored file → the harness compares the full id with the checkout prefix removed and seeds the shebang tool; the named ignored file ran as its own real Semgrep case, because no real project gate names one. My plan first said the harness seeded that file; the closing review caught the false claim. A new `.hooks` file for the reviewer order added about 230 calls to every session start config walk → its code moved into `challenge.py`, and the walk is counted on installed fixtures. A patched TypeScript compiler with the same version gave a different result, so reuse by version was unsound → the twin was removed and kept as a Proposal. My builder briefs copied the annotations gate by hand without its `--config` part, which bans `typing.Any`, so a test used it until the gate ran as written after the rebase → the briefs run every gate from `hard-eng.gates.json` as written through one script. Release 3 left a shared test file at 1001 lines after the rebase → its earlier-base counter moved to the push reuse tests that use it. Escaped bug: on develop the root scan skipped a whole package that scans itself, even when the gate named a Git-ignored file in it, so no scan read that file; the test suite is the gate that should catch it → the rule filter and the child skip now share one check for a named target that Git does not list, with a test that fails on develop. The root scan tests moved to `tests/test_root_scan_pass.py`, their owner, so `tests/test_ci_speed.py` stays under 1000 lines.

Delivery target: Merge
Delivery: Pending — required remote proof.
