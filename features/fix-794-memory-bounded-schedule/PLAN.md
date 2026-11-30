# Bound serial gate concurrency and Semgrep jobs by available memory (#794)

Status: Complete

## Outcome + scope

Bound `.hooks/gate_schedule.py` heavy serial-gate and `security` scan concurrency—and `.hooks/hot_paths.py` Semgrep `--jobs` scaling—by O(1) available memory (Linux `/proc/meminfo` + cgroup v2/v1 mount-aware limits via `/proc/self/cgroup` and `/proc/self/mountinfo`, POSIX `os.sysconf` fallback, and safe conservative fallback when memory is unreadable) so high-vCPU, bounded-RAM runners cannot OOM-kill multi-runtime monorepos while full-RAM machines keep maximum speed for both serial and parallel gates. Non-goals: throttling lightweight `parallel: true` checks, adding unneeded environment/config knobs, or weakening any blocking gate.

## Sources + coverage

Sources: N/A — GitHub issue #794 and repository source files are the sole sources.
Deliverables: None

## Repository context

Owners: `.hooks/gate_schedule.py` (`available_memory_bytes`, `semgrep_job_budget`, `gate_memory_bytes`, `serial_budget`, `run_checks`), `.hooks/hot_paths.py` (`semgrep_jobs`), `tests/test_memory_budget.py`, `tests/test_ci_speed.py`, `tests/test_gate_speed.py`, `.agents/skills/he/references/gates.md`, `README.md`.
Same cause: Earlier changes in `features/ci-and-merge-speed/PLAN.md` (raised serial budget to `max(2, min(4, workers // 2))` and added `semgrep_jobs` CPU scaling — helped speed, left memory unchecked) and `features/ci-scheduler-bootstrap-and-hook-speedups/PLAN.md` (raised serial budget to `max(2, min(8, workers // 2))` — hurt bounded-RAM 16+ vCPU runners, causing issue #794 OOM kills). Searched all concurrency caps in `.hooks/` (`ThreadPoolExecutor`, `ProcessPoolExecutor`, `os.cpu_count`, `--jobs`, `max_workers`, `parallel_map`): `.hooks/gate_schedule.py:run_checks` (`budget` + shared `security` scan reservation) and `.hooks/hot_paths.py:semgrep_jobs` (`max(2, min(cpus, 6))`) share the same CPU-only unbounded-memory cause and are fixed together via one memory owner; `.hooks/resolved_settings.py` (fixed 8 lightweight `--show-settings` checks), `.hooks/tool_setup.py` (fixed 4 PyPI lookups), `.hooks/project_files.py:parallel_map` (I/O-bound callers capped at 8), `.hooks/ci_usage.py` (I/O-bound `gh api` capped at 8), `.hooks/ship_scope.py` (1 worker), and `.hooks/shards.py` (separate CI jobs) do not co-schedule heavy build/test runtimes in one VM.
Single source: `.hooks/gate_schedule.py` (`GIB`, `BYTES_PER_SEMGREP_JOB`, `available_memory_bytes`, `semgrep_job_budget`, `gate_memory_bytes`, `serial_budget`) is the single owner of memory detection, Semgrep worker budgeting, and scheduler concurrency limits; `.hooks/hot_paths.py:semgrep_jobs` delegates directly to `gate_schedule.semgrep_job_budget` and `gate_schedule.available_memory_bytes`; `tests/test_memory_budget.py:assert_concurrent_serial_packages` is the single helper for concurrent serial-package barrier tests. Searched `.hooks/`, `.agents/skills/`, `README.md`, and `tests/`.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — coordinator-delegated fix for GitHub issue #794 on branch `fix/794-memory-bounded-schedule` targeting `develop` (PR only; do not merge).

## Acceptance + steps

- [x] On a 16-vCPU bounded-RAM runner (12 GiB available), a 3-package multi-runtime monorepo (`next build`, `flutter test`, `dart test`) runs at most 2 heavy serial gates concurrently (and 1 at 8 GiB or under an 8 GiB cgroup v2 cap) while lightweight `parallel: true` checks still overlap, reserves 3 GiB for parallel `security` scans from the same memory budget (never admitting `next build` + `flutter test` + `semgrep` together on 12 GiB), and scales to 8 serial gates + `security` on a 64 GiB 16-vCPU runner with zero regression → `tests/test_memory_budget.py::test_multi_runtime_serial_budget_prevents_oom_on_bounded_ram_sixteen_core_runner` + `tests/test_memory_budget.py::test_security_scan_shares_memory_budget_with_heavy_serial_gates` + `tests/test_ci_speed.py::test_heavy_gate_budget_scales_to_four_on_eight_cores` + `tests/test_ci_speed.py::test_read_only_roles_metadata_scans_and_sixteen_core_budget`
- [x] `available_memory_bytes()` reads Linux `/proc/meminfo` (`MemAvailable` with `MemTotal` fallback), resolves cgroup v2 (`memory.max`, `memory.current` minus `inactive_file`, ancestor hierarchy via `/proc/self/cgroup` relative to mount roots from `/proc/self/mountinfo`, `"max"` unlimited) and cgroup v1 (`memory.limit_in_bytes`, `memory.usage_in_bytes` minus `total_inactive_file`, mount-root resolution, unlimited sentinel), falls back to POSIX `os.sysconf` on non-Linux, and returns `None` on unreadable/malformed inputs so `serial_budget` falls back safely to at most 2 (12 GiB shared cap) → `tests/test_memory_budget.py::test_available_memory_bytes_reads_meminfo_cgroups_and_safe_fallback` + `tests/test_memory_budget.py::test_cgroup_subtree_mount_from_mountinfo_resolves_container_limit` + `tests/test_memory_budget.py::test_sysconf_fallback_and_serial_budget_boundaries`
- [x] `hot_paths.semgrep_jobs()` delegates to `gate_schedule.semgrep_job_budget()` (512 MiB per worker out of half of available memory: 4 on 4 GiB, 1 on 1 GiB, safe fallback 2 when unreadable, 6 on 12+ GiB 8+ vCPU with zero regression) matching the scheduler's exact `security` scan reservation → `tests/test_memory_budget.py::test_semgrep_jobs_bounds_workers_by_available_memory` + `tests/test_ci_speed.py::test_semgrep_options_scales_default_jobs_with_cpu_count`
- [x] Existing rendezvous tests in `tests/test_gate_speed.py` explicitly supply CPU and memory inputs so they stay deterministic on bounded-RAM hosts → `tests/test_gate_speed.py::test_serial_gates_of_two_packages_run_at_the_same_time` + `tests/test_gate_speed.py::test_every_failure_is_reported_when_one_package_fails_first`
- [x] Documentation in `.agents/skills/he/references/gates.md` (35,944 / 36,000 B) and `README.md` matches the memory-bounded scheduler behavior → `tests/test_skill_links.py::test_distributed_skill_links_resolve`

## Baseline + execution

Result: Passed
Evidence: Worktree branched from `origin/develop` (`4fb525bc7`) with submodules initialized; baseline `uv run --with pytest pytest tests/test_ci_speed.py tests/test_gate_speed.py tests/test_check_signals.py -q` passed (54 passed in 23.01s).
Execution: Single builder in an isolated linked worktree; fresh `research` Skill Prose Reader for `.agents/skills/he/references/gates.md`; local `hard-eng.py challenge --base origin/develop` before pushing.

## Risks + recovery

Low risk: memory bounds preserve exact existing concurrency on standard 4-vCPU/16 GiB (`budget=2, semgrep=4`), 8-vCPU/32 GiB (`budget=4 + security, semgrep=6`), and 16-vCPU/64 GiB (`budget=8 + security, semgrep=6`) runners, keep `workers = os.cpu_count() or 2` untouched for lightweight `parallel: true` checks, always admit at least one memory-counted gate to prevent deadlock at any memory value, and throttle only memory-constrained runners and unknown-memory fallback. No gate becomes stricter, so `release_canary.py` new-project flows are unaffected. Undo is reverting the branch commit.

- Review declined: .hooks/gate_schedule.py:716 Nested multi-layer launchers (such as `uv run -- env VAR=val semgrep scan --jobs 6`) or wrapper flags before `semgrep` without `scan`/`--` fall back to default Semgrep job reservation :: Outside heuristic scope — static command inspection intentionally covers direct `semgrep`, `uvx semgrep[@ver]`, `semgrep scan` before `--`, and single-layer `-- [VAR=val...] semgrep` rather than implementing a full launcher/shell grammar.
- Review declined: .hooks/hot_paths.py:505 A uv dependency group literally named `scan` (`uv run --group scan -- semgrep scan`) causes `_semgrep_scan_index` to match the group name :: Pre-existing unchanged behavior on `origin/develop` (`hot_paths.py` diff only updates `semgrep_jobs()` to call `gate_schedule.semgrep_job_budget()`) and outside the scope of issue #794.

## ux_reference

N/A — no visible UI changes; scheduler, Semgrep job scaling, and reference docs only.

## Verification

Result: Passed
Evidence: Escaped-bug red proof on unpatched `4fb525bc7` (tests gate): `test_multi_runtime_serial_budget_prevents_oom_on_bounded_ram_sixteen_core_runner` failed with `assert 3 == 2` (launching `next build`, `flutter test`, and `dart test` concurrently on 16 vCPU / 12 GiB available) and `test_semgrep_jobs_bounds_workers_by_available_memory` failed with `assert '6' == '2'`. Real Semgrep parity check: compared 6 `-j`/`--jobs` CLI forms (`--jobs 6`, `--jobs=6`, `-j 6`, `-j6`, invalid `-j=6`, `--jobs 2 -- -j6`) against live `semgrep scan` (`6/6` agree). Post-fix green proof: focused pytest suites (`test_memory_budget`, `test_ci_speed`, `test_gate_speed`, `test_gate_limits`, `test_check_signals`, `test_quick_dart_analysis`, `test_skill_links`, `test_derived_copies`) passed; full repository pytest suite passed on the core scheduler change (9,338 passed, 92.62% line coverage, 86.47% branch coverage) and performance suite passed (4 passed in 6.15s); `python3 .hooks/hard-eng.py hot-paths .hooks/gate_schedule.py .hooks/hot_paths.py` reported 0 findings; `check --base origin/develop --quick --without-dependents` and `check --base origin/develop --plan-stage Complete --static --without-dependents` passed (0 findings across format, lint, annotations, types, complexity, duplicates, declarations, dead-code, secrets-files, shipped-focused-tests, and security/Semgrep 253 rules / 482 files); fresh Skill Prose Reader verified `.agents/skills/he/references/gates.md` (Biome-formatted, 35,944 / 36,000 B) matches `.hooks/gate_schedule.py` with zero reread triggers.
E2E: N/A — CLI scheduler and Semgrep job-scaling logic verified via concurrency unit tests and Hard Eng checks.
Real service: N/A — no external network service calls added or changed.
Retro: (1) Pyrefly flagged 5 `implicit-any-lambda` diagnostics in `monkeypatch.setattr` calls -> replaced with typed `def` helpers; prevented by focused `types` gate (`pyrefly`). (2) `check --quick` flagged `HE-FILE-LENGTH` (1,025 > 1,000 lines) on `tests/test_ci_speed.py` -> split memory-budget tests into `tests/test_memory_budget.py`; prevented by `HE-FILE-LENGTH`. (3) `check --static` flagged a `jscpd` clone across `tests/test_ci_speed.py` and `tests/test_memory_budget.py` -> merged into single helper `tests/test_memory_budget.py::assert_concurrent_serial_packages`; prevented by `duplicates` gate. (4) Skill Prose Reader caught imprecise `"free RAM"` and ambiguous `(minimum 1; 2 if memory cannot be read)` wording in `.agents/skills/he/references/gates.md` -> reworded to match `.hooks/gate_schedule.py`; prevented by `writing-great-skills` Reader review. (5) Local `challenge` reviews caught defects before push across three rounds: shared memory budgeting for Semgrep (`security`) including explicit `--jobs`/`-j` counts, mount-aware cgroup v2/v1 lookup across all readable mounts in `/proc/self/mountinfo` without crashing on `PermissionError`, host-RAM-dependent rendezvous tests in `tests/test_gate_speed.py`, and an absolute local path in `PLAN.md` -> fixed all with regression tests (`tests/test_memory_budget.py`, `tests/test_gate_speed.py`); prevented by local `challenge` review.

Delivery target: Merge
Delivery: Pending — local `challenge` recheck before pushing PR to `develop`.
