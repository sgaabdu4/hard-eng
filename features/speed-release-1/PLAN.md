# Remove repeat CI rounds that installed projects lose to Hard Eng

Status: Complete

## Outcome + scope

Look records and captures stay valid across a rebase. Hard Eng reuses a clean linked update worktree as specified in [issue #1362](../guard-trust-and-update/PLAN.md). GitLab jobs carry Bun, a push names every missing record at once, push copies avoid filling disks, one commit gets one freshness answer per UTC day, and ship's Git fetch fits large repositories. New checks, agent hook changes, CI template work beyond issue 852 and the UI motion work in issue 851 belong outside this release.

## Sources + coverage

Sources: maintainer request in this session (2026-12-03, "go" on release 1 of the reported plan) read in full; public issue 852 read in full; the session's findings list built from three client threads, read in full.
Reviewer: A second reader read only the request, issue 852, the findings list and this plan: 18 items checked; 1 missing (issue 852 asks for a test that ties the job's tool list to the Bun need of the check), now added under E; 3 additions no source named (capture freshness, the `ui_library` key, the update sweep of the visible temp root), kept as parts of the approved "update churn" and "remove old push copies" items and named in the report to the maintainer; the push-copy sweep cost is now stated under Risks.
Deliverables: None

- Review record carried across a Hard Eng-only rebase: Proposal — moved to a later release, rule not loosened: on one installed project the strict carry rule fires on 3 of 12 recent updates, because most updates change review inputs; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call.
- Open update PR restarted by a newer release (K5): Proposal — dropped: shipping is blocked by any newer verified release, so holding the PR saves no CI run; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call.
- Look records lost after a rebase: In scope — A clean look record carries to the rebased head of its branch and the look check passes
- Captures made stale by Hard Eng updates: In scope — A change to `bun_reach.py` keeps the carried capture
- Merged update worktree freed by hand: In scope — After a merged update, a clean linked update worktree is detached and the next release builds
- `ui_library` missing after an update: Proposal — not built: of the installed projects on this Mac, none lacks the key while its release reads it (the projects on newer releases already hold it; older ones read no key), so the fix would fire 0 times and it needed a new setup option; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- Issue 852, GitLab job without Bun: In scope — The GitLab job installs Bun for a docs-only change, a Python-only project and a pinned Bun, with no second Bun
- Refused GitLab upload hint: Proposal — moved to its own PR after this release: its proof needs a real GitLab run, and GitLab refuses requests from this machine until the rate limit resets; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- Pushes refused one record at a time: In scope — A push with both records missing names both in one refusal
- Commit warning missing on CI-only pushes: In scope — A CI-only push warns near the commit cap and still passes
- Push copies filling the disk: In scope — A new push copy removes copies whose owner ended and keeps live or starting ones
- Freshness flips on one commit: In scope — A release that turns two days old during the day keeps its verdict until 00:00 UTC
- Bun freshness on the day floor: Proposal — not built; Bun stays on the live clock: real `bun outdated` on 14 packages changes its Latest column with the age value even with no release in the age band, so a day-floored age would still flip during the day; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- Ship git fetch on large repositories: In scope — Both fetches get a 120 s limit; other git calls keep 30 s

## Repository context

Owners:
- Look records: `.hooks/look_records.py` (`_newest_earlier`, `of_branch`, `branch_heads`); capture freshness: `.hooks/capture_fresh.py` (`TAKING_FILES`).
- Update: `.hooks/update_runner.py` (`build_update`, `merged_update`), `.hooks/update_pr.py` (`fix_steps`).
- GitLab: `.hooks/gitlab_ci.py` (`IMPACT_TOOLS_LINE`).
- Push: `.hooks/ship_actions.py` (`check_pushes`, `snapshot`, `remote_base`), `.hooks/push_text.py` (`push_text_checks`), `.hooks/change_size.py` (`commit_note`), `.hooks/gate_runner.py` (`check_command`, `managed_command`), `.hooks/stale_updates.py` (`sweep_temporary`).
- Freshness: `.hooks/freshness.py` (`stale_dependencies`, `pub_waiting`, `bun_waiting`), `.hooks/tool_setup.py` (`release_cutoff`).
- Ship git: `.hooks/shipping.py` (`git`, `_GIT_TIMEOUT`, `_remote_base`).
Same cause: Proof lost on rebase has three owners: the review record per revision (later release, see coverage), look records via `on_branch`, and capture freshness via `TAKING_FILES`. The look carry already keys on content (`look_records.py` `carried_record`); only its branch test is wrong. The day-floored cutoff already exists for tool installs (`tool_setup.release_cutoff`); freshness reuses it.
Single source: Release cutoff: one owner, `tool_setup.release_cutoff`; `freshness.cutoff_moment` reads it as a time for tool installs, the CI Bun choice (`ci_jobs.bootstrap_bun`) and `freshness.py` (Bun and Poetry keep their own live-clock ages: stated limits). Bun version for CI: the impact output `bun` with `latest` fallback, same as GitHub. Searched `.hooks` for `datetime.now(UTC) - ` and `RELEASE_AGE_SECONDS`; Poetry's `POETRY_SOLVER_MIN_RELEASE_AGE` is a solver setting with no cutoff value to share (stated limit).

## Decisions + authorization

Blockers: None
Handoff: None
Decisions (mine, per the maintainer's standing rule that Hard Eng design is Claude's call):
- `TAKING_FILES` drops only `bun_reach.py`; `tool_setup.py` holds the browser package and its release age, so it stays. This release leaves `tool_setup.py` byte-equal to develop, so it adds no capture-file change of its own. A capture whose `TAKING_FILES` already match develop stays valid; one from an older release with a different file stays stale, as before.
- `--negotiation-tip` is not added: unmeasured.
Authority: Human-loop: the maintainer said "go" on 2026-12-03 to build release 1 of the reported plan. Commits, the push and the rebase merge of this task PR into `develop` are covered by the maintainer's standing approval to merge task PRs when green (2026-09) and the request to stop asking. The release from `develop` to `main` is a separate step under the release cadence rule.

## Acceptance + steps

B. Look records after a rebase:
- [x] A clean look record carries to the rebased head of its branch and the look check passes → `tests/test_look_carry.py::test_a_clean_look_record_carries_to_the_rebased_head_of_its_branch` (fails on the base).
- [x] A record of another branch does not carry → `tests/test_look_carry.py::test_a_look_record_of_another_branch_does_not_carry`.

C. Capture freshness:
- [x] A change to `bun_reach.py` keeps the carried capture → `tests/test_capture_freshness.py::test_a_bun_reach_change_keeps_the_carried_capture`.
- [x] Every hook file a capture reaches is in `TAKING_FILES` or the named install-only set → `tests/test_capture_freshness.py::test_the_taking_files_are_the_hook_files_that_run_in_a_capture` (changed).

D. Update worktree:
- [x] After a merged update, a clean linked update worktree is detached and the next release builds → N/A — #1362 replaced detachment with reuse. See [the original test](https://github.com/sgaabdu4/hard-eng/blob/d35dc24714ecc4050f6227c885eb941689411cd9/tests/test_update_worktree.py#L52).
- [x] An unmerged clean update worktree is still refused → N/A — #1362 replaced this refusal when another branch holds the fix. See [the original test](https://github.com/sgaabdu4/hard-eng/blob/d35dc24714ecc4050f6227c885eb941689411cd9/tests/test_update_worktree.py#L18).

E. GitLab job (issue 852):
- [x] The GitLab job installs Bun for a docs-only change, a Python-only project and a pinned Bun, with no second Bun → `tests/test_gitlab_ci.py::test_gitlab_job_installs_bun_for_docs_only_python_and_pinned_changes`.
- [x] Every tool list the GitLab job can choose holds the Bun that `tool_setup.mise_launcher` needs → `tests/test_gitlab_ci.py::test_every_gitlab_tool_list_holds_the_bun_that_mise_launcher_needs`.

F. Push refusals:
- [x] A push with both records missing names both in one refusal → `tests/test_pre_push_look.py::test_pre_push_lists_missing_review_and_look_records_in_one_refusal`.
- [x] A dirty tree still names only the review → `tests/test_pre_push_look.py::test_pre_push_names_only_the_review_when_the_tree_is_dirty`.
- [x] A CI-only push lists every failed record at once → `tests/test_push_check.py::test_left_to_ci_push_lists_every_failed_record_in_one_refusal`.
- [x] A CI-only push warns near the commit cap and still passes → `tests/test_push_check.py::test_a_ci_push_warns_when_the_branch_nears_the_commit_cap`.

G. Push copies:
- [x] A new push copy removes copies whose owner ended and keeps live or starting ones → `tests/test_storage_hygiene.py::test_new_push_copy_removes_copies_whose_owner_process_ended`.
- [x] The update sweep scans the visible temp root when TMPDIR is hidden → `tests/test_storage_hygiene.py::test_sweep_temporary_scans_visible_temp_root_when_tmpdir_is_hidden`.

H. Freshness:
- [x] A release that turns two days old during the day keeps its verdict until 00:00 UTC → `tests/test_freshness_cutoff.py::test_a_release_that_turns_two_days_old_mid_day_keeps_its_verdict_until_utc_midnight`.

I. Ship git:
- [x] Both fetches get a 120 s limit; other git calls keep 30 s → `tests/test_shipping_delivered.py::test_delivered_fetch_gets_its_own_longer_limit`.

Whole change:
- [x] A quiet Stop and a session start load no more modules, compile no more patterns and keep their time → `tests/test_gate_speed.py::test_stop_with_nothing_changed_starts_no_more_git_commands_than_before` and `tests/test_gate_speed.py::test_the_session_start_modules_compile_no_more_patterns_at_import` (existing) pass unchanged; timed comparison in Verification. `failures.py`, `polling.py` and `previews.py` are unchanged. Stated limit: when a decision record fails, the record checks now go on to the attribution and requirement checks so one refusal names every fault; that failure path loads the same two modules and patterns a passing Stop already loads.

## Baseline + execution

Result: Passed
Evidence: `origin/develop` f5cb98014: GitHub check runs `hard-eng`, `canary` and every `hard-eng-tests` shard completed with success (read 2026-12-03 with `gh api repos/sgaabdu4/hard-eng/commits/f5cb98014/check-runs`).
Execution: Two builders (Sonnet, high, the Claude implementation role; two at most because client builders share this Mac) in separate worktrees from the plan commit, no shared files: builder 1 = B, C, D, E; builder 2 = F, G, H, I. Each wrote the failing test first, ran its focused tests and the static gates, and committed. Two fix builders then repaired the first review's points; I repaired the second review's point. Combined on `fix/speed-release-1`; three independent review rounds (GPT 6.2 Sol), the last clean.

## Risks + recovery

- Freshness floor: a due release can wait up to 24 h, and a run across 00:00 UTC can still flip. Same rule tool installs already use.
- Worktree detach: a session on a clean merged update branch loses the branch name; no files are lost.
- GitLab: one more tool install per job; measured in the job image, Bun installs beside uv (2 tools in 7.1 s against 4.6 s for uv alone).
- Push-copy sweep cost: it lists only the push-copy folder and tries one non-blocking file lock per entry; no git call unless it removed a copy. Measured on a loaded Mac: empty folder 0.05 ms, three live copies 0.09 ms, one small ended copy removed plus `git worktree prune` 13.5 ms; a full-size dead copy costs one removal of its files, once (not timed). The code lives in `tidy_guards.py`, so installed projects load no new hook file (config load file count equal to `origin/develop`).
- Push-copy sweep safety: a removal error is ignored and never fails the push. A copy whose owner was killed may still have child processes writing in it; the sweep removes the folder under them, which ends only work of a push that is already dead.
- GitLab duplicate Bun: the job's Python line now prints the final tool list, SDK tools first, then `EXTRA_SDK_TOOLS` with any extra Bun dropped, so mise gets one Bun and a project pin wins over the issue 852 workaround (`EXTRA_SDK_TOOLS=bun@latest`). A real `mise install` and `mise exec` with a duplicate Bun and with two Bun versions both passed before this, and the first listed version won.

## ux_reference

N/A — no visible change; the work is in hooks, ship and generated CI text.

## Verification

Result: Passed
Evidence: Hook timing, develop hooks against branch hooks in two fixture repositories, compiled, two sets of 61 alternating runs on the final code: quiet Stop median 61.6 ms against 60.3 ms and 61.5 ms against 61.6 ms, session start 62.1 ms against 61.7 ms and 61.1 ms against 60.9 ms; modules loaded equal (102 and 116, none added or removed); Python calls 44,547 against 44,548 at Stop (one call from the cutoff helper layer). `.hooks/tool_setup.py` is byte-equal to `origin/develop`: `freshness.cutoff_moment` reads `tool_setup.release_cutoff`, the push-copy folder lives in `tidy_guards.py` and `PUSH_REF` in `push_text.py`, so this release adds no capture-file change; a capture taken from an older release with different `TAKING_FILES` stays stale, as before. A first version passed the base tip as a new `check --target` option, which added 25 calls to every session start through the argument parser; it now passes the tip in the push check's environment instead. Every changed test file plus the hook speed, cleanup, update and plan suites: 822 passed after the first fix round; the push suites (236 tests, including `tests/test_gate_speed.py`) passed after the last fix. `python3 .hooks/hard-eng.py check --base origin/develop --plan-stage Ready --static` passed on the final code. The privacy grep of the diff and commit messages found no private name or local path. Config load of this repository: `.hooks` and `.agents` tracked file count equal to `origin/develop` (310), so installed projects load no new hook file. Escaped bugs (issue 852 and the look record branch test): `tests/test_gitlab_ci.py::test_every_gitlab_tool_list_holds_the_bun_that_mise_launcher_needs` and `tests/test_look_carry.py::test_a_clean_look_record_carries_to_the_rebased_head_of_its_branch` each failed on `origin/develop` before the fix. Limits: Bun and Poetry freshness keep the live clock; a run across 00:00 UTC can still flip; a full-size dead push copy removal was not timed; no gitlab.com pipeline ran.
E2E: N/A — no user-facing journey; the changed paths are hooks, ship and generated CI text, proven by the tests above on real git repositories.
Real service: Passed — GitHub releases API: `ci_jobs.bootstrap_bun` read the 5 real Bun releases with the day-floored cutoff (2026-12-01 00:00 UTC) and chose 1.4.5, the same version the live-clock rule chose that day. Bun download host and the GitLab job image: the generated GitLab job script, run for a docs-only change in `python:3.12-bookworm` with real downloads, installed only `uv` and `bun@1.4.5` (2 tools in 7.1 s, uv alone 4.6 s), then gitleaks through the Bun-backed installer, and both secret scans passed (exit 0). A real gitlab.com pipeline was not run: gitlab.com refused this machine's requests (rate limit) at the time.
Retro: Failed checks: file length over 1000 lines (builders, three times), copied code (builders and me, three times) and one types finding → None — the existing static checks in the builder brief caught each before any push. Review round 1 corrections: live push copy swept by age → `tests/test_storage_hygiene.py::test_update_sweeps_keep_an_old_push_copy_whose_owner_lock_is_held`; shared `/tmp` folder → `tests/test_storage_hygiene.py::test_a_push_copy_folder_that_another_account_owns_does_not_stop_this_account`; two Bun versions → `tests/test_gitlab_ci.py::test_gitlab_job_keeps_the_pinned_bun_when_the_issue_852_workaround_is_set`; look record from another checkout → `tests/test_look_carry.py::test_a_look_record_carries_when_a_rebased_branch_is_pushed_by_name_from_another_checkout`; pruned owner breaking the batch → `tests/test_look_carry.py::test_a_look_record_of_a_pruned_commit_does_not_stop_the_batched_check`; one-at-a-time push failures → `tests/test_push_text_checks.py::test_left_to_ci_push_lists_the_plan_stage_and_each_invalid_record_together`; weak look test → `tests/test_pre_push_look.py::test_pre_push_lists_missing_review_and_look_records_in_one_refusal` (now seeds captures and names both records); silent single-branch warning → `tests/test_push_text_checks.py::test_a_ci_push_warns_in_a_single_branch_clone_from_the_base_it_was_given`; wrong cutoff words → `tests/test_freshness_cutoff.py::test_the_passing_summary_names_the_cutoff_that_the_verdict_used`; mocked real-service proof → HE-REAL-SERVICE-RUN, the existing rule; the real runs on the Real service line are its proof here. Round 2 (follow-up single-branch warning) → `tests/test_push_text_checks.py::test_a_follow_up_ci_push_warns_from_the_target_tip_not_the_push_base` and `tests/test_push_check.py::test_a_follow_up_ci_push_names_the_base_tip_for_the_commit_warning`. Rounds 4 and 5 (plan claims: a self-referring gate line, an unmeasured hook speed claim, an unscoped module claim) → the plan lines were corrected and the hook timing above was measured. Advisor corrections (the review carry fires on 3 of 12 updates; the `ui_library` fix fires 0 times) → None — measured before build, both moved out. Escaped bugs 852 and the look record branch test → the two tests named in Evidence, each failing on `origin/develop`.

Delivery target: Merge
Delivery: Pending — required remote proof.
