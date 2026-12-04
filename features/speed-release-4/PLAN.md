# Release 4: make each check, scan and review round cheaper with equal results

Status: Ready

## Outcome + scope

A full check in a multi-package project starts fewer scanners and tool processes, loads fewer rules; a push reuses a pass from an earlier branch point that ran every gate the push needs; a failing reviewer stops costing the next review its wait; and one check stops asking for more threads than the Mac has. Every change keeps each finding, gate and review the same. Two step PRs to `develop` (the thread share is its own PR so its timing proof cannot hold the rest), then one release to `main` together with release 3. Non-goals: any queue, lock or load check across processes; reuse of a review or a gate whose inputs changed; a freshness window; moving local checks to CI; a weaker or skipped check.

## Sources + coverage

Sources: maintainer message "remember Performance, speed, O(1), efficiency without regression" read in full; maintainer message "Why s this mac sooo busy right now? Are any of the issues with hard-eng or any of the threads using hard-eng so would that be an issue with hard-eng? Liaise with neon and elt me know and ask advisro too" read in full; maintainer message "Also check this thread as well and liaise with neon as here we did soo many unnecessary checks and compute for things that dont need checks too, do optimisations, work with advisor and neon pls and we need to optimise hard-eng pls" read in full; maintainer message "so from all learnings liaise with advisor and neon and think of optimising it and remember Performance, speed, O(1), efficiency without regression" read in full; maintainer message "yes do all and double check no regressions" read in full.
Also read: a live capture of the busy Mac (load 35 to 88 on 16 cores); five research reports (Gemini 4 Neon twice, Opus, GPT 6.2 Sol, and the busy-Mac report), each with replays over one client thread's history (326 Hard Eng calls in 3.5 days), its 145 review records and 116 screen review records, and 39 saved scan reports from four projects.
Reviewer: A second reader read only the sources file (five messages, binding rules) and the evidence files, then this plan. It found 3 missing items (the `--base HEAD` route, a Dart listing cache, two whole-release checks missing from step 1): now a row, a decision and two step 1 items. 3 additions: hosts with exit notices (withdrawn with the Stop item), the look missing-program fallback (cited from the research), two counts (now with their full breakdown in the evidence). 3 clashes: approved items set aside are now named as such for the maintainer; the config load baseline is now the commit before release 3; the harness claim is narrowed. 10 regression risks: the Stop tree mark moved to a Proposal (an old mark, a check of another session and an unread failure); the language filter gained three tests (Semgrep's own language table, a gate left with no speed rule, Semgrep's own rule check on the filtered copy); the harness gained Swift, plist and Python layouts; pre-push reruns every base-reading rule; two reviewer-order tests; a wall-time limit for the thread share in a big project; the Dart `--config` change is named and tested. 4 speed gaps: the TypeScript duplicate is built with a run-time version guard; the findings command uses the filter; test gates join the thread share; the early stop on a reviewer's terminal event stays a Proposal.
Deliverables: None

- Speed with no regression: In scope — Findings stay equal on real projects
- Scanner rule load: In scope — A security gate loads only the speed rules for the languages in its files
- Root scan rescans Dart packages: In scope — The root scan skips a Dart package that scans itself and keeps its web files
- Repeat Dart tool starts: In scope — One package check reads the Dart tool config once
- Stop blocks behind the agent's own check: Proposal — not built: a tree mark in the lock file can be left by an older check or written by another session or a pre-push run, and a turn that ends on a wrong mark leaves a failure unread; the saving is 7 short turns in 3.5 days; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- Duplicate TypeScript compile: Proposal — built, then removed after review: a project compiler with a local patch printed the same version and flags as the managed one and failed where it passed, so equal versions do not prove equal results, and proving equal installs costs more than the run it saves; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- Push reruns a full check after a pass: In scope — A push to an existing branch reuses a pass from its earlier branch point
- Slow switch from a failing reviewer: In scope — A quota failure moves the next review to another independent reviewer first
- No-op update push: In scope — An update whose remote branch already holds the head skips the push
- Threads beyond the cores in one check: In scope — One check never grants its heavy gates more threads than the Mac has
- Session start cost of new Hard Eng files: In scope — A session start config load makes no more calls than on develop
- Reuse of a full check after plan-only edits (approved in "yes do all" as skipping unaffected gates): Proposal — set aside and the maintainer is told: the exact rule qualifies 5 of 59 real full checks (about 3 to 4 minutes in 3.5 days) and needs about 10 input keys; online scan rule packs are fetched at run time, so security would rerun anyway; revisit when the packs are local; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- Review and screen review reuse (screen review reuse approved in "yes do all"): Proposal — set aside and the maintainer is told: a replay of all 145 review records found 0 runs with identical reviewer input that the current carry missed, and 8 of the 11 repeated screen reviews already reused their result; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- Review rounds after a clean verdict: Proposal — no rule change: of 58 rounds after a clean verdict in the same base group, 34 followed code or other file changes, 8 decline lines only, 7 status lines only (the build rules already order those before the review), 2 decline and status lines, 5 other plan text with or without status or decline lines, 1 Hard Eng files only and 1 an identical tree; the reviewer must judge a decline and the plan text it reads; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- One shared security scan for all packages: Proposal — not built now: it needs a findings diff on six project layouts with zero missed findings, and it would scan the whole repository on a one-package change; the findings harness built here makes that proof cheap later; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- One-pass update merge with forge auto-merge (approved in "yes do all"): Proposal — set aside and the maintainer is told: of 9 observed two-pass updates, 0 could be proven to have the forge enforce every check Hard Eng waits for; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- UI proof asked on a Hard Eng update: Proposal — no change: the two refusals came from a range bug that the current source already fixes, with a test; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- The documented `--base HEAD` route for plan-only edits (`plan-checks.md`): Proposal — no change now: it stays as documented until an automatic reuse replaces it; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- Ending the wait on a reviewer's terminal failure event: Proposal — not built now: the installed program must first be checked against recorded terminal and retry cases, and a silent but healthy review must never be cut off; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- Agent work outside Hard Eng (repeated full suites in a builder, shell CI poll loops, chained check and review with `;`): Proposal — no Hard Eng change: these were agent choices, and existing rules already say focused tests, background runs and `&&`; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call

## Repository context

Owners:
- Scanner options: `.hooks/hot_paths.py` (`RULES`, `rules_skipping`, `semgrep_options`, `_child_covers_semgrep`, `_covered_semgrep_children`, `_semgrep_child_excludes`, `findings`); rules in `.agents/skills/he/semgrep/performance.yaml`.
- Dart tool calls: `.hooks/decimate_resolved.py` (`printed_config`), `.hooks/dart_boundaries.py` (`validate_dart_boundaries`, `judged_once`, `package_roots`, `leave_out_copies`); the per-check cache `project_files.keep("freshness", ...)`.
- TypeScript gates: `.hooks/gate_hygiene.py` (`bun_tsc_arg_start`, `typecheck_subsumed`), the gate run path in `.hooks/gate_runner.py`.
- Pre-push reuse: `.hooks/push_text.py` (`spared`), `.hooks/process_group.py` (`covering_minutes`); base-reading rules `.hooks/debt.py` (`require_shrink`, `refuse_new_debt`), `.hooks/comments.py` (`validate_rules`), `.hooks/plans.py` (`validate_records`).
- Reviewer order: `.hooks/challenge.py` (`challenge`, `unavailable`), `.hooks/look_reviewer.py` (`run_first_reviewer`).
- Update push: `.hooks/update_pr.py`.
- Scheduler: `.hooks/gate_schedule.py` (`run_checks`, `_can_admit`, `semgrep_jobs`), `.hooks/hot_paths.py` (`scaled_semgrep_jobs`), `.hooks/gitleaks_scan.py` (`run_gate_command`).
- Config load at session start: `.hooks/gate_config.py` (`load_groups`), the tracked-file walk.
Same cause: Each cost repeats work whose inputs did not change (rule text for absent languages, a second scan of the same files, the same tool call twice, a push of a commit the remote holds, a reviewer already known to be out of quota) or runs more threads than cores. Each fix keys reuse or skipping on the full input set and reruns on any change.
Single source: One rules file stays the source of the speed rules; a language filter derives each gate's rule set. One reviewer-order function serves `challenge` and `look`. The pass record stays the one owner of reuse.

## Decisions + authorization

Blockers: None
Handoff: None
Decisions (mine, per the maintainer's standing rule that Hard Eng design is Claude's call):
- Reuse rule for every item: a result is reused only when its exact inputs are identical (for a gate: declared inputs, tool versions, rule files, environment and date-dependent data). A missed input is a skipped finding, which is a regression.
- Scanner rules: `rules_skipping` writes each gate's temporary rule copy with only the rules whose languages occur in the gate's own target files (the file list `semgrep_options` already holds; the first 256 bytes of each executable or extensionless file for a shebang, since Semgrep reads a shebang on executable files), plus the rule blocks that define an anchor a kept rule reuses. Symlinks are ignored, as Semgrep scans none (installed projects hold skill links, so keeping every rule on a symlink would stop every root filter); a test fails if Semgrep starts scanning them. It keeps all rules when the gate uses `--no-git-ignore`, when a target is outside the folder, when a nested repository is in range, when a gate names a file that the Git listing lacks (Semgrep scans a named ignored file), or when the filter would leave a gate with no rule at all. A gate that scans the installed rules file keeps that path and drops absent-language rules with `--exclude-rule`, so its reported ids equal `develop`'s. The `findings` command loads every rule and walks no folder. The filter's suffix and shebang table is tested against Semgrep's own language table, and each filtered copy passes Semgrep's own rule check with no fallback (the rules file has 977 anchors, 6 shared across languages). Rule ids stay the same: Semgrep prefixes the config path, so the installed path and the temporary copy each keep `develop`'s ids, checked with real Semgrep JSON. No new tracked file: the filtered copy lives in the temp folder under a content hash, as today. Replay over 39 saved scan reports: 60 rules down to 16 to 20 per gate, 0 rules with a match left out.
- Root scan and Dart packages: a package's own security gate covers the root gate's rules for its folder when every rule set the root adds has no file of its languages in that package; a package that holds such files, counted by suffix and by the shebang of an executable or extensionless file, keeps them in the root scan and only its Dart, Swift and plist files leave it. One pass over the listing groups the files by covering package. Only for packages selected in this check, only for standard rule packs, never with `--no-git-ignore`. Replay: 1,789, 185 and 236 Dart files no longer scanned twice in three monorepos, 0 findings lost.
- Findings harness: one script runs the old and new scan layouts on a fixed commit and compares findings by (rule, path, line, message); any finding in the old set and not in the new one fails. Real projects: the three monorepos above (Dart with TypeScript), a two-package TypeScript project, a Flutter app with Swift and plist files, a Python project with TypeScript, Hard Eng itself (Python) and the public canary project. The script stays in the coordinator's scratch folder; its path and results go in Verification.
- Dart tool: `validate_dart_boundaries` reads the config through `decimate_resolved.printed_config`, cached per check in `keep("freshness", ...)`, keyed on the folder, the `--config` file bytes, the tool binary path, size and time, every settings file's bytes, `pubspec.yaml` bytes and `DART_DECIMATE_*` variables. This also makes `validate_dart_boundaries` honour a gate's `--config` file, which it ignores today (a stricter, correct read). `package_roots` caches its listing per check under the same kind of key plus every `pubspec.yaml`'s bytes, so a second gate in the same folder reuses it; `leave_out_copies` skips its second workspace listing when the kept list equals the full list or is empty and every name is a plain folder name, which the real tool selects literally; a name with a glob character keeps the second listing. Replay on the largest monorepo: 62 tool starts per full check, at least 15 fewer from the shared config read, 0 findings lost.
- Pre-push: `spared` accepts a pass record whose base is an ancestor of the push base (one `git merge-base --is-ancestor`, only when the two differ) only when the record's gates (package path and gate name) hold every gate that a full check against the push base selects, read with the same `load_groups`; a record with no gate list never covers an earlier base. That path starts about 11 more git commands than a same-base push, still far fewer than a full check. It and still runs every rule that reads the base (the debt shrink and new-debt rules, the comment rules, the plan record rules) against the push base; only gate results are reused, because a wider range is not stricter for a rule that compares with the base's own value. Replay: one push from 85 s to about 8 s. Stop's `covering_minutes` also accepts an earlier base and then runs no rule; a repair that ran a quick check there undid Stop's earlier-base reuse and slowed that Stop path, so it was reverted: Stop is an early signal, and pre-push and CI rerun every base rule against the push base.
- Reviewer order: one function in `challenge.py` orders reviewers for `challenge` and `look`; `look_reviewer.py` imports it one way, and no new hook file is added (the push challenge check moved to `push_text.py` to make room). After a confirmed quota, auth or connection failure it records the reviewer, failure kind, time, resolved program and profile under `.git/hard-eng/`; for 600 s (quota) or a shorter command-specific window (connection, timeout) other independent reviewers go first, the delayed one is still tried if they fail, and the same-agent session stays last. A record grants no review. `look` also falls back after a timeout or a missing program when no review completed, as `challenge` already does, instead of ending with no result.
- Update push: `update_pr` skips `git push` only when a successful targeted fetch shows the local head and every push URL of `origin` equals its first fetch URL; a stale ref, a failed fetch or another push destination pushes as today.
- Thread share (step 2): inside one check, each gate gets a thread share from the check's own worker count; a security gate with the default job count gets `--jobs` up to its share; `RAYON_NUM_THREADS`, `TOKIO_WORKER_THREADS` and `GOMAXPROCS` are set to the share and never raised above a lower value the user set; a test gate that starts a parallel runner holds a larger share of scheduler slots, with no change to its command; a gate alone gets the whole budget. Kept only if a lone check on a quiet Mac is not slower (5 paired runs, median new at most 1.02 times old), a multi-package check is not slower in wall time, and each capped tool honours its cap.
- Config load: release 3 adds tracked files that every session start walks; the release 3 PR offsets them in the same PR against 22c086181, with a count test. This release adds no tracked file to installed projects, and its count is taken against `develop` after release 3 merges.
Authority: Human-loop: the maintainer said "yes do all and double check no regressions" on 2026-12-04. Commits, pushes and the rebase merge of each step PR into `develop` are covered by the standing approval to merge task PRs when green. The release to `main` follows the release cadence rule, together with release 3.

## Acceptance + steps

Step 1 (`features/speed-release-4/fixes/PLAN.md`):
- [ ] Findings stay equal on real projects → N/A — a findings diff by (rule, path, line, message) of the old and new scan layouts on six real projects, 0 missed findings, recorded in Verification; Semgrep runs only on a quiet Mac.
- [ ] A security gate loads only the speed rules for the languages in its files → `tests/test_hot_path_languages.py::test_a_security_gate_loads_only_the_speed_rules_for_the_languages_in_its_files`.
- [ ] A new language file in a package adds its speed rules at once → `tests/test_hot_path_languages.py::test_a_new_language_file_adds_its_speed_rules_at_once`.
- [ ] Every speed rule keeps its id and its languages after the filter → `tests/test_hot_path_languages.py::test_every_speed_rule_keeps_its_id_and_languages_after_the_filter`.
- [ ] The language filter agrees with Semgrep's own language table → `tests/test_hot_path_languages.py::test_the_language_filter_agrees_with_semgreps_own_language_table`.
- [ ] A gate the filter would leave with no rule keeps every speed rule → `tests/test_hot_path_languages.py::test_a_gate_the_filter_would_leave_with_no_rule_keeps_every_speed_rule`.
- [ ] Each filtered rule copy passes Semgrep's own rule check → `tests/test_semgrep_rule_check.py::test_each_filtered_rule_copy_passes_semgreps_own_rule_check`.
- [ ] The root scan skips a Dart package that scans itself and keeps its web files → `tests/test_root_scan_pass.py::test_the_root_scan_skips_a_dart_package_that_scans_itself_and_keeps_its_web_files`.
- [ ] The root scan keeps a Dart package that a base check did not select → `tests/test_root_scan_pass.py::test_the_root_scan_keeps_a_dart_package_that_a_base_check_did_not_select`.
- [ ] One package check reads the Dart tool config once → `tests/test_decimate_settings.py::test_one_package_check_reads_the_dart_tool_config_once`.
- [ ] A changed Dart tool settings file reads the config again → `tests/test_decimate_settings.py::test_a_changed_dart_tool_settings_file_reads_the_config_again`.
- [ ] The boundary check reads the config file a gate names → `tests/test_decimate_settings.py::test_the_boundary_check_reads_the_config_file_a_gate_names`.
- [ ] A copy and its source package share one Dart tool config read → `tests/test_proven_copy_judged_once.py::test_a_copy_and_its_source_package_share_one_dart_tool_config_read`.
- [ ] A second gate in the same folder reuses the workspace listing → `tests/test_proven_copy_judged_once.py::test_a_second_gate_in_the_same_folder_reuses_the_workspace_listing`.
- [ ] A package whose copies hold no workspace skips the second workspace listing → `tests/test_proven_copy_judged_once.py::test_a_package_whose_copies_hold_no_workspace_skips_the_second_workspace_listing`.
- [ ] A push to an existing branch reuses a pass from its earlier branch point → `tests/test_push_reuse.py::test_a_push_to_an_existing_branch_reuses_a_pass_from_its_earlier_branch_point`.
- [ ] A reused push still checks debt against the push base → `tests/test_push_reuse.py::test_a_reused_push_still_checks_debt_against_the_push_base`.
- [ ] A reused push still runs the comment rules against the push base → `tests/test_push_reuse.py::test_a_reused_push_still_runs_the_comment_rules_against_the_push_base`.
- [ ] A pass whose base is not an ancestor of the push base runs the full check → `tests/test_push_reuse.py::test_a_pass_whose_base_is_not_an_ancestor_of_the_push_base_runs_the_full_check`.
- [ ] A quota failure moves the next review to another independent reviewer first → `tests/test_reviewer_delay.py::test_a_quota_failure_moves_the_next_review_to_another_independent_reviewer_first`.
- [ ] An expired or changed reviewer record restores the configured order → `tests/test_reviewer_delay.py::test_an_expired_or_changed_reviewer_record_restores_the_configured_order`.
- [ ] A delayed reviewer is still tried when the others fail → `tests/test_reviewer_delay.py::test_a_delayed_reviewer_is_still_tried_when_the_others_fail`.
- [ ] The same-agent session stays last in the reviewer order → `tests/test_reviewer_delay.py::test_the_same_agent_session_stays_last_in_the_reviewer_order`.
- [ ] A timed-out screen reviewer falls back to the next reviewer → `tests/test_look.py::test_a_timed_out_screen_reviewer_falls_back_to_the_next_reviewer`.
- [ ] An update whose remote branch already holds the head skips the push → `tests/test_update_push_skip.py::test_an_update_whose_remote_branch_already_holds_the_head_skips_the_push`.
- [ ] A stale fetch never skips the update push → `tests/test_update_push_skip.py::test_a_stale_fetch_never_skips_the_update_push`.
Review fixes (independent review of 478f7f231):
- [ ] An earlier-base pass covers a push only when it ran every gate the push selects → `tests/test_push_reuse.py::test_an_earlier_base_pass_covers_a_push_only_when_it_ran_every_gate_the_push_selects`.
- [ ] The root scan keeps an extensionless executable that a missing pack scans → `tests/test_root_scan_pass.py::test_the_root_scan_keeps_an_extensionless_executable_that_a_missing_pack_scans`.
- [ ] The root scan layout reads the file list and the shebang candidates once → `tests/test_root_scan_pass.py::test_the_root_scan_layout_reads_the_file_list_and_the_shebang_candidates_once`.
- [ ] A gate that names a Git-ignored file keeps every speed rule → `tests/test_hot_path_languages.py::test_a_gate_that_names_a_git_ignored_file_keeps_every_speed_rule`.
- [ ] A filtered gate reports the rule ids that the unfiltered gate reports → `tests/test_hot_path_languages.py::test_a_filtered_gate_reports_the_rule_ids_that_the_unfiltered_gate_reports`.
- [ ] The findings command loads every speed rule and walks no ignored tree → `tests/test_hot_path_languages.py::test_the_findings_command_loads_every_speed_rule_and_walks_no_ignored_tree`.
- [ ] A project type check before a code generation gate keeps its configured order → `tests/test_ci_speed.py::test_a_project_type_check_before_a_code_generation_gate_keeps_its_configured_order`.
- [ ] A workspace name with a glob character keeps the second workspace listing → `tests/test_proven_copy_judged_once.py::test_a_workspace_name_with_a_glob_character_keeps_the_second_workspace_listing`.
- [ ] The boundary check reads a named config in each accepted spelling of the scan (a `develop` bug) → `tests/test_decimate_settings.py::test_the_boundary_check_reads_a_named_config_in_each_accepted_spelling_of_the_scan`.
- [ ] The Dart config modules import each other one way only → `tests/test_decimate_settings.py::test_the_dart_config_modules_import_each_other_one_way_only`.
- [ ] An update never skips the push when origin pushes to another remote → `tests/test_update_push_skip.py::test_an_update_never_skips_the_push_when_origin_pushes_to_another_remote`.
- [ ] The reviewer order and failure records have one owner that imports no caller → `tests/test_reviewer_delay.py::test_the_reviewer_order_and_failure_records_have_one_owner_that_imports_no_caller`.
Review fixes (closing review of 41b4fc228):
- [ ] The root scan keeps a named Git-ignored file inside a Dart package → `tests/test_root_scan_pass.py::test_the_root_scan_keeps_a_named_git_ignored_file_inside_a_dart_package`.
- [ ] The root scan keeps a named Git-ignored file inside a package that scans itself (a `develop` bug) → `tests/test_root_scan_pass.py::test_the_root_scan_keeps_a_named_git_ignored_file_inside_a_package_that_scans_itself`.
- [ ] A session start config load makes no more calls than on develop → N/A — a count, not a time: Python calls of one `load_groups(root, starting=True)` on an installed fixture project, develop against the branch, recorded in Verification.

Step 2 (`features/speed-release-4/thread-share/PLAN.md`):
- [ ] One check never grants its heavy gates more threads than the Mac has → `tests/test_memory_budget.py::test_one_check_never_grants_its_heavy_gates_more_threads_than_the_mac_has`.
- [ ] A heavy gate alone gets the whole thread budget → `tests/test_memory_budget.py::test_a_heavy_gate_alone_gets_the_whole_thread_budget`.
- [ ] A thread cap never raises a lower cap the user set → `tests/test_memory_budget.py::test_a_thread_cap_never_raises_a_lower_cap_the_user_set`.
- [ ] A custom scanner job count is kept and counted → `tests/test_memory_budget.py::test_a_custom_scanner_job_count_is_kept_and_counted`.
- [ ] A test gate with a parallel runner holds a larger slot share → `tests/test_memory_budget.py::test_a_test_gate_with_a_parallel_runner_holds_a_larger_slot_share`.
- [ ] A lone check is not slower → N/A — a timing: a full check of Hard Eng and of a two-package project on a quiet Mac, 5 paired runs each, median new at most 1.02 times old; a multi-package check's wall time not slower, with its peak thread count and CPU seconds, old against new; each capped tool proven to honour its cap.

Whole release:
- [ ] A quiet Stop keeps its modules and git commands → `tests/test_gate_speed.py::test_stop_with_nothing_changed_starts_no_more_git_commands_than_before` (existing) passes unchanged.
- [ ] A session start compiles no more patterns → `tests/test_gate_speed.py::test_the_session_start_modules_compile_no_more_patterns_at_import` (existing) passes unchanged.
- [ ] A full check gets faster in a multi-package project → N/A — a timing: one full check of the largest local monorepo copy, old against new, 2 forced runs each on a quiet Mac, with scanner and tool start counts.

## Baseline + execution

Result: Passed
Evidence: `origin/develop` 98c65f05a (release 3 merged): GitHub runs `Hard Eng` and `Canary` on the push completed with success (read 2026-12-04 with `gh run list --commit 98c65f05a0c2c1846b683c426302a1b0818300b0`).
Execution: Two builders in sequence (Sonnet high, the implementation role), failing tests first, focused test files only while client threads load the Mac; the full suite, the findings harness and timings once, on a quiet Mac. A fresh GPT 6.2 Sol review on each PR. Release 3 merges to `develop` first.

## Risks + recovery

- A language filter that misses a file type drops rules silently. Recovery: the filter keeps all rules whenever it cannot prove the language set, a test fails when a rule's languages fall outside the filter's table, and the findings harness runs on six projects before merge.
- The thread share could slow a lone check. Recovery: step 2 is its own PR and merges only after the timing proof.

## ux_reference

N/A — no visible change in Hard Eng.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user-facing journey; the changes are proven by tests on real git repositories, the findings harness and timings.
Real service: N/A — no outside service.

Delivery target: Merge
Delivery: Pending — required remote proof.
