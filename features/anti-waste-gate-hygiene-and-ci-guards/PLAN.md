# Deterministic anti-waste gate hygiene and CI workflow guards

Status: Complete

## Outcome + scope

Adds deterministic anti-waste configuration hygiene, parse-time dependency graph validation, CI workflow `mise` token enforcement, an advisory Playwright install warning, and advisory CI/test speed guidance:
1. New cohesive module `.hooks/gate_hygiene.py` (lazy-imported from `.hooks/gate_config.py:validate_required_checks` when `not starting`, added to `pyproject.toml` `[tool.deptry] known_first_party`, with `.hooks/project_setup.py:native_typecheck` delegating to it as the single owner, and `.hooks/tool_setup.py` accepting and provisioning `tsgo` alongside `tsc` for JS `types`) that refuses duplicate gate names within a group, exact duplicate `(resolved_cwd, normalized_command)` gates across `hard-eng.gates.json` (normalizing equivalent JS launcher spellings like `bun x`/`bunx`, `npm exec`/`npx`, `pnpm dlx`/`pnpx` and hook-free package scripts without conflating `pre`/`post` lifecycle hooks, `uv tool run` vs `uvx`, or local pinned tools with `uvx ...@latest`), JS/TS `project-typecheck` gates running plain `tsc --noEmit` subsumed by a strict default-tsconfig `types` gate (`tsc`/`tsgo`, respecting `--skipLibCheck`), and redundant workspace-child `lockfiles`/`vulnerabilities`/`freshness` gates when the child has no own lockfile and a workspace ancestor actually covers that same lockfile/manifest ecosystem (requiring unfiltered `-r`/`--recursive` for nested `osv-scanner` directory targets and `-r`/`--recursive` for JS/Deno `freshness`).
2. Parse-time O(V + E) iterative Tarjan SCC validation in `.hooks/dependency_graph.py:dependency_review_guidance` refusing self-dependencies, duplicate entries in `depends_on`, unknown `depends_on` targets, and `depends_on` cycles whose members all declare non-JavaScript languages (`python`, `dart`, `swift`, `deno`, `rust`), while preserving 2+ node JavaScript and unspecified-language cycles for cross-package Fallow coverage reuse.
3. Deterministic blocking check `mise_token_hits` in `.hooks/ci_cache.py` (wired lazily from `.hooks/whole_project.py:validate_whole_project`, reusing `whole_project`'s generated-files set with zero extra `git check-attr` calls) requiring `GITHUB_TOKEN`, `MISE_GITHUB_TOKEN`, or `MISE_GITHUB_CREDENTIAL_COMMAND` on every `mise` invocation in `.github/workflows/*.yml` `run:` steps (scoping inline tokens to their command, unconditional top-level `export` to subsequent commands, `unset`/empty overrides clearing active tokens, `$GITHUB_ENV` only when a redirected statement writes a token under unconditional or matching `if:` steps, joining `\` line continuations, handling `<<<` here-strings and skipping heredoc bodies, and exempting `uses: jdx/mise-action` and non-invocation mentions), plus advisory `playwright_install_messages` in `.hooks/ci_cache.py:report_cache_problems` warning when `playwright install --with-deps` runs unconditionally alongside a Playwright browser cache step.
4. Advisory `## CI + test speed` section in `.agents/skills/he/references/efficiency.md` covering combined single-platform test+coverage runs, performance folder exclusion, batched check scripts, scoped DOM test setup, and scoped serial/low-concurrency settings.

Non-goals: modifying `AGENTS.md`, `requirements.md`, `gates.md`, `he-plan/SKILL.md`, `he-learn/SKILL.md`, adding git subprocesses, or increasing Stop-hook startup imports or SessionStart regex compilations.

## Sources + coverage

Sources: N/A — the task prompt is the sole source.
Deliverables: None

## Repository context

Owners: `.hooks/gate_hygiene.py` owns gate hygiene checks and `native_typecheck_subsumed`; `.hooks/gate_config.py` invokes `validate_gate_hygiene` lazily from `validate_required_checks`; `.hooks/project_setup.py:native_typecheck` delegates to `gate_hygiene.native_typecheck_subsumed`; `.hooks/dependency_graph.py` owns `depends_on` validation and cycle detection; `.hooks/ci_cache.py` owns workflow cache advisories and `mise_token_hits`; `.hooks/whole_project.py` wires `mise_token_hits` into whole-project validation; `.agents/skills/he/references/efficiency.md` owns advisory CI/test speed patterns.
Same cause: N/A — new deterministic hygiene checks and advisory guidance.
Single source: `gate_hygiene.py` is the single source of truth for plain `tsc --noEmit` subsumption shared by setup (`project_setup.native_typecheck`) and validation (`validate_gate_hygiene`); `ci_cache.py` owns workflow `mise` token checks and Playwright cache/install warnings; `dependency_graph.py` owns all `depends_on` graph rules. Checked `release_canary.py` (`install_new` flows) — scaffolds, greenfield, and brownfield flows generate unique gates, valid graphs, and `GITHUB_TOKEN` on every `mise` step, so none trigger the new refusals.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: User-approved merge to develop.

## Acceptance + steps

- [x] Duplicate gate names in the same group and exact duplicate `(resolved_cwd, normalized_command)` gates across `hard-eng.gates.json` (normalizing equivalent launcher spellings and hook-free `<mgr> run <script>`, exempting `pre`/`post` lifecycle hooks, distinct cwds, and local pinned tools vs `uvx ...@latest`) are refused → `tests/test_gate_hygiene.py::test_duplicate_gate_names_in_same_group_are_refused` + `tests/test_gate_hygiene.py::test_duplicate_gate_commands_including_uvx_and_script_expansion_are_refused` + `tests/test_gate_hygiene.py::test_package_scripts_with_lifecycle_hooks_are_not_conflated_with_direct_commands` + `tests/test_gate_hygiene.py::test_distinct_cwds_and_pinned_uvx_versions_are_not_duplicate_commands`
- [x] Subsumed JS/TS plain `tsc --noEmit` `project-typecheck` gates alongside strict default-tsconfig `tsc`/`tsgo` `types` gates are refused (respecting `--skipLibCheck`) while `-p`/`--project`/`-b`/`--build`, `pre`/`post` hooks, and distinct cwds remain allowed → `tests/test_gate_hygiene.py::test_subsumed_plain_tsc_no_emit_project_typecheck_is_refused` + `tests/test_gate_hygiene.py::test_distinct_project_typecheck_configurations_are_allowed` + `tests/test_gate_hygiene.py::test_tsgo_passes_real_group_loader_and_still_refuses_subsumed_project_typecheck` + `tests/test_adoption.py::test_setup_keeps_only_a_distinct_project_typecheck`
- [x] Redundant workspace-child `lockfiles`, `vulnerabilities`, and `freshness` gates (child has no own lockfile, ancestor covers the same lockfile/manifest ecosystem with `-r` for JS/Deno freshness, child runs standard tool) are refused while own-lockfile, different-ecosystem/extra-target, non-member, non-recursive ancestor freshness, and custom commands remain allowed → `tests/test_gate_hygiene.py::test_redundant_js_workspace_child_service_gates_are_refused` + `tests/test_gate_hygiene.py::test_workspace_child_exemptions_pass_hygiene` + `tests/test_gate_hygiene.py::test_redundant_python_and_deno_workspace_child_services_are_refused` + `tests/test_gate_hygiene.py::test_workspace_child_vulnerabilities_compares_actual_scan_targets`
- [x] Parse-time O(V + E) iterative Tarjan SCC `dependency_review_guidance` refuses self-dependencies, duplicate `depends_on` entries, unknown `depends_on` targets, and all-non-JS cycles while keeping JS/unspecified cycles and DAGs valid → `tests/test_gate_hygiene.py::test_dependency_graph_refuses_invalid_edges_and_non_js_cycles_at_parse_time` + `tests/test_gate_hygiene.py::test_dependency_graph_allows_js_cycles_and_non_js_dags` + `tests/test_gate_hygiene.py::test_dependency_graph_tarjan_scc_scales_linearly_on_long_chains` + `tests/test_affected_selection.py::test_cross_package_fallow_coverage_owner_must_be_selected_with_its_consumer`
- [x] Workflow `run:` steps invoking `mise` without `GITHUB_TOKEN`, `MISE_GITHUB_TOKEN`, or `MISE_GITHUB_CREDENTIAL_COMMAND` on every invocation (respecting inline scope, `export`, prior step `if:` conditions, `\` continuations, and heredocs) fail whole-project validation while `jdx/mise-action`, valid token scopes, non-invocation mentions, and Hard Eng's own workflows pass; unconditional `playwright install --with-deps` alongside a Playwright browser cache warns cleanly → `tests/test_gate_hygiene.py::test_workflow_mise_run_step_without_token_is_blocked` + `tests/test_gate_hygiene.py::test_workflow_mise_with_token_or_non_invocation_passes` + `tests/test_gate_hygiene.py::test_workflow_mise_token_respects_prior_step_if_conditions` + `tests/test_gate_hygiene.py::test_hard_eng_repository_passes_gate_hygiene_and_mise_token_checks` + `tests/test_gate_hygiene.py::test_unconditional_playwright_install_alongside_cache_warns` + `tests/test_gate_hygiene.py::test_guarded_or_uncached_playwright_install_emits_no_warning`
- [x] Performance, startup-import, file-length, and scanner invariants hold (`<= 31` git processes, `<= 76` SessionStart `re.compile` calls, zero extra `git check-attr` calls, `gate_hygiene` skipped during `starting=True`, all `.hooks/*.py <= 1,000` lines, `0` react-doctor matches) → `tests/test_gate_speed.py::test_stop_after_a_source_edit_starts_few_git_processes` + `tests/test_gate_speed.py::test_the_session_start_modules_compile_no_more_patterns_at_import` + `tests/test_gate_hygiene.py::test_whole_project_reuses_generated_sources_for_mise_token_checks` + `tests/test_gate_hygiene.py::test_session_start_skips_importing_gate_hygiene_with_packages` + `tests/test_hook_setup.py::test_a_clean_hook_event_loads_no_module_that_it_does_not_use` + `tests/test_updates.py::test_installed_hooks_pass_react_doctor_command_input_rule` + `tests/performance/test_setup_scaling.py::test_baseline_validation_does_not_rescan_siblings`
- [x] Advisory `## CI + test speed` guidance in `.agents/skills/he/references/efficiency.md` passes link/size/formatting checks and fresh Skill Prose Reader verification (`CLEAN: 0 quoted sentences`) → `tests/test_skill_links.py::test_distributed_skills_fit_the_codex_skill_limit` + `tests/test_skill_links.py::test_distributed_skill_links_resolve`

## Baseline + execution

Result: Passed
Evidence: Branched `feat/anti-waste-gate-hygiene-and-ci-guards` cleanly from `origin/develop` (`c442f55d6`); existing gate, workflow, dependency, speed, hook-setup, capture-freshness, skill-link, and requirement suites pass.
Execution: Single builder in isolated worktree plus fresh `research` subagents as independent Skill Prose Readers.

## Risks + recovery

Low risk: all new checks are deterministic, O(V + E)/O(N)/O(1) with zero extra git subprocesses, lazy-imported off the Stop-hook and SessionStart critical paths, and verified with zero false positives against Hard Eng, language templates, starters, and existing test suites. Synthetic duplicate dummy commands in `tests/test_change_filtered_judges.py` and `tests/performance/test_setup_scaling.py` and missing `GITHUB_TOKEN` in `tests/test_ci_blocking.py` test fixture `ENV` were updated to match real configurations. Undo is reverting the branch commits.

## ux_reference

N/A — CLI validation gates and skill reference markdown only; no visible UI.

## Verification

Result: Passed
Evidence: Full pytest suite passed (8,985 passed, 0 failed, including `tests/test_gate_hygiene.py`, `tests/performance/test_setup_scaling.py`, `tests/test_gate_speed.py`, and `tests/test_updates.py -k react_doctor` with 0 matches), plus `ruff format --check`, `ruff check`, `C901/PLR0912/PLR0915`, `ANN/TID251/RUF017/ASYNC210`, `pyrefly` (0 diagnostics), `vulture` (0 findings), `deptry` (0 findings), `jscpd --threshold 0` (0 clones), `hot-paths` (`HE-HOT-PATH: 0 findings`), `check --plan-stage Complete --base origin/develop --quick --without-dependents`, and `check --static --plan-stage Complete --base origin/develop --without-dependents`. Fresh Skill Prose Reader verified `.agents/skills/he/references/efficiency.md` clean (`CLEAN: 0 quoted sentences`).
E2E: N/A — CLI static validation gates and skill reference markdown verified through automated unit, integration, speed, and full Hard Eng gate checks.
Real service: N/A — all checks operate locally on repository configuration, dependency graphs, and workflow YAML with no external service calls.
Retro: No repeated failure. Two early checks caught subtle issues before commit: `vulture --min-confidence 60` flagged `shlex.shlex.whitespace_split` attribute assignment in `.hooks/ci_cache.py` (resolved by replacing with a clean quote-aware shell segment splitter), and `jscpd --threshold 0` caught two repeated fixture blocks in `tests/test_gate_hygiene.py` (resolved by extracting shared builders). Iterative Skill Prose Reader passes refined `.agents/skills/he/references/efficiency.md` to clear advisory plain prose.
Delivery target: Merge
Delivery: Pending — required remote proof.
