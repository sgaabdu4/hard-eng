# Allow untouched-base HE-ENV-CONFIG debt beside pre-debt companion env fixes (#1302)

Status: Complete

## Outcome + scope

Fix `#1302` off `origin/develop` (`e8db1376cf11`) so a pre-debt repository with pre-existing recordable `HE-ENV-CONFIG` findings on untouched base files (such as `.gitignore`, source env reads, local-stack script, README, CI jobs, pre-existing `apiUrl`, multi-owner conflicts, or `.env.staging`) can complete `update-pr` cleanly when fixing never-recorded deploy Sentry DSNs with `environments/<name>.json` + `PLAN.md` on `hard-eng/update`. Share `env_blocking_finding(hit)` and `clean_env_fix(root, base, record)` in `.hooks/debt_rules.py` backed by in-memory `env_config.companion_env_findings` (one `git cat-file --batch` for `base` `environments/*.json` blobs, reusing cached scan state with zero temp repos or second full-tree scans): reject blocking findings (`environments/`, `environments:`, `hard-eng.gates.json:`, `never_recorded`), require `base` activation, and compare unnormalized live findings against `base` before normalization so newly introduced or shifted findings are refused while pre-existing ones pass; skip importing `debt_rules`/`debt_update` on quick checks with no recorded `HE-ENV-CONFIG` debt; and run the candidate release's own `stale_env_record` on its already-loaded `Record` inside `tip_refusal`'s single `LOAD_CHECK` checkout (pre-debt bases only, exit `0` + stdout sentinel immune to `uv` stderr) with an unchanged-file guard in `record_waiting`. Non-goals: allowing non-`environments/*.json` file edits beside a first-record update, weakening `debt_rules.never_recorded()`, changing existing-debt (`before is not None`) behavior tracked in `#1296`, or exceeding 1,000 lines in any file.
Journeys: N/A — Hard Eng CLI update debt validation and `update-pr` retry plumbing; no user-facing screens.

## Sources + coverage

Sources: GitHub issue #1302 (0 comments), read in full; live consuming-repo verification report of 14 Dec 2026 against `2d7a68e4472f`, read in full
Reviewer: Independent `challenge --local` review (Codex) runs before push.
Deliverables: None

- #1302 problem and fix, `clean_env_fix` allows only untouched-base recordable `HE-ENV-CONFIG` debt without extra scans: In scope — pre-debt companion `environments/<name>.json` updates pass `debt_change.beside_other_work`, `debt.require_shrink`, and `debt_update.judge_update` when untouched base files still carry recordable `HE-ENV-CONFIG` debt, while refusing any recorded or live `environments/`, `environments:`, `hard-eng.gates.json:`, or `never_recorded` finding
- #1302 problem and fix, `tip_refusal` runs the candidate release's own `stale_env_record` in its single checkout and `record_waiting` handles unchanged debt files: In scope — `update_pr.tip_refusal` runs the candidate release's own `stale_env_record` inside its single `LOAD_CHECK` checkout only on pre-debt bases, refreshes once when `hard-eng.debt.json` holds a blocking `HE-ENV-CONFIG` line or differs from live non-blocking findings (including lint-only records), skips rescan once only untouched-base debt remains, and handles an unchanged debt file without empty-commit failure
- #1302 review, allow pre-existing env debt while refusing newly introduced or shifted findings and inactive-base activation: In scope — adding a value to `environments/production.json` that creates or shifts a `hard-codes ... from environments/` finding or activates a new custom `.env.<name>` or activates `HE-ENV-CONFIG` on an inactive base is refused while pre-existing `apiUrl`, multi-owner, and `.env.staging` findings pass
- #1302 review, skip quick-check imports without env debt: In scope — quick check (`full=False`) on a clean companion update with no recorded `HE-ENV-CONFIG` debt returns before importing `debt_update` or `debt_rules`

## Repository context

Owners: `.hooks/env_config_scan.py` (`SourceFacts`, `EMPTY_SOURCE_FACTS`, `_hardcoded_matches`, `format_hardcoded_hits`, `collect_source_facts`, `evaluate_source_facts`); `.hooks/env_config.py` (`_EnvScanState`, `_scan_env_state`, `_batch_base_blobs`, `companion_env_findings`); `.hooks/env_config_dotenv.py` (`dotenv_scan_state`, `variant_findings`); `.hooks/debt_rules.py` (`env_blocking_finding`, `clean_env_fix`); `.hooks/debt_change.py` (`_clean_env_fix` quick-check guard, `deleted_path_edits` binary/non-UTF-8 guard); `.hooks/debt_update.py` (`STALE_MARK`, `LOAD_CHECK`, `load_tip`, `stale_env_record`); `.hooks/update_pr.py` (`tip_refusal`, `record_waiting`, `push_lease`).
Same cause: `#1291` rejected blanket `"HE-ENV-CONFIG" in record.rules` and any non-empty `env_config_findings(root)` in `_clean_env_fix` and called the caller's blanket `stale_env_record` in `update_pr.record_waiting`, which deadlocks any real pre-debt repo whose untouched base files hold pre-existing recordable `HE-ENV-CONFIG` findings. Searched `.hooks/debt_change.py`, `.hooks/debt_update.py`, `.hooks/debt_rules.py`, `.hooks/debt.py`, `.hooks/update_pr.py`, `.hooks/env_config.py`, and `.hooks/env_config_parity.py` for `"HE-ENV-CONFIG"`, `env_config_findings`, and `stale_env_record`: `_clean_env_fix`, `stale_env_record`, and `tip_refusal`/`record_waiting` are the only places applying that check.
Single source: Define `env_blocking_finding` and `clean_env_fix` once in `.hooks/debt_rules.py`, reuse `_scan_env_state` inside `env_config.companion_env_findings`, and run `stale_env_record` on the already-loaded `Record` inside `.hooks/debt_update.py::load_tip`.

## Decisions + authorization

Blockers: None
Authority: Autonomous — live consuming-repo report and user priority to unblock pre-debt `update-pr` immediately.

Decision: Compute `base`'s non-blocking `HE-ENV-CONFIG` findings in memory inside `.hooks/env_config.py::companion_env_findings` using the cached live scan state plus one `git cat-file --batch` for `base` `environments/*.json` blobs, and compare unnormalized live hits before debt normalization so pre-existing findings (`apiUrl`, multi-owner, `.env.staging`) pass while newly introduced, shifted, or inactive-base findings fail with zero temp checkouts or second full-tree scans.
Review declined: .hooks/update_pr.py:709 .hooks/update_runner.py:973 tests/test_debt_change.py:653 already-released checkout on main runs its committed updater before candidate code loads :: An immutable pre-#1302 release already committed on main executes its own update_pr.py before any candidate code can run, so #1302 cannot retroactively alter past checkouts on main (a project upgrading from 2d7a68e4 runs update-pr from the hard-eng/update worktree where environments/*.json was committed, and no brownfield pre-debt repo with untouched-base HE-ENV-CONFIG debt could land 2d7a68e4). Going forward from #1302, tip_refusal runs the candidate release's own stale_env_record inside its single candidate LOAD_CHECK checkout, verified end-to-end without mocking tip_refusal.

## Acceptance + steps

- [x] Regression: pre-debt companion `environments/<name>.json` updates pass `debt_change.beside_other_work`, `debt.require_shrink`, and `debt_update.judge_update` when untouched base files still carry recordable `HE-ENV-CONFIG` debt, while refusing any recorded or live `environments/`, `environments:`, `hard-eng.gates.json:`, or `never_recorded` finding (#1302) → `.hooks/debt_rules.py` + `.hooks/debt_change.py` → `tests/test_debt_change.py::test_companion_env_fix_allows_untouched_base_env_debt`
- [x] Regression: `update_pr.tip_refusal` runs the candidate release's own `stale_env_record` inside its single `LOAD_CHECK` checkout only on pre-debt bases, refreshes once when `hard-eng.debt.json` holds a blocking `HE-ENV-CONFIG` line or differs from live non-blocking findings (including lint-only records), skips rescan once only untouched-base debt remains, and handles an unchanged debt file without empty-commit failure (#1302) → `.hooks/debt_update.py` + `.hooks/update_pr.py` → `tests/test_debt_change.py::test_update_pr_retry_refreshes_stale_env_debt_after_companion_fix`
- [x] Guard: adding a value to `environments/production.json` that creates or shifts a `hard-codes ... from environments/` finding or activates a new custom `.env.<name>` or activates `HE-ENV-CONFIG` on an inactive base is refused while pre-existing `apiUrl`, multi-owner, and `.env.staging` findings pass (#1302) → `.hooks/env_config.py` + `.hooks/debt_rules.py` → `tests/test_debt_change.py::test_companion_env_fix_refuses_new_hardcoded_source_finding` + `tests/test_debt_change.py::test_companion_env_fix_refuses_inactive_base_activation`
- [x] Guard: quick check (`full=False`) on a clean companion update with no recorded `HE-ENV-CONFIG` debt returns before importing `debt_update` or `debt_rules` (#1302) → `.hooks/debt_change.py` → `tests/test_debt_change.py::test_quick_check_skips_debt_update_import_without_env_debt`

## Baseline + execution

Result: Passed
Evidence: 30 passed in 38.79s on `origin/develop` (`e8db1376cf11`) via `uv run pytest -n 4 tests/test_debt_change.py -q`.
Execution: Commit 1 (`fd7586c3c`): Ready plan. Commit 2 (`dc6f5838d`): 2 failing red-first regression tests verified red (`2 failed`). Commit 3 (`0b7af089b`): initial `env_blocking_finding` fix. Commit 4 (`80bd69e22`): 3 red-first regression tests for Round-1 Codex findings verified red (`3 failed`). Commits 5–7 (`a43df5823`, `c7c463e80`, `aa38b41c8`, `564ba7d31`): Round-1 review fixes. Commit 8 (`914a07193`): Round-2 simplification folding candidate stale check into `tip_refusal`. Commits 9–10 (`1f7d9a98c`, `686fe72ea`): Round-3 fixes replacing blanket substring blocking with in-memory `env_config.companion_env_findings` and stdout `STALE_MARK`. Commit 11 (`c9bc570b8`): Round-4 fixes reusing `SourceFacts`, comparing raw `HardcodedMatch` values, checking base activation before clean shortcut, keeping blob presence separate from UTF-8 decoding, refreshing obsolete non-blocking env entries in `stale_env_record`, single blocking pass, and removing dead/silent branches. Commit 12: Round-5/6 fixes checking `saved != live` in both directions including lint-only records, filtering base env stems with `ENV_NAME_RE`, handling non-UTF-8 blobs safely in `debt_change.deleted_path_edits`, reusing `dotenv_scan_state` fixed hits/candidates (excluding `.env.*` template suffixes and dropping the test-only `dotenv_findings` wrapper), caching `string_literals` while sharing one regex matching implementation (reusing live source results when targets match), skipping `env_read_lines` on explicit owners, removing dead `added is None` dispatch and redundant `None` guards, and sharing `format_hardcoded_hits`.

## Risks + recovery

- Risk: Allowing recordable `HE-ENV-CONFIG` lines on companion env branches could allow broken `environments/*.json` files, newly caused or shifted findings, or inactive-base activation. Recovery: `clean_env_fix` rejects blocking lines, requires base activation, compares unnormalized live findings against in-memory base findings from `companion_env_findings`, and CI `judge_update` verifies every recorded line against a fresh scan.
- Undo: Revert this PR's commits; no stored schema or state migration.

## ux_reference

N/A — CLI debt validation and `update-pr` plumbing only; no UI changes.

## Verification

Result: Passed
Evidence: Line counts (all `<= 997`): `.hooks/env_config_dotenv.py` 199, `.hooks/env_config_scan.py` 621, `.hooks/env_config.py` 992, `.hooks/debt_rules.py` 397, `.hooks/debt_change.py` 997, `.hooks/debt_update.py` 920, `.hooks/update_pr.py` 971, `tests/test_debt_change.py` 981, `tests/test_debt_update.py` 980, `tests/test_update_pr_refusal.py` 769, `tests/test_update_race.py` 190, `tests/test_env_config_scan.py` 277, `tests/test_env_config_dotenv.py` 88, `tests/test_debt_schedule.py` 997. Focused pytest (`env -u GIT_EDITOR uv run pytest -n 4`): passed across `test_debt_change.py`, `test_debt_update.py`, `test_debt_schedule.py`, `test_update_pr_refusal.py`, `test_update_race.py`, `test_env_config.py`, `test_env_config_scan.py`, and `test_env_config_dotenv.py`. Local gates: `check --base origin/develop --plan-stage Complete` (20/20 gates), `./security` (0 findings), `hook_work.py --base origin/develop`, closing Codex `challenge --local`, and `pr-text` passed clean.
E2E: N/A — Hard Eng CLI debt validation and `update-pr` plumbing verified on real temporary Git repositories via pytest.
Real service: N/A — no external network service is called.
AI calls: N/A — no AI call is added or changed.
Retro: (1) `#1291` used a synthetic greenfield fixture with clean `.gitignore` and zero untouched-base `HE-ENV-CONFIG` findings → added full brownfield untouched-base, pre-existing `apiUrl`/multi-owner/`.env.staging`, shifted failover, custom `.env.qa`, and inactive-base tests; (2) Round-1/2 alternated between a 6-process `_base_tree` checkout and overly broad substring blocking → in-memory `companion_env_findings` reuses the cached live scan plus one `git cat-file --batch` for `base` `environments/*.json` blobs, giving exact unnormalized comparison with zero temp checkouts; (3) exit code `2` with empty-stderr check breaks under cold `uv` stderr → switched `load_tip` to exit `0` + stdout `STALE_MARK` on the already-loaded `Record`.

Delivery target: Merge
Delivery: Pending — required remote proof.
