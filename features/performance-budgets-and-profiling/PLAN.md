# Deterministic performance budgets, query budgets, and profile-driven speedups

Status: Complete

## Outcome + scope

Adds deterministic, CI-jitter-free performance budget validation, closes the silent skip loophole on performance test reports, adds native Swift `performance-xcode` support, upgrades starter performance suites to deterministic / CPU-time patterns, and documents deterministic budgets, per-stack query budgets, and profile-first optimization. New module `.hooks/performance_reports.py` (registered in `pyproject.toml` `known_first_party` and wired via lazy delegates from `.hooks/reports.py` and `.hooks/scan_findings.py`, with `.hooks/gate_config.py` accepting the two new report types) owns: (1) rejecting skipped tests in `performance-junit` and `performance-dart` even when other tests pass; (2) validating Swift `performance-xcode` (`xcrun xcresulttool get test-results summary` JSON requiring `result == "Passed"`, `passedTests >= 1`, `failedTests == 0`, `skippedTests == 0`, `expectedFailures == 0`) with per-failure finding output; and (3) validating cross-language `performance-budget` JSON reports (`version: 1`, nonempty `metrics` with unique nonblank `name`, 9 allowed `unit` values, finite non-negative `actual`/`budget`, optional paired `scale_small`/`scale_large` with zero-baseline and `max_ratio` checks, strict `bool` rejection) with per-metric finding output. Starter suites in `.agents/starters/python/tests/performance/test_greeting_performance.py` and `release_canary.py` (`BROWNFIELD_SUITE_TEXT`) switch from wall-clock `time.perf_counter()` to `resource.getrusage(resource.RUSAGE_SELF)` CPU time, and `.agents/starters/flutter/test/performance/counter_notifier_performance_test.dart` asserts exact 1-to-1 listener notifications (`notifications == 10000`) alongside warmed-up timing. `.agents/skills/he/references/efficiency.md` and `.agents/skills/he-build/SKILL.md` document deterministic budgets, query/request budgets, and profile-first optimization. Non-goals: growing `AGENTS.md`, `he-plan/SKILL.md`, `requirements.md`, or `gates.md`; changing existing `debt.py` `OUTPUT_REPORTS` or `REPORT_FINDINGS`; altering Stop-hook startup imports.

## Sources + coverage

Sources: N/A — the task prompt and real `xcrun xcresulttool get test-results summary --schema` output (schema 0.5.0) are the sole sources.
Deliverables: None

## Repository context

Owners: `.hooks/performance_reports.py` owns `validate_performance_junit`, `validate_performance_dart`, `validate_performance_xcode`, `validate_performance_budget`, `performance_budget_findings`, and `performance_xcode_findings`; `.hooks/reports.py` owns `completed_tests`, `reported_skips`, `SCANNERS`, and `FINDING_READERS`; `.hooks/scan_findings.py` owns scanner finding reader wrappers and `PRINTED_ELSEWHERE`; `.hooks/gate_config.py` owns `validate_performance`; `.agents/starters/python/tests/performance/test_greeting_performance.py`, `.agents/starters/flutter/test/performance/counter_notifier_performance_test.dart`, and `release_canary.py` own starter and brownfield canary performance suites; `.agents/skills/he/references/efficiency.md` and `.agents/skills/he-build/SKILL.md` own performance budget and optimization guidance.
Same cause: N/A — closes the silent skip loophole uniformly across `performance-junit`, `performance-dart`, and `performance-xcode` through one shared `_validate_test_performance` helper.
Single source: `.hooks/performance_reports.py` is the sole owner of performance report validation and finding extraction, lazily imported by `.hooks/reports.py` and `.hooks/scan_findings.py` so Stop-hook startup loads zero new modules; `reports.completed_tests` and `reports.reported_skips` remain the single owners of native test report parsing; `efficiency.md` owns deterministic budget, query budget, and profile-first optimization rules, routed from `he-build/SKILL.md` in one line. Searched `.hooks/`, `tests/`, `.agents/`, `release_canary.py`, and `pyproject.toml`.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — push PR, verify checks and independent review, and merge into develop for release to main per user request.

## Acceptance + steps

- [x] `performance-junit` and `performance-dart` pass clean reports and fail when any test is skipped alongside passing tests → `tests/test_performance_reports.py::test_performance_junit_passes_clean_and_rejects_skipped_alongside_passing` + `tests/test_performance_reports.py::test_performance_dart_passes_clean_and_rejects_skipped_alongside_passing`
- [x] `performance-xcode` accepts valid `xcresulttool` summary reports, rejects zero tests, failures, skipped tests, expected failures, invalid counts, and malformed/missing files, and prints XCTest findings → `tests/test_performance_reports.py::test_performance_xcode_accepts_passing_reports` + `tests/test_performance_reports.py::test_performance_xcode_rejects_failures_skips_and_invalid_counts` + `tests/test_performance_reports.py::test_performance_xcode_and_budget_reject_malformed_and_missing_files` + `tests/test_performance_reports.py::test_performance_xcode_findings_report_failures_and_skips`
- [x] `performance-budget` validates schema v1, all 9 allowed units, exact/over-budget checks, `scale_small`/`scale_large` O(1) pass, superlinear failure, zero-baseline edge cases, duplicate names, strict `bool`/NaN/Inf/negative rejections, and prints human-readable per-metric findings → `tests/test_performance_reports.py::test_performance_budget_accepts_all_units_and_boundary_values` + `tests/test_performance_reports.py::test_performance_budget_reports_over_budget_and_scaling_failures` + `tests/test_performance_reports.py::test_performance_budget_scaling_passes_and_handles_zero_baselines` + `tests/test_performance_reports.py::test_performance_budget_rejects_invalid_schema_and_numbers`
- [x] `gate_config.validate_performance` accepts `performance-budget` and `performance-xcode` serially while rejecting `parallel: true`, `debt.recordable` refuses both, every scanner in `reports.SCANNERS` has finding output, and Stop-hook startup loads zero new modules → `tests/test_performance_reports.py::test_gate_config_accepts_new_performance_reports_serially_and_debt_refuses_them` + `tests/test_performance_reports.py::test_importing_reports_and_gate_config_loads_no_performance_reports_module` + `tests/test_scan_findings.py::test_every_report_type_shows_its_findings_on_a_failure` + `tests/test_hook_setup.py::test_a_clean_hook_event_loads_no_module_that_it_does_not_use` + `tests/test_gate_speed.py::test_stop_with_nothing_changed_loads_no_network_module`
- [x] Python and Flutter starter performance suites and `release_canary.py` (`BROWNFIELD_SUITE_TEXT`) use deterministic / CPU-time assertions without breaking new-project setup or file length caps → `tests/test_new_project.py::test_python_locks_the_scaffold_and_adds_tested_starter_code` + `.agents/starters/python/tests/performance/test_greeting_performance.py::test_greeting_builds_100k_messages_within_budget` + `dart format --output=none --set-exit-if-changed .agents/starters/flutter/test/performance/counter_notifier_performance_test.dart`
- [x] Skill and reference prose (`efficiency.md`, `he-build/SKILL.md`) documents deterministic budgets, per-stack query budgets, and profile-first optimization within byte limits, with valid links and zero copied requirement sentences, verified clean by independent Skill Prose Reader (`research` subagent) → `tests/test_skill_links.py::test_distributed_skill_links_resolve` + `tests/test_skill_links.py::test_distributed_skills_fit_the_codex_skill_limit` + `tests/test_requirements.py::test_proven_registry_passes`

## Baseline + execution

Result: Passed
Evidence: Branch `feat/performance-budgets-and-profiling` created from `origin/develop` (`c442f55d6`); after initializing worktree submodules, baseline `tests/test_reports.py`, `tests/test_scan_findings.py`, `tests/test_gate_tools.py`, `tests/test_swift.py`, `tests/test_new_project.py`, `tests/test_debt.py`, `tests/test_hook_setup.py`, `tests/test_skill_links.py`, and `tests/test_requirements.py` passed cleanly.
Execution: Single builder in isolated worktree + fresh `research` subagents as Skill Prose Reader across revision rounds.

## Risks + recovery

Low risk: `performance-budget` and `performance-xcode` are additive report types; `performance-junit` and `performance-dart` now refuse skipped tests alongside passing tests, closing a bypass loophole. Checked every `install_new` flow in `release_canary.py` (scaffolds, greenfield Python, brownfield `itsdangerous`): none writes skipped performance tests, so no new-project flow triggers the new refusal. Undo is reverting the branch commits.

## ux_reference

N/A — no app screen changes; Hard Eng is a CLI and skill repository.

## Verification

Result: Passed
Evidence: Targeted pytest suites passed (`tests/test_performance_reports.py`, `tests/test_reports.py`, `tests/test_scan_findings.py`, `tests/test_gate_tools.py`, `tests/test_swift.py`, `tests/test_new_project.py`, `tests/test_debt.py`, `tests/test_hook_setup.py`, `tests/test_capture_freshness.py`, `tests/test_skill_links.py`, `tests/test_requirements.py`, `tests/test_agent_hooks.py`, `tests/test_gate_speed.py`, plus `.agents/starters/python/tests/performance/test_greeting_performance.py`), `dart format --output=none --set-exit-if-changed .agents/starters/flutter/test/performance/counter_notifier_performance_test.dart` (0 changed), `ruff format --check`, `ruff check`, `ruff check --select C901,PLR0912,PLR0915`, `ruff check --select ANN,TID251,RUF017,ASYNC210`, `pyrefly check` (0 diagnostics), `vulture` (0 findings), `deptry` (0 issues), `jscpd` (0 clones across 416 files), `biome ci --config-path .agents/biome.json` (196 files, 0 errors), `hard-eng.py hot-paths` (`HE-HOT-PATH: 0 findings`), and `hard-eng.py check --plan-stage Complete --base origin/develop --quick --without-dependents`. Fresh Skill Prose Reader (`research` subagent) reviewed `.agents/skills/he/references/efficiency.md` and `.agents/skills/he-build/SKILL.md` against `origin/develop` across 4 rounds, finishing `CLEAN — 0 issues found`.
E2E: N/A — CLI report validation, starter templates, and skill guidance verified through automated test suites and real `xcresulttool` schema inspection.
Real service: N/A — no external network service; `xcrun xcresulttool get test-results summary --schema` (0.5.0) was inspected locally to confirm `result`, `passedTests`, `failedTests`, `skippedTests`, `expectedFailures`, and `testFailures` fields.
Retro: No repeated failure. Two early checks caught issues before commit: `ruff` flagged `TRY004` (`TypeError` for `isinstance` failures) and `ISC004` in `performance_reports.py`, and two Skill Prose Reader passes caught dense rule sentences, an `N` symbol collision, and a wording contradiction with byte/wall-latency budgets in `efficiency.md` and `he-build/SKILL.md`.

Delivery target: Merge
Delivery: Pending — required remote proof.
