# Hook timing tool: a stop wins, equal code, printed times (#1522 #1400)

Status: Complete

## Outcome + scope

A stop signal ends a `hook_work` run, also when Python drops the exit that the signal handler raises, when the signal does not break the wait for a hook, and when it arrives during the cleanup. A head whose installed tree equals that of the base is not measured. Each entry prints its time, and the time of the last run with the same stored base. Non-goals: any hook file, the loaded-file set of an entry, a single counted run, recorded stat calls, a weaker rule for any count.
Journeys: N/A — these are command line tools of this repository; no person uses a screen or a message channel.

## Sources + coverage

Sources: issue #1522, read in full; issue #1400 with its comments, read in full; the builder brief and the start message of this builder, read in full; `features/backlog-batch-89/PLAN.md`, read in full.
Reviewer: a second reader read the sources and this plan, and attacked the code by running it. It found one real fault, a second stop that kept a hook alive or left the folder, a stop lost after an ignored interrupt, a damaged stored time, no time on an equal-code entry, and rows that promised more than was measured or named no owner. Repaired: each is a test, a row or a limit here.
Deliverables: None

- #1522, find where the main process is when the signal arrives; two possible causes are shown and closed, the cause of the one CI failure is not proven: In scope — a run whose stop Python drops ends
- #1522, the window in which a child runs and nobody stops it: In scope — a stop that breaks no wait ends a run that waits for a hook
- #1522, suggestion 2, a run that does not end fails soon with its process tree: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); batch 89 built it, see `features/backlog-batch-89/PLAN.md`
- A second stop while the run ends: In scope — a second stop does not keep the hook alive or cut the cleanup
- A stop that a repeat or a second signal brings into the cleanup leaves no folder: In scope — a stop during the cleanup ends the run after it
- #1400, a head with equal code needs no measure: In scope — a head with the installed tree of base is not measured
- #1400, ruling 9, each entry prints its elapsed time and the expected time: In scope — each entry prints its time
- #1400, rulings 1 to 5, the stored base, the sampler counts and the two sources of noise that stay (the process table and the pipe wait loop): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); batch 89 built the stored base and shows the sampler counts apart; the printed lines do not name the two sources
- #1400, ruling 10, the time before this work and the time of pre-push: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); a shared machine gives no fair before and after, and pre-push did not end in 540 s
- #1400, the wall time of a full run and of a rerun: In scope — real wall times of guard, session and stop
- #1400, the exact loaded-file set of an entry and `equal code` by that set (design step 1, rulings 7 and 8): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the guard entries alone have an exact set, and the full measure of one took 7 s here
- #1400, one counted run when no function varies (design step 3, ruling 6): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the sampler counts follow the run time, so one run shows no noise and a normal step would read as more work
- #1400, stat calls recorded (ruling 7): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); only the exact loaded-file set reads them

## Repository context

`hook_work_case.py` would be full after this change, so the handlers move to a small module, `run_stops.py`. Its `stops_exit` is used by `hook_work.py` and `project_compare.py`. No shipped hook file changes.
Same cause: the handler of `stops_exit` raises in the frame that the signal finds. Python drops an exception that leaves a `__del__`, a weakref callback or a gc callback, and prints "Exception ignored in". A handler also runs only between Python steps, so a signal that lands just before a wait is handled when the wait ends. `join_merge.py` holds the same kind of handler in a hook file; its restore runs in a `finally`, so a dropped stop does not skip it, and it is left as it is.
Single source: the handlers live in `run_stops.py`; the installed tree is read in `extract_tree`, which writes it; records stay in `load_record` and `save_record`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's start message authorizes the build and local commits; delivery is the coordinator's.
Decisions:
- #1522: the CI failure was not reproduced as it happened. What is shown: a stop that Python drops makes the run wait for the hook of head, and a test that waits 60 s then fails with the same words as CI. CI sent the signal while the clone of head was built, when the run starts many short Git processes.
- A dropped stop is raised again 0.05 s later through the deadline signal, from `sys.unraisablehook`, and again until it gets through. A stop that gets through is not repeated, so no `except` or `finally` of a normal stop is cut short. A stop that is still not through at the end ends the run there.
- `KeyboardInterrupt` that Python drops is raised again too, so one Ctrl-C is enough.
- The wait for a hook ends by itself each second, and then waits again. A run with signals at random times showed the real window: in 5 of 24,000 starts the handler ran only after the child ended. A handler that runs between the start of a child and its wait did not make the tool wait; it can leave the child running.
- After the first stop that gets through, a further one changes nothing, so neither the kill of the hook nor the cleanup is cut short. An interrupt that the shell ignores stays ignored.
- A stop during the cleanup of the scratch folder is held until the folder is removed. That takes at most 10 s. Before, a second signal left the folder for the next run to remove.
- Equal code: the installed tree is each path under `.hooks` and `.agents` as the clones get it, with its mode and its bytes or link target. When base and head give one digest, every entry prints `equal code: no measure needed` with it, verdict `yes`, and no case is built and no hook is run. All entries install the same trees, so they are cleared or measured together. The case is the same for both sides by construction.
- A change of `hook_work.py` in head does not matter for an entry: the tool that runs is the one of the checkout, on both sides.
- Newly accepted: a head with an equal installed tree reads `yes` also where a measure gave `no verdict` (a case that the hook refuses, or two copies of the base that disagree) or a `no` from noise.
- Four tests compared one tree with itself. They now take a head that differs, and their expected values do not change. One of them, the real refused push, clones this repository and adds one empty hook file.
- Times: the record of an entry holds the seconds of the last run that got a timing with it. A record without them prints no expected time. The time does not depend on `--samples` or `--runs` in the key, so it is a guide only.

## Acceptance + steps

- [x] Regression: a run whose stop Python drops ends, and leaves no temp folder (#1522) → `tests/test_hook_work_stop.py::test_a_run_whose_stop_python_dropped_ends_and_leaves_no_temp_folder`; fix in `hook_work_case.py`
- [x] Logic: a stop dropped in a `__del__`, a weakref callback or a gc callback, and a dropped `KeyboardInterrupt`, still ends the run (#1522) → `tests/test_hook_work_stop.py::test_a_stop_that_python_drops_in_a_callback_still_ends_the_run`
- [x] Logic: a dropped stop gives back the handlers and the deadline, and ends the run even at its last line (#1686) → `tests/test_hook_work_stop.py::test_a_dropped_stop_gives_back_the_deadline_and_ends_even_at_the_last_line`
- [x] Regression: a stop that breaks no wait ends a run that waits for a hook (#1522) → `tests/test_hook_work_stop.py::test_a_stop_that_breaks_no_wait_ends_a_run_that_waits_for_a_hook`; fix in `hook_work.py`
- [x] Regression: a stop during the cleanup ends the run after it, and the folder is removed (#1522) → `tests/test_hook_work_stop.py::test_a_stop_during_the_cleanup_ends_the_run_after_the_folder_is_removed`; fix in `hook_work.py` and `hook_work_case.py`
- [x] Logic: a second stop does not keep the hook alive or cut the cleanup (#1522) → `tests/test_hook_work_stop.py::test_a_second_stop_while_the_run_ends_does_not_keep_the_hook_alive`, `tests/test_hook_work_stop.py::test_a_stop_that_got_through_ends_a_cleanup_with_a_waiting_repeat`
- [x] Logic: a stop in the cleanup counts also after an ignored interrupt → `tests/test_hook_work_stop.py::test_a_stop_in_the_cleanup_counts_after_an_ignored_interrupt`
- [x] Logic: a damaged stored time gives no expected time → `tests/test_hook_work_store.py::test_a_damaged_stored_time_gives_no_expected_time`
- [x] Regression: a head with the installed tree of base is not measured (#1400) → `tests/test_hook_work_store.py::test_a_head_with_the_installed_tree_of_base_is_not_measured`; fix in `hook_work.py` and `hook_work_case.py`
- [x] Logic: a head with one more file, one other byte, mode or link target, or a file in place of a link, is measured (#1400) → `tests/test_hook_work_store.py::test_a_head_whose_installed_tree_differs_is_measured`
- [x] Regression: each entry prints its time, and the stored time when its record holds one (#1400) → `tests/test_hook_work_store.py::test_each_entry_prints_its_time_and_the_time_of_the_stored_record`; fix in `hook_work.py` and `hook_work_case.py`
- [x] Logic: real wall times of guard, session and stop, for a first run and a rerun, with the load (#1400) → N/A — a measurement on one machine, recorded in Verification

## Baseline + execution

Result: Passed
Evidence: On 24 Dec 2026, together with the other open rests on the head that lands before them: static and quick pass every gate and the plan check; the commit order check printed `None`; the red proof gave `bad: 0` for 9 regression tests; the changed test files passed, 246 tests. The rest shard failed only `source-freshness` (HTTP 403 on this machine). `hook_work.py` gave counts at or under the base and CPU inside the band for guard, session, stop and pre-push. With no Git identity and no proxy the stop tests pass too, also when a shell starts them with the interrupt ignored.
Execution: one builder. Commits: this plan; for each fault its test and then its fix; the closing record.

## Risks + recovery

A head that is cleared by equal code runs no hook, so it says nothing about whether the hook passes. A stop that lands while a child process is being started can still leave that child running; the tool itself ends. Only the hook is killed: a process that the hook started, such as a gate, can go on after a stop and disturb the next measure. Equal code does not see files outside `.hooks` and `.agents`, submodule files that no skill link names, or files marked `export-ignore`; the measure did not see them either. The waits of the setup of the standard case and of `project_compare.py` are not woken, so a stop that lands just before one of them acts when it ends. Recovery: revert the commits.

## ux_reference

N/A — no screen changes; only printed lines of a command.

## Verification

Result: Passed
Evidence: On 24 Dec 2026. Red proof on the head of batch 89 as the base: 5 regression tests failed before their fix, `bad: 0`, and the order check printed `order: None`. The 15 test files that name `hook_work`, `project_compare` or `release_canary`, and the hook input rule test: 403 passed and 2 failed. The 2 are a difference of 7 Python calls in small test cases of `tests/test_hook_work_skill_pad.py`; in 12 runs of that file on each side, the code before this change and this change each had such failures in 3 runs. The rest shard passed 21 gates and failed `source-freshness` with HTTP 403. Static and quick checks passed every gate. With the base before batch 89, the order check also reports five `regression first` lines, because a commit of batch 89 changed the same two files.
Wall times: a Linux machine with 4 cores that other work shared, load 1.1 to 3.3, the default count of runs, a head that differs from base in one hook file. guard: 6.7 s first, 6.8 s rerun. session: 66.0 s first, 66.7 s rerun, which counted its base again. stop: 133.5 s first, 96.9 s rerun with the stored base. The three entries in one command, with the standard case: 214 s and 177 s. The same command with an equal head: 2.7 s. pre-push did not end in 540 s and was stopped with SIGTERM; no folder and no process of it stayed.
E2E: N/A — no user journey; the tests run the real tools against local repositories.
Real service: N/A — no outside service; the tools run with no network.
AI calls: N/A — no model call in the changed code.
Retro: Faults on the base branch that the tests gate should have caught: a stop that Python drops → `tests/test_hook_work_stop.py::test_a_run_whose_stop_python_dropped_ends_and_leaves_no_temp_folder`; a stop that broke no wait → `tests/test_hook_work_stop.py::test_a_stop_that_breaks_no_wait_ends_a_run_that_waits_for_a_hook`. No new rule text or check.

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch and lands it.
