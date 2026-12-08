# Update branch hygiene, the Bun ignore list and every Journeys line in one run

Status: Complete
Journeys: N/A — no product user journey; these are Hard Eng's own update, gate and plan check commands.

## Outcome + scope

Three fixes. (1) `update-pr` refuses to publish an update branch with project commits under its update commit, names them, and gives steps that end in a published update; a failing update PR whose branch holds such commits names them as the cause; the push of the update runs the update's own pre-push code (#979). (2) The tests gate keeps the `bunfig.toml` ignore list when it leaves out the performance files (#980). (3) One plan check names every changed plan that misses its `Journeys:` line (#981). Non-goals: rebuilding the update branch by itself; Bun's global or `--config` settings files; other plan errors, which keep their form.

## Sources + coverage

Sources: the task owner's brief (batch19-BRIEF.md), read in full; hard-eng issues #979, #980 and #981 with comments, read in full
Reviewer: Pending
Deliverables: None

- Brief #979 outcome 1 and issue #979 suggestion 2, refuse a local update branch with commits other than generated update commits on the base tip, name each (short SHA and subject), give steps: In scope — A local update branch with project commits under its update commit is refused, each commit is named by short SHA and subject, and nothing is pushed
- Brief #979 facts, the update branch was built on a feature branch, so it held 7 project commits under the update commit: In scope — The update is built on the base tip when another fetch runs in the same checkout
- Brief #979 outcome 1, generated update and repair commits still publish: In scope — A pure update, a repair commit, a fix commit above the update commit, a moved base and a base merged into the branch still publish
- Issue #979 comment, no update-pr path drops the commits, so the only way out was a manual reset and force push: In scope — The printed steps, run as printed from a pushed bad branch with an open failing PR, end in a published pure update
- Brief #979 outcome 2 and issue #979 comment, a failing check step must not send the user to fix findings that come from those commits: In scope — The next step for a failing update PR whose remote branch holds project commits names them as the cause, on GitHub and GitLab
- Brief #979 outcome 3 and issue #979 suggestion 1, the pushed update commit is judged by its own hooks, no skip and no `--no-verify`: In scope — A caller with old hooks pushes a newer update, and the newer pre-push check runs on it
- Issue #979 reproduction 1, the old `shipping.py` refuses the new gates file keys: In scope — A caller whose old shipping code refuses the new gates keys pushes the update, because the update's own code judges it
- Brief #979 outcome 3, no skip, and the repo's own form of a hooks path set for one worktree (`tests/test_update_pr.py`): In scope — A push where only the caller finds a pre-push hook (a hooks path set for its worktree alone) runs in the caller, so the hook still runs
- Brief #979 outcome 3, a hook layout where the push could run no hook: In scope — A Husky project's update push from a fresh worktree still runs the pre-push hook
- Brief #980 outcome, keep each bunfig entry as its own flag in file order, then the performance files: In scope — A bunfig list of two patterns plus one performance file gives three flags in file order
- Brief #980, no bunfig or no list gives today's command: In scope — No bunfig, no `[test]` list, an empty list or a bunfig that cannot be read gives today's command
- Brief #980 near miss, a project that repeats its list in its script still runs the same files: In scope — A script that passes its own ignore flags gets today's command, since Bun then reads no bunfig list
- Brief #980, a real `bun test` run in a fixture shows the listed folders stay out: In scope — Real Bun runs the files the unchanged command runs, minus the performance files
- Brief #980, read the file once per gate run with stdlib tomllib, no hook slowdown: In scope — Logic: the bunfig is read only for a Bun tests gate with performance files
- Brief #981 outcome, one run names every changed plan that misses its line, one finding per plan, in a fixed order: In scope — Three Ready plans with no `Journeys:` line give three findings in one run, in path order; one gives one; a skip line with a reason gives none
- Brief #981, other plan errors keep their current form: In scope — A plan that misses its line, then a plan with another fault, give both lines; the other fault keeps its current form and still ends the run
- Brief #981, no extra file reads: In scope — Logic: the gates file is read once per run for every Journeys finding, and a hook run reads nothing more
- Brief checks, real-project replay of the update and `update-pr`'s check path, develop against head: In scope — Installed projects give the same update replay, update check and touched gate results on develop and head, or each difference is judged

## Repository context

Owners: `.hooks/update_pr.py` (`publish`, `update_lease`, `next_step`, the push); `.hooks/perf_split.py` (`left_out_of_bun`); `.hooks/plan_parent.py` (`scope_problem`, beside the per-plan stage loop that `plans.plan_stages` calls); `.hooks/plan_e2e.py` (`journey_line_problem`).
Same cause: the generated-commit test sits inline in `update_lease`; it moves to one owner that the new refusal reads too. `fix_steps` has four callers (`next_step`, `push_lease`, `settle`, `gitlab_publish_mr`); after the refusal, only `next_step` can see a branch with project commits, since the others judge the local branch that the refusal has passed. Bun's ignore list is read only in `left_out_of_bun`. A proven way to get the bad branch's shape (not proven as the real case's cause): `update_runner.fetch_base` fetched the base, then read `FETCH_HEAD` in a second command; a plain `git fetch` in the same checkout between the two (an editor's auto-fetch, an agent) writes the current branch's tip there first, so the update is built on the feature branch with the base tip below it (probe: scratch repo, a fetch on a feature branch puts its tip first in `FETCH_HEAD`, which each worktree has its own copy of). This fix is a scope addition. `fetch_base` is the one place that reads the base tip for the build, `publish` and `next_step`. `dependency_bump.pushed_tree` also reads `FETCH_HEAD` after a fetch, but only in the scheduled bump job on a fresh CI runner where nothing else fetches, so it stays.
Single source: the generated-commit test and the project-commit listing live once in `update_pr.py`; the steps text lives once and both the refusal and the failing-PR step read it.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
Reading: the update branch's fix flow puts fix commits above the update commit (`fix_steps`); only commits under the oldest generated commit are project commits, as the issue says ("under the update commit").
Mixed faults: Journeys findings collect; any other fault ends the run as today, after the Journeys lines found before it, so other errors keep their form and order.
Push place: a push from the update branch's worktree runs that worktree's `.hooks/hard-eng.py`, since every launcher runs `$(git rev-parse --show-toplevel)/.hooks/hard-eng.py`. Probe (git, scratch repo): a linked worktree ran its own code with default hooks and with an absolute hooks path; with Husky's relative path into an ignored folder no hook ran until the folder was linked. Read-only survey of the 34 installed projects' main checkouts: 26 use the default hooks folder (8 of them with worktree settings on), 2 an absolute hooks path, 5 a tracked relative folder, 1 Husky's relative path into an ignored folder; 2 have no pre-push hook. So the push runs in the caller when its HEAD is the update tip, else in a fresh worktree of the tip that gets the caller's local files and hooks folder (`ship_actions.prepare_checkout`, which copies an ignored hooks folder). When the caller finds a pre-push hook and that worktree finds none, the push runs in the caller as today, so no push skips a hook.

## Acceptance + steps

- [x] A local update branch with project commits under its update commit is refused, each commit is named by short SHA and subject, and nothing is pushed → `tests/test_update_pr_hygiene.py::test_update_pr_refuses_an_update_branch_with_project_commits_under_its_update_commit`
- [x] The update is built on the base tip when another fetch runs in the same checkout → `tests/test_update_pr_hygiene.py::test_the_update_is_built_on_the_base_tip_when_another_fetch_runs_in_the_checkout`
- [x] A pure update, a repair commit, a fix commit above the update commit, a moved base and a base merged into the branch still publish → `tests/test_update_pr_hygiene.py::test_update_pr_still_publishes_an_update_branch_with_only_generated_commits_under_its_fixes`
- [x] The printed steps, run as printed from a pushed bad branch with an open failing PR, end in a published pure update → `tests/test_update_pr_hygiene.py::test_the_printed_steps_turn_a_pushed_bad_update_branch_into_a_published_pure_update`
- [x] The next step for a failing update PR whose remote branch holds project commits names them as the cause, on GitHub and GitLab → `tests/test_update_pr_hygiene.py::test_a_failing_update_pr_with_project_commits_names_them_as_the_cause`
- [x] A caller with old hooks pushes a newer update, and the newer pre-push check runs on it → `tests/test_update_pr_hygiene.py::test_the_update_push_runs_the_updates_own_pre_push_check`
- [x] A caller whose old shipping code refuses the new gates keys pushes the update, because the update's own code judges it → `tests/test_update_pr_hygiene.py::test_a_caller_whose_old_shipping_code_refuses_new_keys_still_pushes_the_update`
- [x] A push where only the caller finds a pre-push hook (a hooks path set for its worktree alone) runs in the caller, so the hook still runs → `tests/test_update_pr_hygiene.py::test_an_update_push_never_skips_a_hook_that_only_the_caller_finds`
- [x] A Husky project's update push from a fresh worktree still runs the pre-push hook → `tests/test_update_pr_hygiene.py::test_a_husky_projects_update_push_from_a_fresh_worktree_runs_the_hook`
- [x] A bunfig list of two patterns plus one performance file gives three flags in file order → `tests/test_perf_split.py::test_a_bun_tests_gate_keeps_the_bunfig_ignore_list_before_the_performance_files`
- [x] No bunfig, no `[test]` list, an empty list or a bunfig that cannot be read gives today's command → `tests/test_perf_split.py::test_a_bun_tests_gate_without_a_bunfig_list_keeps_todays_command`
- [x] A script that passes its own ignore flags gets today's command, since Bun then reads no bunfig list → `tests/test_perf_split.py::test_a_bun_script_with_its_own_ignore_flags_keeps_todays_command`
- [x] Real Bun runs the files the unchanged command runs, minus the performance files → `tests/test_perf_split.py::test_real_bun_runs_the_same_files_less_the_performance_files`
- [x] Logic: the bunfig is read only for a Bun tests gate with performance files → N/A — code reading: the read sits after the early returns of `leave_out_performance` and `left_out_of_bun`; timed under Verification.
- [x] Three Ready plans with no `Journeys:` line give three findings in one run, in path order; one gives one; a skip line with a reason gives none → `tests/test_plan_e2e.py::test_one_run_names_every_plan_that_misses_its_journeys_line`
- [x] A plan that misses its line, then a plan with another fault, give both lines; the other fault keeps its current form and still ends the run → `tests/test_plan_e2e.py::test_a_missing_journeys_line_and_another_plan_fault_are_named_in_one_run`
- [x] Logic: the gates file is read once per run for every Journeys finding, and a hook run reads nothing more → N/A — counted and timed under Verification.
- [x] Installed projects give the same update replay, update check and touched gate results on develop and head, or each difference is judged → N/A — real project runs, not a test; the table goes under Verification.

## Baseline + execution

Result: Passed
Evidence: The red runs used develop `e2daffa2e`; the branch was then rebased onto develop `d38c07e53` and then `38e253f67`, every commit with an equal patch each time, and the IDs here are the rebased ones. Failing tests came first, each in its own commit, and failed on develop's hook files: #981 `82339370b` (3 failed: three plans, two of three, and the mixed case each named one plan; 2 passed: one plan, and a skip line with a reason); #980 `de4f759a1` (4 failed: the list and one-string commands, and real Bun ran `e2e/b` and `supabase/functions/c` too; 21 passed); #979 `633f82347` (8 failed: no refusal and the push went through, no names for a failing PR on GitHub and GitLab, no steps printed, the old caller code judged the push and refused it for its own reason, the update was built on the feature tip after another fetch, and the Husky push went through with no refusal; 7 passed: the near misses and the caller-only hook guard). The push tests failed again on `b060eaa7d`, the commit with every #979 fix but the push place and with the Husky shim executable as Husky makes it (3 failed: the update's own check, the old caller code and the Husky push each ran the caller's old code, which refused the push; 1 passed: the caller-only hook guard).
Execution: one builder; for each issue, failing tests first, then the fix.

## Risks + recovery

A push from a fresh worktree has no earlier pass record, so its pre-push check runs in full, as on any new checkout. `update-pr` runs the calling checkout's own `update_pr.py` and `update_runner.py`, so the refusal, the cause note, the base-tip read and the push place apply from the first update after a project holds this release; the update that brings this release still runs the project's older code. Bun's global settings file and a `--config` flag are not read; no installed project uses them. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Code head `7c14b1ba9` on develop `38e253f67`; later commits change only this plan. Tests: the 70 files that name a changed hook file, on the code before the type fixes, gave 2538 passed and 1 failed, the React Doctor command input rule on the new fetch refspec; after `24ee0a4cc` that test and the 3 refusal and fetch tests gave 7 passed. The update test files (`tests/test_update_push_skip.py`, `tests/test_update_pr_hygiene.py`, `tests/test_update_pr.py`) gave 67 passed after the one listing in `587095a26` kept the skip path at 21 git calls. After the type fixes, `tests/test_update_pr_hygiene.py` gave 15 passed. After the rebase onto `38e253f67`, the 15 test files of the files develop changed, `tests/test_plan_e2e.py` and `tests/test_skill_links.py` gave 521 passed. Static: Semgrep with the performance and Python rules is clean on the 6 changed hook files; a scratch copy of the code on develop `d38c07e53`, whose only change fills the `Reviewer:` line, passed all 19 local gates of `check --base origin/develop --plan-stage Ready`, types after `873f812a5` and `7c14b1ba9`; this plan's own check stops at the pending reader. Timing (compiled modules, turns): #981 plan loop with 8 plans about +0.4 µs per call; #980 tests command build about +0.12 ms per call (the bunfig read), only for a Bun tests gate with performance files; the base fetch shows no steady change (medians 273 and 249 ms); the update push from a new worktree adds 2.2 to 3.8 s in a 3000-file fixture (worktree add 1.9 s, remove 1.0 s, process check 0.4 s), in `update-pr` only, not in a hook. Real projects: 18 of 34 run on the batch head (all match except p7, intended under #980, and p9, a newer main); the rest run on the release group's joined branch. In those 18, the update leaves no project commit under its commit, and each push place is a new worktree whose hook runs that worktree's own code; p7's tests command keeps its 7 bunfig patterns in file order before the performance file, where develop keeps only the performance file. A read-only probe of the 46 existing update branches in 33 projects finds no project commit, so none is refused, among them 3 with fixes or repairs above the update. Limit: `update-pr` runs the calling checkout's own code, so the #979 fixes apply from the update after this release.
E2E: N/A — Hard Eng commands with no user journey; the tests run the real commands on fixture repositories.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI call; the changed code calls git, gh and Bun only.
Retro: Escaped bugs from the base branch, each now caught by a test that failed on develop: #979 → `tests/test_update_pr_hygiene.py::test_update_pr_refuses_an_update_branch_with_project_commits_under_its_update_commit`, `tests/test_update_pr_hygiene.py::test_the_update_is_built_on_the_base_tip_when_another_fetch_runs_in_the_checkout` and `tests/test_update_pr_hygiene.py::test_the_update_push_runs_the_updates_own_pre_push_check`; #980 → `tests/test_perf_split.py::test_a_bun_tests_gate_keeps_the_bunfig_ignore_list_before_the_performance_files`; #981 → `tests/test_plan_e2e.py::test_one_run_names_every_plan_that_misses_its_journeys_line`. Failed checks in this task: the command input rule caught an f-string in the fetch call → `tests/test_updates.py::test_installed_hooks_pass_react_doctor_command_input_rule`; the git call limit caught one more call on the skip path → `tests/test_update_push_skip.py::test_an_update_whose_remote_branch_already_holds_the_head_skips_the_push`; the strict type check first ran at the Ready check (ran too late) → step: `check --base origin/develop --quick` after each code round; the Husky push test also failed with the fix, since its shim was not executable and git ran no hook on either side → `tests/test_update_pr_hygiene.py::test_a_husky_projects_update_push_from_a_fresh_worktree_runs_the_hook`.

Delivery target: Merge
Delivery: Pending — required remote proof.
