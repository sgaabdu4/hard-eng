# Fix strict-types gate migration duplicate name collision (#795)

Status: Complete

## Outcome + scope

Upgrade existing managed JavaScript/TypeScript `types` gates (`tsc` and `tsgo` with `--strict` and `--noCheck false`) in place to add `--allowUnreachableCode false --allowUnusedLabels false` without duplicating flags or clobbering custom flags, accept `tsgo` equivalents in `configure_typing_checks`, heal superseded demoted template copies, and guarantee `configure_typing_checks` never emits duplicate gate names across JavaScript, Python, Deno, and Dart when demoting or appending `strict-*` gates.

Non-goals: weakening `--allowUnreachableCode false --allowUnusedLabels false` enforcement; weakening `gate_hygiene`'s duplicate-name check; rewriting unrelated project-owned `project-types` or custom `tsc --noEmit` gates.

## Sources + coverage

Sources: N/A — GitHub issue #795 and direct inspection of `setup.py`, `.hooks/untrusted_input.py`, `.hooks/gate_hygiene.py`, and language templates; no external client documents.

## Repository context

Owners: `.hooks/untrusted_input.py` (`TSC_DEAD_CODE_FLAGS`, `upgraded_typescript_command`, `strict_typing_rules`, `retire_covered_annotations`); `.hooks/gate_hygiene.py` (`unique_gate_name`, `reconcile_typing_gate`, `validate_gate_hygiene`, `_check_duplicate_names`); `setup.py` (`configure_typing_checks`); `.agents/skills/he/templates/hard-eng.{javascript,python,deno,dart}.json`; `tests/test_typing_gate_migration.py`.

Same cause: Earlier fixes of typing-template drift in `strict_typing_rules` (`605db09e1` for Biome `--only=nursery/noUnsafeTypeAssertion`, helped; `128e477d5` for Ruff banned-api inline table + `retire_covered_annotations`, helped) patched one tool at a time without upgrading JS/TS `tsc`/`tsgo` flags or preventing `configure_typing_checks` from colliding on `"strict-" + required["name"]` when demoting an existing `strict-*` gate. Audited every typing/annotation/style gate migration path (`setup.py::configure_typing_checks`, `.hooks/untrusted_input.py::strict_typing_rules`, `.hooks/untrusted_input.py::retire_covered_annotations`, and all `.append(`/`.insert(` gate sites across `setup.py`, `.hooks/project_setup.py`, `.hooks/ci_setup.py`) across JS/TS (`types`, `typing-style`), Python (`types`, `annotations`), Deno (`types`, `typing-style`), and Dart (`types` / `types-lint`): fixed JS/TS `tsc`/`tsgo` in-place upgrade, accepted `tsgo` in `configure_typing_checks`, healed superseded demoted copies, and eliminated duplicate-name collisions for all languages and roles in `.hooks/gate_hygiene.py::reconcile_typing_gate`.

Single source: TypeScript strict dead-code flag upgrade rules live in `.hooks/untrusted_input.py` (`TSC_DEAD_CODE_FLAGS`, `upgraded_typescript_command`, `strict_typing_rules`), while gate-name uniqueness and typing-gate reconciliation live in `.hooks/gate_hygiene.py` (`unique_gate_name`, `reconcile_typing_gate`, beside `_check_duplicate_names`), called by `setup.py::configure_typing_checks`; searched `setup.py`, `.hooks/project_setup.py`, `.hooks/python_setup.py`, `.hooks/deno_setup.py`, and `.hooks/gate_hygiene.py` for duplicate migration paths and kept one owner.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Coordinator-authorized bug fix for GitHub issue #795 targeting a PR to `develop` (no merge).

## Acceptance + steps

- [x] Upgrading an older JS/TS `hard-eng.gates.json` containing `types` (`project-types`) + `strict-types` (`types`, ending in `--noCheck false`) + subsumed `project-typecheck` via `setup.py` upgrades `strict-types` in place to include `--allowUnreachableCode false --allowUnusedLabels false`, preserves `types` untouched, drops subsumed `project-typecheck`, passes `load_groups` and `validate_gate_hygiene` with zero duplicate names, and is idempotent on rerun → `tests/test_typing_gate_migration.py::test_js_update_upgrades_strict_types_in_place_and_passes_gate_hygiene`.
- [x] Upgrading an older JS/TS `hard-eng.gates.json` with a default `tsc` or `tsgo` `types`/`strict-types` gate, a `bunx`/`bun x`-wrapped gate, or case-insensitive/reordered boolean flags upgrades it in place without demoting it to `project-types` or adding a redundant `tsc` gate (while still demoting `npx`, weakened `--allowUnreachableCode true`, or extra `--skipLibCheck`), and passes `validate_group`, `validate_required_checks`, and `validate_gate_hygiene` → `tests/test_typing_gate_migration.py::test_js_update_upgrades_default_tsc_and_tsgo_gates_without_demotion`, `tests/test_typing_gate_migration.py::test_js_equivalent_case_and_bun_launcher_types_gates_are_not_duplicated`.
- [x] `strict_typing_rules` handles `tsc`, `tsgo`, and Bun launcher wrappers (`bun x`, `bunx`), avoids duplicating existing `--allowUnreachableCode` or `--allowUnusedLabels` flags (including partial presence, bare flags, and case variants), preserves valid custom flags, and leaves plain/disabled/non-`types` commands untouched → `tests/test_typing_gate_migration.py::test_strict_typing_rules_preserves_custom_flags_and_avoids_duplicate_tsc_flags`.
- [x] Re-running `setup.py` heals an already-broken `270723df` `hard-eng.gates.json` containing a superseded demoted `tsc`/`tsgo` copy (`strict-types` or `types` with `project-types`), a colliding custom `project-types` gate, or a colliding non-`project-types` custom `strict-types` gate beside the new `strict-types` gate while keeping custom gates intact → `tests/test_typing_gate_migration.py::test_js_update_heals_already_duplicated_strict_types_from_previous_buggy_release`.
- [x] Demoting a non-matching gate whose name collides with `strict-<name>` (or appending when `strict-<name>` or `project-<name>` is already taken) never produces duplicate gate names in `javascript`, `python`, `deno`, or `dart` across `types`, `annotations`, and `typing-style`, passes `validate_gate_hygiene`, and is idempotent → `tests/test_typing_gate_migration.py::test_demoting_colliding_strict_gate_never_emits_duplicate_names_across_languages`, `tests/test_typing_gate_migration.py::test_python_strict_annotations_covered_gate_is_retired_without_duplicate_names`.
- [x] Guardrails remain strict: `validate_gate_hygiene` still refuses duplicate `strict-types` names, upgraded JS/TS gates enforce `--allowUnreachableCode false --allowUnusedLabels false`, and real `tsc` 7.0.2 agrees with `upgraded_typescript_command` and `_tsc_boolean_flags` parsing (31/31 agree) → `tests/test_typing_gate_migration.py::test_strict_gate_hygiene_still_refuses_duplicate_names_and_enforces_dead_code_flags`.

## Baseline + execution

Result: Passed
Evidence: 2026-11-30 on `origin/develop` (`4fb525bc7`) in an isolated worktree: `uv sync --locked && uv run --no-sync --with pytest pytest tests/test_setup.py tests/test_banned_api_update.py tests/test_untrusted_input.py tests/test_gate_hygiene.py tests/test_python_dead_code.py -q` → 256 passed in 31.20s.
Execution: Single builder in isolated worktree on branch `fix/795-strict-types-migration`; TDD red proof before production edits, real `tsc` 7.0.2 parity check, targeted pytest suites, local `check --quick` / `check --static` / `check --plan-stage Complete`, and local `challenge` before pushing once and opening PR to `develop`.

## Risks + recovery

Low risk: only typing-gate migration during `setup.py` changes; `gate_hygiene` duplicate-name enforcement and TypeScript strictness checks are unchanged. Revert the commit(s) on `fix/795-strict-types-migration` to undo.

## ux_reference

N/A — no visible UI; installer gate migration (`setup.py`, `.hooks/untrusted_input.py`, `.hooks/gate_hygiene.py`) and pytest regression tests only.

## Verification

Result: Passed
Evidence: 2026-11-30 on `fix/795-strict-types-migration`.
- Escaped-bug red proof (gate that should have caught it: `pytest` test suite — `tests/test_typing_gate_migration.py` upgrading an older JS/TS `hard-eng.gates.json` through `setup.py` + `validate_gate_hygiene`): on pre-fix `origin/develop` (`4fb525bc7`), `uv run --no-sync --with pytest pytest tests/test_typing_gate_migration.py -v` failed 14/15 tests, reproducing the exact duplicate `strict-types` emission (`['performance', ..., 'types', 'strict-types', 'strict-types']`) and duplicate-name collisions across all 7 language/role combinations (`js-types`, `js-typing-style`, `py-types`, `py-annotations`, `deno-types`, `deno-typing-style`, `dart-types`).
- Green regression & targeted suites: `uv run --no-sync --with pytest --with pytest-xdist pytest -n auto --dist=worksteal tests/test_typing_gate_migration.py tests/test_setup.py tests/test_banned_api_update.py tests/test_untrusted_input.py tests/test_gate_hygiene.py tests/test_updates.py tests/test_python_dead_code.py tests/test_hook_setup.py tests/test_capture_freshness.py -q` (417 passed before round-1 challenge fix), and after round-1 challenge fix `tests/test_typing_gate_migration.py` (21 passed) plus `tests/test_gate_hygiene.py`, `tests/test_setup.py`, `tests/test_banned_api_update.py`, `tests/test_untrusted_input.py`, and `tests/test_python_dead_code.py` → 277 passed in 52.24s (0 failed).
- Real-tool parity (`tsc` 7.0.2): 31/31 inputs agree between real `tsc` 7.0.2 (`--showConfig` + live check) and `.hooks/untrusted_input.py` + `.hooks/gate_hygiene.py` (`_nocheck_insert_index`, `upgraded_typescript_command`, `_tsc_boolean_flags`) — 12/12 flag-parsing cases (case-insensitivity, last-flag-wins for `--strict` and `--noCheck`, rejection of `--noCheck=false` and `--noCheck FALSE`), 8/8 upgraded commands accepted with expected `compilerOptions`, 10/10 canonical boolean-flag match cases (lowercase `--allowunusedlabels`, reordered flags, explicit `"true"`, weakened `"true"`, extra `--skipLibCheck`, `-p tsconfig.app.json`, invalid `=` and uppercase `"FALSE"`), and 1/1 live enforcement check confirming exit 1 with both `TS7027` and `TS7028`.
- Static & performance checks: `hot-paths`: `HE-HOT-PATH: 0 findings`; Ruff format, lint, complexity (`C901,PLR0912,PLR0915`), annotations (`ANN,TID251,RUF017,ASYNC210`): all passed; Pyrefly strict (`--min-severity info`): 0 diagnostics; Vulture (`--min-confidence 60`): 0 findings; `jscpd` (`--threshold 0`): 0 clones across 442 files; Semgrep `p/python` on touched files: 0 findings; `check --base origin/develop --plan-stage Complete --quick --without-dependents`: passed; file lengths: `setup.py` 975, `.hooks/untrusted_input.py` 966, `.hooks/gate_hygiene.py` 866, `tests/test_typing_gate_migration.py` 739 (all ≤ 1,000 lines).
E2E: N/A — no browser or native UI journey; CLI installer and gate-loader flows run end-to-end on real Git repositories in pytest.
Real service: N/A — no outside service is called by gate migration.
Retro: (1) Escaped bug #795 (tightening `hard-eng.javascript.json` `types` without an in-place upgrade or collision-safe demotion broke `update-pr`) → `tests/test_typing_gate_migration.py::test_js_update_upgrades_strict_types_in_place_and_passes_gate_hygiene` and `tests/test_typing_gate_migration.py::test_demoting_colliding_strict_gate_never_emits_duplicate_names_across_languages`. (2) `hot-paths` flagged per-iteration `set(counts) | {strict_name}` inside `_add_strict_typing_gate` loop in `.hooks/gate_hygiene.py` → hoisted `reserved = set(counts) | {strict_name}` before the loop and updated in O(1) (`HE-HOT-PATH: 0 findings`). (3) Initial test fixture omitted `PRODUCT.md`/`DESIGN.md` for `load_groups` and parent dir creation before `init` → fixed `_js_repo_with_gates` in `tests/test_typing_gate_migration.py`. (4) `ruff format --check` caught 2 long lines in `tests/test_typing_gate_migration.py` → formatted with `ruff format`. (5) Codex challenge round 1 caught two P2 defects: `_dedupe_demoted_matching_names` ignored colliding pre-existing non-`project-types` `strict-types` gates, and raw command equality demoted case-insensitive (`--allowunusedlabels false`) and `bunx`/`bun x`-wrapped equivalent `tsc`/`tsgo` commands → fixed in `.hooks/gate_hygiene.py` (`_dedupe_matching_names`, `_tsc_boolean_flags`, `_bun_tsc_args`, `_matches_typing_command`), aligned `_tsc_arg_start` in `.hooks/untrusted_input.py` to Bun launchers, and added regression tests (`tests/test_typing_gate_migration.py::test_js_update_heals_already_duplicated_strict_types_from_previous_buggy_release`, `tests/test_typing_gate_migration.py::test_js_equivalent_case_and_bun_launcher_types_gates_are_not_duplicated`). (6) Local `jscpd` caught a 14-line repeated `Group` dict in `tests/test_typing_gate_migration.py` → extracted `_js_group` helper (0 clones).

Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to `develop`.
