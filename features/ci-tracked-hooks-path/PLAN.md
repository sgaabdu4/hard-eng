# Infer tracked hooks folder when core.hooksPath is unset in CI

Status: Complete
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
Single source: tracked hook path detection, planned file matching, and `GIT_CONFIG_*` `core.hooksPath` overrides live in `.hooks/hook_chain.py` (`WORKTREE_HOOKS`, `tracked_hooks_path`, `matches_planned`, `hooks_path_env`, `own_hooks_env`) and are reused by `.hooks/ci_setup.py` (`setup_written`, `base_plan`). Searched `.hooks` for `core.hooksPath` and `GIT_CONFIG_KEY_`; no duplicate helper.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — coordinator brief for public issue #1278 targeting `origin/main` on branch `hotfix/ci-tracked-hooks-path`.

## Acceptance + steps

- [x] Regression: a fresh CI clone with core.hooksPath unset refused an update PR that updated a tracked worktree hook and added the first hard-eng.debt.json → `tests/test_update_hooks_folder.py::test_a_fresh_clone_without_hooks_path_recognizes_a_tracked_worktree_hook_update`, fixed in `.hooks/hook_chain.py` and `.hooks/ci_setup.py`
- [x] A local checkout with core.hooksPath already set keeps working, and A fresh CI clone with core.hooksPath unset recognizes tracked worktree hook updates in any tracked hooks directory that already holds tracked hooks in base (including `.githooks`, nested `scripts/hooks`, and Husky `.husky` with `.husky/_`, updating an old launcher or chaining an owner hook, with cache isolation under `keeping`) → `tests/test_update_hooks_folder.py::test_a_fresh_clone_without_hooks_path_recognizes_a_tracked_worktree_hook_update`
- [x] A fresh CI clone still refuses untracked directories, unrelated files, multiple hook directories, and tampered hook content under HE-DEBT-SHRINK-ONLY → `tests/test_update_hooks_folder.py::test_a_fresh_clone_without_hooks_path_still_refuses_untracked_multiple_or_tampered_hooks`

## Baseline + execution

Result: Passed
Evidence: On `origin/main` (`e6a04f845975`), `tests/test_update_hooks_folder.py` passed (31 passed in 294.96s).
Execution: One builder in this worktree, branch `hotfix/ci-tracked-hooks-path` from `origin/main`; commit the plan first, then the failing reproduction tests, then the fix; verify with focused tests, static gates, `hook_work.py --base origin/main`, `check --base origin/main --plan-stage Complete`, and `challenge --local --base origin/main`.

## Risks + recovery

Inferring `core.hooksPath` when unset only activates when changed worktree-hook filenames all share one directory that holds a tracked executable (`100755`, or `100644`/`100755` for `.husky`) Hard Eng `pre-push` launcher (or `.husky/_/h`) in `base`, and `setup_written` verifies exact bytes plus the POSIX execute bit on non-Husky worktree launchers. Recovery: revert the hotfix commits; no stored state.

Review declined: .hooks/update.py:915 fresh Husky clone leaves `.husky/pre-push` unchecked in `release_installed` :: this hotfix does not change `.hooks/update.py`; `.hooks/update.py:909-915` already ran with `own_hooks_env(root)` on `origin/main` and is outside issue #1278's hotfix scope.
Review declined: .hooks/debt_change.py:406 .hooks/debt_change.py:367 .hooks/debt.py:782 deleted-reference exemption findings on workflow paths, binary blobs, quoted paths, and bytes/mode :: this branch does not change `.hooks/debt_change.py` or `.hooks/debt.py`; those lines came from `origin/main` PR #1265 before this hotfix branched.
Review declined: .hooks/ui_measure.py:767 .hooks/ui_measure.py:780 title-row grouping findings :: this branch does not change `.hooks/ui_measure.py`; those lines came from `origin/main` PR #1233 before this hotfix branched.
Review declined: .hooks/comments.py:682 quoted Python test name in Removed test :: this branch does not change `.hooks/comments.py`; those lines came from `origin/main` before this hotfix branched.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: On `origin/main` (`e6a04f845975`) with only the new tests, the 4 fresh-clone cases failed on `debt.sole_update` and the 4 refusal cases passed (4 failed, 4 passed). With the initial fix at `2591581ea`, all 8 new cases and the focused 10-file suite (`tests/test_update_hooks_folder.py`, `tests/test_hook_chain.py`, `tests/test_ci_setup.py`, `tests/test_debt_update.py`, `tests/test_debt_change.py`, `tests/test_update_proof.py`, `tests/test_update_deleted_refs.py`, `tests/test_updates.py`, `tests/test_scaffold_replay.py`, `tests/test_change_size.py`) passed: 404 passed. Round 1 independent review (`challenge --local`, codex at `52b480b96`) found 3 real defects on this hotfix's code (tracked fixture `post-checkout` without Hard Eng `pre-push`, `pre-push` in changed-file folder discovery, and CRLF / execute mode in `setup_written`); red tests for all 3 failed before the repair (3 failed) and all 10 fresh-clone cases passed after it; findings on untouched `origin/main` files are declined above. Round 2 independent review (`challenge --local`, codex at `836734de3`) found 1 remaining defect: a non-executable (`100644`) canonical `pre-push` fixture copy in `base` still matched; the red regression test failed (`1 failed`), requiring git mode `100755` for non-Husky folders fixed it, and all 10 fresh-clone cases (`tests/test_update_hooks_folder.py -k fresh_clone_without_hooks_path`) plus Semgrep `performance.yaml` + `python.yaml` on `.hooks/hook_chain.py` and `.hooks/ci_setup.py` (0 findings) passed. Quick, static, and Complete checks (`dependencies-locked`, `format`, `lint`, `annotations`, `complexity`, `types` 0 diagnostics, `hook-text`, `dead-code`, `declarations`, `duplicates`, `shipped-format`, `shipped-focused-tests`, `source-freshness`, `freshness`, `vulnerabilities`, `zizmor`, `shellcheck`, `actionlint`, `secrets-files`, `secrets-history`, `security` 0 findings) passed. `hook_work.py --base origin/main` at `2591581ea` against an installed project case: `pre-push`, `session`, and `guard` all reported `counts head <= base: yes; CPU difference inside the control band: yes`; `stop` had identical counts (no verdict); later review-fix commits only changed lazy helpers inside `.hooks/hook_chain.py` and `setup_written` in `.hooks/ci_setup.py` with no new top-level imports or hook-path work. `.hooks/ci_setup.py` is 995 lines; net hotfix diff is 3 files, 200 lines (within 6 files / 200 lines).
E2E: N/A — agent tool command and CI check with no user journey.
Real service: N/A — the check reads local git state only and calls no outside service.
AI calls: N/A — no AI or paid-media call.
Retro: (1) Escaped bug (HE Learn): `tests/test_update_hooks_folder.py` only tested local checkouts with `core.hooksPath` set, never a fresh clone with `core.hooksPath` unset; guarded by `tests/test_update_hooks_folder.py::test_a_fresh_clone_without_hooks_path_recognizes_a_tracked_worktree_hook_update` and `tests/test_update_hooks_folder.py::test_a_fresh_clone_without_hooks_path_still_refuses_untracked_multiple_or_tampered_hooks`. (2) Mechanical: `ruff` (`RUF018`), `pyrefly` (`tuple[str, ...]` key type and empty dict annotation), and `plan_hotfix` (200-line cap) caught issues in focused checks before push — existing gates worked as intended. (3) Steering: first `hook_work.py` call omitted `--case` and timed `stop` on this repository instead of an installed project; killed and rerun with `--case` per `AGENTS.override.md` line 17. (4) Independent review rounds 1 and 2 found 4 real defects (fixture `post-checkout` directory without Hard Eng `pre-push`, non-executable canonical `pre-push` fixture in `base`, `pre-push` in folder discovery, and CRLF / execute mode in `setup_written`); each now has a red-first regression case in `tests/test_update_hooks_folder.py` — Judgement, `.agents/skills/code-review/references/review.md` already covers adversarial fixtures and byte/mode fidelity.

Delivery target: Merge
Delivery: Pending — required remote proof.
