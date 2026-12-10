# Cleanup removes merged, clean, idle worktrees by itself

Status: Draft
Follow-up: None — the five causes of issue #1132 are all fixed here; the parked tidy branch is a separate decision, named under Repository context.

## Outcome + scope

Hard Eng removes merged, clean, idle worktrees in every project, with no person and no ship step. A worktree counts as merged when a long-lived branch holds all of its changes, whatever the merge shape. Regenerable caches and byte-equal copies of the main checkout's files no longer keep a worktree, and a clean submodule no longer keeps one. The tidy starts in the background after `ship --stage merge` and once a day from the session start background job. Non-goals: the hook files of other builders (#1100, #1053); remote branch deletion; a project whose update is blocked gets no session-start run, which is reported as a limit.
Journeys: N/A — no product user journey; this is an agent tool command.

## Sources + coverage

Sources: hard-eng issue #1132, read in full; the task owner's message 1, the brief, read in full
Reviewer: Pending
Deliverables: None

- #1132 cause 1, nothing runs cleanup outside a task's ship: In scope — Ship merge starts the tidy in the background, and the session job runs it once a day for each repository
- #1132 cause 2, a branch with no own commits stays: In scope — A worktree with no commits of its own is removed when it is idle and clean
- #1132 cause 2, a detached worktree stays: In scope — A detached worktree whose commit a long-lived branch holds is removed
- #1132 cause 2, a squash merge or a conflict-changed rebase merge stays: In scope — A squash merged branch is removed
- #1132 cause 2, a branch merged into a second long-lived branch stays: In scope — A branch merged into the integration branch is removed
- #1132 proposal 1, the forge reports a merged PR whose head equals HEAD: In scope — A branch whose merged pull request head equals HEAD is removed
- #1132 cause 3, any ignored file counts as work: In scope — A worktree that holds only regenerable ignored folders is removed
- #1132 proposal 2, an ignored file byte-equal to the main checkout's copy: In scope — An ignored file equal to the main checkout's copy does not keep the worktree
- #1132 proposal 2, any other ignored file keeps the worktree and the output names it: In scope — An unknown ignored file keeps the worktree and the output names it
- #1132 cause 4, submodules, code and rule text disagree: In scope — A clean submodule worktree is removed, forced only after a fresh status check
- #1132 proposal 3, force only for git's refusal, right after a fresh status check: In scope — A submodule with work, or work that appears after the plan, keeps the worktree
- #1132 proposal 4, no hook gets slower: In scope — Logic: the session hook adds no foreground work
- #1132 proposal 4, keep the read-only plan, print what stayed and why: In scope — The plan prints what stayed and why
- #1132 proposal 5, a running process, a recent session or uncommitted work keeps a worktree: In scope — Uncommitted work, a running process, a recent session or a lock keeps the worktree
- #1132 acceptance, the stay case of an unknown ignored file: In scope — An unknown ignored file keeps the worktree and the output names it
- #1132 acceptance, no hook timing change: In scope — Logic: the session hook adds no foreground work
- #1132 cause 5, one base branch: Proposal — the long-lived set is the policy base, the branch `origin/HEAD` names and the base that ship passes, because the shipping policy holds only `base`; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #1132 cause 5, the 24-hour idle window: Proposal — unchanged, because the brief keeps it: a worktree stays when a recent session uses it; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Task owner's message 1, rule text and code say the same: In scope — Rule text and code say the same about submodules and ignored files
- Task owner's message 1, new stay cases of "no own commits" and "detached": In scope — A worktree on a long-lived branch, in a paused rebase, or whose HEAD log names commits that nothing holds stays
- Task owner's message 1, a branch with work that no long-lived branch holds: In scope — A branch with work that no long-lived branch holds stays

## Repository context

Owners: `.hooks/worktree_cleanup.py` (the plan and the apply of a tidy: `merged`, `_keep_reason`, `plan_tidy`, `apply_plan`); `.hooks/ship_actions.py` (`checkout_work`, `submodule_work`, which hold the work test and are at the 1000-line limit, so the first commit moves them to `.hooks/checkout_work.py`); `.hooks/stale_updates.py` (`tidy`, run by `update_runner.run_update` in the session start background job; its `Tidy` class owns the merge-tree test in a scratch repository, the cached forge answers and the rescue refs); `.hooks/tidy_guards.py` (idle, open file and rescue helpers).
Same cause: two tidies exist, `worktree_cleanup.tidy` (ship) and `stale_updates.tidy` (session). The branch `feature/session-start-tidy-worktrees` (51 commits, never in develop) once held a worktree removal in `Tidy`; it was split off on 2026-11-18 and is not imported here. This change makes `worktree_cleanup` the one owner of worktree removal and lets `Tidy` call it.
Single source: the merge-tree test exists once, in `tidy_guards`; `Tidy.content_merged` calls it. The ignored-file test exists once, in `checkout_work`; ship cleanup and the tidy both read it.
Limit: a project whose update is blocked (no installed source revision, such as this repository) gets no session-start tidy, because `start_update` returns before it starts the background job. The after-merge start covers it.

## Decisions + authorization

Blockers: Reviewer: Pending — the task owner starts the second reader; the plan becomes Ready after its round
Handoff: Clarification
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)

## Acceptance + steps

- [ ] A worktree with no commits of its own is removed when it is idle and clean → `tests/test_worktree_merged.py::test_a_worktree_with_no_own_commits_is_removed`
- [ ] A detached worktree whose commit a long-lived branch holds is removed → `tests/test_worktree_merged.py::test_a_detached_merged_worktree_is_removed`
- [ ] A squash merged branch is removed → `tests/test_worktree_merged.py::test_a_squash_merged_branch_is_removed`
- [ ] A branch merged into the integration branch is removed → `tests/test_worktree_merged.py::test_a_branch_merged_into_the_integration_branch_is_removed`
- [ ] A branch whose merged pull request head equals HEAD is removed → `tests/test_worktree_forge.py::test_a_branch_whose_merged_pull_request_head_equals_head_is_removed`
- [ ] A branch with work that no long-lived branch holds stays → `tests/test_worktree_merged.py::test_a_branch_with_unmerged_work_stays`
- [ ] A worktree on a long-lived branch, in a paused rebase, or whose HEAD log names commits that nothing holds stays → `tests/test_worktree_merged.py::test_a_worktree_on_a_long_lived_branch_stays`, `tests/test_worktree_merged.py::test_a_worktree_in_a_paused_rebase_stays`, `tests/test_worktree_merged.py::test_commits_that_only_the_head_log_names_keep_the_worktree`
- [ ] A worktree that holds only regenerable ignored folders is removed → `tests/test_worktree_ignored.py::test_a_worktree_with_only_regenerable_folders_is_removed`
- [ ] An ignored file equal to the main checkout's copy does not keep the worktree → `tests/test_worktree_ignored.py::test_an_env_copy_equal_to_the_main_checkout_is_removed`
- [ ] An unknown ignored file keeps the worktree and the output names it → `tests/test_worktree_ignored.py::test_an_unknown_ignored_file_keeps_the_worktree_and_is_named`
- [ ] A cache-named folder with no manifest or cache tag beside it keeps the worktree → `tests/test_worktree_ignored.py::test_a_cache_named_folder_without_its_manifest_stays`
- [ ] A clean submodule worktree is removed, forced only after a fresh status check → `tests/test_worktree_submodules.py::test_a_clean_submodule_worktree_is_removed`
- [ ] A submodule with work, or work that appears after the plan, keeps the worktree → `tests/test_worktree_submodules.py::test_a_submodule_with_work_keeps_the_worktree`, `tests/test_worktree_submodules.py::test_work_that_appears_after_the_plan_keeps_the_worktree`
- [ ] Uncommitted work, a running process, a recent session or a lock keeps the worktree → `tests/test_worktree_cleanup.py::test_uncommitted_work_keeps_the_worktree`, `tests/test_worktree_cleanup.py::test_a_running_process_keeps_the_worktree`, `tests/test_worktree_cleanup.py::test_a_recent_session_keeps_the_worktree`, `tests/test_worktree_cleanup.py::test_a_locked_worktree_stays`
- [ ] The plan prints what stayed and why → `tests/test_worktree_cleanup.py::test_the_plan_names_what_stayed_and_why`
- [ ] Ship merge starts the tidy in the background, and the session job runs it once a day for each repository → `tests/test_worktree_background.py::test_ship_merge_starts_the_tidy_in_the_background`, `tests/test_worktree_background.py::test_the_session_job_tidies_once_a_day`
- [ ] Rule text and code say the same about submodules and ignored files → N/A — rule text: `tests/test_skill_links.py`, the Writing Great Skills Reader, one Claude and one Codex `tests/agent_checks.py --judge` case
- [ ] Logic: the session hook adds no foreground work → N/A — counted, not a test: the real session hook entry, base and head, process starts, imports and file opens

## Baseline + execution

Result: Pending
Evidence: Base develop `491e4afc3`. Each red test comes in its own commit before its fix.
Execution: one builder; the first commit moves `checkout_work` and `submodule_work` out of `ship_actions.py`, the second moves the merge-tree test to its one owner, then red and green pairs in the order of the acceptance lines.

## Risks + recovery

A merged test that is too wide removes a worktree that holds work. Each new shape has a stay test beside it: a long-lived branch, a paused rebase, commits only the HEAD log names, a changed submodule. Every removal runs a fresh status read right before its commands, and the removal names its commits by rescue refs first. Recovery: revert the commits; a removed worktree comes back from its rescue refs within 30 days.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — agent tool command with no user journey; the tests build real git repositories with real worktrees and a real submodule.
Real service: N/A — no deployed service; the forge answer is a fixed reply at the `gh` boundary.
AI calls: N/A — the change adds no AI call.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
