# Release 4: make each check, scan and review round cheaper with equal results

Status: Ready

## Outcome + scope

A full check in a multi-package project starts fewer scanners and tool processes and loads fewer rules; the Stop hook stops blocking an agent behind its own running check; a push reuses a pass from an earlier branch point; a failing reviewer stops costing the next review its wait; and one check stops asking for more threads than the Mac has. Every change keeps each finding, gate and review the same. Two step PRs to `develop` (the thread share is its own PR so its timing proof cannot hold the rest), then one release to `main` together with release 3. Non-goals: any queue, lock or load check across processes; reuse of a review or a gate whose inputs changed; a freshness window; moving local checks to CI; a weaker or skipped check.

## Sources + coverage

Sources: maintainer message "remember Performance, speed, O(1), efficiency without regression" read in full; maintainer message "Why s this mac sooo busy right now? Are any of the issues with hard-eng or any of the threads using hard-eng so would that be an issue with hard-eng? Liaise with neon and elt me know and ask advisro too" read in full; maintainer message "Also check this thread as well and liaise with neon as here we did soo many unnecessary checks and compute for things that dont need checks too, do optimisations, work with advisor and neon pls and we need to optimise hard-eng pls" read in full; maintainer message "so from all learnings liaise with advisor and neon and think of optimising it and remember Performance, speed, O(1), efficiency without regression" read in full; maintainer message "yes do all and double check no regressions" read in full.
Also read: a live capture of the busy Mac (load 35 to 88 on 16 cores); five research reports (Gemini 4 Neon twice, Opus, GPT 6.2 Sol, and the busy-Mac report), each with replays over one client thread's history (326 Hard Eng calls in 3.5 days), its 145 review records and 116 screen review records, and 39 saved scan reports from four projects.
Reviewer: Pending — a second reader before the build.
Deliverables: None

- Speed with no regression: In scope — Findings stay equal on real projects
- Scanner rule load: In scope — A security gate loads only the speed rules for the languages in its files
- Root scan rescans Dart packages: In scope — The root scan skips a Dart package that scans itself and keeps its web files
- Repeat Dart tool starts: In scope — One package check reads the Dart tool config once
- Stop blocks behind the agent's own check: In scope — Stop ends the turn when the agent's own full check covers this tree on a host with exit notices
- Push reruns a full check after a pass: In scope — A push to an existing branch reuses a pass from its earlier branch point
- Slow switch from a failing reviewer: In scope — A quota failure moves the next review to another independent reviewer first
- No-op update push: In scope — An update whose remote branch already holds the head skips the push
- Threads beyond the cores in one check: In scope — One check never grants its heavy gates more threads than the Mac has
- Session start cost of new Hard Eng files: In scope — A session start config load makes no more calls than on develop
- Reuse of a full check after plan-only edits: Proposal — not built now: the exact rule qualifies 5 of 59 real full checks (about 3 to 4 minutes in 3.5 days) and needs about 10 input keys; online scan rule packs are fetched at run time, so security would rerun anyway; revisit when the packs are local; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- Review and screen review reuse: Proposal — not built: a replay of all 145 review records found 0 runs with identical reviewer input that the current carry missed, and 8 of the 11 repeated screen reviews already reused their result; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- Review rounds after a clean verdict: Proposal — no rule change: of 58 rounds after a clean verdict, 34 followed code changes, 10 followed decline lines (the reviewer must judge a decline), 7 followed status lines that the build rules already order before the review; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- One shared security scan for all packages: Proposal — not built now: it needs a findings diff on six project layouts with zero missed findings, and it would scan the whole repository on a one-package change; the findings harness built here makes that proof cheap later; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- Duplicate TypeScript compile: Proposal — not built: the project's own compiler can be an older version than the managed one, so dropping either run can miss a version-specific error (an earlier decision kept them apart on purpose); yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- One-pass update merge with forge auto-merge: Proposal — not built now: 0 of 9 observed cases could be proven to have the forge enforce every check Hard Eng waits for; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- UI proof asked on a Hard Eng update: Proposal — no change: the two refusals came from a range bug that the current source already fixes, with a test; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- Agent work outside Hard Eng (repeated full suites in a builder, shell CI poll loops, chained check and review with `;`): Proposal — no Hard Eng change: these were agent choices, and existing rules already say focused tests, background runs and `&&`; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call

## Repository context

Owners:
- Scanner options: `.hooks/hot_paths.py` (`RULES`, `rules_skipping`, `semgrep_options`, `_child_covers_semgrep`, `_covered_semgrep_children`, `_semgrep_child_excludes`, `findings`); rules in `.agents/skills/he/semgrep/performance.yaml`.
- Dart tool calls: `.hooks/decimate_resolved.py` (`printed_config`), `.hooks/dart_boundaries.py` (`validate_dart_boundaries`, `judged_once`, `package_roots`, `leave_out_copies`); the per-check cache `project_files.keep("freshness", ...)`.
- Stop and the pass record: `.hooks/agent_hooks.py` (Stop, `lock_and_pass` use), `.hooks/process_group.py` (`check_lock_file`, `lock_and_pass`, `record_pass`, `covering_minutes`), `.hooks/gate_runner.py` (`check`).
- Pre-push reuse: `.hooks/push_text.py` (`spared`); base-relative rules `.hooks/debt.py` (`require_shrink`, `refuse_new_debt`), `.hooks/comments.py` (`validate_rules`).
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
- Scanner rules: `rules_skipping` writes each gate's temporary rule copy with only the rules whose languages occur in the gate's own target files (the file list `semgrep_options` already holds; the first 256 bytes of each extensionless file for a shebang). It keeps all rules when the gate uses `--no-git-ignore`, when a target is outside the folder, or when a submodule or symlink is in range. Rule ids stay the same (Semgrep prefixes the folder, not the file name). No new tracked file: the filtered copy lives in the temp folder under a content hash, as today. Replay over 39 saved scan reports: 60 rules down to 16 to 20 per gate, 0 rules with a match left out.
- Root scan and Dart packages: a package's own security gate covers the root gate's rules for its folder when every rule set the root adds has no file of its languages in that package; a package that holds such files keeps them in the root scan and only its Dart, Swift and plist files leave it. Only for packages selected in this check, only for standard rule packs, never with `--no-git-ignore`. Replay: 1,789, 185 and 236 Dart files no longer scanned twice in three monorepos, 0 findings lost.
- Findings harness: one script runs the old and new scan layouts on a fixed commit and compares findings by (rule, path, line, message); any finding in the old set and not in the new one fails. Real projects: the three monorepos above, a two-package TypeScript project, Hard Eng itself and the public canary project.
- Dart tool: `validate_dart_boundaries` reads the config through `decimate_resolved.printed_config`, cached per check in `keep("freshness", ...)`, keyed on the folder, the `--config` file bytes, the tool binary path, size and time, every settings file's bytes, `pubspec.yaml` bytes and `DART_DECIMATE_*` variables. `leave_out_copies` skips its second workspace listing when the kept list equals the full list or is empty. Replay on the largest monorepo: 62 tool starts per full check, at least 15 fewer from the shared config read, 0 findings lost.
- Stop: a full, non-partial check writes a tree mark into the lock file after it takes the lock (head, a digest of `git status --porcelain=v2` with untracked files, a digest of each changed file, stage and base). Stop opens the lock file without truncating it. When the mark equals the current tree, the stage covers Stop's need and the base is the default, Stop ends the turn with a notice that names the running check, only on hosts whose shell sends an exit notice (Claude Code, Antigravity); Codex keeps today's block. A free lock costs no new process, import or file read. Replay: 7 of 7 blocks in the client thread become notices, 0 failures unread.
- Pre-push: `spared` accepts a pass record whose base is an ancestor of the push base (one `git merge-base --is-ancestor`, only when the two differ), as Stop's `covering_minutes` already does, and still runs the debt shrink rule and the base-relative comment rules against the push base, because a wider range is not stricter for a rule that compares with the base's own value. Replay: one push from 85 s to about 8 s.
- Reviewer order: one function orders reviewers for `challenge` and `look`. After a confirmed quota, auth or connection failure it records the reviewer, failure kind, time, resolved program and profile under `.git/hard-eng/`; for 600 s (quota) or a shorter command-specific window (connection, timeout) other independent reviewers go first, the delayed one is still tried if they fail, and the same-agent session stays last. A record grants no review. `look` also falls back after a timeout or a missing program instead of ending with no result.
- Update push: `update_pr` skips `git push` only when a successful targeted fetch of the push destination shows the local head; a stale ref or a failed fetch pushes as today.
- Thread share (step 2): inside one check, each gate gets a thread share from the check's own worker count; a security gate with the default job count gets `--jobs` up to its share; `RAYON_NUM_THREADS`, `TOKIO_WORKER_THREADS` and `GOMAXPROCS` are set to the share and never raised above a lower value the user set; a gate alone gets the whole budget. Kept only if a lone check on a quiet Mac is not slower (5 paired runs, median new at most 1.02 times old) and each capped tool honours its cap.
- Config load: release 3 adds tracked files that every session start walks. The release 3 PR offsets them in the same PR; this release adds no tracked file to installed projects, and a count test pins the config load.
Authority: Human-loop: the maintainer said "yes do all and double check no regressions" on 2026-12-04. Commits, pushes and the rebase merge of each step PR into `develop` are covered by the standing approval to merge task PRs when green. The release to `main` follows the release cadence rule, together with release 3.

## Acceptance + steps

Step 1 (`features/speed-release-4/fixes/PLAN.md`):
- [ ] Findings stay equal on real projects → N/A — a findings diff by (rule, path, line, message) of the old and new scan layouts on six real projects, 0 missed findings, recorded in Verification; Semgrep runs only on a quiet Mac.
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
- [ ] A session start config load makes no more calls than on develop → N/A — a count, not a time: Python calls of one `load_groups(root, starting=True)` on an installed fixture project, develop against the branch, recorded in Verification.

Step 2 (`features/speed-release-4/thread-share/PLAN.md`):
- [ ] One check never grants its heavy gates more threads than the Mac has → `tests/test_memory_budget.py::test_one_check_never_grants_its_heavy_gates_more_threads_than_the_mac_has`.
- [ ] A heavy gate alone gets the whole thread budget → `tests/test_memory_budget.py::test_a_heavy_gate_alone_gets_the_whole_thread_budget`.
- [ ] A thread cap never raises a lower cap the user set → `tests/test_memory_budget.py::test_a_thread_cap_never_raises_a_lower_cap_the_user_set`.
- [ ] A custom scanner job count is kept and counted → `tests/test_memory_budget.py::test_a_custom_scanner_job_count_is_kept_and_counted`.
- [ ] A lone check is not slower → N/A — a timing: a full check of Hard Eng and of a two-package project on a quiet Mac, 5 paired runs each, median new at most 1.02 times old; a multi-package check's peak thread count and CPU seconds, old against new; each capped tool proven to honour its cap.

Whole release:
- [ ] A quiet Stop keeps its modules and git commands → `tests/test_gate_speed.py::test_stop_with_nothing_changed_starts_no_more_git_commands_than_before` (existing) passes unchanged.
- [ ] A session start compiles no more patterns → `tests/test_gate_speed.py::test_the_session_start_modules_compile_no_more_patterns_at_import` (existing) passes unchanged.
- [ ] A full check gets faster in a multi-package project → N/A — a timing: one full check of the largest local monorepo copy, old against new, 2 forced runs each on a quiet Mac, with scanner and tool start counts.

## Baseline + execution

Result: Passed
Evidence: `origin/develop` 22c086181: GitHub runs `Hard Eng` and `Canary` on the push completed with success (read 2026-12-03 with `gh run list --commit 22c08618129727090effaf3123874b85f4a2b2e0`).
Execution: Two builders in sequence (Sonnet high, the implementation role), failing tests first, focused test files only while client threads load the Mac; the full suite, the findings harness and timings once, on a quiet Mac. A fresh GPT 6.2 Sol review on each PR. Release 3 merges to `develop` first.

## Risks + recovery

- A language filter that misses a file type drops rules silently. Recovery: the filter keeps all rules whenever it cannot prove the language set, a test fails when a rule's languages fall outside the filter's table, and the findings harness runs on six projects before merge.
- A Stop notice on a host that sends no exit notice would leave a failure unread. Recovery: Codex keeps the block; an agent case on both hosts proves the notice path wakes the agent.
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
