# Deterministic property-test guards, formal-prover auto-detection, SQL DDL invariants, and bug-audit CLI

Status: Complete

## Outcome + scope

Adds always-on deterministic enforcement and read-only auditing with linear O(N) runtime, zero overhead on repositories without property tests or formal specs, and zero false positives on existing repositories or Canary targets:
1. `.hooks/pbt_guards.py` enforces `HE-NO-SWITCH-OFF` anti-weakening for property-based and stateful fuzzing tests (`Hypothesis`, `fast-check`, `proptest`, `QuickCheck`, `glados`/`kiri_check`) and formal provers (`Kani`, `CrossHair`, `Quint`, `TLA+`), auto-requires matching `hard-eng.gates.json` gates in full checks when formal proofs/specs/config exist (`#[kani::proof]`, CrossHair in `pyproject.toml`, `.qnt`, `.tla` + `.cfg`), and updates test recognition in `.hooks/comments.py`, `.hooks/requirement_registry.py`, and `.hooks/plan_tests.py` for `test.prop`, `it.prop`, `Glados<...>().test(...)`, and Rust `proptest!`.
2. `.hooks/sql_invariants.py` and extended `.hooks/supabase_sql_ddl.py` / `.hooks/supabase_rls.py` reuse the single chronological SQL migration replay to enforce always-on PostgreSQL invariants (active `CREATE POLICY` without `ENABLE ROW LEVEL SECURITY`; persistent non-`TEMP`/`UNLOGGED` tables without a `PRIMARY KEY`, exempting `LIKE ... INCLUDING ALL`, `INHERITS (...)`, and `PARTITION OF`) plus Supabase changed-migration checks (`public.*` tables without `ENABLE ROW LEVEL SECURITY`; `CREATE [OR REPLACE] VIEW` without `security_invoker = true`, exempting `CREATE MATERIALIZED VIEW`) without breaking legacy unchanged migrations.
3. `.hooks/bug_audit.py` exposes `python3 .hooks/hard-eng.py bug-audit` (`--since`, `--limit`, `--json`) using one `git ls-files` and one `git log` subprocess to rank currently tracked production files from past bug-fix commits lacking property-based tests.
4. Concise skill reference updates in `.agents/skills/he/references/testing.md`, `.agents/skills/codebase-design/references/domain.md`, and `.agents/skills/code-review/references/review.md`.

Non-goals: growing `AGENTS.md`, `he-plan/SKILL.md`, `he-learn/SKILL.md`, `gates.md`, or `requirements.md`; banning Hypothesis `deadline=None` or `derandomize=True`; failing unchanged legacy Supabase lookup tables or views.

## Sources + coverage

Sources: N/A — the task specification is the sole source.
Deliverables: None

## Repository context

Owners: `.hooks/pbt_guards.py` owns property-test and formal-prover anti-weakening plus formal-prover gate auto-detection; `.hooks/sql_invariants.py` owns SQL DDL invariant evaluation over `.hooks/supabase_sql_ddl.py` and `.hooks/supabase_rls.py` replay state; `.hooks/bug_audit.py` owns the `bug-audit` CLI; `.hooks/whole_project.py`, `.hooks/comments.py`, `.hooks/requirement_registry.py`, `.hooks/plan_tests.py`, `.hooks/ci_jobs.py`, `.hooks/deliver.py`, and `.hooks/gate_runner.py` wire those owners lazily while keeping `comments.py`, `gate_config.py`, and `gate_runner.py` at or under 1,000 lines; `.agents/skills/he/references/testing.md`, `.agents/skills/codebase-design/references/domain.md`, and `.agents/skills/code-review/references/review.md` own the skill guidance.
Same cause: N/A — new deterministic guards, SQL DDL invariant checks, read-only audit command, and skill guidance.
Single source: `.hooks/supabase_sql_ddl.py` and `.hooks/supabase_rls.py` remain the single SQL lexer and chronological migration replay owner shared by RLS InitPlan checks and `.hooks/sql_invariants.py` in one pass; `.hooks/pbt_guards.py` is the single owner of property-test and formal-prover anti-weakening called from both changed-line (`comments.py`) and whole-project (`whole_project.py`) checks; `.hooks/bug_audit.py` is the single owner of `bug-audit`. Searched `.hooks/`, `tests/`, `.agents/skills/`, `release_canary.py`, `.agents/starters/`, and `pyproject.toml` (`known_first_party`).

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — push PR, verify checks and independent review, and merge into develop for release to main per user request.

## Acceptance + steps

- [x] Property-test and formal-prover anti-weakening refuses weakened `Hypothesis`, `fast-check` (including imported options passed by reference), `proptest` (including `test_runner` `Config`), `QuickCheck`, `glados`/`kiri_check`, `Kani` (scoping `#[cfg(not(kani))]` away from unit-test modules/tests), `CrossHair`, and `Quint` (scoping `--max-samples`/`--max-steps` to `quint` commands) settings in both diff (including deletion-only weakening without flagging untouched legacy lines) and whole-project checks, allows `deadline=None`, `derandomize=True`, comments, and string literals, and reports zero findings on Hard Eng itself → `tests/test_pbt_guards.py::test_pbt_and_formal_anti_weakening_rejects_weak_configs` + `tests/test_pbt_guards.py::test_valid_pbt_and_formal_configs_and_ci_flags_pass` + `tests/test_pbt_guards.py::test_hard_eng_self_check_has_zero_pbt_or_formal_findings` + `tests/test_pbt_guards.py::test_deletion_only_pbt_weakening_caught_without_flagging_untouched_legacy` + `tests/test_pbt_guards.py::test_proptest_test_runner_config_and_fast_check_options_by_reference` + `tests/test_pbt_guards.py::test_cfg_not_kani_and_quint_flags_are_scoped_to_prover_code` + `tests/test_gate_speed.py::test_stop_after_a_source_edit_starts_few_git_processes`
- [x] Formal-prover auto-detection requires matching `hard-eng.gates.json` gates for Kani proofs, CrossHair in `pyproject.toml`, `.qnt`, and `.tla` + associated TLC `.cfg` (ignoring unrelated `.cfg` like `setup.cfg` and rejecting syntax-only SANY gates) outside `.agents/` and `tests/fixtures/`, and skips repos without them → `tests/test_pbt_guards.py::test_formal_prover_auto_detection_requires_matching_gates` + `tests/test_pbt_guards.py::test_tla_gate_rejects_sany_and_unrelated_cfg_files`
- [x] Property-test forms (`test.prop`, `it.prop` single-line and multiline direct/curried, `Glados<...>().test`, and Rust `proptest!` / test-attributed functions, excluding plain Rust helper functions) are recognized across `comments.py`, `requirement_registry.py`, and `plan_tests.py` → `tests/test_pbt_guards.py::test_property_tests_are_recognized_as_real_tests` + `tests/test_pbt_guards.py::test_requirement_registry_excludes_rust_helpers_and_matches_multiline_prop`
- [x] Single-pass chronological SQL replay tracks per-migration `search_path` (resetting per file), primary-key constraint names (`DROP CONSTRAINT` / `RENAME CONSTRAINT`), RLS/schema mutations, and database boundaries (scoping Supabase rules to each `supabase/config.{toml,jsonc}` root and skipping PostgreSQL `PRIMARY KEY` on SQLite), enforcing always-on `CREATE POLICY` without `ENABLE ROW LEVEL SECURITY` and persistent non-`TEMP`/`UNLOGGED` tables without `PRIMARY KEY`, plus Supabase changed-migration `public.*` RLS (including `UNLOGGED` tables, later `DISABLE ROW LEVEL SECURITY`, and `SET SCHEMA public`) and view `security_invoker = true` checks → `tests/test_sql_invariants.py::test_policy_without_rls_and_after_disable_rls_fail` + `tests/test_sql_invariants.py::test_persistent_table_primary_key_rules_and_exemptions` + `tests/test_sql_invariants.py::test_rename_table_preserves_rls_and_pk_state` + `tests/test_sql_invariants.py::test_supabase_changed_sql_enforces_public_rls_and_view_security_invoker` + `tests/test_sql_invariants.py::test_non_supabase_repo_skips_supabase_only_public_rls_and_view_rules` + `tests/test_sql_invariants.py::test_supabase_later_migration_disabling_rls_or_moving_to_public_fails` + `tests/test_sql_invariants.py::test_supabase_unlogged_public_table_still_requires_rls` + `tests/test_sql_invariants.py::test_sql_replay_tracks_search_path_and_resets_per_migration` + `tests/test_sql_invariants.py::test_dropping_primary_key_constraint_clears_pk_protection` + `tests/test_sql_invariants.py::test_sql_checks_respect_monorepo_supabase_roots_and_sqlite_dialect`
- [x] `python3 .hooks/hard-eng.py bug-audit` supports `--since`, `--limit`, and `--json`, ranks surviving logic bug-fix files lacking PBT as `HIGH` vs UI/CSS/config as `LOW`, excludes docs/CI/update commits, reserves `has_pbt` for stem/import/inline-linked PBT tests (reporting unrelated co-changed PBT tests separately as `cochanged_pbt_hints`), and uses O(1) subprocesses (one `git ls-files` and one `git log`) → `tests/test_bug_audit.py::test_bug_audit_help_and_invalid_limit` + `tests/test_bug_audit.py::test_bug_audit_ranks_logic_files_excludes_docs_ci_updates_and_marks_pbt_coverage` + `tests/test_bug_audit.py::test_bug_audit_uses_single_git_log_and_ls_files_subprocesses` + `tests/test_bug_audit.py::test_bug_audit_keeps_unrelated_cochanged_pbt_as_hint_only`
- [x] Skill reference updates in `testing.md`, `domain.md`, and `review.md` resolve all links/anchors/CLI flags, fit within byte caps, copy no `requirements.md` sentences, and pass independent fresh Skill Prose Reader review clean → `tests/test_skill_links.py::test_distributed_skill_links_resolve` + `tests/test_skill_links.py::test_distributed_skills_fit_the_codex_skill_limit` + `tests/test_skill_links.py::test_documented_commands_and_flags_exist` + `tests/test_requirements.py::test_copied_rule_sentence_fails`

## Baseline + execution

Result: Passed
Evidence: Branch `feat/property-tests-and-invariants` created cleanly from `origin/develop` (`c442f55d6`); existing `supabase_setup`, `comments`, `hook_setup`, `capture_freshness`, `skill_links`, `requirements`, `agent_hooks`, `plan_acceptance`, and `deno` suites pass.
Execution: Single builder in isolated git worktree + fresh `research` subagents for Skill Prose Reader verification across all edited reference files.

## Risks + recovery

Low risk: all new guards fast-path skip files lacking PBT/formal/SQL tokens, Stop-hook startup remains lazy, and Supabase `public.*` RLS and view `security_invoker` rules apply strictly to added/changed `.sql` files in repos with `supabase/config.toml` or `supabase/config.jsonc` so legacy migrations stay green. Undo is reverting the branch commit(s).

## ux_reference

N/A — CLI guards, SQL DDL replay, and skill reference updates only; no visible UI.

## Verification

Result: Passed
Evidence: Targeted pytest suites passed (904 passed across `tests/test_pbt_guards.py`, `tests/test_sql_invariants.py`, `tests/test_bug_audit.py`, `tests/test_gate_speed.py`, `tests/test_supabase_setup.py`, `tests/test_requirements.py`, `tests/test_comments.py`, `tests/test_hook_setup.py`, `tests/test_capture_freshness.py`, `tests/test_skill_links.py`, `tests/test_agent_hooks.py`, `tests/test_own_hooks_semgrep.py`, `tests/test_plan_acceptance.py`, `tests/test_deno.py`, and `tests/test_deno_jscpd.py`), `python3 .hooks/hard-eng.py bug-audit --limit 20` completed in <1s on Hard Eng with 0 false PBT hits, `hot-paths` reported `HE-HOT-PATH: 0 findings`, `biome ci` passed (196 files, 0 errors), `ruff format --check`, `ruff check`, `ruff check --select C901,PLR0912,PLR0915`, `ruff check --select ANN,TID251,RUF017,ASYNC210`, `pyrefly` (0 diagnostics), `vulture` (0 findings), `jscpd` (0 clones), `deptry` (0 issues), `semgrep` (253 rules, 0 findings), and `hard-eng.py check --plan-stage Complete --base origin/develop --quick --without-dependents` + `--static` passed. Fresh Skill Prose Reader (`research` subagent) reviewed `testing.md`, `domain.md`, and `review.md` against `origin/develop` and verified `CLEAN: 0 quoted sentences`.
E2E: N/A — deterministic hook guards, CLI audit command, and skill references verified through automated test suites and live CLI execution on Hard Eng.
Real service: N/A — local deterministic checks and Git history inspection call no external service.
Retro: Running `bug-audit` on Hard Eng caught a false PBT match caused by a Python test file containing a Rust `"quickcheck"` fixture string; making PBT construct detection language-aware and string/comment-stripped eliminated it. Independent challenge review surfaced 12 edge cases across SQL replay (`search_path`, `DROP CONSTRAINT`, `UNLOGGED`, later RLS/schema mutations, monorepo/SQLite boundaries), TLA+/Quint/Kani/proptest/fast-check scoping, deletion-only PBT diffs, Rust doc-comment helper attribution, multiline `test.prop`, and `bug-audit` co-change attribution, plus 1 extra `git check-attr` call in `pbt_added_hits` caught by `test_gate_speed.py`; all 13 were fixed with regression tests.

Delivery target: Merge
Delivery: Pending — required remote proof.
