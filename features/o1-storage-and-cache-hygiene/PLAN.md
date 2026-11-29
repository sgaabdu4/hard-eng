# O(1) shared tool storage and bounded cache hygiene

Status: Complete

## Outcome + scope

Hard Eng keeps local native tools, Python scanner caches, Dart analyzer plugin caches, temporary snapshot worktrees and idle worktree build folders bounded across linked worktrees instead of growing per checkout and per hour. Non-goals: changing CI `RUNNER_TEMP` paths, altering project dependency managers or deleting user agent transcripts and databases.

## Sources + coverage

Sources: N/A — user request in this session to fix Hard Eng's per-worktree tool copies, hourly uv scanner bloat, Dart analyzer plugin cache growth and stale worktree/build cleanup, targeting develop and releasing to main; no other source.

## Repository context

Owners: `.hooks/tool_setup.py` (`DART_CACHE`, `release_cutoff`, `scanner_uv_cache`, `scanner_uv_env`, `command_uv_env`, `scanner_version`, `held_launcher`, `use_installed_tools`, `broken_tools`, `provision_latest`, `_install_and_export`, `export_tool_paths`, `checkout_storage`, `prune_tool_versions`, `prune_checkouts`, `managed_command`); `.hooks/gitleaks_scan.py` (`run_gate_command`); `.hooks/resolved_settings.py` (`printed`, `shown`); `.hooks/project_setup.py` (`python_interpreter`); `.hooks/hot_paths.py` (`findings`); `.hooks/poetry_freshness.py` (`solver_versions`); `.hooks/mutation.py` (`run`); `.hooks/ship_actions.py` (`snapshot`); `.hooks/stale_updates.py` (`TEMPORARY`, `BUILD_CACHES`, `abandoned`, `remove_stale_candidates`, `Tidy.target_reason`, `Tidy.trim_target`, `Tidy.run`); `.hooks/tidy_guards.py` (`flutter_build_cache`, `next_build_cache`, `prune_shared_caches`); `tests/conftest.py`, `tests/test_ci_setup.py`, `tests/test_tool_setup.py`, `tests/test_tool_execution.py`, `tests/test_storage_hygiene.py`.
Same cause: Earlier commit `088f79ce` isolated tools into `checkouts/<hash>` to stop revisions overwriting one unhashed `bun-node/node` shim and reused a checkout's tools for its push snapshot; that helped shim collisions but duplicated ~300-875 MB per linked worktree. `bun-node/<hash>/node` and locked `mise-launcher/<version>` now prevent collisions directly, so one shared `hard-eng-tools/shared` folder with `use.lock` and `install.lock` replaces per-checkout folders while pruning legacy `checkouts/<hash>` entries. Escaped bug: `stale_updates.abandoned` returned `False` on `FileNotFoundError` and `remove_stale_candidates` only unlocked worktrees matching `OWNER`, leaving missing locked `hard-eng-push-*` worktrees stuck in Git's worktree list forever; both are fixed here.
Single source: `shared_tool_folder()` in `.hooks/tool_setup.py` owns the shared tool root, `scanner_uv_cache()` owns the managed `uvx` cache path, `release_cutoff()` owns the daily cutoff string, and `prune_shared_caches()` in `.hooks/tidy_guards.py` owns the shared cache pruning rules called from `stale_updates.Tidy.run`. Searched `.hooks/` for `checkout_storage`, `release_cutoff`, `TEMPORARY`, `trim_target`, and `dart analyze`; all callers route through these owners.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the user authorized implementing these storage and cache hygiene fixes on latest `develop`, testing them, merging to `develop` and releasing to `main` in this session (2026-11-29).

## Acceptance + steps

- [x] Local checkouts share one `hard-eng-tools/shared` tool store (`mise`, `mise-launcher`, `bun-node`) with `LOCK_SH`/`LOCK_EX` coordination, keep distinct content-hashed shims across revisions, resolve exported tool paths, uninstall only broken versions, prune old unheld tool versions and remove legacy `checkouts/<hash>` folders for deleted or migrated checkouts → `tests/test_storage_hygiene.py::test_local_checkouts_share_one_tool_store_and_prune_legacy_copies`, `tests/test_storage_hygiene.py::test_use_installed_tools_holds_launcher_and_install_locks`, `tests/test_storage_hygiene.py::test_broken_tool_reinstall_uninstalls_only_the_broken_version` and `tests/test_tool_setup.py::test_checkouts_on_different_revisions_keep_their_own_shims`.
- [x] `release_cutoff()` floors `--exclude-newer` to the UTC day (`00:00:00Z`), and every managed `uvx` caller outside CI uses `hard-eng-tools/uv-cache` when `UV_CACHE_DIR` is unset → `tests/test_storage_hygiene.py::test_release_cutoff_floors_to_the_utc_day`, `tests/test_storage_hygiene.py::test_managed_uvx_scanners_use_the_shared_scanner_uv_cache_outside_ci` and `tests/test_storage_hygiene.py::test_all_managed_uvx_callers_use_the_scanner_uv_cache`.
- [x] `ship_actions.snapshot()` sets `HARD_ENG_DART_CACHE` and `ANALYZER_STATE_LOCATION_OVERRIDE` in its temporary directory and `managed_command()` passes `--cache=<path>` to `dart analyze` unless `--cache` is already set, leaving `~/.dartServer` untouched for both `dart analyze` and `flutter analyze` → `tests/test_storage_hygiene.py::test_snapshot_dart_analyze_uses_temporary_cache`.
- [x] `stale_updates.remove_stale_candidates()` unlocks and prunes missing locked `hard-eng-push-*` and `hard-eng-update-*` worktrees, and `sweep_temporary()` also removes stale `hard-eng-seal-*` folders → `tests/test_storage_hygiene.py::test_missing_locked_push_worktree_is_unlocked_and_pruned` and `tests/test_storage_hygiene.py::test_sweep_temporary_removes_stale_seal_folders`.
- [x] `tidy` prunes `hard-eng-tools/uv-cache`, skips a locked default `uv` cache without blocking, and prunes `~/.dartServer/.plugin_manager/*` entries idle for more than 7 days (at most once per day, skipping symlinks and open paths) → `tests/test_storage_hygiene.py::test_tidy_prunes_scanner_uv_cache_and_stale_dart_plugins`.
- [x] `tidy` trims idle (>24h), git-ignored, untracked `.dart_tool/flutter_build` and `.next/cache` build caches in inactive secondary worktrees under the same safety guards as Cargo `target/` → `tests/test_storage_hygiene.py::test_tidy_trims_idle_flutter_and_next_caches_with_guards`.

## Baseline + execution

Result: Passed
Evidence: 2026-11-29 on `origin/develop` `405ee0a8` (whose GitHub Actions `Hard Eng` and `Canary` runs passed): `uv run --no-sync --with pyyaml python .hooks/hard-eng.py check --plan-stage Draft --base origin/develop` exited 0 (secrets-files and secrets-history passed); `check --plan-stage Ready --base origin/develop` exited 0; focused baseline pytest on `test_tool_setup.py`, `test_tool_environment.py`, `test_tidy.py`, `test_tidy_safety.py`, `test_tidy_rules.py`, `test_tidy_end.py` passed (151 passed after submodule init).
Execution: One builder, this session; independent `challenge` review on the final head before shipping to `develop`, then release PR `develop` → `main`.

## Risks + recovery

Sharing one local `mise` store means concurrent checks share `MISE_DATA_DIR`; `use.lock` (`LOCK_SH`) and `install.lock` (`LOCK_EX`) serialize writes, and pruning old tool versions only runs when `LOCK_EX | LOCK_NB` on `use.lock` confirms no other check is running. Changing `release_cutoff()` from hour to day keeps scanner pins up to 24 hours longer within the 2-day release-age window. Removing stale `.plugin_manager` folders older than 7 days only triggers a one-time Dart recompile if an older project reopens later. Revert the commit to undo. No gate becomes stricter, so no new-project flow in `release_canary.py` is refused.

## ux_reference

N/A — no visible UI; hook tooling and cache management only.

## Verification

Result: Passed
Evidence: 2026-11-29 on this branch. Red-first run of `tests/test_storage_hygiene.py` failed 8/8 before implementation. After implementation: full `hard-eng.py check --plan-stage Complete --base origin/develop` ran every gate (`performance`, `lockfiles`, `freshness`, `format`, `lint`, `complexity`, `annotations`, `types`, `dead-code`, `duplicates`, `declarations`, `actionlint`, `zizmor`, `shellcheck`, `shipped-format`, `shipped-focused-tests`, `secrets-files`, `secrets-history`, `vulnerabilities`, `security`, plan/rule checks) — all passed, and pytest ran 8,622 tests with 8,620 passed and 2 expected path-assertion updates in `tests/test_ci_setup.py` (`checkouts/<hash>` → `shared`). After independent `challenge` review flagged 3 findings (5 remaining `managed_command()` `uvx` callers bypassing `scanner_uv_env()`, missing launcher/`install.lock` `LOCK_SH` in `use_installed_tools()`, and `uninstall --all` + unresolved `latest/bin` path in broken-tool recovery), all 3 were fixed with 3 new regression tests in `tests/test_storage_hygiene.py` (11/11 passed), `ruff format`, `ruff check` (including complexity/annotations), `pyrefly` (0 diagnostics), `hot-paths` (0 findings), `check --plan-stage Complete --base origin/develop --quick --static` (complexity, duplicates, declarations, dead-code, security all passed), and focused pytest suites (`test_tool_setup.py`, `test_tool_execution.py`, `test_mutation.py`, `test_ci_setup.py`, `test_resolved_settings.py`, `test_hot_paths.py`, `test_freshness.py`, `test_storage_hygiene.py`). Real-tool verification on Dart 3.14.0 (`dart analyze --cache=<tmp>`) and `ANALYZER_STATE_LOCATION_OVERRIDE=<tmp>` on both `dart analyze` and `flutter analyze` confirmed `.analysis-driver` and `.plugin_manager` redirect into `<tmp>` with 0 entries written to `~/.dartServer`.
E2E: N/A — no user-facing UI journey; verified via unit, concurrency, real-tool (`dart analyze --cache`) and full Hard Eng gate tests.
Real service: N/A — no external hosted service called; local `dart analyze --cache` experiment ran against Dart 3.14.0 before planning.
Retro: (1) Escaped bug: missing locked `hard-eng-push-*` worktrees stayed locked forever because `stale_updates.abandoned` returned `False` on `FileNotFoundError` and `remove_stale_candidates` only unlocked `OWNER`-matched locks → `tests/test_storage_hygiene.py::test_missing_locked_push_worktree_is_unlocked_and_pruned`; fixed both checks and added the regression test. (2) Trimming `.dart_tool/flutter_build` updated `.dart_tool/` mtime so a second build cache (`.next/cache`) in the same worktree was mistakenly skipped as active → computed worktree idle/busy state once per worktree before trimming; caught by `test_tidy_trims_idle_flutter_and_next_caches_with_guards`. (3) Pre-existing `pyrefly` diagnostic on `versions = stored["versions"] if stored["cutoff"] == cutoff else {}` in `.hooks/tool_setup.py` → explicitly typed as `object`. (4) Independent `challenge` review caught 5 `managed_command()` `uvx` callers without `scanner_uv_env()`, unlocked `use_installed_tools()` reads, and `uninstall --all` during broken-tool reinstall → centralized `command_uv_env()`, added `held_launcher()` + `install.lock` `LOCK_SH`, resolved `export_tool_paths()`, and switched to version-scoped `uninstall <tool>@<version>`, each with a dedicated regression test.

Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to develop, then release PR from `develop` to `main`.
