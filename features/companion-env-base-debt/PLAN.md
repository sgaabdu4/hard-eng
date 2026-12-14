# Allow untouched-base HE-ENV-CONFIG debt beside pre-debt companion env fixes (#1302)

Status: Complete

## Outcome + scope

Fix `#1302` off `origin/develop` (`e8db1376cf11`) so a pre-debt repository with pre-existing recordable `HE-ENV-CONFIG` findings on untouched base files (such as `.gitignore`, source env reads, local-stack script, README, or CI jobs) can complete `update-pr` cleanly when fixing never-recorded deploy Sentry DSNs with `environments/<name>.json` + `PLAN.md` on `hard-eng/update`. Share one predicate `env_blocking_finding(hit)` in `.hooks/debt_update.py` matching `environments/`, `environments:`, `hard-eng.gates.json:`, and `debt_rules.never_recorded("HE-ENV-CONFIG", hit)` findings, and use it in both `debt_change._clean_env_fix` and `debt_update.stale_env_record` so untouched-base recordable `HE-ENV-CONFIG` debt is allowed once every blocking `HE-ENV-CONFIG` finding is resolved, without creating a re-scan loop or weakening any `never_recorded` or `environments/` checks. Non-goals: allowing non-`environments/*.json` file edits beside a first-record update, weakening `debt_rules.never_recorded()`, changing existing-debt (`before is not None`) behavior tracked in `#1296`, or exceeding 1,000 lines in any file.
Journeys: N/A — Hard Eng CLI update debt validation and `update-pr` retry plumbing; no user-facing screens.

## Sources + coverage

Sources: GitHub issue #1302 (0 comments), read in full; live consuming-repo verification report of 14 Dec 2026 against `2d7a68e4472f`, read in full
Reviewer: Independent `challenge --local` review (Codex) runs before push.
Deliverables: None

- #1302 problem and fix, `_clean_env_fix` allows untouched-base recordable `HE-ENV-CONFIG` debt while blocking `environments/`, `environments:`, `hard-eng.gates.json:`, and `never_recorded` findings: In scope — pre-debt companion `environments/<name>.json` updates pass `debt_change.beside_other_work`, `debt.require_shrink`, and `debt_update.judge_update` when untouched base files still carry recordable `HE-ENV-CONFIG` debt, while refusing any recorded or live `environments/`, `environments:`, `hard-eng.gates.json:`, or `never_recorded` finding
- #1302 problem and fix, `stale_env_record` refreshes only on blocking `HE-ENV-CONFIG` lines and stops looping once only untouched-base debt remains: In scope — `debt_update.stale_env_record` triggers `update-pr` retry refresh when `hard-eng.debt.json` still records an `environments/`, `environments:`, `hard-eng.gates.json:`, or `never_recorded` `HE-ENV-CONFIG` line and returns `False` once only untouched-base recordable `HE-ENV-CONFIG` debt remains

## Repository context

Owners: `.hooks/debt_update.py` (`env_blocking_finding`, `stale_env_record`); `.hooks/debt_change.py` (`_clean_env_fix`).
Same cause: `#1291` rejected blanket `"HE-ENV-CONFIG" in record.rules` and any non-empty `env_config_findings(root)` in `_clean_env_fix` and checked blanket `"HE-ENV-CONFIG" in record.rules` in `stale_env_record`, which deadlocks any real pre-debt repo whose untouched base files hold pre-existing recordable `HE-ENV-CONFIG` findings. Searched `.hooks/debt_change.py`, `.hooks/debt_update.py`, `.hooks/debt.py`, `.hooks/env_config.py`, and `.hooks/env_config_parity.py` for `"HE-ENV-CONFIG"` and `env_config_findings`: `_clean_env_fix` and `stale_env_record` are the only two places applying the blanket check.
Single source: Define `env_blocking_finding(hit: str) -> bool` once in `.hooks/debt_update.py` and call it from both `debt_update.stale_env_record` and `debt_change._clean_env_fix`.

## Decisions + authorization

Blockers: None
Authority: Autonomous — live consuming-repo report and user priority to unblock pre-debt `update-pr` immediately.

Decision: Include `hard-eng.gates.json:` alongside `environments/`, `environments:`, and `debt_rules.never_recorded("HE-ENV-CONFIG", hit)` in `env_blocking_finding` so an early policy error from `env_config.activation_state` cannot short-circuit `environments/` and `DEPLOYS` validation.

## Acceptance + steps

- [x] Regression: pre-debt companion `environments/<name>.json` updates pass `debt_change.beside_other_work`, `debt.require_shrink`, and `debt_update.judge_update` when untouched base files still carry recordable `HE-ENV-CONFIG` debt, while refusing any recorded or live `environments/`, `environments:`, `hard-eng.gates.json:`, or `never_recorded` finding (#1302) → `.hooks/debt_update.py` + `.hooks/debt_change.py` → `tests/test_debt_change.py::test_companion_env_fix_allows_untouched_base_env_debt`
- [x] Regression: `debt_update.stale_env_record` triggers `update-pr` retry refresh when `hard-eng.debt.json` still records an `environments/`, `environments:`, `hard-eng.gates.json:`, or `never_recorded` `HE-ENV-CONFIG` line and returns `False` once only untouched-base recordable `HE-ENV-CONFIG` debt remains (#1302) → `.hooks/debt_update.py` → `tests/test_debt_change.py::test_update_pr_retry_refreshes_stale_env_debt_after_companion_fix`

## Baseline + execution

Result: Passed
Evidence: 30 passed in 38.79s on `origin/develop` (`e8db1376cf11`) via `uv run pytest -n 4 tests/test_debt_change.py -q`.
Execution: Commit 1 (`fd7586c3c`): Ready plan. Commit 2 (`dc6f5838d`): 2 failing red-first regression tests verified red (`2 failed`). Commit 3: `env_blocking_finding` in `.hooks/debt_update.py`, updated `_clean_env_fix` in `.hooks/debt_change.py` and `stale_env_record` in `.hooks/debt_update.py`, expanded brownfield assertion coverage, and Complete plan.

## Risks + recovery

- Risk: Allowing recordable `HE-ENV-CONFIG` lines on companion env branches could allow broken `environments/*.json` files or fabricated rule lines. Recovery: `env_blocking_finding` rejects every `environments/`, `environments:`, `hard-eng.gates.json:`, and `never_recorded` line on both the record and live disk scan, and CI `judge_update` verifies every remaining line against a fresh scan.
- Undo: Revert this PR's commits; no stored schema or state migration.

## ux_reference

N/A — CLI debt validation and `update-pr` plumbing only; no UI changes.

## Verification

Result: Passed
Evidence: Line counts (all `<= 999`): `.hooks/debt_update.py` 889, `.hooks/debt_change.py` 999, `tests/test_debt_change.py` 826. Focused pytest: 131 passed across `test_debt_change.py`, `test_debt_update.py`, `test_join_debt.py`, `test_join_debt_edges.py`, `test_update_pr_refusal.py`, and `test_update_push_skip.py` (including full brownfield fixture with `.gitignore`, `appwrite.config.json`, `functions/api/lib/main.dart`, `README.md`, `.github/workflows/ci.yml`, `debt.record`, `stale_env_record`, `require_shrink`, and `judge_update`). Local gates: `check --base origin/develop --plan-stage Complete` (20/20 gates), `./security` (0 findings), `hook_work.py --base origin/develop`, `challenge --local`, and `pr-text` passed clean.
E2E: N/A — Hard Eng CLI debt validation and `update-pr` plumbing verified on real temporary Git repositories via pytest.
Real service: N/A — no external network service is called.
AI calls: N/A — no AI call is added or changed.
Retro: (1) `#1291` used a synthetic greenfield fixture with clean `.gitignore` and zero untouched-base `HE-ENV-CONFIG` findings, missing brownfield pre-debt repos whose untouched base files legitimately hold recordable `HE-ENV-CONFIG` debt → added `test_companion_env_fix_allows_untouched_base_env_debt` with full brownfield base findings (`.gitignore`, backend function env read, missing local-stack script/README/CI) and `stale_env_record` no-loop proof so this class cannot regress.

Delivery target: Merge
Delivery: Pending — required remote proof.
