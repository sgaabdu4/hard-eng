# Fix join deadlock on HE-DEBT-SHRINK-ONLY (#1286)

Status: Ready

## Outcome + scope

Joining the remote default branch (`origin/main`) into a shipping base (`origin/develop`) passes `HE-DEBT-SHRINK-ONLY` without demanding a tenth debt shrink, on both sync-branch joins and direct `--head main --base develop` pull requests, while keeping zero debt growth and full shrink enforcement on ordinary feature pull requests. Non-goals: weakening `HE-DEBT-SHRINK-ONLY` or `HE-NO-SWITCH-OFF`, changing non-join branch merges, or adding new CLI flags.
Journeys: N/A — no user-facing or cross-channel product journey; this fixes Hard Eng CLI checks and git hooks.

## Sources + coverage

Sources: issue #1286 (no comments), read in full
Reviewer: N/A — single short issue with two clear deadlock paths, verified directly against the hook source
Deliverables: None

- Issue #1286 path 1, sync-branch join merge into a base without a debt file: In scope — Sync-branch join into a base without a debt file keeps schedules and drops already-fixed lines via adopt
- Issue #1286 path 1, sync-branch join into a base with an existing debt file: In scope — Sync-branch join into a base with an existing debt file combines records without counting a PR
- Issue #1286 path 2, direct PR from default branch into base in CI: In scope — Direct PR from main to develop passes in CI when develop already fixed recorded lines
- Issue #1286 constraint, zero debt growth and new findings still fail: In scope — Pure joins still refuse new findings, debt growth, schedule edits, and code edits without review
- Issue #1286 constraint, ordinary feature PRs still shrink a tenth: In scope — Ordinary feature PRs that merge main still count prs + 1 and enforce tenth shrink
- Issue #1286 edge case, foreign waiting mark on direct join PR: In scope — Direct join PR carrying a foreign waiting mark keeps it cleanly and refuses tampering

## Repository context

Owners: `.hooks/ship_record.py` (`is_join`, `joins_cleanly`, `_unedited`, `join_tip`), `.hooks/forge.py` (`release_branch`), `.hooks/debt_change.py` (`pr_head`, `received_record`, `received_base`, `recording_base`, `kept_mark`, `refuse_new_debt`, join helpers), `.hooks/debt.py` (`judge`, `recorded_schedules`, `shrink_problems`), `.hooks/debt_update.py` (`judge_update`), `.hooks/debt_rules.py` (`counts`, `recorded_rules`).
Same cause: Earlier fixes (`ada9f613a`, `01c896f40`, `a164ee343`) handled non-join branch syncs (counting `sync` as an ordinary PR) and added join route detection in `ship_record.py`, but debt checks (`debt.py`, `debt_change.py`, `debt_update.py`, `debt_rules.py`) never consulted the join definition; `joins_cleanly` stays strict so edited merges still require independent review while `is_join` stays valid. All six hook owners are fixed together here.
Single source: `ship_record.join_tip` is the single join-graph detector shared by `ship_record.joins_cleanly` and `debt_change.join_source`; `forge.release_branch` is the single default-branch name reader (with GitHub and GitLab CI fallbacks); searched `.hooks/` for `received_record`, `is_join`, `joins_cleanly`, `release_branch`, and `pr_head` with no second copy left unmerged.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — coordinator task authorizes planning, red tests, implementation, local verification, and local commits on `fix/join-debt-1286`, holding locally without pushing or opening a PR.

## Acceptance + steps

- [ ] Sync-branch join into a base without a debt file keeps schedules and drops already-fixed lines via adopt → `tests/test_join_debt.py::test_sync_join_into_base_without_debt_file_keeps_schedules_and_drops_fixed_lines`
- [ ] Sync-branch join into a base with an existing debt file combines records without counting a PR → `tests/test_join_debt.py::test_sync_join_into_base_with_existing_debt_file_combines_without_counting_a_pr`
- [ ] Direct PR from main to develop passes in CI when develop already fixed recorded lines → `tests/test_join_debt.py::test_direct_main_to_develop_pr_passes_with_lines_already_fixed_on_develop`
- [ ] Pure joins still refuse new findings, debt growth, schedule edits, and code edits without review → `tests/test_join_debt.py::test_join_still_refuses_new_findings_and_debt_growth_and_code_edits`
- [ ] Ordinary feature PRs that merge main still count prs + 1 and enforce tenth shrink → `tests/test_join_debt.py::test_ordinary_feature_pr_merging_main_still_counts_and_shrinks_debt`
- [ ] Direct join PR carrying a foreign waiting mark keeps it cleanly and refuses tampering → `tests/test_join_debt.py::test_join_preserves_foreign_waiting_mark_on_direct_pr`
- [ ] Regression: sync-branch join deadlocks on tenth shrink and `joins_cleanly` fails on debt-only adopt; `tests/test_join_debt.py::test_sync_join_into_base_without_debt_file_keeps_schedules_and_drops_fixed_lines` fails before the fix in `.hooks/ship_record.py`, `.hooks/debt_change.py`, and `.hooks/debt.py` and passes after it
- [ ] Regression: direct main-to-develop PR fails on lines already fixed on develop; `tests/test_join_debt.py::test_direct_main_to_develop_pr_passes_with_lines_already_fixed_on_develop` fails before the fix in `.hooks/forge.py`, `.hooks/debt_change.py`, `.hooks/debt.py`, `.hooks/debt_update.py`, and `.hooks/debt_rules.py` and passes after it

## Baseline + execution

Result: Passed
Evidence: Base `origin/develop` `f3cd5438299fc42fbbd5603e4549d6bf7ba5d9f6` has passing `Hard Eng` and `Canary` GitHub Actions push runs (`gh run list --commit f3cd5438299fc42fbbd5603e4549d6bf7ba5d9f6`). Local baseline debt and join suites (`test_debt_change.py`, `test_debt_update.py`, `test_debt_hop.py`, `test_debt_schedule.py`, `test_ship_routes.py`, `test_join_merge.py`) passed all 201 tests (`env -u GIT_EDITOR uv run pytest`).
Execution: Single builder; commit order is (1) this Ready plan, (2) red regression tests in `tests/test_join_debt.py` verified failing, (3) minimal root-cause fix across the six hook files (keeping every file <= 1,000 lines), (4) Complete plan after focused pytest, `check --base origin/develop --plan-stage Complete`, `hook_work.py`, and `challenge --local`.

## Risks + recovery

- A loose join detector could waive `HE-DEBT-SHRINK-ONLY` on feature PRs. Recovery: `join_tip` requires zero non-merge commits outside `origin/<default>`, `join_problems` enforces zero debt growth, exact joined schedules, and no fabricated waiting mark before the ordinary PR fast path, `direct_join` applies only to verified CI direct-PR or landed push merges, and `joins_cleanly` still requires independent review for any edited merge; revert the fix commit if needed.
- Adding hook work on non-join paths would regress Stop or pre-push speed. Recovery: join checks run only on the non-fast-path failure or fixed-line branches; verify with `hook_work.py` (`counts head <= base: yes`).

## ux_reference

N/A — no visible UI change; Hard Eng hook and debt logic only.

## Verification

Result: Pending
Evidence: Pending — build not started.
E2E: N/A — Hard Eng CLI and hook rules with no user journey; verified via real git repository tests, `check`, and `hook_work.py`.
Real service: N/A — no outside service called.
AI calls: N/A — no AI call added or changed.
Retro: Pending — written before Status: Complete.

Delivery target: Merge
Delivery: Pending — required remote proof.
