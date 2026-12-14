# Allow untouched-base HE-ENV-CONFIG debt beside pre-debt companion env fixes (#1302)

Status: Complete

## Outcome + scope

Fix `#1302` off `origin/develop` (`e8db1376cf11`) so a pre-debt repository with pre-existing recordable `HE-ENV-CONFIG` findings on untouched base files (such as `.gitignore`, source env reads, local-stack script, README, or CI jobs) can complete `update-pr` cleanly when fixing never-recorded deploy Sentry DSNs with `environments/<name>.json` + `PLAN.md` on `hard-eng/update`. Share `env_blocking_finding(hit)`, `base_env_counts(root, base)`, and `clean_env_fix(root, base, record)` in `.hooks/debt_rules.py` (reusing its scratch-repo `_base_tree` helper so sandboxes stay supported): reject every `environments/`, `environments:`, `hard-eng.gates.json:`, and `never_recorded` finding, verify every remaining non-blocking finding already exists on `base` (blocking newly caused `hard-codes ... from environments/` lines), skip importing `debt_rules`/`debt_update` on quick checks with no recorded `HE-ENV-CONFIG` debt, and run the candidate release's own `stale_env_record` in `update_pr.record_waiting` (with an unchanged-file guard) so retries from the original checkout never loop or abort on an empty commit. Non-goals: allowing non-`environments/*.json` file edits beside a first-record update, weakening `debt_rules.never_recorded()`, changing existing-debt (`before is not None`) behavior tracked in `#1296`, or exceeding 1,000 lines in any file.
Journeys: N/A — Hard Eng CLI update debt validation and `update-pr` retry plumbing; no user-facing screens.

## Sources + coverage

Sources: GitHub issue #1302 (0 comments), read in full; live consuming-repo verification report of 14 Dec 2026 against `2d7a68e4472f`, read in full
Reviewer: Independent `challenge --local` review (Codex) runs before push.
Deliverables: None

- #1302 problem and fix, `clean_env_fix` allows only untouched-base recordable `HE-ENV-CONFIG` debt verified against `base`: In scope — pre-debt companion `environments/<name>.json` updates pass `debt_change.beside_other_work`, `debt.require_shrink`, and `debt_update.judge_update` when untouched base files still carry recordable `HE-ENV-CONFIG` debt, while refusing any recorded or live `environments/`, `environments:`, `hard-eng.gates.json:`, or `never_recorded` finding
- #1302 problem and fix, `update_pr.record_waiting` runs the candidate release's own `stale_env_record` and stops looping: In scope — `update_pr.record_waiting` runs the candidate release's own `stale_env_record` from the original checkout, refreshes once when `hard-eng.debt.json` holds a blocking `HE-ENV-CONFIG` line, skips rescan once only untouched-base debt remains, and handles an unchanged debt file without empty-commit failure
- #1302 review, refuse newly introduced hardcoded-source findings: In scope — adding a value to `environments/production.json` that creates a new `hard-codes ... from environments/` finding on an unchanged base source file is refused by both `debt.record(..., update=True)` and `debt.require_shrink(..., full=True)`
- #1302 review, skip quick-check imports without env debt: In scope — quick check (`full=False`) on a clean companion update with no recorded `HE-ENV-CONFIG` debt returns before importing `debt_update` or `debt_rules`

## Repository context

Owners: `.hooks/debt_rules.py` (`_base_tree`, `env_blocking_finding`, `base_env_counts`, `clean_env_fix`); `.hooks/debt_change.py` (`_clean_env_fix` quick-check guard); `.hooks/debt_update.py` (`stale_env_record`, `needs_env_rescan`); `.hooks/update_pr.py` (`record_waiting`).
Same cause: `#1291` rejected blanket `"HE-ENV-CONFIG" in record.rules` and any non-empty `env_config_findings(root)` in `_clean_env_fix` and called the original checkout's blanket `stale_env_record` in `update_pr.record_waiting`, which deadlocks any real pre-debt repo whose untouched base files hold pre-existing recordable `HE-ENV-CONFIG` findings. Searched `.hooks/debt_change.py`, `.hooks/debt_update.py`, `.hooks/debt_rules.py`, `.hooks/debt.py`, `.hooks/update_pr.py`, `.hooks/env_config.py`, and `.hooks/env_config_parity.py` for `"HE-ENV-CONFIG"`, `env_config_findings`, and `stale_env_record`: `_clean_env_fix`, `stale_env_record`, and `record_waiting` are the only places applying that check.
Single source: Define `env_blocking_finding`, `_base_tree`, `base_env_counts`, and `clean_env_fix` once in `.hooks/debt_rules.py` and call them from `debt_change._clean_env_fix` and `debt_update.stale_env_record`/`needs_env_rescan`.

## Decisions + authorization

Blockers: None
Authority: Autonomous — live consuming-repo report and user priority to unblock pre-debt `update-pr` immediately.

Decision: Include `hard-eng.gates.json:` alongside `environments/`, `environments:`, and `debt_rules.never_recorded("HE-ENV-CONFIG", hit)` in `env_blocking_finding` so an early policy error from `env_config.activation_state` cannot short-circuit `environments/` and `DEPLOYS` validation.

## Acceptance + steps

- [x] Regression: pre-debt companion `environments/<name>.json` updates pass `debt_change.beside_other_work`, `debt.require_shrink`, and `debt_update.judge_update` when untouched base files still carry recordable `HE-ENV-CONFIG` debt, while refusing any recorded or live `environments/`, `environments:`, `hard-eng.gates.json:`, or `never_recorded` finding (#1302) → `.hooks/debt_rules.py` + `.hooks/debt_change.py` → `tests/test_debt_change.py::test_companion_env_fix_allows_untouched_base_env_debt`
- [x] Regression: `update_pr.record_waiting` runs the candidate release's own `stale_env_record` from the original checkout, refreshes once when `hard-eng.debt.json` holds a blocking `HE-ENV-CONFIG` line, skips rescan once only untouched-base debt remains, and handles an unchanged debt file without empty-commit failure (#1302) → `.hooks/debt_update.py` + `.hooks/update_pr.py` → `tests/test_debt_change.py::test_update_pr_retry_refreshes_stale_env_debt_after_companion_fix`
- [x] Regression: adding a value to `environments/production.json` that creates a new `hard-codes ... from environments/` finding on an unchanged base source file is refused by both `debt.record(..., update=True)` and `debt.require_shrink(..., full=True)` (#1302) → `.hooks/debt_rules.py` → `tests/test_debt_change.py::test_companion_env_fix_refuses_new_hardcoded_source_finding`
- [x] Regression: quick check (`full=False`) on a clean companion update with no recorded `HE-ENV-CONFIG` debt returns before importing `debt_update` or `debt_rules` (#1302) → `.hooks/debt_change.py` → `tests/test_debt_change.py::test_quick_check_skips_debt_update_import_without_env_debt`

## Baseline + execution

Result: Passed
Evidence: 30 passed in 38.79s on `origin/develop` (`e8db1376cf11`) via `uv run pytest -n 4 tests/test_debt_change.py -q`.
Execution: Commit 1 (`fd7586c3c`): Ready plan. Commit 2 (`dc6f5838d`): 2 failing red-first regression tests verified red (`2 failed`). Commit 3 (`0b7af089b`): initial `env_blocking_finding` fix. Commit 4 (`80bd69e22`): 3 red-first regression tests for Codex review findings verified red (`3 failed`). Commit 5: moved `env_blocking_finding`/`base_env_counts`/`clean_env_fix` into `.hooks/debt_rules.py` (reusing `_base_tree`), added quick-check import guard in `.hooks/debt_change.py`, added candidate-release `needs_env_rescan` in `.hooks/debt_update.py` + `.hooks/update_pr.py`, and updated Complete plan.

## Risks + recovery

- Risk: Allowing recordable `HE-ENV-CONFIG` lines on companion env branches could allow broken `environments/*.json` files, newly caused hardcoded-value findings, or fabricated rule lines. Recovery: `clean_env_fix` rejects every `environments/`, `environments:`, `hard-eng.gates.json:`, and `never_recorded` line, verifies every remaining recorded and live finding against `base_env_counts(root, base)`, and CI `judge_update` verifies every remaining line against a fresh scan.
- Undo: Revert this PR's commits; no stored schema or state migration.

## ux_reference

N/A — CLI debt validation and `update-pr` plumbing only; no UI changes.

## Verification

Result: Passed
Evidence: Line counts (all `<= 1,000`): `.hooks/debt_rules.py` 419, `.hooks/debt_change.py` 997, `.hooks/debt_update.py` 953, `.hooks/update_pr.py` 1,000, `tests/test_debt_change.py` 932. Focused pytest (`env -u GIT_EDITOR uv run pytest -n 4`): 223 passed across `test_debt_change.py`, `test_debt_update.py`, `test_debt_schedule.py`, `test_update_pr.py`, `test_update_pr_refusal.py`, and `test_join_debt.py`. Local gates: `check --base origin/develop --plan-stage Complete` (20/20 gates), `./security` (0 findings), `hook_work.py --base origin/develop`, closing Codex `challenge --local`, and `pr-text` passed clean.
E2E: N/A — Hard Eng CLI debt validation and `update-pr` plumbing verified on real temporary Git repositories via pytest.
Real service: N/A — no external network service is called.
AI calls: N/A — no AI call is added or changed.
Retro: (1) `#1291` used a synthetic greenfield fixture with clean `.gitignore` and zero untouched-base `HE-ENV-CONFIG` findings, missing brownfield pre-debt repos whose untouched base files legitimately hold recordable `HE-ENV-CONFIG` debt → added `test_companion_env_fix_allows_untouched_base_env_debt` with full brownfield base findings and `test_companion_env_fix_refuses_new_hardcoded_source_finding` to pin base-tree equality; (2) initial `#1302` retry test imported `stale_env_record` in-process instead of invoking the candidate branch from `main` → updated `test_update_pr_retry_refreshes_stale_env_debt_after_companion_fix` to switch to `main`, install real candidate `.hooks/`, and stub local `stale_env_record` to fail if called.

Delivery target: Merge
Delivery: Pending — required remote proof.
