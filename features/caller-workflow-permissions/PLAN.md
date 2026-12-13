# Sync caller-workflow permissions with hard-eng.yml (#1297)

Status: Complete

## Outcome + scope

During Hard Eng setup and update, sibling workflows in `.github/workflows/*.yml` and `.github/workflows/*.yaml` that call `uses: ./.github/workflows/hard-eng.yml` with an explicit `permissions:` mapping (on the calling job, or at workflow top level only when a calling job omits `permissions:`) gain any missing read permissions declared by `.github/workflows/hard-eng.yml` (`actions`, `checks`, `pull-requests`, plus `contents` so `permissions: {}` or a mapping lacking `contents: read` also starts cleanly), with zizmor-compliant explanatory comments, while deterministic update verification (`sole_update`, `installed_update_paths`, `check_scaffold_update`, `change_size`, `without_freshness_for_update`, `update_runner.build_update`, and `update_pr.project_setup_edit`) recognizes exact migrated caller workflows as part of the verified update and rejects any tampered edit. Non-goals: editing workflows without an explicit `permissions:` block, editing `read-all` or `write-all` permissions, modifying already-present keys (including `write` or explicit `none`), modifying unrelated jobs or non-Hard-Eng `uses:` targets, or weakening `HE-DEBT-SHRINK-ONLY`.
Journeys: N/A — no user-facing or cross-channel product journey; this fixes Hard Eng CI setup/update migration and hook verification.

## Sources + coverage

Sources: issue #1297 (no comments), read in full
Reviewer: Independent read-only reader checked issue #1297 against this plan; confirmed full coverage and publication privacy, and flagged four clarifications (explain `contents: read` for `permissions: {}`, explain why `update.py` needs no edit while adding `ci_setup.setup_written` and `update_pr` to `Owners`, state job-vs-workflow precedence and keeping explicit `none` untouched) — all four resolved in this revision
Deliverables: None

- Issue #1297, scan `.github/workflows/*.yml` and `.github/workflows/*.yaml` for `uses: ./.github/workflows/hard-eng.yml`: In scope — Sibling `.yml` and `.yaml` caller workflows calling `uses: ./.github/workflows/hard-eng.yml` (unquoted or quoted) sync missing read permissions from `hard-eng.yml` at job level or workflow level
- Issue #1297, preserve formatting and skip `read-all`/`write-all`, absent `permissions:`, duplicates, and unrelated jobs/uses: In scope — Caller permission migration handles `permissions: {}` and flow/block styles, preserves comments/indentation/order, and leaves `read-all`, `write-all`, absent `permissions:`, existing keys, and unrelated jobs untouched
- Issue #1297, deterministic migrated workflows stay valid under workflow linters: In scope — Migrated caller workflows pass real `actionlint` and `zizmor` checks with explanatory comments
- Issue #1297, update verification recognizes deterministic caller-workflow migrations with zero debt penalty: In scope — Verified Hard Eng updates migrating caller workflows pass `sole_update`, `require_shrink`, `installed_update_paths`, `check_scaffold_update`, `update_only`, `size_verdict`, `without_freshness_for_update`, and `project_setup_edit`
- Issue #1297 constraint, zero loophole for arbitrary edits in caller workflows: In scope — Arbitrary edits to a caller workflow on an update branch fail `sole_update`, `check_scaffold_update`, `update_only`, `size_verdict`, and `require_shrink`

## Repository context

Owners: `.hooks/ci_mise_cache.py` (`migrate_permissions`, `ACTIONS_PERMISSION`, `CHECKS_PERMISSION`, new `required_caller_permissions` and `migrate_caller_permissions`), `.hooks/ci_setup.py` (`migrate_project_workflows`, `adapt_ci`, `setup_written`), `.hooks/local_edits.py` (`WORKFLOW_MIGRATION_RE`, `matched_setup_yaml`, `is_ambiguous_setup_yaml`, `setup_may_write`), `.hooks/update.py` (`update_wrote`, `release_installed`, `installed_update_paths`, `check_scaffold_update` — already verify setup-written workflows via `setup_may_write` + `setup_written` once migration is deterministic and idempotent, so no edit is needed in `update.py`), `.hooks/update_runner.py` (`build_update`), `.hooks/update_pr.py` (`project_setup_edit`, `record_waiting`), `.hooks/debt_change.py` (`update_alone`), `.hooks/debt.py` (`sole_update`), `.hooks/change_size.py` (`_big_without_update`, `update_only`, `update_written`), `.hooks/update_gates.py` (`without_freshness_for_update`).
Same cause: Earlier commit `9a8a7a63e` added `actions: read` to `.github/workflows/hard-eng.yml` inside `ci_mise_cache.migrate_permissions` without syncing sibling caller workflows; `799d5cfe6` added `ci_setup.migrate_project_workflows` for tool-directory lines in sibling workflows, and `c6b21445f` added `local_edits.WORKFLOW_MIGRATION_RE = r"hard-eng-tools/"` for pre-filtering modified workflows in `change_size._big_without_update`. All three places (`ci_mise_cache.py`, `ci_setup.py`, and `local_edits.py`) are fixed together here so both migration and verified-update proof cover caller workflows.
Single source: `CALLER_PERMISSION_LINES` in `.hooks/ci_mise_cache.py` reuses `ACTIONS_PERMISSION`, `CHECKS_PERMISSION`, and `ci_jobs.PERMISSIONS` as the single source for Hard Eng permission lines and explanatory comments; `CALLER_WORKFLOW` defines `"./.github/workflows/hard-eng.yml"` in one place; searched `.hooks/` for `migrate_permissions`, `migrate_project_workflows`, `WORKFLOW_MIGRATION_RE`, and `permissions:` with no unmerged duplicate left behind.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — coordinator task authorizes planning, red-first tests, implementation, local verification, and PR body drafting on `fix/caller-workflow-perms-1297` while holding locally without pushing or opening a PR.

## Acceptance + steps

- [x] Sibling `.yml` and `.yaml` caller workflows calling `uses: ./.github/workflows/hard-eng.yml` (unquoted or quoted) sync missing read permissions from `hard-eng.yml` at job level or workflow level → `tests/test_caller_workflow_permissions.py::test_syncs_missing_permissions_in_workflow_and_job_level_callers`
- [x] Caller permission migration handles `permissions: {}` and flow/block styles, preserves comments/indentation/order, and leaves `read-all`, `write-all`, absent `permissions:`, existing keys, and unrelated jobs untouched → `tests/test_caller_workflow_permissions.py::test_handles_empty_and_inline_flow_permissions_and_skips_protected_cases`
- [x] Migrated caller workflows pass real `actionlint` and `zizmor` checks with explanatory comments → `tests/test_caller_workflow_permissions.py::test_migrated_caller_workflows_pass_real_actionlint_and_zizmor`
- [x] Verified Hard Eng updates migrating caller workflows pass `sole_update`, `require_shrink`, `installed_update_paths`, `check_scaffold_update`, `update_only`, `size_verdict`, `without_freshness_for_update`, and `project_setup_edit` → `tests/test_caller_workflow_permissions.py::test_update_syncs_caller_workflow_and_passes_sole_update_freshness_and_size_checks`
- [x] Arbitrary edits to a caller workflow on an update branch fail `sole_update`, `check_scaffold_update`, `update_only`, `size_verdict`, and `require_shrink` → `tests/test_caller_workflow_permissions.py::test_tampered_caller_workflow_on_update_branch_is_rejected`
- [x] Regression: updating `hard-eng.yml` with `actions: read` leaves sibling caller workflows missing `actions: read` and deadlocks updates on debt-holding repos; `tests/test_caller_workflow_permissions.py::test_syncs_missing_permissions_in_workflow_and_job_level_callers` and `tests/test_caller_workflow_permissions.py::test_update_syncs_caller_workflow_and_passes_sole_update_freshness_and_size_checks` fail before the fix in `.hooks/ci_mise_cache.py`, `.hooks/ci_setup.py`, and `.hooks/local_edits.py` and pass after it

## Baseline + execution

Result: Passed
Evidence: Base `origin/develop` `687ee7d567dd41972c0ee36d43dad72e625d63dd` has passing `Hard Eng` and `Canary` GitHub Actions push runs (`gh run list --repo sgaabdu4/hard-eng --commit 687ee7d567dd41972c0ee36d43dad72e625d63dd`). Local baseline focused suites (`test_base_gate_cache.py`, `test_ci_head.py`, `test_tool_environment.py`, `test_debt_change.py`, `test_update_hooks_folder.py`, `test_updates.py`, `test_ci_setup.py`) passed all 208 tests (`env -u GIT_EDITOR uv run pytest -n auto --dist=worksteal -q`). Red regression tests (`375f7af60`) failed 5/5 cases before the fix.
Execution: Single builder; commit order is (1) Ready plan after independent plan reader check and `check --plan-stage Ready`, (2) red-first regression tests in `tests/test_caller_workflow_permissions.py` verified failing, (3) minimal root-cause fix across `.hooks/ci_mise_cache.py`, `.hooks/ci_setup.py`, and `.hooks/local_edits.py` (every file <= 1,000 lines), (4) local Complete check, `hook_work.py`, and closing `challenge --local` until clean, (5) Complete plan and validated PR body held locally.

## Risks + recovery

- Emitting bare `actions: read` without explanatory comments fails `zizmor --persona=auditor` (`undocumented-permissions`) in consuming repos. Recovery: reuse Hard Eng's explanatory comments from `ci_mise_cache.py` and `ci_jobs.py` and verify output with real `actionlint` and `zizmor`.
- Widening `WORKFLOW_MIGRATION_RE` in `.hooks/local_edits.py` could risk letting non-update workflow edits bypass `size_verdict` or `sole_update`. Recovery: `WORKFLOW_MIGRATION_RE` only allows a modified workflow calling `./.github/workflows/hard-eng.yml` on the base commit to reach `update_written`, where `ci_setup.setup_written` enforces exact byte-for-byte equality with the verified release's `setup.py --plan` output; revert the fix commit if needed.
- Adding top-level imports or regex compiles in hook modules could regress Stop or pre-push work. Recovery: keep `import yaml` lazy inside `ci_mise_cache.py` functions, fast-exit when `./.github/workflows/hard-eng.yml` is absent, and verify `counts head <= base: yes` with `hook_work.py`.

## ux_reference

N/A — no visible UI change; Hard Eng CI setup/update migration and hook verification only.

## Verification

Result: Passed
Evidence: Focused pytest suites (`test_caller_workflow_permissions.py`, `test_base_gate_cache.py`, `test_ci_head.py`, `test_ci_setup.py`, `test_tool_environment.py`, `test_updates.py`, `test_update_hooks_folder.py`, `test_debt_change.py`, `test_pre_push_challenge_and_speed.py`, `test_scaffold_replay.py`) passed all 297 tests (`0 failed`). Real-tool comparison against `actionlint -no-color`, `zizmor --offline --strict-collection --persona=auditor`, and `zizmor --offline --strict-collection --persona=pedantic` agreed on 10/10 migrated caller workflow shapes. Line counts stay <= 1,000 (`.hooks/ci_mise_cache.py` 583, `.hooks/ci_setup.py` 991, `.hooks/local_edits.py` 464, `tests/test_caller_workflow_permissions.py` 552). `hot-paths` reported 0 findings, and `hook_work.py --base origin/develop` on an installed project reported `counts head <= base: yes` across all measured entries (`pre-push`, `session`, `guard`; zero added imports, file opens, process starts, or regex compiles). Local `check --base origin/develop --plan-stage Complete` and closing `challenge --local` run on this Complete plan; full sharded pytest, performance, and security gates run in CI on the PR.
E2E: N/A — Hard Eng CLI/setup/hook workflow logic with no user-facing product journey; verified via real git update repositories, real `actionlint` and `zizmor`, `check`, and `hook_work.py`.
Real service: N/A — no outside service called.
AI calls: N/A — no AI call added or changed.
Retro: (1) Escaped bug on develop: `ci_mise_cache.migrate_permissions` added `actions: read` only to `hard-eng.yml`, leaving sibling caller workflows failing with `startup_failure` and deadlocking updates on debt-holding repos → `tests/test_caller_workflow_permissions.py::test_syncs_missing_permissions_in_workflow_and_job_level_callers`, `tests/test_caller_workflow_permissions.py::test_update_syncs_caller_workflow_and_passes_sole_update_freshness_and_size_checks`. (2) Real-tool verification with `zizmor --persona=auditor` and `--persona=pedantic` caught `undocumented-permissions` on bare permission lines → reused Hard Eng's single-source explanatory constants via `CALLER_PERMISSION_LINES` and locked in `tests/test_caller_workflow_permissions.py::test_migrated_caller_workflows_pass_real_actionlint_and_zizmor`. (3) Self-review and initial green run caught a flow-style `jobs:` indentation calculation in `_caller_targets` and a test fixture reusing `CHECKS_LINE` verbatim → fixed in `.hooks/ci_mise_cache.py` and `tests/test_caller_workflow_permissions.py`.

Delivery target: Merge
Delivery: Pending — required remote proof.
