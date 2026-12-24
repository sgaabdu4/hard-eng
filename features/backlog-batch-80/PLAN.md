# Backlog batch 80: tool setup works offline and in the sandbox, and the daily prune covers the shared tool folder (#1376, #1368, #1366, #1621)

Status: Draft

## Outcome + scope

The restart through uv works with a stale index and no network, a managed Poetry gate with its own uv cache starts in the Codex sandbox, and the daily tidy prunes what it skipped before. Non-goals: #1367, a uv wrapper for gates that change folders, the old uv schema folders, and a person's own mise store.
Journeys: N/A — developer hook tooling changes; no app screen or message flow changes.

## Sources + coverage

Sources: the coordinator's builder rules and batch list for batch 80, read in full; issue #1376, read in full; issue #1368, read in full; issue #1366, read in full; issue #1621, read in full; issue #1367, read in full
Reviewer: Pending
Deliverables: None

- #1376 item 1, "With no network and a stale uv index, the restart through `uv run --with pyyaml` fails": In scope — a restart with a stale index and no network uses the PyYAML that the cache holds
- Batch list #1376, "go online only when it does not, with no extra process on the standard case": In scope — a cache with no usable PyYAML goes online as before
- #1376 item 2, the doubled full stop: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); already fixed by 9ff5dc86d, which is on this branch
- #1376 item 3, the Stop signal in the pushed check: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); `HARD_ENG_STOP_CHECK` occurs nowhere in the tree
- #1368, "A managed Poetry gate can use a writable uvx cache while the inner uv keeps the package's cache settings.": In scope — a managed Poetry gate gives uvx the writable cache and the inner uv keeps the package's cache
- #1368, "Gate-local cache settings should still take precedence, and shell commands should stay intact.": In scope — a cache that uvx reads itself stays, and a shell command keeps its words
- #1368 reproduction, the fill step: In scope — the sandbox warm-up uses the same writable cache
- #1366, "Each package can run the gate with its own cache": In scope — each of the two ways in the printed step lets the gate pass
- #1366, a way that needs no setting for each package: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); a `uv` wrapper for each start is larger than the fault
- #1621 fault 1, the stamp before the prune: In scope — a prune that was skipped runs again on the next tidy
- #1621 fault 2, Bun and mise caches: In scope — Bun and mise cache entries older than 30 days go
- #1621 fault 2, old uv schema folders and pinned scanner archives: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the batch list asks for the Bun and mise caches only
- #1621 fault 3, tool folders that the table does not name: In scope — a tool folder that no table entry names goes 30 days after the tidy first saw it
- #1621 fault 3, the folder that `native_data_dir()` returns: In scope — the tidy prunes the data folder that Hard Eng owns
- #1621 fault 3, the launcher lock file: In scope — an old launcher goes with its lock file
- #1621, "a prune must not remove a tool version that a held check or an older revision still needs": In scope — a held store keeps its caches and tool folders
- Coordinator rule, "a test must never touch the real cache folders of this machine": In scope — each prune test works in a temporary folder only
- #1376 suggestion, "Run the default hook work for Stop and pre-push before review.": In scope — hook work for Stop and pre-push gives no new work
- #1367: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); it needs a copy of locked Git entries between uv caches, which is not small
- Proposal for a person's own mise store: Proposal — a `MISE_DATA_DIR` outside Hard Eng's shared folder is not pruned, because other versions there belong to the person; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- Proposal for the 30 days: Proposal — the age limit of caches and of unnamed tool folders is 30 days; a checkout on an older revision downloads a removed tool again; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- Proposal for the offline restart: Proposal — the restart names the cached PyYAML release, and only when uv was installed before that release was cached; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."

## Repository context

Owners: `.hooks/tool_setup.py` (`ensure_python_runtime`, `yaml_python`, `managed_command`, `prune_tool_versions`, `prune_launchers`); `.hooks/sandbox_uv_cache.py` (`cache_environment`, `warm_gate_tools`); `.hooks/tidy_guards.py` (`prune_shared_caches`); `.hooks/bun_reach.py`.
Same cause: #1355 gave gates a writable uv cache and left `uvx` and changed folders out; it helped and #1368 and #1366 are what stayed. The stamp of `prune_shared_caches` has no earlier fix. Every other stamp that is written before its work, searched in `.hooks` for `stamp`: `worktree-pruned` is written after the removal, `browser-refreshed` and `hard-eng-warmed` after their success.
Single source: the folder name of a mise tool gets one function in `.hooks/tool_setup.py`; the install check and the prune use it. The writable sandbox cache stays owned by `.hooks/sandbox_uv_cache.py`. Searched `.hooks` for `replace(":", "-")` and for `--cache-dir`.

## Decisions + authorization

Blockers: the second reader has not run. This builder has no subagent tool, and the command line reader is not signed in. Resume: one reader reads the sources and this plan, then the plan is set Ready.
Handoff: Clarification
Authority: Autonomous — the handover prompt of 23 Dec 2026 orders batch 80: "Decide design questions yourself."
Decision: `uv run --offline` alone fails when a newer release is listed and not cached. The restart therefore names the release that the cache holds.
Decision: a uv installed after that release was cached can use another cache layout. The restart then goes online as before.
Decision: `uvx --cache-dir` does not reach the inner uv. The writable cache is added only when `uvx` would read the default cache.
Decision: the new prune work runs in the daily tidy only, so no hook does more work for it.
Decision: `install_launcher` moves to `.hooks/bun_reach.py`, which `tool_setup.py` already imports, because `tool_setup.py` is at 997 of 1,000 lines.

## Acceptance + steps

- [ ] Regression: a restart with a stale index and no network uses the PyYAML that the cache holds → `tests/test_tool_restart.py::test_a_stale_index_with_no_network_restarts_from_the_cache`; fixed file `.hooks/tool_setup.py`
- [ ] Stated: hook work for Stop and pre-push gives no new work → N/A — it is a measured run, not a test; the result is in Verification
- [ ] Logic: a cache with no usable PyYAML goes online as before → `tests/test_tool_restart.py::test_a_cache_without_a_usable_pyyaml_restarts_online`
- [ ] Regression: a managed Poetry gate gives uvx the writable cache and the inner uv keeps the package's cache → `tests/test_sandbox_gate_caches.py::test_a_poetry_gate_with_a_package_cache_starts`; fixed files `.hooks/tool_setup.py` and `.hooks/sandbox_uv_cache.py`
- [ ] Logic: a cache that uvx reads itself stays, and a shell command keeps its words → `tests/test_sandbox_gate_caches.py::test_uvx_keeps_a_cache_that_a_setting_names`
- [ ] Regression: the sandbox warm-up uses the same writable cache → `tests/test_sandbox_gate_caches.py::test_the_warm_up_of_a_poetry_package_uses_the_writable_cache`; fixed file `.hooks/sandbox_uv_cache.py`
- [ ] Logic: each of the two ways in the printed step lets the gate pass → `tests/test_sandbox_gate_caches.py::test_the_printed_step_for_a_changed_folder_works`
- [ ] Regression: a prune that was skipped runs again on the next tidy → `tests/test_shared_prune.py::test_a_skipped_prune_runs_again` and `tests/test_storage_hygiene.py::test_tidy_prunes_scanner_uv_cache_and_stale_dart_plugins`; fixed file `.hooks/tidy_guards.py`
- [ ] Regression: Bun and mise cache entries older than 30 days go → `tests/test_shared_prune.py::test_old_bun_and_mise_cache_entries_go`; fixed file `.hooks/tidy_guards.py`
- [ ] Regression: a tool folder that no table entry names goes 30 days after the tidy first saw it → `tests/test_shared_prune.py::test_an_unnamed_tool_folder_goes_after_thirty_days`; fixed files `.hooks/tidy_guards.py` and `.hooks/tool_setup.py`
- [ ] Regression: the tidy prunes the data folder that Hard Eng owns, and leaves a person's mise store → `tests/test_shared_prune.py::test_only_a_data_folder_of_hard_eng_is_pruned`; fixed files `.hooks/tidy_guards.py` and `.hooks/tool_setup.py`
- [ ] Regression: an old launcher goes with its lock file → `tests/test_shared_prune.py::test_an_old_launcher_goes_with_its_lock_file`; fixed file `.hooks/tool_setup.py`
- [ ] Logic: a held store keeps its caches and tool folders → `tests/test_shared_prune.py::test_a_held_store_keeps_its_caches_and_tools`
- [ ] Logic: each prune test works in a temporary folder only → `tests/test_shared_prune.py::test_old_bun_and_mise_cache_entries_go`

## Baseline + execution

Result: Passed
Evidence: On the branch point 7f97b23bc, `pytest` of `tests/test_storage_hygiene.py`, `tests/test_tool_environment.py`, `tests/test_tool_setup.py` and `tests/test_poetry_gates.py` gave 131 passed and 3 failed. The 3 failures come from a `UV_NATIVE_TLS` warning that this machine's environment makes uv print. With that variable unset, `tests/test_tool_environment.py` gave 52 passed, exit 0. `check --base origin/join-local --static` exited 0.
Execution: One builder; the failing tests first, then one commit for each fix. The review runs through `challenge` and is owed.

## Risks + recovery

- Limit: the restart stays on the cached PyYAML release while the cache holds it.
- Limit: a cache folder that only a uv settings file names is not read; the restart then goes online as before.
- Limit: a change of package index after the release was cached can make the offline restart fail.
- Limit: a checkout on an older revision downloads a removed tool or cache entry again.
- Recovery: revert the commits of this branch.

## ux_reference

N/A — no screen changes; the change is hook tooling.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey; real uv, uvx, Bun and mise runs are recorded in Evidence.
Real service: N/A — no outside service is called by the changed code; uv runs against a local index in the tests.
AI calls: N/A — none.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
