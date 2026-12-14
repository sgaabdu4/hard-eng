# Fix existing-debt HE-ENV-CONFIG update deadlock (#1296)

Status: Ready

## Outcome + scope

Extend `#1291`'s fail-closed companion-environment allowance on verified Hard Eng update branches to repositories that already hold `hard-eng.debt.json` on their base branch (`before is not None`), while preserving pre-existing recordable `HE-ENV-CONFIG` debt on untouched base files: keep existing debt schedules uncounted (`added_schedule`) when the branch carries only a verified Hard Eng update plus clean non-schema `environments/<name>.json` fixes and their required `PLAN.md`, with zero `environments/` or unrecordable `HE-ENV-CONFIG` findings, zero fabricated `HE-ENV-CONFIG` debt, zero unchanged-gate growth, and no waiting mark; keep `judged_update` active so CI judges the update record cleanly; refresh stale `environments/` or unrecordable `HE-ENV-CONFIG` debt once per `update-pr` retry without looping on untouched base debt; clarify existing-debt `update_pr.fix_steps`; and lock in a regression test confirming `update_gates.without_freshness_for_update` still skips `freshness` when no manifest or lockfile changes. Non-goals: weakening `debt_rules.never_recorded()` for secrets or missing deploy Sentry DSNs, allowing unvalidated `environments/*.schema.json` or non-environment code/config edits beside an update without counting the PR, adding new modules, exceeding 1,000 lines in any file, or pushing, opening, or merging a PR.
Journeys: N/A — Hard Eng CLI debt judging, update-pr refresh, and freshness-skip plumbing; no user-facing screens.

## Sources + coverage

Sources: GitHub issue #1296 (0 comments), read in full
Reviewer: N/A — single short GitHub issue (#1296, 0 comments) read in full alongside the task instructions.
Deliverables: None

- #1296 existing-debt companion `environments/<name>.json` allowance and zero-loophole guardrails: In scope — existing-debt update branches carrying only a verified Hard Eng update plus clean non-schema `environments/<name>.json` fixes and their required `PLAN.md` keep existing schedules uncounted across `debt.recorded_schedules`, `debt.update_problems`, `debt.judged_update`, and `debt_update.judge_update` (while allowing pre-existing recordable `HE-ENV-CONFIG` debt on untouched base files), skip disk env scans on `check --quick`, keep `debt_rules.never_recorded()` strict, and refuse dirty `environments/` or unrecordable `HE-ENV-CONFIG` findings, fabricated `HE-ENV-CONFIG` debt, waiting marks, unchanged-gate growth, forged schedules, schema files, plan-only edits, and non-environment edits
- #1296 `stale_env_record` refresh without looping on untouched base debt: In scope — `debt_update.stale_env_record` triggers `update_pr.record_waiting` once on existing-debt update branches when `hard-eng.debt.json` still holds stale `environments/` or unrecordable `HE-ENV-CONFIG` lines alongside committed `environments/<name>.json` fixes, and does not re-trigger when only untouched-base `HE-ENV-CONFIG` debt remains
- #1296 existing-debt `update_pr.fix_steps` guidance: In scope — `update_pr.fix_steps` on an existing-debt base explains that clean `environments/*.json` fixes for `HE-ENV-CONFIG` and their plan may be committed on `hard-eng/update` without counting existing `hard-eng.debt.json` schedules while other checks belong on the base branch first, and taking that step clears the deadlock
- #1296 `without_freshness_for_update` regression proof: In scope — `update_gates.without_freshness_for_update` skips `freshness` on `hard-eng/update` carrying only a verified Hard Eng update plus companion `environments/*.json` and `PLAN.md` (both from base and on follow-up pushes) while keeping `freshness` when a manifest or lockfile changes

## Repository context

Owners: `.hooks/debt.py` (`recorded_schedules`, `update_problems`, `sole_update`, `judged_update`), `.hooks/debt_change.py` (`record_problems`, `first_record_kind`, `_clean_env_fix`, `first_record_update`, `beside_other_work`, `new_file_problems`, `unchanged_growth`), `.hooks/debt_update.py` (`env_file_finding`, `clean_env_fix`, `uncounted_env_update`, `update_record_problems`, `judge_update`, `stale_env_record`), `.hooks/update_pr.py` (`fix_steps`, `record_waiting`, `push_lease`), `.hooks/update_gates.py` (`without_freshness_for_update`).
Same cause: Earlier fix `#1291` (`features/update-pr-flutter-predebt/PLAN.md`) helped pre-debt (`before is None`) update branches by introducing `first_record_kind`, `_clean_env_fix`, `first_record_update`, and `stale_env_record`, but left existing-debt (`before is not None`) update branches deadlocked in `debt.recorded_schedules`, `debt.update_problems`, `debt_change.first_record_update`, `debt_update.stale_env_record`, and `update_pr.fix_steps`, and rejected untouched-base recordable `HE-ENV-CONFIG` findings in `_clean_env_fix` and `stale_env_record`. Searched `.hooks/` for `first_record_kind`, `first_record_update`, `_clean_env_fix`, `sole_update`, `judged_update`, `stale_env_record`, `update_problems`, `recorded_schedules`, `judge_update`, `fix_steps`, and `without_freshness_for_update`: found all four existing-debt debt/update seams plus waiting-mark handling in `debt_change.record_problems` and `debt_update.judge_update`, and confirmed `update_gates.without_freshness_for_update` already skips `freshness` for companion `environments/*.json` + `PLAN.md` edits without manifest or lockfile changes.
Single source: Companion-environment classification stays in `.hooks/debt_change.py` (`first_record_kind`, reusing `#1291`'s merged non-schema `env_json_files` + `is_plan_path` allowlist) for both pre-debt and existing-debt update branches; the `HE-ENV-CONFIG` cleanliness predicate (`env_file_finding`, `clean_env_fix`) and existing-debt update judging helpers (`uncounted_env_update`, `update_record_problems`, `stale_env_record`, `judge_update`) live in `.hooks/debt_update.py` with lazy imports on update paths only; searched `.hooks/` for duplicate `HE-ENV-CONFIG` filters and merged `_clean_env_fix` and `stale_env_record` onto `env_file_finding`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — coordinator implementation task messages of 14 Dec 2026 for GitHub issue #1296 ("Fix GitHub issue #1296 cleanly off origin/develop ... STRICT HOLD LOCALLY: Do NOT push, open a PR, merge, or watch.").

Decision: Reuse `#1291`'s merged fail-closed non-schema allowlist in `first_record_kind` (`env_json_files` + `is_plan_path`, keeping unvalidated `environments/*.schema.json` in `"other"`, consistent with `tests/test_debt_change.py` and `.agents/skills/he/references/env-config.md`) for both pre-debt and existing-debt update branches so there is one single source of truth and zero schema smuggling loophole.
Decision: Define `env_file_finding(hit)` as `hit.startswith(("environments/", "environments:")) or never_recorded("HE-ENV-CONFIG", hit)` so `clean_env_fix` and `stale_env_record` refuse every `environments/` layout, value, parity, collision, symlink, Sentry, deploy-DSN, and secret finding (and refuse any fabricated `HE-ENV-CONFIG` debt not matching live disk findings) while allowing pre-existing recordable `HE-ENV-CONFIG` debt on untouched base files (`.gitignore`, source env reads, local-stack files).
Decision: Place `env_file_finding`, `clean_env_fix`, `uncounted_env_update`, and `update_record_problems` in `.hooks/debt_update.py` (877 lines) and lazy-import them only on `updating` paths so `.hooks/debt.py`, `.hooks/debt_change.py`, `.hooks/debt_update.py`, and `.hooks/update_pr.py` all stay `<= 1,000` lines with zero extra work on non-update hooks.

## Acceptance + steps

- [ ] Regression: existing-debt update branches carrying only a verified Hard Eng update plus clean non-schema `environments/<name>.json` fixes and their required `PLAN.md` keep existing schedules uncounted across `debt.recorded_schedules`, `debt.update_problems`, `debt.judged_update`, and `debt_update.judge_update` (while allowing pre-existing recordable `HE-ENV-CONFIG` debt on untouched base files), skip disk env scans on `check --quick`, keep `debt_rules.never_recorded()` strict, and refuse dirty `environments/` or unrecordable `HE-ENV-CONFIG` findings, fabricated `HE-ENV-CONFIG` debt, waiting marks, unchanged-gate growth, forged schedules, schema files, plan-only edits, and non-environment edits (#1296) → `.hooks/debt.py` + `.hooks/debt_change.py` + `.hooks/debt_update.py` → `tests/test_debt_change.py::test_existing_debt_update_allows_only_clean_env_json_fixes`
- [ ] Regression: `debt_update.stale_env_record` triggers `update_pr.record_waiting` once on existing-debt update branches when `hard-eng.debt.json` still holds stale `environments/` or unrecordable `HE-ENV-CONFIG` lines alongside committed `environments/<name>.json` fixes, and does not re-trigger when only untouched-base `HE-ENV-CONFIG` debt remains (#1296) → `.hooks/debt_update.py` + `.hooks/update_pr.py` → `tests/test_debt_change.py::test_existing_debt_update_pr_retry_refreshes_stale_env_debt_once`
- [ ] Regression: `update_pr.fix_steps` on an existing-debt base explains that clean `environments/*.json` fixes for `HE-ENV-CONFIG` and their plan may be committed on `hard-eng/update` without counting existing `hard-eng.debt.json` schedules while other checks belong on the base branch first, and taking that step clears the deadlock (#1296) → `.hooks/update_pr.py` + `.hooks/debt.py` + `.hooks/debt_change.py` + `.hooks/debt_update.py` → `tests/test_update_pr_refusal.py::test_fix_steps_with_existing_debt_guides_env_json_and_step_passes`
- [ ] `update_gates.without_freshness_for_update` skips `freshness` on `hard-eng/update` carrying only a verified Hard Eng update plus companion `environments/*.json` and `PLAN.md` (both from base and on follow-up pushes) while keeping `freshness` when a manifest or lockfile changes (#1296) → `tests/test_update_freshness.py::test_update_branch_with_companion_env_files_still_skips_freshness`
- [ ] Logic: all touched files stay `<= 1,000` lines, privacy audit is clean, `hook_work.py` stays `<= base` on `pre-push`, `session`, and `guard`, `check --base origin/develop --plan-stage Complete` and `check --gate ./security --base origin/develop` pass, `challenge --local --base origin/develop` ends clean, and `pr-body-1296.md` passes `pr-text` while holding locally (#1296) → N/A — verified by `wc -l`, privacy audit, `hook_work.py`, `check`, `challenge --local`, and `pr-text` recorded in Verification

## Baseline + execution

Result: Passed
Evidence: `env -u GIT_EDITOR uv run pytest -n 4 tests/test_debt_change.py tests/test_debt_update.py tests/test_join_debt.py tests/test_join_debt_edges.py tests/test_update_pr_refusal.py tests/test_update_push_skip.py tests/test_updates.py -q` passed (`188 passed in 485.06s`) on `origin/develop` (`e8db1376cf11`).
Execution: Single builder (this thread). Commit 1: Ready plan (`features/existing-debt-env-config/PLAN.md`). Commit 2: red-first regression tests verified failing on `origin/develop`. Commit 3: production fix across `.hooks/debt.py`, `.hooks/debt_change.py`, `.hooks/debt_update.py`, and `.hooks/update_pr.py`, verified green with `pytest -n 4`, `check --base origin/develop --plan-stage Complete`, `check --gate ./security --base origin/develop`, `hook_work.py`, `challenge --local --base origin/develop`, and `pr-text` validation while holding locally.

## Risks + recovery

- Risk: Allowing companion `environments/<name>.json` + `PLAN.md` edits on existing-debt update branches could let a PR smuggle feature edits, waiting marks, fabricated `HE-ENV-CONFIG` debt, forged schedules, or unchanged-gate growth without paying the 10% debt schedule. Recovery: reuse fail-closed `first_record_kind` (non-schema `environments/<name>.json` + `PLAN.md` + `update_alone(rest)`), route `updating and current.pending` through `update_problems`, refuse waiting marks and dirty `environments/` or unrecordable `HE-ENV-CONFIG` findings in both `update_record_problems` and `judge_update`, reject fabricated `HE-ENV-CONFIG` debt against live disk findings (`recorded - actual`), keep `unchanged_growth` strict, and keep `judged_update` active.
- Risk: Triggering `stale_env_record` on any `"HE-ENV-CONFIG"` key in `hard-eng.debt.json` loops forever on repos with pre-existing untouched-base `HE-ENV-CONFIG` findings (`.gitignore`, source env reads, local-stack files). Recovery: restrict `stale_env_record` to `env_file_finding(hit)` entries only, verified by a two-pass retry test.
- Risk: `.hooks/debt.py` (997), `.hooks/debt_change.py` (997), and `.hooks/update_pr.py` (999) sit close to the 1,000-line cap, and importing `.hooks/debt_update.py` on non-update hooks would regress `hook_work.py`. Recovery: place shared update helpers in `.hooks/debt_update.py` (877 lines) behind lazy imports on `updating` paths only, and verify `wc -l` and `hook_work.py`.
- Undo: Revert this PR's commits; no stored schema or state migration.

## ux_reference

N/A — no screen or visible UI changes; Hard Eng CLI debt judging, update-pr refresh, and freshness-skip plumbing only.

## Verification

Result: Pending
Evidence: Pending — baseline passed (188 passed in 485.06s); red-first tests, implementation, full gates, `hook_work.py`, `challenge --local`, and `pr-text` pending.
E2E: N/A — Hard Eng CLI debt, update-pr, and freshness-skip behavior verified on real temporary Git repositories via pytest.
Real service: N/A — no external network service is called.
AI calls: N/A — no AI call is added or changed.
Retro: Pending — to be completed at task end before setting Status: Complete.

Delivery target: Merge
Delivery: Pending — required remote proof.
