# Core CI scheduler, Semgrep deduplication, bootstrap reuse, hook fast-paths, and balanced sharding

Status: Complete

## Outcome + scope

Cuts CI wall-clock time and redundant work across five owners without weakening any gate, security guard, or file-length ceiling:
1. **Scheduler & parallel flags** (`.hooks/gate_schedule.py`, `.hooks/project_setup.py`, `setup.py`, `.agents/skills/he/references/gates.md`): marks `boundaries`, `project-typecheck`, `project-types`, `project-annotations`, and `project-typing-style` read-only; marks generated `react-doctor`, Dart `lint:boundaries`, `project-typecheck`, and `trivy-config` `parallel: true`; moves `performance` suites to the end of `gate_order()`; schedules `early_scan` gates behind only disturbing writers (letting metadata scans `secrets-history`, `vulnerabilities`, `freshness`, `workflows`, and `ci-security` start beside `build` while `codegen`/`generated` writers still block `security` scans); narrows `_cleared_by` to overlapping `_report_paths` inside `_clear_dirs` so report-less checks run beside JavaScript tests; and raises the heavy-gate concurrency cap to `max(2, min(8, CPUs / 2))`.
2. **Child-package Semgrep deduplication** (`.hooks/hot_paths.py`, `.hooks/gate_runner.py`): adds `every` and `selected` parameters to `semgrep_options`, excludes child packages strictly inside the group via anchored `--exclude=/<escaped>/` only when the child has a `security` Semgrep gate scanning `.` with a superset of `--config` packs and no narrowing filters, and returns `[]` (`COVERED ... by selected child checks`) when zero scannable files remain and every excluded child is in the selected run so `validate_semgrep` never fails on empty content.
3. **Bootstrap & tool reuse** (`.hooks/tool_setup.py`, `.hooks/text_readers.py`, `.hooks/python_setup.py`, `.hooks/dependency_graph.py`, `.hooks/gate_config.py`): parallelizes `pin_python_scanners()` across up to 4 workers with deterministic `names` order; skips redundant `uv@latest` provisioning when `uv` already resolves inside `MISE_DATA_DIR` under Mise or CI; adds `persistent_tool_folder()` (`HARD_ENG_TOOLS_DIR` > persistent `MISE_*_DIR` outside `RUNNER_TEMP` > `shared_tool_folder()`) for `mise-launcher`, `scanner-versions.json`, and `text_readers.tool_folder()`. Moves `entry_point_names`/`with_entry_points` to `.hooks/python_setup.py` and `require_shared_roles` to `.hooks/dependency_graph.py` to keep `.hooks/tool_setup.py` under 1,000 lines.
4. **Hook fast-paths & `gitleaks` hardlinks** (`.hooks/gate_runner.py`, `.hooks/deliver.py`, `.hooks/resolved_settings.py`, `.hooks/gitleaks_scan.py`): reuses the already-parsed `config` in `judge_settings()` instead of calling `load_groups(ROOT)` twice; adds `defer_gate_judges` to `validate_resolved()` so Ruff validates up front while Fallow and Dart Decimate validate once right before running in `judge_before_run()`, with immutable defaults cached per `(resolved_binary_path, mtime_ns)` inside `keep("freshness", ...)`; and hardlinks regular non-symlink files in `gitleaks_scan.copy_scan_tree` with O(1) `cache.linkable = False` fallback on cross-filesystem errors. Moves CLI subcommand parser registration into `.hooks/deliver.py` to keep `.hooks/gate_runner.py` under 1,000 lines.
5. **`proven=true` short-circuit, balanced sharding, and Dart-only shard tooling** (`.hooks/ci_jobs.py`, `.hooks/workflow_blocking.py`, `.hooks/ci_setup.py`, `.hooks/shards.py`, `.github/hard-eng.yml`, `.github/workflows/hard-eng.yml`, `hard-eng.shard-times.json`, `pyproject.toml`): emits `proven=true` (and writes `proven.txt` for numbered shards) when `proven_elsewhere(base)` succeeds; short-circuits `setup-bun` and check steps on `steps.impact.outputs.proven != 'true'` while enforcing fail-closed workflow and `job_covers` checks; balances pytest shards deterministically from committed `hard-eng.shard-times.json` with integer-scaled byte fallback for new files; drops unconditional `EXTRA_SDK_TOOLS: dart@latest` and emits `dart@latest` from `impact --shard "$SHARD"` only on shards whose tests require the Dart SDK.

Non-goals: weakening any blocking check, changing Stop-hook import footprints, or altering unrelated target-project workflows.

## Sources + coverage

Sources: N/A — the task specification and repository source files are the sole sources.
Deliverables: None

## Repository context

Owners: `.hooks/gate_schedule.py` owns gate ordering and concurrency; `.hooks/project_setup.py` and `setup.py` own generated gate definitions; `.hooks/hot_paths.py` owns Semgrep option rewriting; `.hooks/tool_setup.py` and `.hooks/text_readers.py` own tool provisioning and persistent tool storage; `.hooks/gate_runner.py` and `.hooks/resolved_settings.py` own check orchestration and settings judging; `.hooks/gitleaks_scan.py` owns snapshot tree creation; `.hooks/shards.py`, `.hooks/ci_jobs.py`, `.hooks/ci_setup.py`, and `.hooks/workflow_blocking.py` own sharding, impact outputs, workflow generation/migration, and blocking validation.
Same cause: N/A — targeted speedups across established owners.
Single source: `.hooks/gate_schedule.py` is the single owner of read-only roles, scan ordering, `_cleared_by`, and worker budgets; `.hooks/tool_setup.py:persistent_tool_folder` is the single owner of persistent tool paths; `.hooks/shards.py:shard_weights` and `discover_test_files` are the single owners of shard balancing and pre-pytest shard file discovery; `.hooks/ci_setup.py:_replace_extra_sdk_tools` is the single owner of `EXTRA_SDK_TOOLS` template substitution; `.hooks/workflow_blocking.py:step_hits` is reused directly by `.hooks/ci_jobs.py:_valid_impact_step`. Searched `.hooks/`, `setup.py`, `.github/`, and `tests/`.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: User-approved merge to develop.

## Acceptance + steps

- [x] Scheduler marks read-only roles, sets `parallel: true` on generated `react-doctor`, Dart `lint:boundaries`, `project-typecheck`, and `trivy-config`, moves `performance` last, unblocks metadata scans beside `build`, narrows `_cleared_by` to overlapping report paths, and raises heavy-gate concurrency to `max(2, min(8, CPUs / 2))` → `tests/test_ci_speed.py::test_read_only_roles_metadata_scans_and_sixteen_core_budget` + `tests/test_ci_speed.py::test_clears_reports_tracks_report_directory_and_places_each_scan_right_after_its_cleaner` + `tests/test_gate_speed.py::test_a_gate_waits_only_for_gates_that_can_disturb_it` + `tests/test_deployment_and_shell_gates.py::test_deployment_detection`
- [x] Child-package Semgrep deduplication excludes strictly nested covered packages via anchored `--exclude=/<escaped>/`, keeps uncovered/narrow/subset children scanned, returns `[]` only when zero scannable files remain and excluded children are selected, and is proven against real Semgrep → `tests/test_ci_speed.py::test_semgrep_dedups_covered_child_packages_and_keeps_uncovered_ones` + `tests/test_ci_speed.py::test_semgrep_returns_covered_only_when_zero_files_remain_and_children_selected` + `tests/test_ci_speed.py::test_real_semgrep_skips_covered_child_only_and_scans_parent`
- [x] Bootstrap runs `pin_python_scanners()` concurrently in deterministic order, skips redundant `uv@latest` provisioning when Mise already supplies `uv`, and routes `mise-launcher`, `scanner-versions.json`, and `text_readers.tool_folder()` through `persistent_tool_folder()` → `tests/test_storage_hygiene.py::test_pin_python_scanners_runs_concurrently_and_records_deterministic_order` + `tests/test_storage_hygiene.py::test_provision_tools_skips_uv_when_already_provided_by_mise` + `tests/test_storage_hygiene.py::test_persistent_tool_folder_precedence_and_consumers`
- [x] Hook fast-paths reuse parsed config in `judge_settings()`, validate Fallow/Decimate once before run while caching immutable tool defaults per `(resolved_binary_path, mtime_ns)`, and hardlink regular non-symlink files in `gitleaks_scan` with O(1) cross-filesystem fallback → `tests/test_change_filtered_judges.py::test_a_base_run_judges_the_changed_group_against_every_group` + `tests/test_fallow_gate_time.py::test_defer_gate_judges_skips_fallow_and_decimate_up_front_and_caches_defaults` + `tests/test_current_files_gitleaks.py::test_copy_scan_tree_hardlinks_regular_files_copies_symlinks_and_falls_back_once`
- [x] `proven=true` short-circuits `setup-bun` and check steps fail-closed (marking `proven.txt` on numbered shards), `hard-eng.shard-times.json` balances shards deterministically, and `dart@latest` is omitted from `EXTRA_SDK_TOOLS` and emitted only for Dart-requiring shards → `tests/test_gate_speed.py::test_impact_takes_the_fast_path_when_the_change_is_already_proven` + `tests/test_shard_workflow.py::test_own_workflow_is_the_generated_shard_form` + `tests/test_shard_workflow.py::test_shard_weights_balance_by_committed_times_and_scale_unknown_files` + `tests/test_shard_workflow.py::test_discover_test_files_matches_pytest_collection_and_limits_dart_to_dart_shards` + `tests/test_shard_workflow.py::test_proven_guard_requires_a_valid_impact_step_in_job_covers` + `tests/test_ci_blocking.py::test_a_hard_eng_workflow_that_cannot_fail_is_refused` + `tests/test_ci_setup.py::test_old_workflow_gains_docs_only_steps`
- [x] Updated `.agents/skills/he/references/gates.md` stays within the 36,000-byte cap (35,944 B), resolves all links, and passed fresh Skill Prose Reader review with zero reread triggers → `tests/test_skill_links.py::test_distributed_skill_links_resolve`

## Baseline + execution

Result: Passed
Evidence: Branch `feat/ci-scheduler-bootstrap-and-hook-speedups` rebased cleanly onto `origin/develop` (`a7d894b72`); submodules initialized and virtual environment synced via `uv sync --locked`.
Execution: Single builder in isolated worktree + fresh `research` Skill Prose Reader subagents reviewing `.agents/skills/he/references/gates.md`.

## Risks + recovery

Low risk: scheduler and deduplication changes preserve every safety barrier (`codegen`/`generated` writers still block `security` scans, overlapping report directories still wait on JavaScript tests, `performance` runs alone at the end, `proven != 'true'` is fail-closed and requires a validated `impact` step, and `shard_weights` falls back cleanly to scaled byte sizes for new files). Undo is reverting the branch commit.

## ux_reference

N/A — no app screen changes; Hard Eng is a CLI and skill repository.

## Verification

Result: Passed
Evidence: Full repository pytest suite plus the two new upstream performance suites (`tests/test_performance_reports.py`, `tests/test_performance_xcode_shell.py`) measured deterministic per-file durations for all 256 test files in `hard-eng.shard-times.json` (cutting 12-shard max/min ratio from 6.00x to 1.65x and limiting `dart@latest` to 4/12 test shards and 0 `checks` jobs). All targeted suites (`test_gate_speed`, `test_ci_speed`, `test_hot_paths`, `test_tool_setup`, `test_tool_environment`, `test_storage_hygiene`, `test_text_readers`, `test_current_files_gitleaks`, `test_resolved_settings`, `test_fallow_resolved`, `test_fallow_gate_time`, `test_decimate_settings`, `test_change_filtered_judges`, `test_shipped_shapes`, `test_shards`, `test_shard_workflow`, `test_ci_blocking`, `test_ci_setup`, `test_hook_setup`, `test_capture_freshness`, `test_updates -k react_doctor`, `test_skill_links`, `test_requirements`), `ruff format --check`, `ruff check`, complexity (`C901,PLR0912,PLR0915`), annotations (`ANN,TID251,RUF017,ASYNC210`), `pyrefly` (0), `vulture` (0), `deptry` (0), `jscpd --threshold 0` (0 clones), `hot-paths` (0 findings), `hard-eng.py check --plan-stage Complete --base origin/develop --quick --without-dependents`, `hard-eng.py check --static --plan-stage Complete --base origin/develop --without-dependents`, and `hard-eng.py check --plan-stage Complete --base origin/develop --shard rest --without-dependents` passed. Fresh Skill Prose Reader confirmed `.agents/skills/he/references/gates.md` (35,944 / 36,000 B, Biome-formatted) has zero reread triggers and matches `.hooks/gate_schedule.py`.
E2E: N/A — CLI, scheduler, hook, and workflow logic verified via automated test suites plus real Semgrep, Ruff, Pyrefly, Vulture, Deptry, JSCPD, and Hard Eng check executions.
Real service: N/A — no external network service mutations or live third-party API writes were added or required.
Retro: No repeated failure. Running `ruff format` early exposed the 1,000-line ceiling on `tool_setup.py`, `gate_runner.py`, and `setup.py`, prompting clean owner moves (`entry_point_names`/`with_entry_points` to `python_setup.py`, `require_shared_roles` to `dependency_graph.py`, and CLI subcommand builders to `deliver.py`). Testing against real `test_ci_setup.py` caught variable shadowing in `migrate_affected_tools` and prevented `migrate_proven_fast_path` from altering project-owned workflow steps.

Delivery target: Merge
Delivery: Pending — local commit ready for push and PR review.
