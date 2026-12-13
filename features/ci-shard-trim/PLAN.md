# Trim CI shard overhead and batch duplicate test work

Status: Complete

## Outcome + scope

Cut per-shard CI overhead in numbered test shards and remove duplicate test runs without weakening any check or assertion:
1. Numeric test shards (`--shard N`) skip `checked_rules()`, `changed_file_rules()`, and `judge_settings()` (which installs and runs Gitleaks on `.gitleaksignore`) in `.hooks/gate_runner.py`, because `--shard rest` (`hard-eng-checks`) already runs them on every sharded workflow.
2. `.hooks/shards.py:part_command()` uses stdlib `_discover_test_files()` instead of running a second `pytest --collect-only` subprocess whenever discovery is unambiguous, keeping `collected()` as the fallback for ambiguous configs or collection filters; `pyproject.toml` and `uv.lock` lock `pytest-xdist` so Hard Eng's `tests` gate in `hard-eng.gates.json` drops `--with ... --upgrade-package ...`.
3. `tests/test_full_check_keeps_added_cases.py` drops the re-run loop over `test_comments.py`, `test_comments_push_range.py`, and `test_swift.py` while keeping its 50-case folder/form parity matrix.
4. `tests/test_hot_paths_reviewer_inputs.py` batches all 1,827 reviewer inputs into one Semgrep run instead of 8, and `tests/test_semgrep_rule_check.py` batches the 4 shipped rule files into one Semgrep run and the 7 filtered copies (in separate per-language subdirectories so Semgrep loads all 93 rules without directory deduplication) into one Semgrep run, keeping every assertion.

Non-goals: removing the `hook-text` gate in `hard-eng.gates.json` (dropped after verification at `origin/develop`: because `pre_push_checks` is `"ci"`, local `check` skips `role: "tests"` and `hook-text` is the sole gate running those two shipped-hook checks locally per #1081 and `tests/test_quick_check.py::test_the_local_full_check_runs_the_tests_that_read_every_shipped_hook_file`; in CI `hard-eng-checks` it runs in 2.35 s in parallel off the 115 s critical path); modifying `tests/conftest.py`, `tests/ui_capture.py`, UI/update tests, `.github/workflows/hard-eng.yml`, or `.hooks/gate_times.py`.

Journeys: N/A — no product user journey; CI shard execution, gate config, and Python test harness only.

## Sources + coverage

Sources: N/A — the task brief and repository files are the sole sources.
Deliverables: None

## Repository context

Owners: `.hooks/gate_runner.py` owns `check()` orchestration and `shard_command()`; `.hooks/shard_discovery.py` owns stdlib pytest config/option/file discovery and ambiguity checks; `.hooks/shards.py` owns shard splitting, weights, `part_command()`, `collected()` fallback, and `merge_reports()`; `pyproject.toml`, `uv.lock`, and `hard-eng.gates.json` own Hard Eng's dev dependencies and `tests` gate command; `tests/test_full_check_keeps_added_cases.py`, `tests/test_hot_paths_reviewer_inputs.py`, and `tests/test_semgrep_rule_check.py` own the trimmed/batched test suites.
Same cause: N/A — CI shard overhead and duplicate test execution optimization, not a bug fix.
Single source: `.hooks/ci_jobs.py:shard_scope` is the single owner classifying shard arguments (`""`, `"rest"`, `"merge"`, `"part"`); `.hooks/shard_discovery.py:pytest_config` is the single owner locating and parsing pytest config tables (removing the duplicate table-parsing block inside `pytest_addopts`); `.hooks/shard_discovery.py:discover_files` and `discovered_files` are the single owners of stdlib pytest test-file discovery shared by `shard_needs_dart`, `shard_times_command`, and `part_command`. Searched `.hooks/`, `hard-eng.gates.json`, `pyproject.toml`, and `tests/`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — coordinator builder brief for `fix/ci-shard-trim` targeting `develop`; standing words "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)

## Acceptance + steps

- [x] Logic: numeric shards (`--shard N`) skip `checked_rules()`, `changed_file_rules()`, and `judge_settings()` (so Gitleaks is neither installed nor run in test shards), while `--shard rest` and unsharded `check` still run them and `--shard merge` still runs `checked_rules(screens=False)` without `judge_settings()` → `tests/test_shard_local.py::test_a_numeric_shard_skips_rule_and_settings_checks_while_rest_runs_them`
- [x] Logic: `part_command()` uses stdlib `discovered_files()` (respecting child packages and `--ignore` paths) without starting `pytest --collect-only`, matches `collected()` shard assignment on a fixture and on Hard Eng's own 466 test files, falls back to `collected()` when discovery is ambiguous or empty, and `--shard merge` still proves every shard reported and meets coverage minimums → `tests/test_shard_local.py::test_stdlib_discovery_matches_pytest_collection_and_falls_back_when_ambiguous` + `tests/test_shards.py::test_an_empty_shard_starts_no_pytest` + `tests/test_shards.py::test_the_gate_job_refuses_missing_shard_reports` + `tests/test_shards.py::test_the_gate_job_applies_the_coverage_minimum_to_the_merged_total` + `tests/test_shard_workflow.py::test_discover_test_files_matches_pytest_collection_and_limits_dart_to_dart_shards`
- [x] Logic: `pytest-xdist` is locked in `pyproject.toml`/`uv.lock` and Hard Eng's `tests` gate in `hard-eng.gates.json` drops `--with`/`--upgrade-package` while keeping 12 worksteal shards → `tests/test_ci_speed.py::test_hard_eng_ci_uses_twelve_worksteal_shards` + `tests/test_shard_local.py::test_hard_eng_tests_gate_uses_locked_pytest_environment`
- [x] Logic: `tests/test_full_check_keeps_added_cases.py` drops the re-run loop over `test_comments.py`, `test_comments_push_range.py`, and `test_swift.py` while preserving its 50-case changed-vs-full parity matrix → `tests/test_full_check_keeps_added_cases.py::test_both_checks_refuse_the_same_files_in_owned_exempt_and_generated_folders`
- [x] Logic: `tests/test_hot_paths_reviewer_inputs.py` batches all 1,827 reviewer inputs into one Semgrep run keeping every finding and parse-gap assertion, and `tests/test_semgrep_rule_check.py` batches the 4 shipped rule files (70 rules) into one Semgrep run and the 7 filtered copies (93 rules in separate subdirectories) into one Semgrep run keeping every assertion → `tests/test_hot_paths_reviewer_inputs.py::test_exact_reported_inputs_keep_all_expected_findings` + `tests/test_hot_paths_reviewer_inputs.py::test_the_reported_input_chunks_cover_every_input_and_every_expectation` + `tests/test_semgrep_rule_check.py::test_semgrep_checks_each_shipped_rule_file_with_its_own_engine` + `tests/test_semgrep_rule_check.py::test_each_filtered_rule_copy_passes_semgreps_own_rule_check`
- [x] Logic: no added hook work on `hook_work.py --base origin/develop` and before/after timings measured (2 runs each locally plus PR CI vs develop CI) → N/A — measured commands (`hook_work.py`, 2-run local timings, and PR CI run)

Removed test: tests/test_full_check_keeps_added_cases.py :: through_the_full_check :: protected changed-vs-full rule parity by monkeypatching validate_comments and validate_suppressions and re-running all 463 tests of test_comments.py, test_comments_push_range.py, and test_swift.py; replaced by tests/test_full_check_keeps_added_cases.py::test_both_checks_refuse_the_same_files_in_owned_exempt_and_generated_folders (50-case folder/form parity matrix) plus the three source files running directly in the test suite.

## Baseline + execution

Result: Passed
Evidence: 2026-12-13 at `origin/develop` (`20d054fd6`): `python3 .hooks/hard-eng.py check --base origin/develop --plan-stage Draft` exited 0 (all 19 local gates passed; `performance`, `tests`, and `security` are left to CI under `pre_push_checks: "ci"`). Pre-edit measurements on `20d054fd6`: develop PR CI run `49035024248` (`hard-eng-tests 1`) spent 15.12 s before `CHECK ./dependencies-locked` (rule scan + gitleaks install/check) and 49.41 s inside `CHECK ./tests` outside pytest (327.47 s gate vs 278.06 s pytest) = 64.53 s per-shard overhead; local 2-run baselines (`uv run --no-sync pytest -q -p no:cacheprovider`): `test_full_check_keeps_added_cases.py` 398.38 s / 512.54 s (513 passed), `test_semgrep_rule_check.py` 198.49 s / 133.96 s (24 passed), `test_hot_paths_reviewer_inputs.py` 926.57 s / 770.13 s (9 passed).
Execution: Single builder in isolated worktree on branch `fix/ci-shard-trim` from `origin/develop`. Plan committed first, then Part A (`.hooks/gate_runner.py`, `.hooks/shards.py`, `pyproject.toml`, `uv.lock`, `hard-eng.gates.json`, tests) and Part B (trimmed/batched test files). Each code-defect review runs through `challenge --local`.

## Risks + recovery

- Stdlib pytest discovery could miss custom pytest collection hooks (`collect_ignore`, `pytest_ignore_collect`), `norecursedirs`, or CLI filtering flags (`-k`, `-m`, `--ignore-glob`, `--deselect`, `--doctest-modules`, `-o`). Mitigation: detect those cases as ambiguous and fall back to `collected()`; compare stdlib discovery against real `pytest --collect-only` across fixtures and Hard Eng's 466 test files.
- Batching Semgrep `--config` files in one directory deduplicates identical rule IDs across filtered copies (observed: 60 vs 93 rules in one directory). Mitigation: write each filtered copy into its own per-language subdirectory (`tmp_path / language / "filtered.yaml"`), verified to load all 93 rules and still catch a YAML-alias fallback fault.
- Undo: revert the branch commits on `develop`.

## ux_reference

N/A — no visible UI; CI shard runner, gate config, and Python tests only.

## Verification

Result: Passed
Evidence: Focused suites (`test_shards`, `test_shard_local`, `test_shard_coverage_minimum`, `test_shard_workflow`, `test_debt_layouts`, `test_text_readers`, `test_ci_speed`, `test_quick_check`, `test_gate_tools`): 601 passed in 56.93 s (`-n auto --dist=worksteal`); shipped hook-text tests (`test_installed_hooks_pass_react_doctor_command_input_rule`, `test_installed_hooks_spell_out_no_claude_email_address`): 2 passed in 1.05 s. Local 2-run Part B timings (`uv run --no-sync pytest -q -p no:cacheprovider`, before → after): `test_full_check_keeps_added_cases.py` 398.38 s / 512.54 s (513 passed) → 32.34 s / 23.91 s (50 passed); `test_semgrep_rule_check.py` 198.49 s / 133.96 s (24 passed) → 58.72 s / 48.67 s (15 passed, asserting 70 shipped rules and 93 filtered rules); `test_hot_paths_reviewer_inputs.py` 926.57 s / 770.13 s (9 passed) → 304.27 s / 626.40 s (2 passed). Real pytest parity probe (`discovered_files` vs `pytest --collect-only`): 8/8 inputs agreed (including Hard Eng's 466 real test files, default layout, multi-testpaths, `--ignore` + child package, and 4 ambiguous fallback cases). Static & hook checks: ruff format/lint/complexity/annotations clean, pyrefly 0 diagnostics at Python 3.12, `deptry` 0 issues, `uv tree --frozen --outdated --all-groups --depth 1` 0 outdated, `hot-paths` (Semgrep `performance.yaml`) 0 findings on `.hooks/gate_runner.py`, `.hooks/shards.py`, `.hooks/shard_discovery.py`; `hook_work.py --base origin/develop` on an installed project reported `counts head <= base: yes` on `session` (258,022 <= 258,118 calls; CPU inside control band), `guard` (4,709 == 4,709 calls), `pre-push` (572,059 == 572,059 calls; CPU -216.6/-209.3 ms inside control band), and identical counts on `stop` (no verdict: clean working tree). Full test suite and PR per-shard CI overhead vs develop run `49035024248` run in PR CI.
E2E: N/A — no product user journey; CLI sharding, gate config, and test harness verified via unit tests, real Semgrep/pytest runs, and PR CI run.
Real service: N/A — no outside service mutated; only standard read-only PyPI lock resolution during `uv lock`.
AI calls: N/A — no AI or paid-media calls added or changed.
Retro: (1) Mechanical: `gate_runner.check()` hit `C901`/`PLR0915` and `.hooks/shards.py`/`tests/test_shards.py` exceeded 1,000 lines during drafting → caught locally via `wc -l` and ruff complexity checks; extracted `.hooks/shard_discovery.py` and placed new shard tests in `tests/test_shard_local.py`. (2) Mechanical: `test_a_listing_that_names_no_file_is_refused` failed with `-k` because `suite_filters.reject_test_filters` blocks `-k` in full-suite gates → switched to `norecursedirs = ["extra"]` in `tests/test_shards.py::test_a_listing_that_names_no_file_is_refused`. (3) Mechanical: `test_a_worker_count_in_the_pytest_settings_leaves_the_shard_files_exact` failed before locking `pytest-xdist` in `.venv` → resolved by locking `pytest-xdist` (`tests/test_shard_local.py::test_hard_eng_tests_gate_uses_locked_pytest_environment`). (4) Real-tool probe: Semgrep deduplicated 7 filtered rule copies in one folder from 93 rules to 60 → placed each copy in a per-language subfolder and asserted `with {total_rules} Code rules` in `tests/test_semgrep_rule_check.py::test_each_filtered_rule_copy_passes_semgreps_own_rule_check`. (5) Real-tool probe: macOS `/var` symlink caused an unresolved `--ignore` path mismatch in the one-off parity script → resolved temp paths in the probe and verified 8/8 agreement (`tests/test_shard_local.py::test_stdlib_discovery_matches_pytest_collection_and_falls_back_when_ambiguous`).

Delivery target: Merge
Delivery: Pending — required remote proof.
