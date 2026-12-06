# Put-off real-service runs block delivery, queries meet the schema, and live edits are checked

Status: Complete

## Outcome + scope

Issues #902 and #907 are fixed on one branch. `ship --stage delivered` refuses while the base branch plan puts the real run off. The full check refuses a user skip for a service whose test project `environments/` names. A changed Appwrite or Supabase query that names a missing column, or an Appwrite query over the length limit, fails. Code that drops a failed HTTP reply with no log fails. A `live-change` helper applies a listed change and fails when a row outside the list changed, printing the undo. The send rule in `requirements.md` says bulk sends go only through the project's own send path. Non-goals: a hook that stops a desktop app send; Appwrite Python sources and runtime-built queries.
Journeys: N/A — Hard Eng has no app screens; the change is ship, plan and source checks plus a CLI helper.

## Sources + coverage

Sources: issue #902 body, read in full; issue #907 body, read in full
Reviewer: A second reader read only the two issues and this plan. It found 10 source items with no row, 7 rows whose line did not fully prove the item, and 1 acceptance line that carried a plan rule. Repaired: rows for the HE-REAL-SERVICE-RUN problem, each acceptance bullet, the click-script rule, the dry run and the named extra row; Proposal rows for where the skip refusal runs, the place of the query check, and what the query and drop checks leave out; the length line names the 4,096 limit, and the rule line names `live-change` and click scripts. Declined: the agent, the person, staff and the admin screen named only in the problem text, since they ask for no outcome.
Deliverables: None

- #902 problem: HE-REAL-SERVICE-RUN accepts a user skip and does nothing with a promise to verify later: In scope — A user skip that waits for the deploy is a put-off run
- #902 fix 1: a user skip that defers the run makes `ship --stage delivered` refuse until a `Passed —` line: In scope — Delivered refuses until the base branch plan records the put-off run
- #902 acceptance: a fixture plan with a deferred user skip, refused at delivered: In scope — Delivered refuses until the base branch plan records the put-off run
- #902 acceptance: with a `Passed —` line it proceeds: In scope — a `Passed` line passes
- #902 fix 2: the plan check refuses a user skip when the project names a test or staging project for that service: In scope — A user skip is refused when the project names a test project for it
- #902 acceptance: a fixture project with a staging project named and a user skip fails the plan check: In scope — A user skip is refused when the project names a test project for it
- #902 where the refusal runs and what names a test project: Proposal — the full check and `ship` refuse the skip, the hooks' quick check does not, and only `environments/` names a test project; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #902 fix 3: every attribute name in an Appwrite query is checked against `appwrite.config.json`: In scope — An Appwrite query naming a missing column fails
- #902 acceptance: a fixture query naming a missing attribute fails: In scope — An Appwrite query naming a missing column fails
- #902 fix 3: the check lives in the `appwrite-backend` gate: Proposal — the query check runs in Hard Eng's full and quick checks, not in a gate of the `appwrite-backend` skill; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #902 fix 3: what the query check leaves out: Proposal — Appwrite Python sources, queries built at runtime, Dart query length, and Supabase `.or()`, `.match()`, embedded filters and wrapper modules are not checked; a project with no table in its config is not checked; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #902 fix 3: every query length is checked against the service limit: In scope — An Appwrite query over the service length of 4,096 characters
- #902 fix 3: Supabase column names are checked against the generated types: In scope — A Supabase query naming a missing column or table fails
- #902 fix 4: code that drops a 4xx from an outside service with no log or alert fails: In scope — A failed reply dropped with no log fails
- #902 fix 4: what the drop check leaves out: Proposal — an exact `== 400` or a 404 test counts as an answer; catch blocks that swallow an SDK error, and Python replies other than `.ok` and `.status_code`, are not checked; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #907 problem: no rule covers bulk production edits made with a click script: In scope — The send rule in `requirements.md` says bulk sends go only through the project's own send path
- #907 fix 1: `live-change --ids <file>`: apply, compare before and after, fail on a row outside the list and print the undo: In scope — A change that touches a row outside the list fails and prints the undo
- #907 fix 1: the dry run: In scope — The dry run changes no row
- #907 acceptance: the extra row is named: In scope — A change that touches a row outside the list fails and prints the undo, naming the row
- #907 acceptance: a clean change passes: In scope — A change of only the listed rows passes
- #907 fix 2: a rule line that bulk sends go only through the project's send path with HE-SEND-LIMIT: In scope — The send rule in `requirements.md` says bulk sends go only through the project's own send path
- #907 fix 2: a hook where the host allows it: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); not built in this PR; the issue stays open for the next PR

## Repository context

Owners: `.hooks/ship_scope.py` (`DEFERRED`, `deferred_run`, `deferred_problem`; only ship reads them, so the Stop hook compiles no new pattern), `.hooks/plan_runs.py` (`staging_names`, `NOT_TEST_PROJECTS`, the staging skip check), `.hooks/gitlab_ship.py` (the GitLab deferral check), `.hooks/backend_queries.py` (#902 fix 3), `.hooks/silent_drops.py` (#902 fix 4), `.hooks/changed_scans.py` and `source_scan.reply_candidates` (pick the changed sources to scan), `.hooks/whole_project.py` (changed files only, except in CI), `.hooks/live_change.py` and `deliver.py` (#907), `requirements.md` HE-REAL-SERVICE-RUN and HE-SEND-LIMIT.
Same cause: N/A — new checks; no earlier fix of these causes.
Single source: the test project names come from one reader of `environments/` in `plan_runs`; the full check and `ship plan_target` call it. Built-in Appwrite list fields are copied verbatim from Appwrite 2.7.5 source (`ALLOWED_ATTRIBUTES`).

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: "feel free to use opsu 5.5 as subagents etc and then let's get this all done and fixed in parallel and released asap pls" (the person, this session)

## Acceptance + steps

- [x] A user skip that waits for the deploy is a put-off run (7 rows); one with no later run is not (5 near misses). Red on base: 14 failed, 6 passed; green 84 passed → `tests/test_plan_runs.py::test_a_user_skip_that_waits_for_the_deploy_is_a_deferred_run` + `tests/test_plan_runs.py::test_a_user_skip_with_no_later_run_is_not_deferred`
- [x] Delivered refuses until the base branch plan records the put-off run; a `Passed` line passes; a skip with no later run passes; the ready stage is not refused (red on base: two rows DID NOT RAISE) → `tests/test_shipping_delivered.py::test_delivered_refuses_until_the_base_branch_plan_records_the_deferred_run`
- [x] The GitLab delivered stage refuses the same; a base plan with missing sections does not crash it (red: ValueError; green: 4 passed) → `tests/test_gitlab_ship.py::test_gitlab_delivered_refuses_while_the_base_branch_plan_puts_the_real_run_off`
- [x] A user skip is refused when the project names a test project for it (service key, environment name) → `tests/test_plan_runs.py::test_a_user_skip_is_refused_when_the_project_names_a_test_project_for_it`
- [x] Near misses: the service is not in the file, a key with no set value, only local or production files → `tests/test_plan_runs.py::test_a_user_skip_passes_when_no_test_project_names_the_service`
- [x] The Stop hook plan check and an unchanged plan leave the test project read out; the full check refuses the skip and the quick check reads no name (red: the commit 1 code failed the Stop test) → `tests/test_plan_runs.py::test_the_stop_hook_plan_check_and_an_unchanged_plan_leave_the_test_project_read_out` + `tests/test_plan_runs.py::test_the_runner_refuses_the_skip_in_the_full_check_and_reads_no_name_in_the_quick_check`
- [x] An Appwrite query naming a missing column fails (equal, order, select, Dart) → `tests/test_backend_queries.py::test_an_appwrite_query_naming_a_missing_column_fails`
- [x] Near misses: known and system names, a variable name, Dart interpolation, a `users.list` field, a string, a comment, a test file; no table means no check → `tests/test_backend_queries.py::test_an_appwrite_query_that_the_schema_holds_or_cannot_read_passes` + `tests/test_backend_queries.py::test_an_appwrite_project_with_no_table_in_its_config_is_not_checked`
- [x] An Appwrite query over the service length of 4,096 characters (#902 problem) fails (4,347 fails, 90 ids pass) → `tests/test_backend_queries.py::test_an_appwrite_query_over_the_service_length_fails`
- [x] A Supabase query naming a missing column or table fails; near misses (alias, json, embed, view, storage, class method, embedded filter) pass → `tests/test_backend_queries.py::test_a_supabase_query_naming_a_missing_column_or_table_fails` + `tests/test_backend_queries.py::test_a_supabase_query_that_the_types_hold_or_cannot_read_passes`
- [x] The whole-project and quick checks scan the changed sources and name the missing column; CI scans them all → `tests/test_backend_queries.py::test_the_whole_project_check_names_the_missing_column` + `tests/test_backend_queries.py::test_a_local_check_scans_the_changed_sources_and_ci_scans_them_all` + `tests/test_backend_queries.py::test_the_quick_check_scans_only_changed_sources_and_reads_no_other_file` + `tests/test_backend_queries.py::test_the_runner_quick_check_refuses_a_changed_query_naming_a_missing_column`
- [x] A changed Supabase query finds the generated types through Git; the quick check takes the Appwrite config from the listing it holds → `tests/test_backend_queries.py::test_a_changed_supabase_query_finds_the_generated_types_through_git` + `tests/test_backend_queries.py::test_the_quick_check_takes_the_appwrite_config_from_the_listing_it_holds`
- [x] A failed reply dropped with no log fails (JS return, status continue, then-param, Dart, Python ok, Python status); an exact `== 400` test is an answer (red 1 failed, green 17 passed) → `tests/test_silent_drops.py::test_a_failed_reply_dropped_with_no_log_fails`
- [x] Near misses: logged, thrown, passed on, not an HTTP reply, a reply from another function, a 404 answer, a test file → `tests/test_silent_drops.py::test_a_failed_reply_that_is_logged_or_passed_on_passes`
- [x] The whole-project check names the silent drop (wiring red with `whole_project.py` reverted: 2 failed; green: 37 passed with the query tests) → `tests/test_silent_drops.py::test_the_whole_project_check_names_the_silent_drop`
- [x] A brace-language change loads no Python parser (red on the old module, green after) → `tests/test_silent_drops.py::test_a_brace_language_change_loads_no_python_parser`
- [x] A change of only the listed rows passes → `tests/test_live_change.py::test_a_change_of_only_the_listed_rows_passes`
- [x] A change that touches a row outside the list fails and prints the undo, naming the row (#907 acceptance) → `tests/test_live_change.py::test_a_change_that_touches_a_row_outside_the_list_fails_and_prints_the_undo`
- [x] The dry run changes no row; the command line refuses a listed row the snapshot lacks → `tests/test_live_change.py::test_the_dry_run_changes_no_row` + `tests/test_live_change.py::test_the_command_line_refuses_a_listed_row_that_the_snapshot_lacks`
- [x] An apply command that fails after a change still prints the undo; a second snapshot that fails points to the before rows → `tests/test_live_change.py::test_an_apply_command_that_fails_after_a_change_still_prints_the_undo` + `tests/test_live_change.py::test_a_second_snapshot_that_fails_points_to_the_before_rows`
- [x] The send rule in `requirements.md` says bulk sends go only through the project's own send path, never a desktop app; more than one live row changes only through `live-change`, never a click script → N/A — rule text in `requirements.md`; Reader results in Verification

## Baseline + execution

Result: Passed
Evidence: Base CI: the Hard Eng push run on develop 04746196d passed (https://github.com/sgaabdu4/hard-eng/actions/runs/47731115506). The notes record no separate starting run. Final focused tests: 2,557 passed and 1 failure that the shared base also has (`tests/test_shards.py` needs pytest-xdist, which this venv lacks). The new tests failed first on the base code, as each row says.
Execution: one builder; #902 fixes 1 and 2, then fixes 3 and 4, then #907.

## Risks + recovery

- Silent drops on 36 real projects: 5 real hits after the fixes. Those projects fail `check` until they log or pass on the failed reply.
- A query built at runtime, or an Appwrite query in Python, is not checked.
- Recovery: revert the commits; the scans run only on changed sources that hold a query or reply mark.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Real projects (read only, scratch copies, removed after). Deferral on 14 real user-skip lines in 5 projects: 12 deferred, 2 not; all 14 judged by hand, 0 false after one pattern fix. Staging: 1 project declares a staging file; all 5 of its user-skip lines refused, all real. Backend queries: first run 23 hits, all false; after the fixes 0 hits on 10 projects. Literal-name call sites matched on 7 projects: 54/54, 15/15, 3902/3902, 4/4, 27/27, 1/1, 68/68. Seeded wrong names: Appwrite 3 of 3 found, Supabase 2 of 2 checkable found. Query length: this serializer against node-appwrite 32.6.0 on 13 inputs, 13 of 13 agree. Silent drops on 36 projects: 5 real hits on the final code. Old full scan against the new filtered scan: 13 of 13 local projects equal. This checkout (385 owned sources) and a pinned public brownfield project (15 sources): 0 hits from both scans. Starter files: 0 hits on all 43. Timing on the final code: plain plan check flat (0.234 / 0.210 ms new against 0.268 / 0.236 ms base); a user-skip plan with `environments/` +0.2 to 0.3 ms; scans 91 + 172 ms on the largest project, 7 + 16 mid, 6 + 5 small. Fresh imports: filter module 0.4 ms; `silent_drops` 3.3 to 4.7 ms and `backend_queries` 2.3 ms, only when a changed file holds the mark. Each commit alone in a temporary checkout: commit 1 ruff clean, 109 passed (2 skill-link failures the base also has, no submodules); commit 2 ruff clean, 101 passed. Static gates 16 of 16, hot-paths 0, Semgrep performance 0. Readers: 16 passes on the rule text, the last quoted nothing; then 4 passes in round 4, the last quoted nothing. Private-name search over the branch log: 0 hits. Not checked: the Complete gate, judge cases and `challenge` (the brief forbids them); GitLab deferral end to end; merge and cleanup stage refusal tests (they reuse the delivered proof); Dart SDK length serialization; Supabase backtick selects; #902 fix 2 on Appwrite projects (none declares a test project in `environments/`); Supabase through a typed client in a separate wrapper module, `.or()`, `.match()` and embedded filters; Appwrite Python sources and queries built from variables; silent drops in Python other than `.ok` or `.status_code`, and catch blocks that swallow an SDK error; a #907 hook.
E2E: N/A — ship, plan and source-check behavior, proved by focused tests; the helper runs the project's own commands.
Real service: N/A — Hard Eng calls no outside service here. The ship check reads the base plan after its existing fetch. The scans read source files. `live-change` runs the project's own commands.
AI calls: N/A — no AI or paid-media call.
Retro: The first backend run had 23 false hits (non-database list fields, fixture strings, test files) → the near-miss rows in `tests/test_backend_queries.py::test_an_appwrite_query_that_the_schema_holds_or_cannot_read_passes`. Silent drops had 5 false hits (result objects with `.ok`, a cache skip) → `tests/test_silent_drops.py::test_a_failed_reply_that_is_logged_or_passed_on_passes`. A base plan with missing sections crashed ship (advisor correction) → `tests/test_gitlab_ship.py::test_gitlab_delivered_refuses_while_the_base_branch_plan_puts_the_real_run_off`. The Stop hook read `environments/` (coordinator timing finding) → `tests/test_plan_runs.py::test_the_stop_hook_plan_check_and_an_unchanged_plan_leave_the_test_project_read_out`. A Supabase pattern backtracked for 1.8 s → anchored at a word start.

Delivery target: Merge
Delivery: Pending — required remote proof.
