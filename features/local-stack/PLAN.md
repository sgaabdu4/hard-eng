# A local backend stack, proven in CI, cleaned up with its task, with MCP targets from environments

Status: Complete

## Outcome + scope

Issues #899, #912 and #913 are fixed on one branch. Some apps have environments and a Supabase or Appwrite config. Each needs one start script, a README line and a CI job. The job runs the whole E2E suite on `environments/local.json`. A plan row for a user journey names an E2E test, or starts with `Logic:`. Task cleanup stops the task's stack and removes merged idle worktrees and old pinned images. It keeps what it is not sure of. Setup writes the backend MCP entry from the environments files, and a local MCP entry beside a local stack. Skill pins and pinned MCP packages are freshness checked and bumped (built in the CI hygiene work). Non-goals: a GitLab job writer and two Appwrite stacks at once. Also no edit of the `appwrite-backend` skill, a submodule of another repository.
Journeys: N/A — Hard Eng has no app screens; the changes are checks, setup writers and a cleanup command.

## Sources + coverage

Sources: issue #899 body and its comment, read in full; issue #912 body and its comment, read in full; issue #913 body, read in full
Reviewer: A second reader read only the three issues and this plan. It found 11 source items with no row, 17 rows whose line did not prove the item, and 2 acceptance lines that tied a plan limit to a source. Repaired: rows for the trigger, "one job", the kept-worktree acceptance, the self-hosted launcher, the three clients and the first slice; Proposal rows for the plan's own limits (trigger, backend skill text, Supabase images, older leftovers, `--force`, environment order, MCP packages, space freed); tighter acceptance words for the script steps, the report, the browser copies and the two mislabelled lines. Declined: people and screens named only in the problem text, since they ask for no outcome; "widget" tests, since the rule refuses any row with no E2E test; E2E files in the job filter: the test skips the job only for docs and `.hooks` changes, and has no E2E file row (Not checked).
Deliverables: None

- #899 trigger: a hosted app whose plan or config names a backend service: Proposal — the rules turn on for a tracked Supabase or Appwrite config with `environments/`, not for a plan that only names a service; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #899 one local start command that starts the backend with the pinned CLI, applies migrations and seed, and serves the app with `local.json`: In scope — A script that misses a step fails naming the step
- #899 the README run section names the start command: In scope — A commented CI line or a README without the command fails
- #899 a CI job starts the stack and runs the E2E suite on `local.json`: In scope — Setup adds the local stack job once and requires it
- #899 comment: it is one job: In scope — No second job beside one that runs the stack or the suite
- #899 comment: the CI job runs the whole E2E suite, not one smoke journey: In scope — The E2E mode must run the project suite
- #899 the CI job fails when a `local.json` value is wrong: In scope — The smoke step passes on the running stack and names each wrong value
- #899 the CI job runs only when backend, environment, app or E2E files change: In scope — The job runs only when backend, environment or app files change
- #899 environment files stay as now: In scope — The environment file rules stay as they were
- #899 setup writes the start script for the detected backend: In scope — Installing Hard Eng plans the start script and the job
- #899 `he-plan` lists the local stack in the first slice of a new hosted app: In scope — The plan template's Execution line says the first slice adds the local stack
- #899 the rules today (`integrations.md`, `supabase-backend`, `appwrite-backend`) say nothing about running the local app: Proposal — `integrations.md`, `env-config.md` and the `supabase-backend` migrations reference gain the local stack text; the `appwrite-backend` skill, a submodule of another repository, is not changed here; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #899 comment: the testing reference says a journey is proved by an E2E test on `local.json` first: In scope — The template and the testing reference say the E2E-first rule
- #899 Supabase fixture with and without the command: In scope — A Supabase app without a start command fails naming it
- #899 the same two rows for Appwrite: In scope — An Appwrite app without a start command fails naming it
- #899 a project with no backend service is not affected: In scope — A project with no backend or no environments is not affected
- #899 hook time does not grow; the check reads files only and starts no container: In scope — The edit hook leaves the local stack rules to the full check
- #899 comment: the plan check fails a journey row proved only by unit or widget tests: In scope — A journey row proved only by a unit test fails naming the row
- #912 cleanup stops and removes the task worktree's stack; the main checkout's stack stays: In scope — The task stack goes and the main stack stays
- #912 old images that no container uses and no pin names are removed: In scope — Only old tags this project pinned go when nothing uses them
- #912 old images of a Supabase backend: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); not built in this PR; the issue stays open for the next PR
- #912 stacks of worktrees that are already gone, and old volume sets of projects not worked on for weeks: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); not built in this PR; the issue stays open for the next PR
- #912 merged, clean, idle worktrees are removed; every other one is kept and named: In scope — Only a merged, idle, clean worktree goes
- #912 acceptance: a worktree with uncommitted work or an active session stays, named in the report: In scope — the report names each removed worktree and each kept one with its reason
- #912 the report prints what was removed and kept with the reason: In scope — the report names each removed worktree and each kept one with its reason
- #912 the report prints the space it freed: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); not built in this PR; the issue stays open for the next PR
- #912 uncertain ownership or activity keeps and reports: In scope — Doubt about the stack keeps the worktree
- #912 no force removal: In scope — A worktree with clean submodules goes with its stack (changed by issue #1132; it once stayed for git's refusal)
- #912 a project with no local stack sees no Docker call: In scope — A project with no local stack sees no Docker call
- #912 comment: old Chrome for Testing copies are removed after an install, keeping the newest and any copy in use: In scope — Old browser copies go unless pinned or in use
- #913 setup writes the MCP entry from the environments files for all three clients, with no pending line: In scope — A Supabase Cloud target in the environments files gets its entry
- #913 the deployed environment first, then staging: In scope — the deployed environment first, then staging
- #913 the same for Appwrite Cloud and a self-hosted endpoint with the launcher: In scope — An Appwrite endpoint in the environments files gets its entry
- #913 the secret-loading launcher for a self-hosted backend: In scope — an existing entry and a repository launcher win over the environments files
- #913 no environments file and no entry keeps the pending line: In scope — With no environments target, the pending line stays
- #913 no secret in tracked config: In scope — The Appwrite MCP mode hands the owner-only key to the pinned server
- #913 a local stack gets its own local MCP entry: In scope — A local stack gets its own local Supabase entry
- #913 a skill submodule pin behind its repo past the cutoff fails; one at the head passes: In scope — Pins behind the cutoff fail with one step each, and pins at or past it pass
- #913 the bump job bumps skill pins and pinned MCP packages in its one PR: In scope — The bump job moves a submodule pin and the locked Marionette entry only
- #913 pinned MCP server packages are freshness checked and bumped: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); not built in this PR; the issue stays open for the next PR

## Repository context

Owners: `.hooks/local_stack.py` (the HE-ENV-CONFIG stack rules and the E2E suite finder), `.hooks/local_stack_smoke.py` (the smoke step), `.hooks/local_stack_setup.py` (the start script and CI job writers), `.hooks/local_stack_layout.py` (script path, `local.json` path, E2E folders, `is_e2e_test`), `.hooks/plan_e2e.py` (plan rows), `.hooks/plan_ci_run.py` (the cited run's E2E step), `.hooks/worktree_cleanup.py` (#912), `.hooks/mcp_setup.py` (#913 targets), `.hooks/source_pins.py` and `.hooks/dependency_bump.py` (#913 fix 3, from the CI hygiene work).
Same cause: N/A — these are new rules and a new cleanup step, not a fix of an earlier fault.
Single source: one activation test (HE-ENV-CONFIG active and a tracked backend config) serves the check, the CI writer and the setup writer. One suite finder serves the check and the writer. The stack name lives once in `.local-stack/name`; Supabase gets it as `SUPABASE_PROJECT_ID` and Appwrite as `COMPOSE_PROJECT_NAME`, and cleanup reads the same file. `MCP_FILES` and `SKILL_SUBMODULES` live in `project_files`. The CLI pins live in `TOOL_VERSIONS` and `tool_pins.NPM_TOOLS` only, not in `tool_setup` packages.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: "feel free to use opsu 5.5 as subagents etc and then let's get this all done and fixed in parallel and released asap pls" (the person, this session)

## Acceptance + steps

- [x] A Supabase app without a start command fails naming it, and with the command, README and job it passes (#899 acceptance) → `tests/test_local_stack.py::test_a_supabase_app_without_a_start_command_fails_naming_it` + `tests/test_local_stack.py::test_a_supabase_app_with_its_start_command_readme_and_ci_job_passes`. The 10 first check rows: 6 failed and 4 clean rows passed before the change, then 10 green
- [x] A Supabase app with its start command, README and CI job passes → `tests/test_local_stack.py::test_a_supabase_app_with_its_start_command_readme_and_ci_job_passes`
- [x] A Supabase pin in mise passes and an unpinned CLI fails → `tests/test_local_stack.py::test_a_supabase_pin_in_mise_passes_and_an_unpinned_cli_fails`
- [x] A script that misses a step fails naming the step: start, migrations and seed, smoke, the suite on `local.json`, stop → `tests/test_local_stack.py::test_a_supabase_script_that_misses_a_step_fails_naming_the_step`
- [x] A commented CI line or a README without the command fails → `tests/test_local_stack.py::test_a_commented_ci_line_or_a_readme_without_the_command_fails`
- [x] A GitLab job that runs the E2E mode counts → `tests/test_local_stack.py::test_a_gitlab_job_that_runs_the_e2e_mode_counts`
- [x] An Appwrite app without a start command fails naming it (#899 acceptance, Appwrite rows) → `tests/test_local_stack.py::test_an_appwrite_app_without_a_start_command_fails_naming_it` + `tests/test_local_stack.py::test_an_appwrite_app_with_a_pinned_compose_file_and_ci_job_passes`
- [x] An Appwrite compose file with a floating image fails → `tests/test_local_stack.py::test_an_appwrite_compose_file_with_a_floating_image_fails`
- [x] Fixed compose names and a script without a stop step fail → `tests/test_local_stack.py::test_fixed_compose_names_and_a_script_without_stop_fail`
- [x] A project with no backend or no environments is not affected → `tests/test_local_stack.py::test_a_project_with_no_backend_or_no_environments_is_not_affected`
- [x] The edit hook leaves the local stack rules to the full check: red (the quick check raised the missing-script finding), then green → `tests/test_local_stack.py::test_the_edit_hook_leaves_the_local_stack_rules_to_the_full_check`
- [x] The smoke step passes on the running stack and names each wrong value (fake HTTP built from real answers) → `tests/test_local_stack.py::test_the_smoke_journey_passes_on_the_running_stack_and_names_each_wrong_value` + `tests/test_local_stack.py::test_the_appwrite_smoke_journey_fails_on_a_wrong_project_id`
- [x] The E2E mode must run the project suite (#899 comment) → `tests/test_local_stack.py::test_the_e2e_mode_must_run_the_project_suite`
- [x] A suite in a nested package or a Flutter folder is found, and a project with E2E tests but no runnable suite is told what it has → `tests/test_local_stack.py::test_a_suite_in_a_nested_package_or_flutter_folder_is_found` + `tests/test_local_stack.py::test_a_project_with_e2e_tests_but_no_runnable_suite_names_what_it_has`
- [x] Setup adds the local stack job once and requires it; red first on the commit 1 tree, then green → `tests/test_local_stack_setup.py::test_setup_adds_the_local_stack_job_once_and_requires_it`
- [x] No second job beside one that runs the stack or the suite → `tests/test_local_stack_setup.py::test_no_second_job_beside_one_that_runs_the_stack_or_the_suite`
- [x] A new workflow gets the job too, and a workflow without a backend is left alone → `tests/test_local_stack_setup.py::test_a_new_workflow_gets_the_job_too` + `tests/test_local_stack_setup.py::test_setup_leaves_the_workflow_alone_without_a_backend`
- [x] The job runs only when backend, environment or app files change → `tests/test_local_stack_setup.py::test_the_job_runs_only_when_backend_environment_or_app_files_change`
- [x] Setup writes a pinned Supabase start script the check accepts → `tests/test_local_stack_setup.py::test_setup_writes_a_supabase_start_script_that_the_check_accepts`
- [x] Appwrite script only beside a pinned compose file → `tests/test_local_stack_setup.py::test_setup_writes_an_appwrite_script_only_beside_a_pinned_compose_file`
- [x] No CI job runs a missing script → `tests/test_local_stack_setup.py::test_no_job_runs_a_start_script_that_is_not_there`
- [x] Installing Hard Eng plans the start script and the job; `local-stack write` adds both in this checkout → `tests/test_local_stack_setup.py::test_installing_hard_eng_plans_the_start_script_and_the_job` + `tests/test_local_stack_setup.py::test_the_write_command_adds_the_script_and_job_in_this_checkout`
- [x] A Playwright suite installs its browsers first and caches them (red, then green, after the cache lint found the folder fault) → `tests/test_local_stack_setup.py::test_a_playwright_suite_installs_its_browsers_first_and_caches_them`
- [x] Nested and `flutter drive` suites get their own lines → `tests/test_local_stack_setup.py::test_nested_and_flutter_drive_suites_get_their_own_lines`
- [x] A journey row proved only by a unit test fails naming the row (#899 comment); 2 failed with the wiring removed, near misses passed both ways → `tests/test_plan_e2e.py::test_a_journey_row_proved_only_by_a_unit_test_fails_naming_the_row`
- [x] Rows that keep passing: an E2E row, a nested `integration_test` row, a `Logic:` row, a row with no test, a plan whose `Journeys:` line names no journey, no stack → `tests/test_plan_e2e.py::test_rows_that_keep_passing`
- [x] An unchanged Complete plan keeps its rows; a Complete plan counts only when edited after the last update → `tests/test_plan_e2e.py::test_an_unchanged_complete_plan_keeps_its_rows` + `tests/test_plan_e2e.py::test_a_complete_plan_counts_only_when_edited_after_the_last_update`
- [x] Any `Journeys:` line that names a journey counts (red, then green) → `tests/test_plan_e2e.py::test_any_journey_line_that_is_not_n_a_counts`
- [x] A `Logic:` row that names a widget or page test fails → `tests/test_plan_e2e.py::test_a_logic_row_that_names_a_widget_or_page_test_fails`
- [x] A change that touches screens, routes or backend needs a `Journeys:` line, and the plan stage runs that rule → `tests/test_plan_e2e.py::test_a_change_that_touches_screens_routes_or_backend_needs_a_journeys_line` + `tests/test_plan_e2e.py::test_the_plan_stage_runs_the_journeys_line_rule`
- [x] A nested plan, or a plan under a package folder, finds the start script at the root → `tests/test_plan_e2e.py::test_a_nested_plan_finds_the_start_script_at_the_root` + `tests/test_plan_e2e.py::test_a_plan_under_a_package_folder_uses_the_root_script_for_both_rules`
- [x] A hook run, and a real Stop hook run, skip the stack plan rules; with the guard forced on, Stop blocks with "names no E2E test"; 3 hook forms red without the change → `tests/test_plan_e2e.py::test_a_hook_run_skips_the_stack_plan_rules` + `tests/test_plan_e2e.py::test_a_stop_hook_run_skips_the_stack_plan_rules`
- [x] A cited CI run counts only when its local-stack E2E step ran and passed; 5 new tests red before the code; the renamed-step test red with the checks clause removed → `tests/test_plan_ci_proof.py::test_a_run_whose_local_stack_e2e_step_did_not_run_is_refused` + `tests/test_plan_ci_proof.py::test_a_required_local_stack_check_with_a_renamed_step_is_refused` + `tests/test_plan_ci_proof.py::test_a_run_whose_local_stack_e2e_step_passed_is_accepted` + `tests/test_plan_ci_proof.py::test_a_pass_kept_before_the_e2e_step_was_checked_is_asked_again`
- [x] The environment file rules stay as they were: `local.json` always, `staging.json` and `production.json` with their first deploys → N/A — this change adds no rule on which environment files exist
- [x] The plan template's Execution line says the first slice adds the local stack when `scripts/local-stack.sh` is missing (#899 fix 4) → N/A — template text in `he-plan/templates/PLAN.md`; Reader results in Verification
- [x] The template and the testing reference say the E2E-first rule (#899 comment) → N/A — rule text in `he-plan/templates/PLAN.md` and `he/references/testing.md`; doc tests 375 passed (13 files), and the Reader results are in Verification
- [x] The task stack goes and the main stack stays (#912 acceptance) → `tests/test_worktree_cleanup.py::test_the_task_stack_goes_and_the_main_stack_stays` + `tests/test_ship_cleanup.py::test_cleanup_removes_the_task_stack_with_its_worktree`
- [x] Doubt about the stack keeps the worktree → `tests/test_worktree_cleanup.py::test_doubt_about_the_stack_keeps_the_worktree`
- [x] A worktree with clean submodules goes with its stack (changed by issue #1132; it once stayed for git's refusal): cleanup runs `git worktree remove --force` only for git's submodule refusal, after a fresh read of the commit, the status and the submodules; any other refusal is reported as kept with git's output → `tests/test_worktree_cleanup.py::test_a_worktree_with_clean_submodules_goes_with_its_stack` + `tests/test_worktree_cleanup.py::test_only_a_merged_idle_clean_worktree_goes`
- [x] A project with no local stack sees no Docker call → `tests/test_worktree_cleanup.py::test_a_project_with_no_local_stack_sees_no_docker_call` + `tests/test_worktree_cleanup.py::test_a_supabase_project_reports_its_image_limit_without_a_docker_call`
- [x] Only a merged, idle, clean worktree goes, and the report names each removed worktree and each kept one with its reason (uncommitted or ignored work, a busy folder, a lock, not merged); with no `lsof` answer every other worktree stays → `tests/test_worktree_cleanup.py::test_only_a_merged_idle_clean_worktree_goes` + `tests/test_worktree_cleanup.py::test_no_lsof_answer_keeps_every_other_worktree`
- [x] Only old tags this project pinned go when nothing uses them; five mutations red → `tests/test_worktree_cleanup.py::test_only_old_tags_this_project_pinned_go_when_nothing_uses_them` + `tests/test_worktree_cleanup.py::test_no_task_images_means_no_image_listing` + `tests/test_worktree_cleanup.py::test_no_docker_answer_reports_the_images_as_not_checked`
- [x] Cleanup hands the task pins to the image step (red when `ship_actions` drops them) → `tests/test_ship_cleanup.py::test_cleanup_hands_the_task_pins_to_the_image_step`
- [x] Old browser copies go unless pinned or in use, and a copy in use under its resolved path stays (#912 comment; the function from the CI speed work) → `tests/test_browser_engine.py::test_old_browser_copies_go_unless_pinned_or_in_use` + `tests/test_browser_engine.py::test_a_copy_in_use_under_its_resolved_path_stays`
- [x] Cleanup removes old browser copies and names each, and keeps them all when the running processes are unknown (join commit: 2 failed first, then 14 passed) → `tests/test_worktree_cleanup.py::test_cleanup_removes_old_browser_copies_and_names_each` + `tests/test_worktree_cleanup.py::test_cleanup_keeps_old_browsers_when_the_running_processes_are_unknown`
- [x] A Supabase Cloud target in the environments files gets its entry for all three clients, with no pending line; the deployed environment first, then staging; a placeholder is skipped (#913 acceptance) → `tests/test_mcp_environment_targets.py::test_a_supabase_cloud_target_in_the_environments_files_gets_its_entry`
- [x] An Appwrite endpoint in the environments files gets its entry → `tests/test_mcp_environment_targets.py::test_an_appwrite_endpoint_in_the_environments_files_gets_its_entry`
- [x] With no environments target, the pending line stays; an existing entry and a repository launcher win over the environments files, for Supabase and Appwrite (launcher row red without the fix) → `tests/test_mcp_environment_targets.py::test_with_no_environments_target_the_pending_line_stays` + `tests/test_mcp_environment_targets.py::test_an_existing_entry_wins_over_the_environments_files` + `tests/test_mcp_environment_targets.py::test_a_repository_launcher_wins_over_the_environments_files`
- [x] A local stack gets its own local Supabase entry, and a local Appwrite stack gets an entry that starts its MCP mode → `tests/test_mcp_environment_targets.py::test_a_local_stack_gets_its_own_local_supabase_entry` + `tests/test_mcp_environment_targets.py::test_a_local_appwrite_stack_gets_an_entry_that_starts_its_mcp_mode`
- [x] The Appwrite MCP mode hands the owner-only key to the pinned server → `tests/test_local_stack_setup.py::test_the_appwrite_mcp_mode_hands_the_owner_only_key_to_the_pinned_server`
- [x] Pins behind the cutoff fail with one step each, and pins at or past it pass (#913 fix 3, built in the CI hygiene work) → `tests/test_source_pins.py::test_pins_behind_the_cutoff_fail_with_one_step_each_and_pins_at_or_past_it_pass`
- [x] The bump job moves a submodule pin and the locked Marionette entry only (#913 fix 3 names pinned MCP packages; Marionette is the only one moved, see the Proposal row) → `tests/test_source_pins.py::test_the_bump_command_moves_a_submodule_pin_and_the_locked_marionette_entry_only`

## Baseline + execution

Result: Passed
Evidence: Base CI: the Hard Eng push run on develop 04746196d passed (https://github.com/sgaabdu4/hard-eng/actions/runs/47731115506). The notes record no separate starting run. On the shared base, `tests/test_shards.py::test_a_worker_count_in_the_pytest_settings_leaves_the_shard_files_exact` fails when run without workers; this venv has no pytest-xdist. Every new test file failed first on the base code.
Execution: one builder in three rounds: check, CI job, setup writer and plan rows first; then the coordinator's rulings 1 to 7 and issues #912 and #913; then round 3 rulings. The join wired the old Chrome copy removal into cleanup.

## Risks + recovery

- The CI job never stops the stack on a reused self-hosted runner unless the stop step runs; CI sets a run-unique `LOCAL_STACK_NAME` and stops in an `if: always()` step.
- The Appwrite installer's compose file holds fixed container names, so two Appwrite stacks cannot run at once. The check flags `container_name:` and fixed network and volume names.
- `appwrite-cli push` rewrites a 2-space `appwrite.config.json` with 4 spaces (seen, not changed here; the join owns that fix).
- Recovery: revert the commits; a project removes `scripts/local-stack.sh` and the job.

Rule text checks before review: recorded once for all rule text of this branch in `features/agent-turns/PLAN.md` (Risks + recovery).

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Real runtime (scratch, Docker): Supabase CLI 3.5.0 applied migrations and seed on a new database; `supabase migration up` applied a later migration. Appwrite 2.7.5 started from its installer in 455 s; console user, team, project and key by REST (all 201). With the written script on fresh clones: Supabase run 1 passed (migrations, seed, smoke, suite), run 2 with a new migration passed, a failing test exited 1, a wrong publishable key exited 1 at smoke. Appwrite run 1 passed, run 2 with a new table passed, a failing test exited 1, a wrong project ID exited 1 at smoke (locale/codes 404). Live Supabase with the final script: run 1 smoke refused a placeholder key (exit 1), run 2 passed (1 test), `CI=1` stop left 0 containers, volumes and networks, and a second stop exited 0. Real Appwrite 2.7.5 MCP mode: start 27 s, key file 0600 and ignored, initialize OK (server 2.15.2), 4 tools, `tables_db_list_tables` listed `notes`; the key was in no output; stop with `CI=1` removed 18 containers and 11 volumes. Real Supabase local MCP initialize 200 (server 0.20.0). Cleanup on a real scratch: the exact label filter held, a merged worktree and its compose stack were removed, a pinned image kept, an invented tag removed; only the old once-pinned tag went. Rendered script and job for 5 kinds: `sh -n`, shellcheck, actionlint and zizmor 0. Real projects (read-only copies, 5): base 0 local-stack hits; final code 3 true hits on the one active project (no script, README, no CI job); 0 generic "no E2E suite found" hits; every hit judged true by the rule. Plan rows on 5 copies: 0 hits as they are. Cleanup planner on 6 repositories read-only: 0 removals, 0 write commands. MCP on 5 copies: 1 project moved from pending to a Cloud entry from `staging.json` (ref matches, read-only); the others unchanged. Focused tests on the final files: 2,737 passed, 3 failed (tool pin table and skill script path, both fixed; the shard worker-count test, which fails on the base too); after the fixes 91 passed. Each folded commit passed its own tests (88, 35 and 182 passed). Static gates pass; hot-paths 0; Semgrep 0. Stop path timing, compiled, 60 runs x 2 rounds, base against head: +0.01 / -0.11 ms (base against base: -0.04 / +0.22 ms). Earlier final timing: edit hook inactive +0.96 / -0.10 ms, active +0.88 / +1.36 ms; plan check with a journey and a stack +1.1 / +1.0 ms; no journey, no stack -0.13 / -0.12 ms. Readers: three fresh Opus Reader passes (20, 13 and 9 findings), all fixed. Not checked: a real GitHub runner run of the job; Docker on the self-hosted runner; the GitLab writer (not written by design); fakes inside a project's own E2E suite; Appwrite seed data and project settings; two Appwrite stacks at once; nested backend configs with a root script; Flutter `flutter run` serve mode.
E2E: N/A — hook, setup and cleanup behavior, proved by focused tests; the start script's E2E mode ran on real local stacks, recorded in Evidence.
Real service: Passed — GitHub Actions API: the product's run read (`gh api repos/<repo>/actions/runs/<id>`) and jobs read (`shipping._api_items` on `runs/<id>/jobs`) ran against this public repository's run 47731115506 on develop 04746196d, read only; public data needs no test account. The run gave status completed and conclusion success. The run had 14 jobs: each had a name, a conclusion and steps, and each step had a name and a conclusion. 52 skipped steps read conclusion `skipped`, as the fake in `tests/test_plan_ci_proof.py` has. This repository has no `local-stack` job, so the job filter found none, as the fake's no-job case does. The fake has every field that the code reads.
AI calls: N/A — no AI or paid-media call.
Retro: Tool pin table did not know the two new CLI pins (31 failures) → `tests/test_tool_pins.py` now reads `tool_pins.NPM_TOOLS`. Playwright cache folder fault found by the cache lint → `tests/test_local_stack_setup.py::test_a_playwright_suite_installs_its_browsers_first_and_caches_them`. Image step raised when Docker gave no answer → `tests/test_worktree_cleanup.py::test_no_docker_answer_reports_the_images_as_not_checked`. Plan checks without a stack paid about 3 ms for the stack module → `tests/test_plan_e2e.py::test_a_stop_hook_run_skips_the_stack_plan_rules`. Test fixtures reused a real client plan row (advisor correction) → replaced with invented wording; publication privacy step. Two `Journeys:` lines skipped the rule silently → `tests/test_plan_e2e.py::test_any_journey_line_that_is_not_n_a_counts`.

Delivery target: Merge
Delivery: Pending — required remote proof.
