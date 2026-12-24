# Hook timing tool: a stop wins, equal code, printed times (#1522 #1400)

Status: Ready

## Outcome + scope

A stop signal ends a `hook_work` run, also when Python drops the exit that the signal handler raises, when the signal does not break the wait for a hook, and when it arrives during the cleanup. A head whose installed tree equals that of the base is not measured. Each entry prints its time, and the time of the last run with the same stored base. Non-goals: any hook file, the loaded-file set of an entry, a single counted run, recorded stat calls, a weaker rule for any count.
Journeys: N/A — these are command line tools of this repository; no person uses a screen or a message channel.

## Sources + coverage

Sources: issue #1522, read in full; issue #1400 with its comments, read in full; the builder brief and the start message of this builder, read in full; `features/backlog-batch-89/PLAN.md`, read in full.
Reviewer: None yet. A second reader did not read this plan.
Deliverables: None

- #1522, find where the main process is when the signal arrives: In scope — a stop that Python drops still ends the run
- #1522, the window in which a child runs and nobody stops it: In scope — a stop that breaks no wait ends a run that waits for a hook
- A stop that a repeat or a second signal brings into the cleanup leaves no folder: In scope — a stop during the cleanup ends the run after it
- #1400, a head with equal code needs no measure: In scope — a head with the installed tree of base is not measured
- #1400, ruling 9, each entry prints its elapsed time and the expected time: In scope — each entry prints its time
- #1400, the wall time of a full run and of a rerun: In scope — real wall times of guard, session and stop
- #1400, the exact loaded-file set of an entry and `equal code` by that set (design step 1, rulings 7 and 8): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the full measure of the guard entries, which alone have an exact set, takes about 12 s now
- #1400, one counted run when no function varies (design step 3, ruling 6): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the sampler counts follow the run time, so one run shows no noise and a normal step would read as more work
- #1400, stat calls recorded (ruling 7): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); only the exact loaded-file set reads them

## Repository context

`hook_work.py` and `hook_work_case.py` hold 922 and 907 lines; both have room, so no module is added. `stops_exit` in `hook_work_case.py` is used by `hook_work.py` and `project_compare.py`. No shipped hook file changes.
Same cause: the handler of `stops_exit` raises in the frame that the signal finds. Python drops an exception that leaves a `__del__`, a weakref callback or a gc callback, and prints "Exception ignored in". A handler also runs only between Python steps, so a signal that lands just before a wait is handled when the wait ends. `join_merge.py` holds the same kind of handler in a hook file; its restore runs in a `finally`, so a dropped stop does not skip it, and it is left as it is.
Single source: the handlers stay in `hook_work_case.py`; the installed tree is read in `extract_tree`, which writes it; records stay in `load_record` and `save_record`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's start message authorizes the build and local commits; delivery is the coordinator's.
Decisions:
- #1522: the CI failure was not reproduced as it happened. What is shown: a stop that Python drops makes the run wait for the hook of head, and a test that waits 60 s then fails with the same words as CI. CI sent the signal while the clone of head was built, when the run starts many short Git processes.
- A dropped stop is raised again 0.05 s later through the deadline signal, from `sys.unraisablehook`, and again until it gets through. A stop that gets through is not repeated, so no `except` or `finally` of a normal stop is cut short. A stop that is still not through at the end ends the run there.
- `KeyboardInterrupt` that Python drops is raised again too, so one Ctrl-C is enough.
- The wait for a hook ends by itself each second, and then waits again. A random signal run showed the real window: in 2 of 4,000 and 2 of 4,000 starts the handler ran only after the child ended.
- A stop during the cleanup of the scratch folder is held until the folder is removed. That takes at most 10 s. Before, a second signal left the folder for the next run to remove.
- Equal code: the installed tree is each path under `.hooks` and `.agents` as the clones get it, with its mode and its bytes or link target. When base and head give one digest, every entry prints `equal code: no measure needed` with it, verdict `yes`, and no case is built and no hook is run. All entries install the same trees, so they are cleared or measured together. The case is the same for both sides by construction.
- A change of `hook_work.py` in head does not matter for an entry: the tool that runs is the one of the checkout, on both sides.
- Newly accepted: a head with an equal installed tree reads `yes` also where a measure gave `no verdict` (a case that the hook refuses, or two copies of the base that disagree) or a `no` from noise.
- Three tests compared base with base, so they now take the head of the same repository, which differs in one text. Their expected values do not change.
- Times: the record of an entry holds the seconds of the last run that got a timing with it. A record without them prints no expected time. The time does not depend on `--samples` or `--runs` in the key, so it is a guide only.

## Acceptance + steps

- [ ] Regression: a run whose stop Python drops ends, and leaves no temp folder (#1522) → `tests/test_hook_work_stop.py::test_a_run_whose_stop_python_dropped_ends_and_leaves_no_temp_folder`; fix in `hook_work_case.py`
- [ ] Logic: a stop dropped in a `__del__`, a weakref callback or a gc callback, and a dropped `KeyboardInterrupt`, still ends the run (#1522) → `tests/test_hook_work_stop.py::test_a_stop_that_python_drops_in_a_callback_still_ends_the_run`
- [ ] Logic: a dropped stop gives back the handlers and the deadline, and ends the run even at its last line (#1686) → `tests/test_hook_work_stop.py::test_a_dropped_stop_gives_back_the_deadline_and_ends_even_at_the_last_line`
- [ ] Regression: a stop that breaks no wait ends a run that waits for a hook (#1522) → `tests/test_hook_work_stop.py::test_a_stop_that_breaks_no_wait_ends_a_run_that_waits_for_a_hook`; fix in `hook_work.py`
- [ ] Regression: a stop during the cleanup ends the run after it, and the folder is removed (#1522) → `tests/test_hook_work_stop.py::test_a_stop_during_the_cleanup_ends_the_run_after_the_folder_is_removed`; fix in `hook_work.py` and `hook_work_case.py`
- [ ] Regression: a head with the installed tree of base is not measured (#1400) → `tests/test_hook_work_store.py::test_a_head_with_the_installed_tree_of_base_is_not_measured`; fix in `hook_work.py` and `hook_work_case.py`
- [ ] Logic: a head with one more file, one other byte, mode or link target, or a file in place of a link, is measured (#1400) → `tests/test_hook_work_store.py::test_a_head_whose_installed_tree_differs_is_measured`
- [ ] Regression: each entry prints its time, and the stored time when its record holds one (#1400) → `tests/test_hook_work_store.py::test_each_entry_prints_its_time_and_the_time_of_the_stored_record`; fix in `hook_work.py` and `hook_work_case.py`
- [ ] Logic: real wall times of guard, session and stop, for a first run and a rerun, with the load (#1400) → Verification

## Baseline + execution

Result: Passed
Evidence: The branch stands on batch 89, whose plan records its checks. Each red test of this plan was run on the unchanged source and failed for its fault; the stopped run waited in `select` under `Clone.once`, and the test failed with `timed out after 60 seconds`.
Execution: one builder. Commits: this plan; for each fault its test and then its fix; the closing record.

## Risks + recovery

A head that is cleared by equal code runs no hook, so it says nothing about whether the hook passes. A stop that lands while a child process is being started can still leave that child running; the tool itself ends. The waits of the setup of the standard case and of `project_compare.py` are not woken, so a stop that lands just before one of them acts when it ends. Recovery: revert the commits.

## ux_reference

N/A — no screen changes; only printed lines of a command.

## Verification

Result: Pending
Evidence: Pending.
E2E: N/A — no user journey; the tests run the real tools against local repositories.
Real service: N/A — no outside service; the tools run with no network.
AI calls: N/A — no model call in the changed code.
Retro: Pending.

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch and lands it.
