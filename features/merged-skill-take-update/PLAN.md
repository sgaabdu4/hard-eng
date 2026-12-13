# Add opt-in `--take-update` conflict resolution for merged skill files

Status: Ready

## Outcome + scope

Add an opt-in `--take-update` flag on `setup.sh` and `python3 .hooks/hard-eng.py update` so projects deadlocked by a conflicting edit in `.agents/skills/trello-coordinator/` can take the update's lines on overlapping hunks only (via `git merge-file -p --theirs`), keep all non-conflicting local customizations, see every replaced local line, and pass CI update verification (`check_scaffold_update`, `release_installed`, `setup_installed`, `base_plan`). Non-goals: changing default strict refusal without `--take-update`, allowing `--take-update` to overwrite non-`MERGED_SKILL` installed files or deleted/missing-base files, adding new Python modules, or pushing/opening/merging a PR.
Journeys: N/A — no product user journey; this is a CLI/shell updater option.

## Sources + coverage

Sources: hard-eng issue #1290 (`https://github.com/sgaabdu4/hard-eng/issues/1290`), read in full; the task brief in this session, read in full
Reviewer: Second Reader (`research`) reviewed this plan against both sources and the repo code and returned Not ready with 9 concrete items: pending Reviewer line, missing explicit `base_plan` coverage and test trigger, non-path backticks and incomplete `Regression:` coverage plus commit order after red tests, explicit <=1,000-line plans for `setup.py` and `gate_runner.py`, `update_runner.py` outcome/remember/first-line parsing details, fixed-signature test fake and 45-newline invariants, explicit earlier-fix effect in `Same cause:`, angle-bracket placeholder removal, and `Retro:` reminder. All 9 items are incorporated in this plan before commit.
Deliverables: None
Review declined: a committed deletion of a shipped Trello file is restored without a refusal or report setup.py:619 .hooks/update.py:363 :: restoring absent shipped scaffold files (`not target.exists()`) is pre-existing intentional Hard Eng behavior across all updates and repairs (`repair_installation`), unchanged by this diff; refusing deleted shipped files would break existing repair behavior and exceeds issue #1290 (overlapping 3-way merge hunks)
Review declined: on an older install, SessionStart still runs the older updater and overwrites update-result.txt before the update PR merges .hooks/update_runner.py:778 :: pre-release installed hooks cannot be changed retroactively, writing replaced skill text into the update commit body risks failing project commit-msg hooks (e.g. line-length limits), and a sidecar file would add new stored state for a single transition; the initial `setup.sh --take-update` run already prints every replaced local line to stdout, `git diff origin/<base>..hard-eng/update -- .agents/skills/trello-coordinator/` always shows the exact diff, and once this release is installed `.hooks/update_runner.py:778` preserves `.hard-eng/update-result.txt` across reruns and SessionStart

- Issue #1290 default strict refusal: In scope — Regression: default updates (SessionStart, setup.sh, hard-eng.py update) still refuse conflicting MERGED_SKILL edits and name both --take-update commands
- Issue #1290 opt-in `--take-update` resolution with `--theirs` and preserved non-conflicting edits: In scope — Regression: setup.sh --take-update and hard-eng.py update --take-update resolve overlapping hunks in MERGED_SKILL with git merge-file -p --theirs, keep non-conflicting local edits, report every replaced local line without corrupting --plan JSON, and bypass remembered conflict failures
- Issue #1290 multiple conflicting `MERGED_SKILL` files and `.py` syntax validation: In scope — Multiple conflicting files under `MERGED_SKILL` resolve and report all replaced blocks, and `.py` files still require `compile(...)` validation
- Task brief strict scope to `MERGED_SKILL` three-way merges: In scope — `--take-update` still refuses edited non-`MERGED_SKILL` installed files and missing-base files via `differs()`
- Issue #1290 CI update verification (`release_installed` and `base_plan`): In scope — A `hard-eng/update` branch built with `--take-update` passes `check_scaffold_update`, `release_installed`, `setup_installed`, and `base_plan` in CI, and replaced lines containing `"failed"` or `NOT_PUBLISHED` do not trigger false failures in `freshness_note` or `run_update`
- Task brief `setup.sh` argument validation and `shellcheck`: In scope — `setup.sh` rejects `--take-update` on a fresh non-installed repository, combined with `--new`, or with unknown/extra options, and passes `shellcheck -- setup.sh`
- Task brief zero new modules and `<= 1,000` line limit per file: In scope — Zero new Python modules are added and every touched file stays at or below 1,000 lines
- Task brief zero extra hook work when `take_update=False`: In scope — Logic: the four real hook entries add no extra imports, file opens, process starts, regex compiles, or CPU outside the control band
- Task brief workflow, checks, PR text, and local hold: In scope — Process: branch, red-first tests, full verification, clean `challenge --local`, validated PR body file, and local hold with no push, PR, merge, or watch

## Repository context

Owners: `.hooks/local_edits.py` (`MERGED_SKILL`, `differs`, `conflict_blocks`, `refusal_reason`, `merge_local_edits`, plus moved `refuse_untracked_overlap` from `.hooks/update_runner.py`, per-file local-edit scaffold helper from `setup.py`, and `--take-update` replaced-conflict formatting/collection helpers); `setup.sh` (CLI flag validation in both outer and inner branches plus `locked_update` dispatch while preserving `, repair=True`); `setup.py` (`--take-update` `--plan`-only option, `scaffold_changes`, `plan_install`, staying `<= 1,000` lines by delegating per-file local-edit resolution to `.hooks/local_edits.py`); `.hooks/deliver.py` (`update --take-update` parser option); `.hooks/gate_runner.py` (`update` CLI dispatch passing `args` to `update_main(ROOT, args)` with `take_update=False` default, staying at 999 lines); `.hooks/update_runner.py` (`locked_update`, `prepare_update`, `build_update`, `apply_update`, `run_update`, `update_main`, `freshness_note`, staying `<= 1,000` lines after moving `refuse_untracked_overlap` to `.hooks/local_edits.py`); `.hooks/update.py` (`update_plan`, `install_revision`, `update`).
Same cause: earlier work on `.hooks/local_edits.py` (#1099, `07a6cdedf`–`eee4b11ee`, helped clarify `differs()` restore steps) and `merge_local_edits` (`tests/test_updates.py`, helped for non-overlapping `MERGED_SKILL` edits; no effect on overlapping-hunk deadlocks when the base branch cannot accept a prerequisite PR). Checked every other refusal path (`differs`, `update_drops.dropped`, `local_settings`, `hook_chain.check_free`, `refuse_untracked_overlap`): only `MERGED_SKILL` three-way merge conflicts are eligible for `--take-update`; all others stay strict.
Single source: `hook_chain.SETUP_COMMAND` owns the published `curl ... | sh` command string reused lazily in the conflict refusal message; `.hooks/local_edits.py` owns `MERGED_SKILL`, conflict block extraction (`conflict_blocks`), `merge_local_edits`, replaced-conflict formatting (`format_replaced_conflicts`), and local-edit scaffold resolution (searched `.hooks/` and `setup.py` — no duplicate copies exist).

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); scoped to issue #1290 and local hold per the task brief.

## Acceptance + steps

- [ ] Regression: default updates (SessionStart, setup.sh, hard-eng.py update) still refuse conflicting MERGED_SKILL edits and name both --take-update commands (issue #1290) across `.hooks/local_edits.py`, `setup.sh`, `setup.py`, `.hooks/update.py`, `.hooks/update_runner.py`, `.hooks/gate_runner.py`, and `.hooks/deliver.py` → `tests/test_local_edits_take_update.py::test_default_update_still_refuses_merged_skill_conflict_and_names_take_update`
- [ ] Regression: setup.sh --take-update and hard-eng.py update --take-update resolve overlapping hunks in MERGED_SKILL with git merge-file -p --theirs, keep non-conflicting local edits, report every replaced local line without corrupting --plan JSON, and bypass remembered conflict failures (issue #1290) across `setup.sh`, `setup.py`, `.hooks/local_edits.py`, `.hooks/update.py`, `.hooks/update_runner.py`, `.hooks/gate_runner.py`, and `.hooks/deliver.py` → `tests/test_local_edits_take_update.py::test_take_update_resolves_overlapping_hunks_preserves_other_local_edits_and_reports_replaced_lines`
- [ ] Multiple conflicting files under `MERGED_SKILL` resolve and report all replaced blocks, and `.py` files still require `compile(...)` validation (task brief) → `tests/test_local_edits_take_update.py::test_take_update_handles_multiple_merged_skill_files_and_validates_python_syntax`
- [ ] `--take-update` still refuses edited non-`MERGED_SKILL` installed files and missing-base files via `differs()` (task brief) → `tests/test_local_edits_take_update.py::test_take_update_still_refuses_non_merged_skill_local_edits`
- [ ] A `hard-eng/update` branch built with `--take-update` passes `check_scaffold_update`, `release_installed`, `setup_installed`, and `base_plan` in CI, and replaced lines containing `"failed"` or `NOT_PUBLISHED` do not trigger false failures in `freshness_note` or `run_update` (issue #1290; test includes a setup-owned workflow/hook change so `base_plan` executes on the conflicting base tree) → `tests/test_local_edits_take_update.py::test_take_update_branch_passes_release_installed_and_setup_installed_in_ci`
- [ ] `setup.sh` rejects `--take-update` on a fresh non-installed repository, combined with `--new`, or with unknown/extra options, and passes `shellcheck -- setup.sh` (task brief) → `tests/test_local_edits_take_update.py::test_setup_sh_rejects_invalid_take_update_invocations`
- [ ] Zero new Python modules are added and every touched file stays at or below 1,000 lines (task brief) → N/A — verified via `git status --short` and `wc -l` on every touched file
- [ ] Logic: the four real hook entries add no extra imports, file opens, process starts, regex compiles, or CPU outside the control band (task brief; `AGENTS.override.md`) → N/A — measured via `uv run python hook_work.py --base origin/develop --case` on a local installed project checkout
- [ ] Process: branch, red-first tests, full verification, clean `challenge --local`, validated PR body file, and local hold with no push, PR, merge, or watch (task brief) → N/A — process rule verified by branch log, `check --base origin/develop --plan-stage Complete`, `challenge --local`, `pr-text --body-file`, and final hand-back report

## Baseline + execution

Result: Passed
Evidence: Base `origin/develop` (`cf7572b92279`). `uv sync --locked && shellcheck -- setup.sh && uv run --no-sync pytest -q tests/test_updates.py tests/test_update_refusal_steps.py tests/test_update_proof.py` exited 0 (`123 passed in 296.25s`, `shellcheck` 0 warnings).
Execution: Single builder. Step 1: validate and commit this Ready plan. Step 2: commit failing red-first tests in `tests/test_local_edits_take_update.py` BEFORE touching any fixed file (so `regression first` passes). Step 3: move `refuse_untracked_overlap` out of `.hooks/update_runner.py` and per-file local-edit resolution out of `setup.py` into `.hooks/local_edits.py` (separate refactor commit after the red-test commit, keeping every file `<= 1,000` lines). Step 4: implement `--take-update` cleanly across `.hooks/local_edits.py`, `setup.py`, `.hooks/update.py`, `.hooks/update_runner.py`, `.hooks/gate_runner.py`, `.hooks/deliver.py`, and `setup.sh` (only passing `take_update=True` to `update()` when enabled so fixed-signature fakes keep working; keeping refusal text `<= 45` newlines; printing every replaced local line without 40-line truncation; preserving `build_update` replaced details onto `ready_message` and `prepare_update` line 1; checking only line 1 in `freshness_note`/`run_update`). Step 5: run focused tests, `shellcheck`, `ruff`, `pyrefly`, `hook_work.py`, `check --base origin/develop --plan-stage Complete`, and `challenge --local` until clean; write Retro and Complete plan; validate external PR body file and hold locally.

## Risks + recovery

Risk: Silently dropping local edits or weakening `differs()` for arbitrary installed files. Mitigation: default runs keep strict conflict refusal (`take_update=False`), `--take-update` only applies to `MERGED_SKILL` three-way merge conflicts where `old` exists, non-conflicting local lines stay via `git merge-file -p --theirs`, `git merge-file --theirs` non-zero exit still raises, `.py` files still validate via `compile(...)`, and every replaced conflict block is surfaced without truncation. Risk: `setup.sh` compatibility with older test fixtures (`tests/test_adoption.py` strips `, repair=True`) or fixed-signature `update()` fakes (`tests/test_adoption.py`, `tests/test_update_pr.py`). Mitigation: preserve `, repair=True` in `setup.sh`, omit `take_update` kwarg when `False`, and verify with `shellcheck` and existing update/adoption/husky suites. Recovery: revert the branch commits; no remote state is changed.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending implementation and verification runs.
E2E: N/A — CLI/shell updater option with no user-facing UI journey; tests exercise real temporary git repositories, real `git merge-file`, real `setup.sh`, real `hard-eng.py update`, and real CI update proof checks (`check_scaffold_update`, `release_installed`, `setup_installed`, `base_plan`).
Real service: N/A — no external network service API calls are added or changed; all tests use local git repositories and local `git merge-file`.
AI calls: N/A — no AI or paid-media calls added or changed.
Retro: Pending task completion before setting Status: Complete.

Delivery target: PR
Delivery: Pending — builder holds locally without pushing or opening a PR.
