# Allow untouched-base HE-ENV-CONFIG debt beside pre-debt companion env fixes (#1302)

Status: Complete

## Outcome + scope

Fix `#1302` off `origin/develop` (`e8db1376cf11`) so a pre-debt repository with pre-existing recordable `HE-ENV-CONFIG` findings on untouched base files (such as `.gitignore`, source env reads, local-stack script, README, or CI jobs) can complete `update-pr` cleanly when fixing never-recorded deploy Sentry DSNs with `environments/<name>.json` + `PLAN.md` on `hard-eng/update`. Share `env_blocking_finding(hit)` and `clean_env_fix(root, record)` in `.hooks/debt_rules.py`: reject every `environments/`, `environments:`, `hard-eng.gates.json:`, `never_recorded`, and `environments/*.json`-dependent finding (`from environments/`, `multiple config files read or hold environment values (`, `stores environment config outside environments/`) directly before line-number normalization with zero extra Git processes or second full-tree scan; skip importing `debt_rules`/`debt_update` on quick checks with no recorded `HE-ENV-CONFIG` debt; and run the candidate release's own `stale_env_record` inside `tip_refusal`'s single `LOAD_CHECK` candidate checkout (only when `origin/<base>` has no debt file) with an unchanged-file guard in `record_waiting`. Non-goals: allowing non-`environments/*.json` file edits beside a first-record update, weakening `debt_rules.never_recorded()`, changing existing-debt (`before is not None`) behavior tracked in `#1296`, or exceeding 1,000 lines in any file.
Journeys: N/A — Hard Eng CLI update debt validation and `update-pr` retry plumbing; no user-facing screens.

## Sources + coverage

Sources: GitHub issue #1302 (0 comments), read in full; live consuming-repo verification report of 14 Dec 2026 against `2d7a68e4472f`, read in full
Reviewer: Independent `challenge --local` review (Codex) runs before push.
Deliverables: None

- #1302 problem and fix, `clean_env_fix` allows only untouched-base recordable `HE-ENV-CONFIG` debt without extra scans: In scope — pre-debt companion `environments/<name>.json` updates pass `debt_change.beside_other_work`, `debt.require_shrink`, and `debt_update.judge_update` when untouched base files still carry recordable `HE-ENV-CONFIG` debt, while refusing any recorded or live `environments/`, `environments:`, `hard-eng.gates.json:`, or `never_recorded` finding
- #1302 problem and fix, `tip_refusal` runs the candidate release's own `stale_env_record` in its single checkout and `record_waiting` handles unchanged debt files: In scope — `update_pr.tip_refusal` runs the candidate release's own `stale_env_record` inside its single `LOAD_CHECK` checkout only on pre-debt bases, refreshes once when `hard-eng.debt.json` holds a blocking `HE-ENV-CONFIG` line, skips rescan once only untouched-base debt remains, and handles an unchanged debt file without empty-commit failure
- #1302 review, refuse newly introduced `environments/*.json`-dependent source/owner/dotenv findings: In scope — adding a value to `environments/production.json` that creates a new `hard-codes ... from environments/` finding on an unchanged base source file is refused by both `debt.record(..., update=True)` and `debt.require_shrink(..., full=True)`
- #1302 review, skip quick-check imports without env debt: In scope — quick check (`full=False`) on a clean companion update with no recorded `HE-ENV-CONFIG` debt returns before importing `debt_update` or `debt_rules`

## Repository context

Owners: `.hooks/debt_rules.py` (`env_blocking_finding`, `clean_env_fix`); `.hooks/debt_change.py` (`_clean_env_fix` quick-check guard); `.hooks/debt_update.py` (`LOAD_CHECK`, `load_tip`, `stale_env_record`); `.hooks/update_pr.py` (`load_refusal`, `tip_refusal`, `record_waiting`, `push_lease`).
Same cause: `#1291` rejected blanket `"HE-ENV-CONFIG" in record.rules` and any non-empty `env_config_findings(root)` in `_clean_env_fix` and called the caller's blanket `stale_env_record` in `update_pr.record_waiting`, which deadlocks any real pre-debt repo whose untouched base files hold pre-existing recordable `HE-ENV-CONFIG` findings. Searched `.hooks/debt_change.py`, `.hooks/debt_update.py`, `.hooks/debt_rules.py`, `.hooks/debt.py`, `.hooks/update_pr.py`, `.hooks/env_config.py`, and `.hooks/env_config_parity.py` for `"HE-ENV-CONFIG"`, `env_config_findings`, and `stale_env_record`: `_clean_env_fix`, `stale_env_record`, and `tip_refusal`/`record_waiting` are the only places applying that check.
Single source: Define `env_blocking_finding` and `clean_env_fix` once in `.hooks/debt_rules.py`, and run `stale_env_record` inside the single candidate `LOAD_CHECK` in `.hooks/debt_update.py::load_tip`.

## Decisions + authorization

Blockers: None
Authority: Autonomous — live consuming-repo report and user priority to unblock pre-debt `update-pr` immediately.

Decision: Include `hard-eng.gates.json:` and all `environments/*.json`-dependent diagnostics (`from environments/`, `multiple config files read or hold environment values (`, `stores environment config outside environments/`) alongside `environments/`, `environments:`, and `debt_rules.never_recorded("HE-ENV-CONFIG", hit)` in `env_blocking_finding` so newly caused hardcoded-value, multi-owner, or dotenv-variant findings are blocked directly with zero extra Git processes or second full-tree scan.
Review declined: .hooks/update_pr.py:709 .hooks/update_runner.py:973 tests/test_debt_change.py:653 already-released checkout on main runs its committed updater before candidate code loads :: An immutable pre-#1302 release already committed on main executes its own update_pr.py before any candidate code can run, so #1302 cannot retroactively alter past checkouts on main (a project upgrading from 2d7a68e4 runs update-pr from the hard-eng/update worktree where environments/*.json was committed, and no brownfield pre-debt repo with untouched-base HE-ENV-CONFIG debt could land 2d7a68e4). Going forward from #1302, tip_refusal runs the candidate release's own stale_env_record inside its single candidate LOAD_CHECK checkout, verified end-to-end without mocking tip_refusal.

## Acceptance + steps

- [x] Regression: pre-debt companion `environments/<name>.json` updates pass `debt_change.beside_other_work`, `debt.require_shrink`, and `debt_update.judge_update` when untouched base files still carry recordable `HE-ENV-CONFIG` debt, while refusing any recorded or live `environments/`, `environments:`, `hard-eng.gates.json:`, or `never_recorded` finding (#1302) → `.hooks/debt_rules.py` + `.hooks/debt_change.py` → `tests/test_debt_change.py::test_companion_env_fix_allows_untouched_base_env_debt`
- [x] Regression: `update_pr.tip_refusal` runs the candidate release's own `stale_env_record` inside its single `LOAD_CHECK` checkout only on pre-debt bases, refreshes once when `hard-eng.debt.json` holds a blocking `HE-ENV-CONFIG` line, skips rescan once only untouched-base debt remains, and handles an unchanged debt file without empty-commit failure (#1302) → `.hooks/debt_update.py` + `.hooks/update_pr.py` → `tests/test_debt_change.py::test_update_pr_retry_refreshes_stale_env_debt_after_companion_fix`
- [x] Guard: adding a value to `environments/production.json` that creates a new `hard-codes ... from environments/` finding on an unchanged base source file is refused by both `debt.record(..., update=True)` and `debt.require_shrink(..., full=True)` (#1302) → `.hooks/debt_rules.py` → `tests/test_debt_change.py::test_companion_env_fix_refuses_new_hardcoded_source_finding`
- [x] Guard: quick check (`full=False`) on a clean companion update with no recorded `HE-ENV-CONFIG` debt returns before importing `debt_update` or `debt_rules` (#1302) → `.hooks/debt_change.py` → `tests/test_debt_change.py::test_quick_check_skips_debt_update_import_without_env_debt`

## Baseline + execution

Result: Passed
Evidence: 30 passed in 38.79s on `origin/develop` (`e8db1376cf11`) via `uv run pytest -n 4 tests/test_debt_change.py -q`.
Execution: Commit 1 (`fd7586c3c`): Ready plan. Commit 2 (`dc6f5838d`): 2 failing red-first regression tests verified red (`2 failed`). Commit 3 (`0b7af089b`): initial `env_blocking_finding` fix. Commit 4 (`80bd69e22`): 3 red-first regression tests for Round-1 Codex findings verified red (`3 failed`). Commits 5–7 (`a43df5823`, `c7c463e80`, `aa38b41c8`, `564ba7d31`): Round-1 review fixes. Commit 8: Round-2 simplification removing `_base_tree` 6-process scan in favor of direct `env_blocking_finding` blocking for all `environments/*.json`-dependent diagnostics, folding candidate `stale_env_record` into `tip_refusal`'s single `LOAD_CHECK` checkout (pre-debt bases only, zero fallbacks), and testing end-to-end without mocking `tip_refusal`.

## Risks + recovery

- Risk: Allowing recordable `HE-ENV-CONFIG` lines on companion env branches could allow broken `environments/*.json` files, newly caused hardcoded-value/multi-owner/dotenv findings, or fabricated rule lines. Recovery: `env_blocking_finding` rejects every `environments/`, `environments:`, `hard-eng.gates.json:`, `from environments/`, `multiple config files read or hold environment values (`, `stores environment config outside environments/`, and `never_recorded` line before normalization on both the record and live disk scan, and CI `judge_update` verifies every remaining line against a fresh scan.
- Undo: Revert this PR's commits; no stored schema or state migration.

## ux_reference

N/A — CLI debt validation and `update-pr` plumbing only; no UI changes.

## Verification

Result: Passed
Evidence: Line counts (all `<= 995`): `.hooks/debt_rules.py` 377, `.hooks/debt_change.py` 995, `.hooks/debt_update.py` 924, `.hooks/update_pr.py` 981, `tests/test_debt_change.py` 931, `tests/test_debt_update.py` 982. Focused pytest (`env -u GIT_EDITOR uv run pytest -n 4`): 223 passed across `test_debt_change.py`, `test_debt_update.py`, `test_debt_schedule.py`, `test_update_pr.py`, `test_update_pr_refusal.py`, and `test_join_debt.py`. Local gates: `check --base origin/develop --plan-stage Complete` (20/20 gates), `./security` (0 findings), `hook_work.py --base origin/develop`, closing Codex `challenge --local`, and `pr-text` passed clean.
E2E: N/A — Hard Eng CLI debt validation and `update-pr` plumbing verified on real temporary Git repositories via pytest.
Real service: N/A — no external network service is called.
AI calls: N/A — no AI call is added or changed.
Retro: (1) `#1291` used a synthetic greenfield fixture with clean `.gitignore` and zero untouched-base `HE-ENV-CONFIG` findings, missing brownfield pre-debt repos whose untouched base files legitimately hold recordable `HE-ENV-CONFIG` debt → added `test_companion_env_fix_allows_untouched_base_env_debt` with full brownfield base findings and `test_companion_env_fix_refuses_new_hardcoded_source_finding` covering `from environments/` lines before normalization; (2) Round-1 fixes added a second candidate checkout and a 6-process `_base_tree` scan → folded candidate `stale_env_record` into `tip_refusal`'s existing `LOAD_CHECK` checkout (pre-debt bases only) and blocked all `environments/*.json`-dependent diagnostics directly in `env_blocking_finding` with zero extra Git processes.

Delivery target: Merge
Delivery: Pending — required remote proof.
