# Test seal folders carry their owner and are removed when it is gone, and one test run installs its tools once

Status: Draft

## Outcome + scope

A test run on this Mac makes one `hard-eng-seal-*` folder for each test process and leaves it when a signal kills the process; each xdist worker also installs its own tools, 336 MB to 903 MB each (#1033). After this change the folder name holds the owner's process id, each test run removes the folders whose owner has ended, and the workers of one run share one tool folder, so a run installs its tools once. Non-goals: tests' own `tmp_path` files (pytest owns them); the tool installs that tests make into their own folders; `.hooks/tool_setup.py` and every other file of `capture_fresh.TAKING_FILES` (the brief bars them unless no other place can hold the fix).
Journeys: N/A — no product user journey; this changes the test suite's own set-up.

## Sources + coverage

Sources: hard-eng issue #1033, read in full; the task owner's brief for #1033 (message 1 of seal-churn-1033-scratch/owner-messages.txt), read in full
Reviewer: Pending
Deliverables: None

- #1033 problem 1, `atexit` does not run when a signal kills the process, so the folder stays: In scope — A killed test run leaves its seal folder, and the next run removes it
- #1033 problem 1, "the test seal folders have none" (no sweep): Proposal — wrong on the base: `stale_updates.sweep_temporary` already removes `hard-eng-seal-<8 characters>` folders after 24 hours, which is why the old names stay in its pattern; the pid name needs the pattern too, so a folder is not lost to that backstop; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #1033 problem 2, each worker installs its own tools under its own seal folder: In scope — The workers of one test run share one tool folder
- #1033 measured, 27 of 87 folders were dead and 48 held tools: In scope — A killed test run leaves its seal folder, and the next run removes it
- #1033 reproduction 1 and 2, a 45 second time limit leaves the main process's folder: In scope — A killed test run leaves its seal folder, and the next run removes it
- #1033 reproduction 3, a run with no time limit leaves 0 folders: In scope — A killed test run leaves its seal folder, and the next run removes it
- #1033 suggestion 1, the owner process id in the folder name: In scope — A seal folder name carries its owner's process id
- #1033 suggestion 1, remove each folder whose process is not alive at test start: In scope — A killed test run leaves its seal folder, and the next run removes it
- #1033 suggestion 1, a live process keeps its folder, so a reused id only delays a removal: In scope — The sweep keeps a folder whose owner is alive, an old-form name, a link and a file
- #1033 suggestion 2, the workers of one run share one tool folder: In scope — The workers of one test run share one tool folder
- #1033 suggestion 2, prove parallel installs into it are safe under the install locks: In scope — Parallel workers install into one folder once, under the existing install locks
- #1033 suggestion 3, a test that kills a run and shows the next run removes the folder: In scope — A killed test run leaves its seal folder, and the next run removes it
- #1033 suggestion 3, tool installs per run, before and after: In scope — Measured before and after on one command: installs, files, time and peak size
- #1033 suggestion 3, test time and peak temp folder size, before and after: In scope — Measured before and after on one command: installs, files, time and peak size
- Task owner's brief 1, seal folder names carry the owner process id: In scope — A seal folder name carries its owner's process id
- Task owner's brief 2, workers of one run share one tool folder, with a test using real parallel workers: In scope — Parallel workers install into one folder once, under the existing install locks
- Task owner's brief 3, proof on the same command: a kill test, tool installs per run, files created per run, test time, peak temp folder size: In scope — Measured before and after on one command: installs, files, time and peak size
- Task owner's brief 4, no change to `.hooks/tool_setup.py` or another `TAKING_FILES` file unless no other place can hold the fix: In scope — No file of `capture_fresh.TAKING_FILES` changes
- Task owner's brief, the order: plan, red tests, code, static gates once, the full suite once in two halves, one challenge round and one closing round, then the Complete check: In scope — Gates and reviews run once at the end, in the brief's order
- Task owner's brief, free disk checked before each long run, floor 20 GiB: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); a working rule for the builder, with no code in this change

## Repository context

Owners: `tests/conftest.py` (the seal folder, `session_tool_folder` and the per-test temporary folder); `.hooks/stale_updates.py` (`TEMPORARY`, the 24 hour sweep of Hard Eng's own temporary folders; `alive`, the process check the new sweep reuses). The tool folder's locks are `text_readers.reader_folder`'s `install.lock`, `tool_setup.mise_launcher`'s `install.lock` and version lock, `tool_setup.provision_pinned`'s `install.lock` and `browser.ensure_tool`'s `browser-install.lock`.
Same cause: the readers of the seal folder's name are `tests/test_pr_create_check.py` (takes the name up to its last dash, still correct for the pid form), `tests/test_text_walls_update.py` (sets `RUNNER_TEMP` to the seal's own `runner` folder, which would be a second tool folder), `tests/test_browser.py` (patches `conftest.SEAL` to get a fresh tool folder) and `stale_updates.TEMPORARY`. `tests/test_text_readers.py` deletes the parser package inside the session tool folder, which a shared folder would let break another worker's read.
Single source: the tool folder of a run is `conftest.session_tool_folder()`; the name pattern of a seal folder is one regular expression in `tests/conftest.py`, and `stale_updates.TEMPORARY` names the same form for the hook sweep.

## Decisions + authorization

Blockers: The second reader has not run: under the builder rules the task owner starts it (`Reviewer: Pending`).
Handoff: Clarification
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Acceptance + steps

- [ ] A seal folder name carries its owner's process id → `tests/test_seal_folders.py::test_a_seal_folder_name_carries_the_owner_process_id`
- [ ] A killed test run leaves its seal folder, and the next run removes it → `tests/test_seal_folders.py::test_a_killed_run_leaves_its_seal_folder_and_the_next_run_removes_it`
- [ ] The sweep keeps a folder whose owner is alive, an old-form name, a link and a file → `tests/test_seal_folders.py::test_the_sweep_keeps_a_live_owners_folder_an_old_name_a_link_and_a_file`
- [ ] The 24 hour hook sweep also removes a seal folder with an owner process id in its name → `tests/test_storage_hygiene.py::test_sweep_temporary_removes_stale_seal_folders`
- [ ] The workers of one test run share one tool folder → `tests/test_seal_folders.py::test_the_workers_of_one_run_share_one_tool_folder`
- [ ] Parallel workers install into one folder once, under the existing install locks → `tests/test_parallel_installs.py::test_parallel_processes_build_one_reader_once` (4 real processes, one reader build under `text_readers.reader_folder`'s lock; passes on the base, since the lock already holds, so it has no red commit), `tests/test_tool_setup.py::test_concurrent_checks_share_one_installation` (existing: 4 real processes, one launcher install under the version and install locks) and `tests/test_seal_folders.py::test_the_workers_of_one_run_share_one_tool_folder` (the 2 real xdist workers of a `--dist each` run build one reader in the run's folder)
- [ ] A test that deletes the parser package does it in its own copy of the reader folder → `tests/test_text_readers.py::test_a_reader_with_its_parser_package_deleted_runs_again`
- [ ] No file of `capture_fresh.TAKING_FILES` changes → N/A — a diff check, not a test: `git diff origin/develop --stat` names none of the 15 files
- [ ] Measured before and after on one command: installs, files, time and peak size → N/A — measured, not a test; the table is under Verification
- [ ] Gates and reviews run once at the end, in the brief's order → N/A — a process step, not a behavior; the results are under Verification

## Baseline + execution

Result: Passed
Evidence: Base develop `386705e35`. The seal and tool tests come first in their own commit and fail on it: the folder name has no process id, a killed run's folder is not removed, and the two workers of a `--dist each` run report two tool folders.
Execution: one builder; plan, then failing tests, then the code.

## Risks + recovery

A reused process id keeps a dead folder until that id ends; it costs only disk. The main process owns the tool folder, so if it is killed, the folder stays until the next run's sweep, which is the same time a worker's folder would be removed. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
Real service: N/A — the change adds no call to an outside service.
E2E: N/A — test-suite set-up with no user journey; the kill and `--dist each` tests start real pytest runs.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
