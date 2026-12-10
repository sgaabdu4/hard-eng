# Cleanup removes merged, clean, idle worktrees by itself

Status: Complete
Follow-up: None — causes 1 to 4 and the base branch half of cause 5 are fixed here; the 24-hour window stays by the Proposal row; the parked tidy branch is a separate decision, named under Repository context.

## Outcome + scope

Hard Eng removes merged, clean, idle worktrees in every project, with no person and no ship step. A worktree counts as merged when a long-lived branch holds all of its changes, whatever the merge shape. Regenerable caches and byte-equal copies of the main checkout's files no longer keep a worktree, and a clean submodule no longer keeps one. The tidy starts in the background after `ship --stage merge` and once a day from the session start background job. Non-goals: the hook files of other builders (#1100, #1053); remote branch deletion; a GitLab merge request into a branch other than the base (the forge test asks for the base only there). A project whose update is blocked, locked or stopped gets no session-start run, which is reported as a limit.
Journeys: N/A — no product user journey; this is an agent tool command.

## Sources + coverage

Sources: hard-eng issue #1132, read in full; the task owner's message 1, the brief, read in full; the task owner's message 2, read in full; the task owner's message 3, read in full; the task owner's message 4, read in full; the common builder rules file that message 1 binds, read in full; the output of the two `challenge --local` rounds of this change, read in full
Reviewer: round 1: a second reader read the sources and the plan at 597ef6788 and returned Not ready, 13 items, all plan text; repaired at 6431d67be. Round 2: the closing reader on the change returned Not ready, 6 items, all repaired at fa05bcf3e; the task owner checked the repair diff and found all 6 repaired (message 4).
Deliverables: None
Review declined: the background start runs the script of the checkout that ran ship, so a coordinator with an old shipping base can read another policy than the task .hooks/update_runner.py:974 .hooks/gate_runner.py:60 tests/test_worktree_background.py:98 :: both checkouts are one repository that shares the origin and the default branch, a base migration is a rare one-off, and the tidy only keeps more when a base is missing
Review declined: the daily run reads the cached default branch tip, which stays old until another command fetches it .hooks/stale_updates.py:217 .hooks/worktree_cleanup.py:71 tests/test_worktree_merged.py:146 :: an old tip only keeps a worktree longer and never removes work, and the brief forbids a new network call on a hook path
Review declined: an ignored folder that a declared report path sits in is exempt as a whole .hooks/worktree_cleanup.py:205 .hooks/worktree_cleanup.py:279 :: the check writes its reports into that folder by definition, and a task that saves its own notes there is not a case the brief names
Review declined: an ignored file inside a folder is named by its top folder in the output .hooks/worktree_cleanup.py:182 .hooks/worktree_cleanup.py:267 .hooks/worktree_cleanup.py:279 :: Git lists an ignored folder as one entry, and the output names that entry, which holds the file; listing each file of a build folder would flood the line
Review declined: the launcher after a merge runs the whole tidy, not only the worktree sweep .hooks/deliver.py:182 .hooks/stale_updates.py:734 :: the brief says to start the tidy after ship merge, and the session job already runs the same tidy once a day, so no step is new
Review declined: a second scratch repository is made when the merge proof needs one .hooks/worktree_cleanup.py:310 .hooks/stale_updates.py:239 :: it is one temporary bare repository on the background path, and sharing it would pass the scratch folder through the planner for no change in result

- #1132 cause 1, nothing runs cleanup outside a task's ship: In scope — Ship merge starts the tidy in the background, and the session job runs it once a day for each repository
- #1132 cause 2, a branch with no own commits stays: In scope — A worktree with no commits of its own is removed when it is idle and clean
- #1132 cause 2, a detached worktree stays: In scope — A detached worktree whose commit a long-lived branch holds is removed
- #1132 cause 2, a squash merge or a rebase merge whose patch a conflict changed stays: In scope — A squash merged branch, or a rebase merged branch whose patch a conflict changed, is removed
- #1132 cause 2, a branch merged into a second long-lived branch stays: In scope — A branch merged into the integration branch or the default branch is removed (long-lived set: Proposal row '#1132 cause 5, one base branch')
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
- #1132 cause 5, the 24-hour idle window: Proposal — the idle window stays 24 hours; no source sets its length, and the brief says only "a recent session"; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Task owner's message 1, rule text and code say the same: In scope — Rule text and code say the same about submodules and ignored files
- #1132 Proposal 1, safety of the wider merged test: Proposal — a worktree on a long-lived branch, in a paused rebase, or whose HEAD log names commits that nothing holds stays, so that the wider test removes no work; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #1132 Proposal 1, a branch with work that no long-lived branch holds: In scope — A branch with work that no long-lived branch holds stays
- #1132 Proposal 1, the forge test on GitLab: Proposal — on GitLab the forge test asks for the base only, so a merge request into another long-lived branch is found only by the merge-tree and cherry tests; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Task owner's message 1, Goal, in every project: Proposal — a project whose update is blocked, or whose update run is locked or stopped, gets no session-start tidy; the after-merge start covers it; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Task owner's message 1, scope 2, cache forms come from the project's own manifests and tools, never a project-specific list: In scope — A cache-named folder with no manifest or cache tag beside it keeps the worktree
- #1132 Proposal 2, Hard Eng's own files never count: In scope — A file Hard Eng placed does not keep the worktree
- Task owner's message 1, scope 1, existing forge helpers and no new network call on a hook path: In scope — The forge check uses the existing cached helpers and adds no network call to a hook
- #1132 Proposal 1, merge-tree gives the branch's tree: In scope — A squash merged branch, or a rebase merged branch whose patch a conflict changed, is removed
- #1132 Proposal 1, git cherry shows no + line: In scope — A rebase merged branch is removed
- Task owner's message 2, item 1, the repairs in plan commits of their own: In scope — Each plan repair is in a plan commit of its own
- Task owner's message 2, item 4, the count at base 491e4afc3 and at head: In scope — Logic: the session hook adds no foreground work
- Task owner's message 3, item 1, the repairs in plan commits of their own: In scope — Each plan repair is in a plan commit of its own
- Task owner's message 3, item 4, a test for each cache form and a GitHub and a GitLab forge test, red first: In scope — A worktree that holds only regenerable ignored folders is removed
- Common rules, Hard Eng is repo-agnostic, test rows cover each language and forge: In scope — A worktree that holds only regenerable ignored folders is removed
- Common rules, Hard Eng is repo-agnostic, test rows cover each language and forge, the forge test: In scope — A branch whose merged pull request head equals HEAD is removed on GitHub and on GitLab
- Task owner's message 4, set the plan to Ready after the repair diff check: In scope — The plan is Ready after the task owner's repair diff check
- Task owner's message 1, no push, no PR: In scope — The builder hands back with no push and no PR; the task owner ships
- Task owner's message 1, do not touch the files of two running builders: In scope — No file of #1100 or #1053 changes
- Task owner's message 1, each red test in its own commit before its fix: In scope — Each red test is in its own commit before its fix
- Task owner's message 1, real git repositories, real worktrees, a real submodule, no mocks of git: In scope — The tests build real git repositories with real worktrees and a real submodule, with no mocks of git
- Task owner's message 1, the order of gates: In scope — The Complete check runs with `--base origin/develop` after the focused tests, the static gates through `check`, one `challenge --local` round and one closing round
- Task owner's message 1, hand back at about 60 commits: In scope — The builder hands back at about 60 commits
- Task owner's message 1, the report contents: In scope — The report names head, commit count, each test and check, hook counts before and after, and what was not checked
- Challenge round 1, `git cherry` skips merge commits: In scope — An edit made in a merge commit keeps the worktree
- Challenge rounds 1 and 2, the forge destination: In scope — A pull request merged only into another branch keeps the worktree, and branch deletion asks about the base alone
- Challenge round 2, a detached head: In scope — A detached worktree at the head of a merged pull request is removed
- Challenge round 1, open files: In scope — A process that holds a file open keeps the worktree
- Challenge round 1, rescue refs and reftable storage: In scope — A removed worktree leaves a rescue ref, and a repository with reftable storage keeps every worktree
- Challenge rounds 1 and 2, submodule logs, stashes and names: In scope — A submodule commit that only its log names, or a stash in a deinitialized submodule, keeps the worktree
- Challenge round 1, the explicit cleanup step: In scope — Ship cleanup forces the removal only for a worktree with submodules
- Challenge round 1, the tidy start and its log: In scope — The tidy starts when the proof of a sent merge is still pending, and its log stays outside the checkout
- Challenge round 3, a nested submodule: In scope — A deinitialized nested submodule that keeps a stash keeps the worktree
- Task owner's message 8, the hook work count for a hook change: In scope — The hook work count of the four hook entries shows no more imports, file opens, process starts or regex compiles than develop
- Challenge round 1, status reads and a Next.js build folder: In scope — A Next.js build folder, a name that Git quotes, and the index read of a kept worktree
- Challenge round 1, images in the unattended sweep: In scope — The sweep that runs with no ship step plans no image removal

## Repository context

Owners: `.hooks/worktree_cleanup.py` (the plan and the apply of a tidy: `merged`, `_keep_reason`, `plan_tidy`, `apply_plan`); `.hooks/ship_actions.py` (it held `checkout_work` and `submodule_work`, the work test, and is at the 1000-line limit, so they moved to `.hooks/worktree_cleanup.py`; the merged and work tests were first two modules, merged back into `worktree_cleanup.py` so that the hook tree has no new file for the hook work count to read); `.hooks/stale_updates.py` (`tidy`, run by `update_runner.run_update` in the session start background job; its `Tidy` class owns the merge-tree test in a scratch repository, the cached forge answers and the rescue refs); `.hooks/tidy_guards.py` (idle, open file and rescue helpers).
Same cause: two tidies exist, `worktree_cleanup.tidy` (ship) and `stale_updates.tidy` (session). The branch `feature/session-start-tidy-worktrees` (51 commits, never in develop) once held a worktree removal in `Tidy`; it was split off on 2026-11-18 and is not imported here. This change makes `worktree_cleanup` the one owner of worktree removal and lets `Tidy` call it.
Single source: the merge-tree test exists once, in `tidy_guards`; `Tidy.content_merged` calls it. The ignored-file test exists once, in `worktree_cleanup`; ship cleanup and the tidy both read it.
Limit: a project whose update is blocked, locked or stopped gets no session-start tidy. `start_update` returns before it starts the background job when no source revision is installed (as in this repository), and `run_update` skips the tidy when another update holds the lock or the run was stopped. The after-merge start covers it.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)

## Acceptance + steps

- [x] A worktree with no commits of its own is removed when it is idle and clean → `tests/test_worktree_merged.py::test_a_worktree_with_no_own_commits_is_removed`
- [x] A detached worktree whose commit a long-lived branch holds is removed → `tests/test_worktree_merged.py::test_a_detached_merged_worktree_is_removed`
- [x] A squash merged branch, or a rebase merged branch whose patch a conflict changed, is removed → `tests/test_worktree_merged.py::test_a_squash_merged_branch_is_removed`, `tests/test_worktree_forge.py::test_a_conflict_changed_rebase_merge_is_removed`
- [x] A rebase merged branch is removed → `tests/test_worktree_merged.py::test_a_rebase_merged_branch_is_removed`
- [x] A branch merged into the integration branch or the default branch is removed (long-lived set: Proposal row '#1132 cause 5, one base branch') → `tests/test_worktree_merged.py::test_a_branch_merged_into_the_integration_branch_is_removed`, `tests/test_worktree_merged.py::test_a_branch_merged_into_the_default_branch_is_removed`
- [x] A branch whose merged pull request head equals HEAD is removed on GitHub and on GitLab (common rules: 'Test rows cover each language and forge the rule applies to') → `tests/test_worktree_forge.py::test_a_branch_whose_merged_pull_request_head_equals_head_is_removed`, `tests/test_worktree_forge.py::test_a_gitlab_merge_request_whose_head_equals_head_removes_the_worktree`
- [x] A branch with work that no long-lived branch holds stays (long-lived set: Proposal row '#1132 cause 5, one base branch') → `tests/test_worktree_merged.py::test_a_branch_with_unmerged_work_stays`
- [x] A worktree on a long-lived branch, in a paused rebase, or whose HEAD log names commits that nothing holds stays (Proposal row: safety of the wider merged test; long-lived set: Proposal row '#1132 cause 5, one base branch') → `tests/test_worktree_merged.py::test_a_worktree_on_a_long_lived_branch_stays`, `tests/test_worktree_merged.py::test_a_worktree_in_a_paused_rebase_stays`, `tests/test_worktree_merged.py::test_commits_that_only_the_head_log_names_keep_the_worktree`, `tests/test_worktree_merged.py::test_log_commits_that_a_long_lived_branch_holds_do_not_keep_the_worktree`
- [x] A worktree that holds only regenerable ignored folders is removed (common rules: 'Test rows cover each language and forge the rule applies to') → `tests/test_worktree_ignored.py::test_a_worktree_with_only_regenerable_folders_is_removed`, one case for each form the code reads: `[node]`, `[python-venv]`, `[python-bytecode]`, `[dart-tool]`, `[flutter-build]`, `[gradle]`, `[rust-target]`, `[pods]`, `[composer-vendor]`, `[cache-tag]`, `[gate-report]`, `[next-build]`
- [x] An ignored file equal to the main checkout's copy does not keep the worktree → `tests/test_worktree_ignored.py::test_an_env_copy_equal_to_the_main_checkout_is_removed`
- [x] An unknown ignored file keeps the worktree and the output names it → `tests/test_worktree_ignored.py::test_an_unknown_ignored_file_keeps_the_worktree_and_is_named`
- [x] A cache-named folder with no manifest or cache tag beside it keeps the worktree (brief scope 2: 'read the forms from the project's own manifests and tools where you can, never a project-specific list') → `tests/test_worktree_ignored.py::test_a_cache_named_folder_without_its_manifest_stays`
- [x] A file Hard Eng placed does not keep the worktree (#1132 Proposal 2: 'regenerable caches and Hard Eng's own files never count') → `tests/test_worktree_ignored.py::test_a_file_hard_eng_placed_does_not_keep_the_worktree`
- [x] A clean submodule worktree is removed, forced only after a fresh status check → `tests/test_worktree_submodules.py::test_a_clean_submodule_worktree_is_removed`
- [x] A submodule with work, or work that appears after the plan, keeps the worktree → `tests/test_worktree_submodules.py::test_a_submodule_with_work_keeps_the_worktree`, `tests/test_worktree_submodules.py::test_work_that_appears_after_the_plan_keeps_the_worktree`
- [x] Uncommitted work, a running process, a recent session or a lock keeps the worktree (recent: 24 hours, Proposal row '#1132 cause 5, the 24-hour idle window') → `tests/test_worktree_cleanup.py::test_uncommitted_work_keeps_the_worktree`, `tests/test_worktree_cleanup.py::test_a_running_process_keeps_the_worktree`, `tests/test_worktree_cleanup.py::test_a_recent_session_keeps_the_worktree`, `tests/test_worktree_cleanup.py::test_a_locked_worktree_stays`
- [x] The plan prints what stayed and why → `tests/test_worktree_cleanup.py::test_the_plan_names_what_stayed_and_why`
- [x] Ship merge starts the tidy in the background, and the session job runs it once a day for each repository → `tests/test_worktree_background.py::test_ship_merge_starts_the_tidy_in_the_background`, `tests/test_worktree_background.py::test_the_session_job_tidies_once_a_day`
- [x] Rule text and code say the same about submodules and ignored files → N/A — rule text: `tests/test_skill_links.py`, the Writing Great Skills Reader, one Claude and one Codex `tests/agent_checks.py --judge` case
- [x] The forge check uses the existing cached helpers and adds no network call to a hook (brief scope 1: 'use the existing forge helpers; no new network call on a hook path') → N/A — counted, not a test: the session hook count in the line 'Logic: the session hook adds no foreground work', with `gh` and `git` process starts named
- [x] Logic: the session hook adds no foreground work (brief scope 4: 'prove its counts do not rise') → N/A — counted, not a test: run the real SessionStart hook entry at base `491e4afc3` and at head; count process starts (`git` and `gh` named), imports, file opens, regex compiles and calls (common rules, 9 Dec, speed); pass when each head count equals its base count; the once-a-day stamp is read only inside the background job; the numbers go in the Verification evidence
- [x] Each plan repair is in a plan commit of its own (message 2: 'Apply all 13 repairs now, in plan commits of their own.') → N/A — process rule; the branch log shows the plan commits
- [x] The plan is Ready after the task owner's repair diff check (message 4: 'set the plan to Ready') → N/A — process rule; the plan Status line and the Reviewer line
- [x] The builder hands back with no push and no PR; the task owner ships (message 1: 'No push, no PR.') → N/A — process rule; the hand-back report shows no push
- [x] No file of #1100 or #1053 changes (message 1: 'Do not touch the files of two running builders') → N/A — process rule; `git diff --stat origin/develop` lists none of them
- [x] Each red test is in its own commit before its fix (message 1: 'each in its own commit before its fix') → N/A — process rule; the branch log shows each red commit before its fix
- [x] The tests build real git repositories with real worktrees and a real submodule, with no mocks of git (message 1: 'Tests build real git repositories in a temp folder, with real worktrees and a real submodule; no mocks of git.') → N/A — process rule; the test files show it, and only `lsof`, `docker` and forge answers are fixed
- [x] The Complete check runs with `--base origin/develop` after the focused tests, the static gates through `check`, one `challenge --local` round and one closing round (message 1: 'then the Complete check with `--base origin/develop`') → N/A — process rule; the Verification evidence names each command
- [x] The builder hands back at about 60 commits (message 1: 'Hand back at about 60 commits if not done.') → N/A — process rule; the report gives the commit count
- [x] The report names head, commit count, each test and check, hook counts before and after, and what was not checked (message 1: 'Report: head, commit count, each test and check with its result, the session hook counts before and after, and what was not checked.') → N/A — process rule; the hand-back report
- [x] An edit made in a merge commit keeps the worktree (the challenge review: `git cherry` skips merge commits) → `tests/test_worktree_merged.py::test_an_edit_made_in_a_merge_commit_keeps_the_worktree`
- [x] A pull request merged only into another branch keeps the worktree, and branch deletion asks about the base alone → `tests/test_worktree_forge.py::test_a_pull_request_merged_into_the_update_branch_keeps_the_worktree`, `tests/test_worktree_forge.py::test_a_pull_request_merged_into_the_default_branch_alone_keeps_the_branch`
- [x] A detached worktree at the head of a merged pull request is removed (GitHub is asked by the commit; GitLab is not asked) → `tests/test_worktree_forge.py::test_a_detached_worktree_whose_head_is_the_head_of_a_merged_pull_request_is_removed`
- [x] A process that holds a file open keeps the worktree → `tests/test_worktree_cleanup.py::test_a_process_that_holds_a_file_open_keeps_the_worktree`
- [x] A removed worktree leaves a rescue ref, and a repository with reftable storage keeps every worktree → `tests/test_worktree_merged.py::test_a_removed_worktree_leaves_a_rescue_ref_for_its_commit`, `tests/test_worktree_merged.py::test_a_repository_with_reftable_storage_keeps_every_worktree`
- [x] The hook work count of the four hook entries shows no more imports, file opens, process starts or regex compiles than develop (message 8; `AGENTS.override.md`) → N/A — counted, not a test: `uv run python hook_work.py --base origin/develop --case <an installed project's repo>`, the verdict lines in the Verification evidence
- [x] A deinitialized nested submodule that keeps a stash keeps the worktree → `tests/test_worktree_submodules.py::test_a_deinitialized_nested_submodule_that_keeps_a_stash_keeps_the_worktree`
- [x] A submodule commit that only its log names, or a stash in a deinitialized submodule, keeps the worktree → `tests/test_worktree_submodules.py::test_a_submodule_commit_that_only_its_log_names_keeps_the_worktree`, `tests/test_worktree_submodules.py::test_a_deinitialized_submodule_that_keeps_a_stash_keeps_the_worktree`
- [x] Ship cleanup forces the removal only for a worktree with submodules → `tests/test_ship_cleanup.py::test_cleanup_forces_the_removal_only_for_a_worktree_with_submodules`
- [x] The tidy starts when the proof of a sent merge is still pending, and its log stays outside the checkout → `tests/test_worktree_background.py::test_ship_merge_starts_the_tidy_when_the_proof_of_the_merge_is_still_pending`, `tests/test_worktree_background.py::test_the_background_start_leaves_the_checkout_clean`, `tests/test_worktree_background.py::test_the_result_line_of_a_started_tidy_names_the_log_that_it_wrote`
- [x] A Next.js build folder, a name that Git quotes, and the index read of a kept worktree → `tests/test_worktree_ignored.py::test_a_worktree_with_only_regenerable_folders_is_removed[next-build]`, `tests/test_worktree_ignored.py::test_an_equal_copy_whose_name_git_quotes_is_removed`, `tests/test_worktree_ignored.py::test_reading_the_plan_does_not_rewrite_the_index_of_a_kept_worktree`
- [x] The sweep that runs with no ship step plans no image removal → `tests/test_worktree_cleanup.py::test_the_unattended_sweep_plans_no_image_removal`

## Baseline + execution

Result: Passed
Evidence: Base develop `491e4afc3`. Each red test comes in its own commit before its fix. The tests of `tests/test_worktree_merged.py` failed on the code before the fix (9 failed, 3 passed, log `prefix-merged.log`), and the forge tests failed before the forge fix (the worktree stayed).
Execution: one builder; the first commit moves `checkout_work` and `submodule_work` out of `ship_actions.py`, the second moves the merge-tree test to its one owner, then red and green pairs in the order of the acceptance lines.

## Risks + recovery

A merged test that is too wide removes a worktree that holds work. Each new shape has a stay test beside it: a long-lived branch, a paused rebase, commits only the HEAD log names, a changed submodule. Every removal runs a fresh status read right before its commands, and the removal names its commits by rescue refs first. Recovery: revert the commits; a removed worktree comes back from its rescue refs within 30 days.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Head 946f44057 (hooks tree 0a08a0d07), 61 commits over base 491e4afc3, 24 of them red-test commits that come before their fixes. Focused tests: 77 test files, 2717 passed (`pytest -n 4`, 14 min 51 s, exit 0). `check --base origin/develop --quick` passed format, lint, annotations, types, shipped-format, shipped-focused-tests and secrets-files. `check --base origin/develop --static` passed complexity, duplicates, declarations, dead-code and security (Semgrep with the performance and python rule sets on the changed hook files, 0 findings). Agent case `cleanup-worktree-rules` with `--judge`: Claude PASS, Codex PASS. The Writing Great Skills Reader read `cleanup.md` before the challenge rounds, and its findings were reworded. It read the challenge round additions in a second pass (old text at `162c5b00f^`, new text at `946f44057`) and returned 8 findings: the `--force` sentence, the rescue ref scope and name, the GitLab target branch, the merge commit proof, the reftable scope, the submodule sentence, the tidy start wording and the detached head sentence. All 8 were reworded at `7dbb57202`, and the agent case ran again on the new text: Claude PASS, Codex PASS. Challenge: round 1 returned findings, which were repaired or declined above with `Review declined` lines; the closing round returned 3 findings, all repaired. Session hook counts, real `session claude` entry in sealed copies with the update spawn stubbed, head 946f44057 against base 491e4afc3: warm, not installed: git 1, ps 1, gh 0, imports 47, file opens 40, regex compiles 37 on both sides; warm, installed: git 3, ps 1, gh 0, update spawn 1, imports 68, file opens 60, regex compiles 43 on both sides; calls 5353 to 5511 at head against 5385 to 5515 at base. Complete check, `check --base origin/develop --plan-stage Complete` with no `--full`: 19 gates passed, exit 0 ("build checks passed"); the check leaves performance, tests and security to CI, and the focused tests and the Semgrep security gate above ran here. After the rebase onto develop `573a1a2b0` (67 commits, all unchanged except the `pyproject.toml` list of first-party modules, which keeps develop's names and adds `worktree_merged` and `checkout_work`): focused tests on 142 test files, 6000 passed and 1 failed (the shard weights lacked the five new test files; fixed by `shard-times`), then `tests/test_shard_workflow.py` passed; `check --static` passed (exit 0, no Semgrep time-out); the challenge round at the rebased head found one fault, a deinitialized nested submodule with a stash, fixed with a red test first; the closing round on that fix returned clean.
 Hook work count at head `abc256c4f` (hooks tree `b7270e4bc`) against develop `573a1a2b0`, on two installed projects with the real command lines of the four entries (logs `hook-work.log`, `hook-work4.log`, `hook-work5.log`): the first run found two more file opens on session and pre-push, and 221 more calls on session (cause: two new hook files, and the hook chain reads every hook file), so the merged-test and work-test modules were merged into `worktree_cleanup.py`; the second run found 303 more calls on stop (cause: the `tidy` subcommand, which costs 157 calls in each process that builds the parser), so the background start now runs a program of its own and the subcommand is gone, and `deliver.py` and `gate_runner.py` equal develop. Final verdict lines: stop `counts head <= base: yes; CPU difference inside the control band: yes`; pre-push `yes`, `yes`; session `yes`, `yes`; guard `yes`, `yes` (the first guard run sat 0.1 ms outside the band with equal counts; five more runs: inside). Not checked: the performance gate; a real-project comparison; a real GitLab reply; the daily tidy for a project whose update is blocked, locked or stopped; `lsof` sees working folders and open files of the processes of this user only.
E2E: N/A — agent tool command with no user journey; the tests build real git repositories with real worktrees and a real submodule.
Real service: Passed — GitHub, through `gh`: one read-only call, `gh pr list --repo sgaabdu4/hard-eng --state merged --head <a merged branch> --json headRefOid,baseRefName`, as the helper sends it (no base filter). The reply was `[{"baseRefName":"develop","headRefOid":"513cdeb0155375ca668703d9356d44d9c87518a7"}]`, and a branch with no merged pull request gave `[]`. Both field names and their string types match the fake. The detached-head request uses `--search <commit>` with the same fields and was not sent to GitHub. The GitLab request and the code that reads its reply do not change.
AI calls: N/A — the change adds no AI call.
Retro: N/A — a builder hand-back; the task owner runs the task-end retro when it ships

Delivery target: Merge
Delivery: Pending — required remote proof (by the task owner).
