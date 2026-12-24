# Backlog batch 80: tool setup works offline and in the sandbox, and the daily prune covers the shared tool folder (#1376, #1368, #1366, #1621)

Status: Complete

## Outcome + scope

The restart through uv works with a stale index and no network, and is not worse than the online restart. A managed Poetry gate with its own uv cache starts in the Codex sandbox. The daily tidy prunes Hard Eng's own uv cache, the shared Bun and mise caches, the tool folders and the launcher lock files that it skipped before. Non-goals: #1367, a uv wrapper for gates that change folders, a person's own mise store and a person's own uv cache.
Journeys: N/A — developer hook tooling changes; no app screen or message flow changes.

## Sources + coverage

Sources: the coordinator's builder rules and batch list for batch 80, read in full; issue #1376, read in full; issue #1368, read in full; issue #1366, read in full; issue #1621, read in full; issue #1367, read in full
Reviewer: a second reader of the plan and two readers of the code found missing rows and wrong statuses, a prune of the person's own uv cache that broke a detached program, a restart that stayed online after a uv update, lost file descriptors and signals, a repeated uv error with a private index, a silent wait and a test that passed without its guard. A third reader found a stale mark of a failed offline start, a crash on an unreadable settings folder and one more lost signal. Each is repaired below; the three kept launcher versions stay, as a Proposal row says.
Deliverables: None

- #1376 item 1, "With no network and a stale uv index, the restart through `uv run --with pyyaml` fails": In scope — a restart with a stale index and no network uses the PyYAML that the cache holds
- Batch list #1376, "go online only when it does not": In scope — the restart goes online when the cache holds no usable PyYAML or the offline start fails
- Batch list #1376, "with no extra process on the standard case": In scope — a restart from the cache starts uv one time
- The first Python during an offline restart: Proposal — it waits for uv, and uv does not replace it, so that it can go online when the offline start fails; it stays as one more waiting process, and no program starts two times; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- #1376 item 2, the doubled full stop: In scope — the Stop error already ends with one full stop
- #1376 item 3, the Stop signal in the pushed check: In scope — no Stop-only variable exists that a pushed check could get
- #1368, "A managed Poetry gate can use a writable uvx cache while the inner uv keeps the package's cache settings.": In scope — a managed Poetry gate gives uvx the writable cache and the inner uv keeps the package's cache
- #1368, "Gate-local cache settings should still take precedence, and shell commands should stay intact.": In scope — a cache that uvx reads itself stays, and a shell command keeps its words
- #1368 reproduction, the fill step: In scope — the sandbox warm-up uses the same writable cache
- #1366, "Each package can run the gate with its own cache": In scope — each of the two ways in the printed step lets the gate pass
- #1366, "Explicit gate settings should retain priority.": In scope — a cache that uvx reads itself stays
- #1366, a gate that changes folders: Proposal — the printed step is the supported way, and no `uv` wrapper chooses a cache for each start, because a wrapper is larger than the fault; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- #1621 fault 1, the stamp before the prune: In scope — a prune that was skipped runs again on the next tidy
- #1621 fault 2, Bun and mise caches: In scope — Bun and mise cache entries older than 30 days go
- #1621 fault 2, old uv schema folders: In scope — the pinned uv removes the old schema folders of the shared cache
- #1621 fault 2, old pinned scanner archives: Proposal — they stay while uv keeps their wheel entry, because an age limit can remove a scanner that an offline check needs; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- #1621 fault 3, tool folders that the table does not name: In scope — a tool folder that no table entry names goes 30 days after the tidy first saw it
- #1621 fault 3, the folder that `native_data_dir()` returns: In scope — the tidy prunes each data folder that is inside the shared folder
- A `MISE_DATA_DIR` or `HARD_ENG_NATIVE_DATA_DIR` outside the shared folder: Proposal — the tidy does not prune it, also when a CI job names it as kept, because it can be the person's or the runner's own store; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- #1621 fault 3, the launcher lock file: In scope — an old launcher goes with its lock file
- #1621 fault 3, "three launcher versions stay (reported: about 460 MB)": Proposal — the three stay: the current one and two others, because a checkout on another revision pins another mise and downloads a removed one again; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- #1621, "a prune must not remove a tool version that a held check or an older revision still needs", held check: In scope — a held store keeps its caches and tool folders
- #1621, the same limit, older revision: Proposal — the limit holds only in part: a tool folder, cache entry or uv schema folder that only an older revision uses can go after it was unused long enough, or with the next uv prune, and that revision downloads it again; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- A tool in use: In scope — a tool that a check provisions or a revision names loses its age mark
- A link out of the shared folder: In scope — the tidy follows no link out of the shared folder
- A person's own uv cache: In scope — the tidy never prunes the person's own uv cache
- Coordinator rule, "a test must never touch the real cache folders of this machine": In scope — each prune test works in a temporary folder only
- #1376 suggestion, "Run the default hook work for Stop and pre-push before review.": In scope — hook work for Stop and pre-push gives no new work
- #1367: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the batch list calls it a very rare case to do last, the seed step copies only the PyYAML archives, and a copy of the Git entries between two uv caches was not built or tried; #1367 stays open
- #1621 suggestion, "an age or size limit": In scope — Bun and mise cache entries older than 30 days go
- Proposal for the 30 days: Proposal — the age limit of caches and of unnamed tool folders is 30 days, and a tool folder goes only when its contents are that old too; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- Proposal for the uv prune: Proposal — the tidy starts `uv cache prune` from the parent of the cache, because uv refuses to prune from inside it; the shared cache is pruned only by the pinned uv of the tool store, and the person's own cache is never pruned; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- Proposal for the offline restart: Proposal — the restart names the newest cached PyYAML release, and a start that failed is not tried again with the same uv, cache and settings; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."

## Repository context

Owners: `.hooks/tool_setup.py` (`ensure_python_runtime`, `yaml_python`, `managed_command`, `provision_batch`, `prune_tool_versions`, `prune_launchers`, `held_launcher`, `mise_launcher`); `.hooks/sandbox_uv_cache.py` (`cache_environment`, `warm_gate_tools`); `.hooks/tidy_guards.py` (`prune_shared_caches`); `.hooks/bun_reach.py` (`install_launcher`, `cached_yaml`, `offline_guess`, `restart_from_cache`, `restart_if_it_starts`, `shared_lock`, `unmark_tools`).
Same cause: #1355 gave gates a writable uv cache and left `uvx` and changed folders out; it helped and #1368 and #1366 are what stayed. The stamp of `prune_shared_caches` has no earlier fix. Every other stamp that is written before its work, searched in `.hooks` for `stamp`: `worktree-pruned` is written after the removal, `browser-refreshed` and `hard-eng-warmed` after their success.
Single source: the folder name of a mise tool gets one function in `.hooks/tool_setup.py`; the install check and the prune use it. The writable sandbox cache stays owned by `.hooks/sandbox_uv_cache.py`. Searched `.hooks` for `replace(":", "-")` and for `--cache-dir`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the handover prompt of 23 Dec 2026 orders batch 80: "Decide design questions yourself."
Decision: `uv run --offline` alone fails when a newer release is listed and not cached. The restart therefore names the release that the cache holds.
Decision: the age of uv is not a test, because after a uv update the offline start would not run again while that release stays cached.
Decision: after a failed offline start, one hash of the uv file, cache, release, Python and settings goes to `offline-restart-failed` in Hard Eng's shared folder. It is read only before an offline start, and it needs no new process or module when no start failed.
Decision: the restarted program gets each inherited file descriptor, and the first Python passes on SIGHUP, SIGINT, SIGQUIT, SIGTERM and SIGUSR1 where they exist.
Decision: a check that waits for the store prints one line.
Decision: an offline start can still fail for a uv setting or another uv version. The first Python waits, and the restarted program writes one byte to a pipe. With no byte, the same command runs online as before.
Decision: `uvx --cache-dir` does not reach the inner uv. The writable cache is added only when `uvx` would read the default cache.
Decision: the prune runs in the daily tidy only. A check that provisions tools also removes the age mark of each, one file removal for each tool, and reads the lock file of the launcher one more time after it locks it.
Decision: `uv cache prune` removes each folder that it does not know (uv 0.11.32 and 0.14.0). For the shared cache the pinned uv runs while no check holds the store. The person's own cache is not pruned, because uv's lock does not protect a process that a `uv run` or `uvx` left running from it.
Decision: the pinned uv prune also removes `hard-eng-warmed`. The marks are written again when each other folder stays, so no quick check starts `uvx` again for them.
Decision: `install_launcher` moves to `.hooks/bun_reach.py`, which `tool_setup.py` already imports, because `tool_setup.py` is at 997 of 1,000 lines.
Decision: `cached_yaml` is in `.hooks/bun_reach.py` for the same reason. It lists folders and uses no pattern, so a restart compiles none.
Decision: the offline restart also needs uv's cached index answer for PyYAML, because a lockfile install caches a wheel without one.
Decision: `uv cache prune` run from inside the cache stops with "is inside the cache directory" (uv 0.11.32 and 0.14.0). The old daily prune therefore never ran.

## Acceptance + steps

- [x] Regression: a restart with a stale index and no network uses the PyYAML that the cache holds → `tests/test_tool_restart.py::test_a_stale_index_with_no_network_restarts_from_the_cache`; fixed file `.hooks/tool_setup.py`
- [x] Stated: hook work for Stop and pre-push gives no new work → N/A — it is a measured run, not a test; the result is in Verification
- [x] Logic: the restart goes online when the cache holds no usable PyYAML or the offline start fails → `tests/test_tool_restart.py::test_a_cache_without_a_usable_pyyaml_restarts_online` and `tests/test_tool_restart.py::test_an_offline_start_that_fails_restarts_online`
- [x] Logic: a restart from the cache starts uv one time → `tests/test_tool_restart.py::test_a_restart_from_the_cache_starts_uv_once`
- [x] Logic: a program that fails after an offline start runs one time and gives its exit code → `tests/test_tool_restart.py::test_a_program_that_fails_after_an_offline_start_runs_once`
- [x] Logic: a signal to the first start reaches the restarted program → `tests/test_tool_restart.py::test_a_signal_to_the_first_start_reaches_the_restarted_program`
- [x] Stated: the Stop error already ends with one full stop → `tests/test_stop_checks.py::test_stop_error_has_one_full_stop` (exists, from 9ff5dc86d)
- [x] Stated: no Stop-only variable exists that a pushed check could get → N/A — `HARD_ENG_STOP_CHECK` occurs in no file of the code or the tests
- [x] Regression: a managed Poetry gate gives uvx the writable cache and the inner uv keeps the package's cache → `tests/test_sandbox_gate_caches.py::test_a_poetry_gate_with_a_package_cache_starts`; fixed files `.hooks/tool_setup.py` and `.hooks/sandbox_uv_cache.py`
- [x] Logic: a cache that uvx reads itself stays, and a shell command keeps its words → `tests/test_sandbox_gate_caches.py::test_uvx_keeps_a_cache_that_a_setting_names`
- [x] Regression: the sandbox warm-up uses the same writable cache → `tests/test_sandbox_gate_caches.py::test_the_warm_up_of_a_poetry_package_uses_the_writable_cache`; fixed file `.hooks/sandbox_uv_cache.py`
- [x] Logic: each of the two ways in the printed step lets the gate pass → `tests/test_sandbox_gate_caches.py::test_the_printed_step_for_a_changed_folder_works`
- [x] Regression: a prune that was skipped runs again on the next tidy → `tests/test_shared_prune.py::test_a_skipped_prune_runs_again` and `tests/test_storage_hygiene.py::test_tidy_prunes_scanner_uv_cache_and_stale_dart_plugins`; fixed file `.hooks/tidy_guards.py`
- [x] Regression: Bun and mise cache entries older than 30 days go → `tests/test_shared_prune.py::test_old_bun_and_mise_cache_entries_go`; fixed file `.hooks/tidy_guards.py`
- [x] Regression: a tool folder that no table entry names goes 30 days after the tidy first saw it → `tests/test_shared_prune.py::test_an_unnamed_tool_folder_goes_after_thirty_days`; fixed files `.hooks/tidy_guards.py` and `.hooks/tool_setup.py`
- [x] Regression: the tidy prunes each data folder that is inside the shared folder, and leaves a person's mise store → `tests/test_shared_prune.py::test_only_a_data_folder_of_hard_eng_is_pruned`; fixed files `.hooks/tidy_guards.py` and `.hooks/tool_setup.py`
- [x] Regression: the daily tidy prunes its own uv cache with the real uv → `tests/test_shared_prune.py::test_the_tidy_prunes_the_shared_uv_cache_with_the_real_uv`; fixed file `.hooks/tidy_guards.py`
- [x] Regression: an old launcher goes with its lock file → `tests/test_shared_prune.py::test_an_old_launcher_goes_with_its_lock_file`; fixed file `.hooks/tool_setup.py`
- [x] Logic: a held store keeps its caches and tool folders → `tests/test_shared_prune.py::test_a_held_store_keeps_its_caches_and_tools`
- [x] Logic: each prune test works in a temporary folder only → `tests/test_shared_prune.py::test_old_bun_and_mise_cache_entries_go`
- [x] Logic: the pinned uv removes the old schema folders of the shared cache, only while no check holds the store → `tests/test_shared_prune.py::test_the_shared_uv_cache_needs_the_pinned_uv_and_no_check`
- [x] Logic: the warmed marks stay only while uv keeps each folder → `tests/test_shared_prune.py::test_a_prune_keeps_the_warmed_marks_only_while_uv_keeps_each_folder`
- [x] Logic: the tidy never prunes the person's own uv cache → `tests/test_shared_prune.py::test_the_tidy_never_prunes_the_persons_uv_cache`
- [x] Logic: a check that waits for a prune says so → `tests/test_shared_prune.py::test_a_check_that_waits_for_a_prune_says_so`
- [x] Logic: an updated uv still starts from the cache → `tests/test_tool_restart.py::test_an_updated_uv_still_starts_from_the_cache`
- [x] Logic: a failed offline start is not repeated until a setting changes → `tests/test_tool_restart.py::test_an_offline_start_that_fails_restarts_online`
- [x] Logic: the restarted program keeps an inherited file descriptor → `tests/test_tool_restart.py::test_the_restarted_program_keeps_an_inherited_file_descriptor`
- [x] Logic: a tool that a check provisions or a revision names loses its age mark → `tests/test_shared_prune.py::test_a_check_that_provisions_a_tool_clears_its_mark` and `tests/test_shared_prune.py::test_a_revision_that_names_a_tool_clears_its_mark_on_any_day`
- [x] Logic: a tool folder with a new install stays → `tests/test_shared_prune.py::test_a_tool_folder_with_a_new_install_stays`
- [x] Logic: the tidy follows no link out of the shared folder → `tests/test_shared_prune.py::test_a_link_out_of_the_shared_folder_is_not_followed` and `tests/test_shared_prune.py::test_a_linked_cache_is_not_followed`
- [x] Logic: a session never holds a lock file that a prune removed → `tests/test_shared_prune.py::test_a_session_never_holds_a_removed_lock_file`

## Baseline + execution

Result: Passed
Evidence: On the base, `develop` at `3519891d8`, with `CI=true`, `pytest` of `tests/test_storage_hygiene.py`, `tests/test_tool_environment.py`, `tests/test_tool_setup.py` and `tests/test_poetry_gates.py` gave 134 passed, exit 0.
Execution: One builder; the failing tests first, then one commit for each fix. The review runs through `challenge` and is owed.

## Risks + recovery

- Limit: the restart stays on the cached PyYAML release while the cache holds it.
- Limit: a cache folder that only a uv settings file names is not read; the restart then goes online as before.
- Limit: when an offline start fails, uv prints its error one time for that uv, cache and settings.
- Limit: after an offline start that failed for another cause, such as a full disk, the start goes online until uv, the release or a setting changes.
- Limit: a `SIGKILL` of the waiting first Python leaves uv running. With a terminal as its input, a `SIGQUIT` sent by `kill` to that Python alone does not reach the program.
- Limit: where the shared folder cannot be written, uv prints the error of a failed offline start each time.
- Limit: a revision before this change clears no age mark and does not check its lock file again.
- Limit: where the tool store holds no pinned uv, such as a mise shell with its own uv, the shared uv cache is not pruned.
- Limit: Hard Eng does not prune the person's own uv cache.
- Limit: a checkout on an older revision downloads a removed tool or cache entry again.
- Recovery: revert the commits of this branch.

## ux_reference

N/A — no screen changes; the change is hook tooling.

## Verification

Result: Passed
Evidence: On `develop` at `3519891d8` with `CI=true`: 85 test files that name a changed module gave 3,861 passed and 4 failed (exit 1). 3 of them also fail on the base on this machine: `test_stop_with_nothing_changed_starts_no_more_git_commands_than_before`, `test_fixture_git_guesses_no_commit_name_from_the_account` and `test_a_worktree_whose_submodule_file_was_touched_lately_counts_as_used`. The 4th named `bun_reach.py` as a new place of a temporary folder beside its target; its list is repaired. After that and a format and type repair, 9 test files of the changed code gave 263 passed, exit 0. After the last repairs (a new index answer, an unreadable settings folder, `SIGUSR2`), the 19 test files that name a module of these repairs gave 781 passed and 1 failed, the submodule test above that also fails on the base. The red proof found no order problem, 9 of 9 Regression tests red on the code before the fix, and bad 0. `hook_work.py --base 3519891d8` exit 0, run before the last repairs: `counts head <= base: yes` and `CPU difference inside the control band: yes` for stop, pre-push, session, guard and guard-sibling. The `uvx` cache choice against real `uvx`: 8 of 8 agree. A copy of a real tool store, with its whole mise cache aged out, still resolved 6 tools offline. `check --static` exit 0 with 5 gates passed and `check --quick` exit 0 with 7. `check --shard rest` exit 1: 21 gates passed, and only `source-freshness` failed, with HTTP 403 from the registry on this machine.
Review: owed. Fresh readers read earlier heads; no review ran through `challenge`.
Not checked: a real Codex sandbox, macOS, Windows, a real Bun cache after its prune, a uv version other than 0.11.32 and 0.14.0, the whole test suite, `check --full`.
E2E: N/A — no user journey; the real uv, uvx and mise runs are recorded in Evidence.
Real service: N/A — no outside service is called by the changed code; uv runs against a local index in the tests.
AI calls: N/A — none.
Retro: The first prune was tested with one uv only, and a check uses another → `tests/test_shared_prune.py::test_the_shared_uv_cache_needs_the_pinned_uv_and_no_check`. A sandbox test package with no `pyproject.toml` read the settings of a folder above it, so it passed on the code before its fix → each test package is now its own project.

Delivery target: Merge
Delivery: Pending — required remote proof.
