# Infer tracked hooks folder when core.hooksPath is unset in CI

Status: Ready
Hotfix: "You are building an urgent Hard Eng hotfix for public issue #1278 targeting origin/main" — the coordinator's brief for #1278, 13 Dec
Follow-up: None — the same-cause search found no other place; see `Same cause:`

## Outcome + scope

When a repository tracks its Git hooks in a versioned directory (such as `.githooks/`, a nested directory like `scripts/hooks/`, or Husky's `.husky/` with `.husky/_`), an update PR that updates a tracked worktree hook and adds the first `hard-eng.debt.json` now passes `sole_update`, `HE-DEBT-SHRINK-ONLY`, `update_only`, and `check_scaffold_update` in fresh CI clones where `core.hooksPath` is unset or points inside `.git/` or outside the checkout. Local checkouts with an in-repo `core.hooksPath` keep their configured hooks folder. Untracked or non-hook directories, unrelated files, multiple hook directories, and tampered hook content are still refused. Non-goals: changing how `setup.py` installs hooks locally, or waiving any other edit beside an update.
Journeys: N/A — no product user journey; this is an agent tool command and CI check.

## Sources + coverage

Sources: hard-eng issue #1278, read in full
Reviewer: N/A — one small source
Deliverables: None

- Issue #1278 problem, tracked hooks update fails HE-DEBT-SHRINK-ONLY in CI when core.hooksPath is unset: In scope — Regression: a fresh CI clone with core.hooksPath unset refused an update PR that updated a tracked worktree hook and added the first hard-eng.debt.json
- Issue #1278 reproduction, local checkout with core.hooksPath set still passes: In scope — A local checkout with core.hooksPath already set keeps working
- Issue #1278 suggestion, infer any tracked hooks folder from base including nested and Husky layouts: In scope — A fresh CI clone with core.hooksPath unset recognizes tracked worktree hook updates in any tracked hooks directory that already holds tracked hooks in base
- Issue #1278 suggestion, refuse arbitrary untracked, non-hook, multiple, or tampered directories: In scope — A fresh CI clone still refuses untracked directories, unrelated files, multiple hook directories, and tampered hook content

## Repository context

Owners: `.hooks/ci_setup.py` (`setup_written`, `base_plan`), `.hooks/hook_chain.py` (`tracked_hooks_path`, `own_hooks_env`, `locate`, `WORKTREE_HOOKS`), `.hooks/update.py` (`update_wrote`, `check_scaffold_update`), `.hooks/debt_change.py` (`update_alone`, `release_written`), `.hooks/debt.py` (`sole_update`), `.hooks/change_size.py` (`update_only`, `update_written`).
Same cause: `ci_setup.base_plan` planned the base tree with `own_hooks_env(tree)` only, leaving `core.hooksPath` unset in a fresh CI clone so `hook_chain.locate` resolved to `.git/hooks/` and missed tracked worktree hooks in any tracked hooks directory. Searched `.hooks` for `base_plan`, `setup_written`, `own_hooks_env`, `update_wrote`, `sole_update`, and `WORKTREE_HOOKS`: every update-proof caller (`debt.sole_update`, `debt_change.update_alone`, `debt_change.release_written`, `change_size.update_only`, `change_size.update_written`, `update.check_scaffold_update`, and `ci_setup.setup_installed`) passes through `ci_setup.setup_written` and `ci_setup.base_plan`, so fixing `tracked_hooks_path` and `own_hooks_env` in `.hooks/hook_chain.py` and wiring them with the cache key in `.hooks/ci_setup.py` fixes every caller. No other place; no earlier fix of this cause.
Single source: tracked hook path detection and `GIT_CONFIG_*` `core.hooksPath` overrides live in `.hooks/hook_chain.py` (`WORKTREE_HOOKS`, `tracked_hooks_path`, `_hooks_path_env`, `own_hooks_env`) and are reused by `.hooks/ci_setup.py` (`setup_written`, `base_plan`). Searched `.hooks` for `core.hooksPath` and `GIT_CONFIG_KEY_`; no duplicate helper.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — coordinator brief for public issue #1278 targeting `origin/main` on branch `hotfix/ci-tracked-hooks-path`.

## Acceptance + steps

- [ ] Regression: a fresh CI clone with core.hooksPath unset refused an update PR that updated a tracked worktree hook and added the first hard-eng.debt.json → `tests/test_update_hooks_folder.py::test_a_fresh_clone_without_hooks_path_recognizes_a_tracked_worktree_hook_update`, fixed in `.hooks/hook_chain.py` and `.hooks/ci_setup.py`
- [ ] A local checkout with core.hooksPath already set keeps working, and A fresh CI clone with core.hooksPath unset recognizes tracked worktree hook updates in any tracked hooks directory that already holds tracked hooks in base (including `.githooks`, nested `scripts/hooks`, and Husky `.husky` with `.husky/_`, updating an old launcher or chaining an owner hook, with cache isolation under `keeping`) → `tests/test_update_hooks_folder.py::test_a_fresh_clone_without_hooks_path_recognizes_a_tracked_worktree_hook_update`
- [ ] A fresh CI clone still refuses untracked directories, unrelated files, multiple hook directories, and tampered hook content under HE-DEBT-SHRINK-ONLY → `tests/test_update_hooks_folder.py::test_a_fresh_clone_without_hooks_path_still_refuses_untracked_multiple_or_tampered_hooks`

## Baseline + execution

Result: Passed
Evidence: On `origin/main` (`e6a04f845975`), `tests/test_update_hooks_folder.py` passed (31 passed in 294.96s).
Execution: One builder in this worktree, branch `hotfix/ci-tracked-hooks-path` from `origin/main`; commit the plan first, then the failing reproduction tests, then the fix; verify with focused tests, static gates, `hook_work.py --base origin/main`, `check --base origin/main --plan-stage Complete`, and `challenge --local --base origin/main`.

## Risks + recovery

Inferring `core.hooksPath` when unset only activates when changed hook filenames all share one directory that already holds at least one tracked hook file in `base`, and `setup_written` still requires exact byte equality with the planned output. Recovery: revert the hotfix commits; no stored state.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending — focused tests, static gates, `hook_work.py`, Complete check, and `challenge` run after the fix.
E2E: N/A — agent tool command and CI check with no user journey.
Real service: N/A — the check reads local git state only and calls no outside service.
AI calls: N/A — no AI or paid-media call.

Delivery target: Merge
Delivery: Pending — required remote proof.
