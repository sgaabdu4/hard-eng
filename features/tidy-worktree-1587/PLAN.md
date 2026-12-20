# The merge-time tidy never works in the task worktree

Status: Ready

## Outcome + scope

The tidy that `ship --stage merge` starts runs from the main checkout, from a copy of the Hard Eng code and from the base interpreter behind any virtual environment, with no site packages and a temporary folder outside the task worktree, and it keeps the task worktree as its session. So the task worktree holds no working folder, code, startup code, temporary folder or write of the tidy. Only path lookups and one stack-name read touch it, and no result of the tidy depends on the folder still being there. `ship --stage cleanup` can then remove the task worktree while that tidy still runs: the tidy goes to its end and does not make the removed folder again. The session-job tidy, which runs in its own checkout, does not change. Not in scope: the ship message of the coordinator's point 2, filed as #1596.
Journeys: N/A — ship and its tidy are command-line steps; no screen changes.

## Sources + coverage

Sources: [#1587](https://github.com/sgaabdu4/hard-eng/issues/1587) and its comment read in full; the coordinator's messages in this session read in full: the #1587 ownership message, the ruling on the second review round, the ruling on the inside-task interpreter case, and the ruling that the interpreter guard decides by folder identity.
Reviewer: A second reader (a new Claude session that got only the two sources and this plan) found 5 missing items (the issue's two Suggestion options, branch removal, proof of the "unless" part, the release close), 2 rows that no source names (the session-job tidy and hook timing, now acceptance lines with their rule places only), acceptance lines with no source place, and 3 missing steps (fetch before the push, stop after one repair round, the release close). All are repaired here, as is its optional point (a row for the coordinator and the reviewer).
Deliverables: None.

- The tidy survives the removal of its task worktree (closed rule; issue Problem and Reproduction): In scope — Regression: A merge-time tidy whose task worktree is removed while it runs goes to its end
- A test that removes the worktree right after the merge step (coordinator, point 1): In scope — Regression: A merge-time tidy whose task worktree is removed while it runs goes to its end
- Merged branches and worktrees go in the same tidy (issue Effect): In scope — it removes another merged worktree and its branch, and prints no stop line and no kept-branch line
- The result file never makes the removed folder again (issue Suggestion: "Write the result file only when its folder still exists"): In scope — does not make the removed folder again
- Cleanup need not wait for a running tidy (issue Suggestion, the other option: "or let cleanup wait for a tidy that still runs"; the closed rule lets the tidy outlive the merge step when it works only outside the task worktree): In scope — Regression: A merge-time tidy whose task worktree is removed while it runs goes to its end
- The tidy never runs inside the task worktree (closed rule; issue Suggestion: "Run the tidy from the main checkout"): In scope — The merge-time tidy starts in the main checkout, with the task worktree as its session and a code copy outside the task worktree
- No code from the task worktree runs in the tidy (closed rule): In scope — No code from the task worktree runs in the tidy
- A copies environment inside the task (coordinator ruling on the second review round): In scope — linked or made with `--copies`, the tidy runs from the base interpreter outside it
- An interpreter whose real path is inside the task starts no tidy (coordinator ruling on the inside-task case): In scope — With a base interpreter whose real path is inside the task worktree, the merge stage starts no tidy
- The interpreter guard decides by folder identity, never by path text (coordinator ruling on the folder-identity guard): In scope — The inside-task interpreter guard decides by folder identity
- The tidy works only on paths outside the task worktree (closed rule, "unless" part): In scope — While the task worktree stays, the tidy works only outside it
- The build folder of the task worktree (closed rule, "unless" part): In scope — The merge-time tidy leaves the build folder of its task worktree and trims an idle one in another worktree
- `Refs #1587` in the pull request; the next release closes it (coordinator, point 1): In scope — The pull request says `Refs #1587` and closes nothing
- The coordinator and the reviewer of the other model family (coordinator, point 1, the lean flow): In scope — One review round by the other model family, then ship merge, then the develop commit to the coordinator

## Repository context

Owners: `.hooks/ship_actions.py` (`start_tidy`, `TIDY_PROGRAM`, `worktrees`); `.hooks/stale_updates.py` (`tidy`, `Tidy.open`, `Tidy.remove_worktrees`, `Tidy.trim_target`); `.hooks/worktree_cleanup.py` (`tidy_worktrees`, `plan_tidy`); `tests/test_worktree_background.py`.
Same cause: `start_tidy(target)` gave the tidy the task worktree as its working folder, its root and its code path, and `plan_tidy` and `trim_target` protect the task worktree only through that folder (helped by nothing; the start moved to `ship_actions` at develop `1562ebf314` with the same arguments). Other places: searched `.hooks/` for `start_tidy`, `TIDY_PROGRAM` and `tidy(`; the session job calls `tidy` in its own checkout, which no ship cleanup removes.
Single source: The session field of `Tidy` already names the checkout that the build-folder trim skips; it now also carries the task worktree into `plan_tidy`, so one value protects it. `update_base` reads refs only, never the working tree, so the main checkout gives the same base.

## Decisions + authorization

Blockers: None.
Authority: Autonomous — the coordinator's message in this session: "#1587: yes, you own it." with the closed rule: "the merge-time tidy never runs inside the task worktree and never outlives the command that started it unless it works only on paths outside that worktree."

## Acceptance + steps

- [ ] Regression: A merge-time tidy whose task worktree is removed while it runs goes to its end: it removes another merged worktree and its branch, and prints no stop line and no kept-branch line; it does not make the removed folder again; and its code copy goes when it ends. Rule: the coordinator's closed rule (point 1) and "Prove it with a test that removes the worktree right after the merge step"; the issue's Reproduction steps 2 to 4 and its Effect → `tests/test_worktree_background.py::test_the_merge_time_tidy_survives_the_removal_of_its_task_worktree` fails on develop and passes after the change to `.hooks/ship_actions.py`. The merge step starts the tidy and returns at once, so the removal comes right after it. The task worktree holds its own `.hooks` copy, and a fake `lsof` removes the task worktree when the tidy first lists running processes, so the tidy is mid-run, as in the issue.
- [ ] The merge-time tidy starts in the main checkout, with the task worktree as its session and a code copy outside the task worktree; its code copy and its temporary folder stay outside the task worktree also when the temporary folder of the merge step is inside it. Rule: the closed rule, "the merge-time tidy never runs inside the task worktree"; the issue's Suggestion, "Run the tidy from the main checkout" → `tests/test_worktree_background.py::test_the_background_start_runs_the_tidy_program_detached`.
- [ ] No code from the task worktree runs in the tidy: started from a Python environment inside the task worktree, linked or made with `--copies`, the tidy runs from the base interpreter outside it, and none of that environment's startup files run. Rule: the closed rule, "the merge-time tidy never runs inside the task worktree"; the coordinator's ruling on the second review round: "the detached tidy starts only with an interpreter whose real path is outside the task worktree" → `tests/test_worktree_background.py::test_the_merge_time_tidy_runs_no_startup_code_of_a_task_environment` fails on develop for both layouts, and for `--copies` also before the base-interpreter change, and passes after it.
- [ ] With a base interpreter whose real path is inside the task worktree, the merge stage starts no tidy and prints only its usual lines, with its `PASS ship merge` line. Rule: the coordinator's ruling on the inside-task interpreter case: "`start_tidy` returns without a start and prints nothing" → `tests/test_worktree_background.py::test_the_merge_stage_starts_no_tidy_with_an_interpreter_inside_the_task` fails before the change and passes after it.
- [ ] The inside-task interpreter guard decides by folder identity (`dart_pubspec._is_under_dir` with `_dir_identity`), not by path text, so a case-changed spelling on a case-insensitive volume or a symlink alias where case does not fold still starts no tidy. Rule: the coordinator's folder-identity ruling: "the guard decides by folder identity, never by path text" → `tests/test_worktree_background.py::test_the_merge_time_tidy_guard_matches_the_task_worktree_by_folder_identity` fails before the folder-identity change and passes after it.
- [ ] While the task worktree stays, the tidy works only outside it: a merged, clean, idle task worktree that started the tidy stays, the tidy prints that the ship still needs it, and the result file goes to the main checkout, not the task worktree. Rule: the closed rule, "unless it works only on paths outside that worktree"; the issue's Reproduction step 2 runs delivered and cleanup in the task worktree after the merge → `tests/test_worktree_background.py::test_the_merge_time_tidy_keeps_its_merged_task_worktree`.
- [ ] The merge-time tidy leaves the build folder of its task worktree and trims an idle one in another worktree. Rule: the closed rule, "unless it works only on paths outside that worktree" → `tests/test_worktree_background.py::test_the_merge_time_tidy_keeps_the_build_folder_of_its_task_worktree`.
- [ ] The session-job tidy keeps today's result. Rule: `AGENTS.md`, "preserve unrelated work" → `tests/test_worktree_background.py::test_the_session_job_tidies_once_a_day` (not changed).
- [ ] Hook timing of the stop, pre-push, session and guard hooks is not slower. Rule: `AGENTS.override.md`, a change to a hook file runs `hook_work.py` before its first review → N/A — a timing, not a test: `hook_work.py --base origin/develop` on the standard case and an installed project must give counts head <= base for each hook with a verdict; the result is in Verification.
- [ ] The pull request says `Refs #1587` and closes nothing; the next release closes #1587. Rule: the coordinator's point 1, "`Refs #1587` in the PR; the next release closes it" → N/A — pull request text, not code: `pr-text` checks the body before the pull request opens, and the release is the coordinator's step.
- [ ] One review round by the other model family, then ship merge, then the develop commit to the coordinator; a new blocking point after one repair round stops the work and goes to the coordinator, with no second repair. Rule: the coordinator's point 1, "Use the lean flow" → N/A — process steps, not code: the review result and the sent commit are in Verification.

## Baseline + execution

Result: Passed
Evidence: develop `f5a007a76e` push CI passed (Hard Eng and Canary), as `ship --stage merge` of #1591 read it; `tests/test_worktree_background.py` on develop: 9 passed. After the rebases, develop `5dc761adbc` and `c7c6b04f06` push CI passed (Hard Eng and Canary, `gh run list`).
Execution: One builder (this session), on branch `fix/tidy-worktree-1587` from develop `f5a007a76e`, rebased onto develop `5dc761adbc` before the closing review. Order: the plan rows, the failing test, the fix. Checks: `tests/test_worktree_background.py` and the tidy and cleanup test files; static and quick gates through `check --base origin/develop`; the rest in the CI shards. Review: one round of plain `challenge`, run by a new Codex session on gpt-6.3-astra, the other model family; a new blocking point after one repair round stops the work and goes to the coordinator, with no second repair. Hook timing runs beside the review. The coordinator ruled the round-2 point (interpreter) as the last repair of that point; a new must fix on the interpreter choice in the next round goes to the coordinator unrepaired. Then `pr-text` must PASS. Before the push, check that each test file with a `Regression:` test loads on the code before its fix. Fetch origin right before the push, and rebase onto develop after #1600 (the #1406 fix) is in. Push and open the pull request when ready, but run `ship --stage merge` only after the coordinator says that release 9 is on main. The pull request opens with plain `gh pr create --body-file`, outside any stack, and says Refs #1587; the next release closes #1587. Ship: rebase merge, then the delivered stage; after the merge, `lsof` must show no tidy in the task worktree, and cleanup runs from a scratch checkout at the new develop tip. When merged, the coordinator gets the develop commit.

## Risks + recovery

- The code copy adds about 0.3 s to `ship --stage merge`, which waits minutes for CI anyway. A copy left by a killed tidy stays in the system temporary folder until the system clears it.
- The tidy now writes its result line into the main checkout's `.hard-eng/update-result.txt`, which Git ignores, so the next session there shows it.
- The tidy starts with no site packages (`-S`), so it can import only the standard library and the code copy; all its modules import that way today (checked with `python -I -S`). A later tidy change that needs a site package fails in the tests that run the started program. The interpreter is the real path of the base interpreter (`sys._base_executable`, else `sys.executable`), so a linked or copied virtual environment gives the interpreter behind it. None of the 48 Hard Eng modules that the tidy loads starts `sys.executable` again on its path.
- A base interpreter whose folder identity lies inside the task worktree (checked with `dart_pubspec._is_under_dir` and `_dir_identity`) starts no merge-time tidy, and nothing is printed; this case leaves the merged worktree to the once-a-day session tidy.
- The code copy and the tidy's temporary folder use `safe_temp_base` from `.hooks/dart_pubspec.py`, as `.hooks/bloat_audit.py` already does, so a temporary folder inside the task worktree is never used.
- Recovery: revert the fix commit; the tidy then runs in the task worktree again, and cleanup must wait for it.

## ux_reference

N/A — no screen changes; ship is a command-line step.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey; the tests run the real tidy program against fixture repositories.
Real service: N/A — the change adds and changes no call to an outside service; the tidy's forge reads are the same as before.
AI calls: N/A — no AI call.
Review declined: .hooks/worktree_cleanup.py:767 the stack-name guard of another merged worktree reads the task's `.local-stack/name` during the detached run :: disproved as a fault. Reading of the closed rule, which the coordinator confirmed in this session: "works only on paths outside that worktree" means no working folder, code, temporary folder, interpreter or write in the task worktree, and no result that depends on the folder still being there; a read whose result is right either way is not work in it. This read writes nothing and gives None for a missing file. When the task has a start script and shares its stack name with another checkout, `stop_stack` in cleanup keeps the task, so the tidy reads an existing file. Otherwise cleanup removes the task's own stack before the folder goes, or the task never had a stack to start, so a None for a removed task lets no wrong stack go.
Review declined: .hooks/worktree_cleanup.py:952 the namespace sweeps resolve `<task>/.hard-eng/browser` during the detached run :: disproved as a fault, with the same reading of the closed rule. `Path.resolve` writes nothing and does not fail on a missing folder, and `browser.output_folder` makes that folder with `mkdir`, never as a link, so the namespace name, and the result of both sweeps, are the same whether the task worktree still exists or not.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
