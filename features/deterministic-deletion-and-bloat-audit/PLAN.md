# Deterministic deletion hardening and read-only bloat-audit CLI

Status: Complete

## Outcome + scope

Close Python dead-code and unused-dependency switch-off loopholes in Vulture and Deptry with single-pass O(N) checks and zero false positives, tighten new JavaScript/TypeScript template `tsc --noEmit` commands against unreachable code and unused labels, add a read-only O(N) `python3 .hooks/hard-eng.py bloat-audit` CLI command, and document the deterministic checks and audit workflow in `.agents/skills/codebase-design/references/structure.md`.

Non-goals: mutating existing target repositories' TypeScript configs; adding auto-blocking rules for subjective facades or pass-throughs; modifying `AGENTS.md`, `requirements.md`, `gates.md`, `he-plan/SKILL.md`, or `he-learn/SKILL.md`.

## Sources + coverage

Sources: N/A — the request is the PR 2 task specification for deterministic deletion hardening and `bloat-audit`; no external documents or client sources.

## Repository context

Owners: `.hooks/python_dead_code.py` (Vulture/Deptry config resolution, switch-off refusal, single-pass AST dead-code checks); `.hooks/gate_config.py` (`validate_gate` lazy hook); `.hooks/whole_project.py` (`config_switch_offs`, `validate_whole_project` lazy hooks); `.hooks/bloat_audit.py` (`audit_repository`, `bloat_audit_command`); `.hooks/ci_jobs.py` (`add_text_commands` CLI parser); `.hooks/deliver.py` (`deliver` lazy dispatch); `.hooks/gate_runner.py` (command routing); `.agents/skills/he/templates/hard-eng.javascript.json` (`tsc` flags); `.agents/skills/codebase-design/references/structure.md`; `pyproject.toml` (`known_first_party`); `tests/test_python_dead_code.py`; `tests/test_bloat_audit.py`.

Same cause: N/A — new deterministic dead-code hardening and audit surface. Verified `whole_project.py` and `gate_config.py` keep lazy imports so Stop-hook startup loads zero extra modules (`tests/test_hook_setup.py`, `tests/test_capture_freshness.py`).

Single source: Vulture and Deptry config/CLI parsing and switch-off rules live in one owner (`.hooks/python_dead_code.py`), reused by both `gate_config.validate_gate` and `whole_project.validate_whole_project`. `bloat-audit` lives in one owner (`.hooks/bloat_audit.py`), reusing `scope_check.SOURCE_FOLDERS`, `scope_check.installed_files`, `generated_marks.generated_sources`, and `plans._is_test`.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — push PR, verify checks and independent review, and merge into develop for release to main per user request.

## Acceptance + steps

- [x] Vulture CLI flags and `[tool.vulture]` settings refuse `min_confidence > 60`, `make_whitelist`, wildcard or non-entry-point `ignore_names` (allowing `tool_setup.entry_point_names`), wildcard `ignore_decorators`, outside `--config`, and `exclude` dropping tracked non-generated package Python files → `tests/test_python_dead_code.py::test_vulture_gate_command_refuses_switch_offs`, `tests/test_python_dead_code.py::test_vulture_gate_allows_valid_confidence_entry_points_decorators_and_exempt_excludes`, `tests/test_python_dead_code.py::test_pyproject_vulture_switch_offs_fail_whole_project`, `tests/test_python_dead_code.py::test_vulture_config_resolution_matches_cli_over_toml_precedence`.
- [x] Real Vulture tool-parity comparison proves exact config resolution, CLI-over-TOML precedence, and scanned file matching (16/16 agree) → N/A — real `vulture` tool-parity harness runs outside pytest; exact 16/16 inputs and agreement are recorded in Verification.
- [x] Deptry CLI flags and `[tool.deptry]` settings refuse `ignore` (`-i`, `--ignore`, attached `-iCODE`), `per_rule_ignores` (`-pri`, `--per-rule-ignores`), outside `--config`, and `exclude`/`extend_exclude` dropping tracked non-generated package Python files while preserving Hard Eng's own `pyproject.toml`, template excludes, Sphinx docs, and library layouts → `tests/test_python_dead_code.py::test_deptry_gate_command_refuses_switch_offs`, `tests/test_python_dead_code.py::test_pyproject_deptry_switch_offs_fail_whole_project`, `tests/test_python_dead_code.py::test_deptry_preserves_hard_eng_and_library_layouts`.
- [x] Real Deptry tool-parity comparison proves exact Click CLI-over-TOML precedence, attached short flags, and Rust file-finder regex matching (20/20 agree) → N/A — real `deptry` tool-parity harness runs outside pytest; exact 20/20 inputs and agreement are recorded in Verification.
- [x] Single-pass O(N) whole-project Python AST check flags undecorated private `_name` production helpers referenced only by tests (including self-recursive ones) with zero false positives on decorated, production-referenced, `__all__`-exported, dunder, or public symbols, and flags empty non-`__init__.py` Python files outside generated outputs and `fixtures/` → `tests/test_python_dead_code.py::test_private_test_only_production_helpers_are_flagged_with_zero_false_positives`, `tests/test_python_dead_code.py::test_empty_non_init_python_files_fail_while_exempt_files_pass`, `tests/test_python_dead_code.py::test_hard_eng_self_check_has_zero_dead_code_or_switch_off_findings`.
- [x] JavaScript/TypeScript gate template passes `--allowUnreachableCode false --allowUnusedLabels false` to `tsc --noEmit`, verified against real `tsc` 7.0.2 (`error TS7027` on unreachable code and `--showConfig` acceptance alongside `tsconfig.json`) → `tests/test_python_dead_code.py::test_javascript_template_enables_unreachable_code_and_unused_label_checks`.
- [x] Read-only O(N) `python3 .hooks/hard-eng.py bloat-audit` CLI supports optional `[paths...]`, `--limit`, and `--json`, ranks test-only production modules, thin/re-export wrappers, and 1-statement pass-through review candidates while excluding entry points, exits 0, and completes in <1s on Hard Eng itself → `tests/test_bloat_audit.py::test_bloat_audit_cli_help_lists_options`, `tests/test_bloat_audit.py::test_bloat_audit_ranks_test_only_thin_wrappers_and_passthroughs_and_excludes_entries`, `tests/test_bloat_audit.py::test_bloat_audit_cli_json_and_text_exit_zero_on_hard_eng`, `tests/test_bloat_audit.py::test_bloat_audit_linear_performance_on_synthetic_repo`.
- [x] `.agents/skills/codebase-design/references/structure.md` documents the deterministic checks and `bloat-audit` within byte caps, passes Biome `shipped-format`, links, requirements, and Skill Prose Reader verification → `tests/test_skill_links.py::test_distributed_skills_fit_the_codex_skill_limit`, `tests/test_skill_links.py::test_documented_commands_and_flags_exist`, `tests/test_requirements.py::test_proven_registry_passes`.
- [x] Stop-hook startup loads zero extra modules, all `.hooks/*.py` files remain ≤ 1,000 lines, and `hot-paths` reports 0 findings → `tests/test_hook_setup.py::test_a_clean_hook_event_loads_no_module_that_it_does_not_use`, `tests/test_capture_freshness.py::test_the_taking_files_are_the_hook_files_that_run_in_a_capture`, `HE-FILE-LENGTH`, `HE-HOT-PATH`.

## Baseline + execution

Result: Passed
Evidence: 2026-11-29 on `origin/develop` (`c442f55d6`): clean worktree before edits; initialized skill submodules; probed real `vulture`, `deptry`, and `tsc` 7.0.2 before implementation.
Execution: Single builder in isolated worktree on branch `feat/deterministic-deletion-and-bloat-audit`; Skill Prose Reader subagent verification on `.agents/skills/codebase-design/references/structure.md`.

## Risks + recovery

A repository that previously weakened `vulture` or `deptry`, kept undecorated private `_name` helpers used only by tests, or tracked empty non-`__init__.py` Python files will now fail `check`; the fix is to remove the switch-off or dead code. Checked all `release_canary.py` (`install_new`) flows: Python greenfield starter (`.agents/starters/python`), JS/TS/Flutter scaffolds, and brownfield `itsdangerous` (`672971d66a2ef9f85151e53283113f33d642dabd`) all produce 0 findings under the new checks (0 empty non-`__init__.py` files, 0 test-only private helpers, valid Sphinx `docs/conf.py` handling). Revert the commits on this branch to undo.

## ux_reference

N/A — no visible UI; hook validators, read-only CLI command, gate template, and skill reference only.

## Verification

Result: Passed
Evidence: 2026-11-29 on `feat/deterministic-deletion-and-bloat-audit`.
- Real-tool parity:
  - Vulture: 16/16 inputs agree between real `vulture` (`vulture.config.make_config` + `vulture.core._match`) and `.hooks/python_dead_code.py` (`resolve_vulture_config` + `vulture_scanned_files`), covering CLI/TOML precedence, `--min-confidence` / `--min-confidence=`, `--exclude` substring and glob matching, `--ignore-names`, `--ignore-decorators`, `--make-whitelist`, `--config custom.toml`, repeated flags, and `--` end-of-options.
  - Deptry: 20/20 inputs agree between real `deptry` (`deptry.cli.cli` + `deptry.python_file_finder.get_all_python_files_in`) and `.hooks/python_dead_code.py` (`resolve_deptry_config` + `deptry_scanned_files`), covering CLI/TOML precedence, `-i`/`--ignore`/`-iCODE`/`--ignore=`, `-pri`/`--per-rule-ignores`, `-e`/`--exclude`/`-ePAT`, `-ee`/`--extend-exclude` multi-flags, default excludes, anchored/unanchored directory regexes, `--config custom.toml`, and multiple roots.
  - TypeScript: real `tsc` 7.0.2 accepted `--noEmit --allowUnreachableCode false --allowUnusedLabels false` alongside `tsconfig.json`, rejected unreachable code (`TS7027`), and confirmed both flags in `--showConfig`.
- Targeted pytest suite (`tests/test_python_dead_code.py`, `tests/test_bloat_audit.py`, `tests/test_hook_setup.py`, `tests/test_capture_freshness.py`, `tests/test_skill_links.py`, `tests/test_requirements.py`, `tests/test_agent_hooks.py`, `tests/test_debt.py`, `tests/test_greenfield.py`): 361 passed, 0 failed.
- `bloat-audit` live run on Hard Eng itself: scanned 434 files in 0.535s (exit 0; 0 test-only modules, 1 thin wrapper, 37 pass-through review candidates).
- Static checks: `hot-paths` (whole repo): `HE-HOT-PATH: 0 findings`; Ruff format, lint, complexity (`C901,PLR0912,PLR0915`), annotations (`ANN,TID251,RUF017,ASYNC210`): all passed; Pyrefly strict (`--min-severity info`): 0 diagnostics; Vulture (`--min-confidence 60`): 0 findings; Deptry: 0 issues; Biome `shipped-format`: 196 files checked, 0 errors; all `.hooks/*.py` files ≤ 1,000 lines (max 999 in `.hooks/gate_runner.py`).
- Final Complete gate: `uv run --no-sync --with pyyaml python .hooks/hard-eng.py check --plan-stage Complete --base origin/develop --quick --without-dependents` verified after final edits.
E2E: N/A — no browser or native UI journey changes; CLI and hook flows run end-to-end via real subprocesses and git repositories in pytest.
Real service: N/A — the change calls no outside service.
Retro: (1) Real-tool Click probe caught attached short flags (`-iDEP001`, `-esrc`) that naive flag splitting would miss → added `_split_deptry_flag` and parity cases 4 and 15 in `tests/test_python_dead_code.py`. (2) `PY_IMPORT_RE` initially used `\s` inside the import-name character class, swallowing newlines across imports in test files → replaced with `[ \t]` and verified exact parity with AST counts. (3) Class-based `TypedDict` field names in `bloat_audit.py` triggered Vulture unused-variable findings → switched to functional `TypedDict(...)` syntax matching `gate_config.py`. (4) Skill Prose Reader passes caught stacked clauses and Deletion Test phrasing tension in `structure.md` → rewrote as a crisp table and re-verified clean with a fresh reader.

Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to develop.
