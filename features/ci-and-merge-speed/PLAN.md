# CI scheduling, Semgrep scaling, shard balance and parallel ship checks

Status: Complete

## Outcome + scope

Hard Eng runs CI checks and `ship` verification faster across multi-package repositories without weakening or reordering required checks: built-in read-only deployment/container scans and custom checks marked `"writes": false` stop stalling early scans, `jscpd` duplicate scans run in parallel with serial suites, multi-package heavy-gate concurrency scales up to 4 on 8+ core runners, Semgrep scales its default `--jobs 2` with CPU count (capped at 6), `ship` runs independent read-only PR queries in parallel on `ready`, and this repository splits its pytest CI suite into 12 work-stealing shards. Non-goals: running coverage-reading tools (`fallow`, `dart-decimate`) in parallel with tests, changing any check's pass/fail criteria or altering merge protection rules.

## Sources + coverage

Sources: N/A — user request in this session to speed up Hard Eng CI and shipping verification with safe parallelization and zero regressions, targeting `develop` before one combined `develop` → `main` release; no other source.

## Repository context

Owners: `.hooks/gate_config.py` (`Gate`, `validate_shards`), `.hooks/gate_schedule.py` (`SCAN_ROLES`, `parallel_gate`, `writes`, `waits`, `run_checks`), `.hooks/hot_paths.py` (`semgrep_jobs`, `scaled_semgrep_jobs`, `semgrep_options`), `.hooks/shipping.py` (`_ready_state`, `verify`), `.hooks/ship_scope.py` (`verify_stage_files_and_checks`), `.agents/skills/he/templates/hard-eng.python.json`, `.agents/skills/he/templates/hard-eng.swift.json`, `.agents/skills/he/templates/hard-eng.deno.json`, `hard-eng.gates.json`, `.github/workflows/hard-eng.yml`, `tests/test_ci_speed.py`.
Same cause: (1) `deployment` (`trivy`) and `container-vulnerabilities` (`osv-scanner`) were registered in `.hooks/tool_setup.py` but omitted from `SCAN_ROLES` in `.hooks/gate_schedule.py`, making the scheduler classify them as root-level writers that hold `early_scan` gates behind package tests; custom read-only gates also lacked an explicit `"writes": false` declaration. (2) `jscpd` (`duplicates`) reads only source files and writes to `coverage/jscpd/`, yet templates omitted `"parallel": true` so it ran serially after tests and consumed a heavy-gate slot; `dart-decimate` and `fallow` read test coverage (`lcov.info` / coverage reports) so they stay serial after tests. (3) `run_checks()` capped concurrent heavy gates at `max(2, workers // 4)` (only 2 on an 8-core runner), leaving multi-package CI runners mostly idle. (4) `semgrep_options()` kept hardcoded `--jobs 2` from gate configs even on 4–8+ core machines. (5) `shipping.py` ran independent read-only `gh api` queries sequentially during `ship ready`. (6) This repository's pytest CI used 6 shards with default xdist scheduling, leaving one shard running 6m 30s while others finished in 3m 27s–4m 32s.
Single source: `.hooks/gate_config.py` and `.hooks/gate_schedule.py` own gate role/write classification and parallel scheduling, `.hooks/hot_paths.py:semgrep_options` owns runtime Semgrep flags across all repositories, and `.hooks/shipping.py` + `.hooks/ship_scope.py` own PR readiness verification. Searched `.hooks/` and `.agents/skills/he/templates/` for `SCAN_ROLES`, `parallel`, `--jobs`, `shards`, and `verify`.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the user authorized implementing, testing, reviewing and merging both this PR and the storage hygiene PR into `develop`, then opening one release PR from `develop` to `main` in this session (2026-11-29).

## Acceptance + steps

- [x] `deployment` and `container-vulnerabilities` belong to `READ_ONLY_ROLES` (running alongside package tests without overtaking root JavaScript tests that clear `coverage/`), optional `"writes": false` lets custom read-only checks avoid stalling early scans, explicit `"parallel": true` marks `jscpd` `duplicates` gates in `python`/`swift`/`deno` templates plus `hard-eng.gates.json` (while gates omitting `"parallel"`, `fallow` and `dart-decimate` remain serial) → `tests/test_ci_speed.py::test_deployment_scans_and_jscpd_do_not_stall_parallel_scheduling`.
- [x] `run_checks()` allows up to `max(2, min(4, workers // 2))` concurrent heavy gates across independent packages (2 on 4 cores, 4 on 8+ cores) → `tests/test_ci_speed.py::test_heavy_gate_budget_scales_to_four_on_eight_cores`.
- [x] `hot_paths.semgrep_options()` upgrades the default `--jobs 2` (or `--jobs=2`) to `max(2, min(cpu_count, 6))` while preserving explicit non-default `--jobs` values → `tests/test_ci_speed.py::test_semgrep_options_scales_default_jobs_with_cpu_count`.
- [x] `shipping.verify(..., "ready")` runs independent read-only PR queries (`reviewThreads` + base comparison) concurrently while preserving exact error precedence, UI evidence before required CI checks, non-polling behavior on `delivered`, and initial/final `_pull()` mutation checks → `tests/test_ci_speed.py::test_ship_ready_runs_independent_queries_in_parallel`.
- [x] This repository's pytest CI uses 12 shards with `--dist=worksteal` in `hard-eng.gates.json` and `.github/workflows/hard-eng.yml` → `tests/test_ci_speed.py::test_hard_eng_ci_uses_twelve_worksteal_shards`.

## Baseline + execution

Result: Passed
Evidence: 2026-11-29 on `origin/develop` `908aa4b7`: focused baseline pytest on `tests/test_shard_workflow.py` and `tests/test_shipping.py` passed (103 passed in 13.85s); `check --plan-stage Ready --base origin/develop --quick --without-dependents` passed exit 0.
Execution: One builder, this session; independent `challenge` review on final HEAD before shipping to `develop`.

## Risks + recovery

Raising heavy-gate concurrency from 2 to 4 on 8+ core machines and Semgrep `--jobs` up to 6 increases peak memory slightly; capping heavy gates at 4 and Semgrep jobs at 6 keeps memory bounded on standard 16–60 GB CI runners and laptops. Parallel `ship ready` queries only run read-only `gh api` calls and check futures in deterministic original order, keeping error messages identical and never parallelizing `delivered` polling loops. Revert the commit to undo. No gate becomes stricter, so no new-project flow in `release_canary.py` is refused.

Review declined: Workflow lint runs after root JavaScript tests instead of before them when clears_reports gates are placed before early scans :: Intentional safety tradeoff — keeping `clears_reports(group, gate)` in `gate_order`'s `cut` guarantees root JavaScript `tests` clears `coverage/` before any root scan (`security`, `actionlint`, `zizmor`, `deployment`) writes artifacts there, while keeping all root scans parallel with each other in the same wave.
Review declined: A shared gate that redirects output into another package's coverage folder (literally or via shell variables) without declaring a report path or writes true can race with nested JavaScript tests :: Outside documented scheduler contract — static gate scheduling does not parse shell redirections or shell variables; gates writing files into another package's report directory must declare their output path in `report` or set `writes: true`.

## ux_reference

N/A — no visible UI; CI scheduling, Semgrep flag tuning and shipping verification only.

## Verification

Result: Passed
Evidence: 2026-11-29 on this branch. Red-first run of `tests/test_ci_speed.py` failed 5/5 before implementation. After implementation: `tests/test_ci_speed.py` passed 5/5 in 0.79s, `ruff format`, `ruff check` (including complexity/annotations), `pyrefly` (0 diagnostics), `hot-paths` (0 findings), focused pytest (`test_ci_speed.py`, `test_gate_speed.py`, `test_shipping.py`, `test_shipping_delivered.py`, `test_shipping_ui_evidence.py`, `test_shard_workflow.py`, `test_shards.py`), and `check --plan-stage Complete --base origin/develop --quick --without-dependents` all passed.
E2E: N/A — no user-facing UI journey; verified via concurrency unit tests, workflow validation and full Hard Eng CI gates.
Real service: N/A — no external hosted service modified; GitHub Actions timing verified on the live PR run.
Retro: (1) Checked `dart-decimate` source before parallelizing it and confirmed it reads `coverage/lcov.info` for CRAP scores, so it was kept serial after tests while read-only `jscpd` was parallelized instead. (2) Kept `delivered` stage `_stage_checks` polling outside `ThreadPoolExecutor` so a `delivered_files` failure never blocks waiting for a polling thread. (3) Extracted `ready_threads_and_text`, `run_parallel_when` and `verify_stage_files_and_checks` to `.hooks/ship_scope.py` to keep `.hooks/shipping.py` under 1000 lines and function complexity ≤ 10. (4) Skipped parallel `_current_with_base` when `pull.rebaseable is False` on ordinary PRs so `rebase_problem()` remains the sole base-comparison caller (verified by `tests/test_ship_commits.py`).

Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to `develop`, then one combined release PR from `develop` to `main`.
