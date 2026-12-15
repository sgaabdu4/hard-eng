# Guard trust and update worktrees

Status: Ready

## Outcome + scope

Keep command guard code in the session, verify pinned guide files, and handle an update branch held in a worktree.
Journeys: N/A — repository checks and updater behavior.

## Sources + coverage

Sources: GitHub issue #1359, read in full; GitHub issue #1360, read in full; GitHub issue #1362, read in full.
Reviewer: The second reader found missing guard parity and hook work checks, incomplete guide check coverage, and missing updater exit and preservation details. The rows now name each.
Deliverables: None

- #1359 guard trust: In scope — Use session guard code and pass the sibling command and directory as data.
- #1359 ordinary decisions: In scope — Keep the same decisions for ordinary sibling-worktree commands.
- #1359 and #1360 hook cost: In scope — Keep hook work within the standard case limits.
- #1360 guide checks: In scope — Exempt exact pinned copies from instruction lint, reference checks and the normal file list.
- #1362 clean checkout: In scope — Place the update in the clean linked checkout that holds `hard-eng/update`.
- #1362 work preservation: In scope — Keep worktree changes and report one named step with a nonzero exit when blocked.
- #1362 branch without a checkout: In scope — Preserve the updater path when no checkout holds the branch.

## Repository context

Owners: `.hooks/command_guard.py` and `.hooks/worktree_guard.py` judge commands. `.hooks/project_files.py` and `.hooks/rule_files.py` select checked files. `official_skills.py` builds pinned copies. `.hooks/update_runner.py` prepares the update branch.
Same cause: #992 added the worktree guard handover. The new handover uses the same session code as the other guard entry points. The file list, instruction lint and reference ratchet all verify the same pin. The earlier updater detached a clean checkout only after a merge. Both update placement and publishing now use the same worktree lookup and status check.
Single source: The session owns command guard code. The sync command writes the file records consumed by all three guide checks. The updater reuses the publisher's update worktree lookup.

## Decisions + authorization

Blockers: None
Authority: Authorized local implementation and commits. Delivery remains pending.

## Acceptance + steps

- [ ] Regression: Use session guard code and pass the sibling command and directory as data. (#1359 Expected) → `tests/test_worktree_guards.py::test_a_sibling_command_does_not_load_its_hook` and `tests/test_worktree_guards.py::test_a_sibling_pr_is_checked_against_its_own_project_files` cover `.hooks/command_guard.py` and `.hooks/worktree_guard.py`.
- [ ] Logic: Keep the same decisions for ordinary sibling-worktree commands. (#1359 Constraints) → N/A — exercised by comparing base and head on the 12 Git worktree inputs in Verification.
- [ ] Regression: Keep hook work within the standard case limits. (#1359 and #1360 Constraints) → `tests/test_strict_refusals.py::test_a_guide_inventory_adds_no_link_search_without_a_required_target` covers the Markdown scan in `.hooks/whole_project.py`. The benchmark measures the real hooks against two copies of the base.
- [ ] Regression: Exempt exact pinned copies from instruction lint, reference checks and the normal file list. (#1360 Expected) → `tests/test_instruction_text.py::test_official_copy_checks_follow_the_pin[edited]`, `tests/test_instruction_text.py::test_official_copy_checks_follow_the_pin[missing-record]` and `tests/test_instruction_text.py::test_official_copy_checks_follow_the_pin[extra]` cover `.hooks/project_files.py`, `.hooks/gate_config.py`, `.hooks/rule_files.py`, `.hooks/whole_project.py`, `official_skills.py`, `.agents/skills/e2e/references/official/modern-web-guidance/SOURCE.json`, `.agents/skills/supabase-backend/references/official/supabase-postgres-best-practices/SOURCE.json` and `.agents/skills/supabase-backend/references/official/supabase/SOURCE.json`.
- [ ] Regression: Place the update in the clean linked checkout that holds `hard-eng/update`. (#1362 Expected) → `tests/test_update_race.py::test_the_updater_honors_the_checkout_that_holds_its_branch` observes a successful exit and a new commit in the existing checkout after the fix in `.hooks/update_runner.py` and `.hooks/update_pr.py`.
- [ ] Keep worktree changes and report one named step with a nonzero exit when blocked. (#1362 Expected) → `tests/test_update_race.py::test_the_updater_honors_the_checkout_that_holds_its_branch` checks tracked and untracked edits. `tests/test_update_race.py::test_a_prepared_update_keeps_an_ignored_file_in_its_checkout` checks an ignored file.
- [ ] Preserve the updater path when no checkout holds the branch. (#1362 Constraints) → `tests/test_update_runner.py::test_an_update_without_a_shipping_policy_uses_the_remote_default_branch` observes a ready update with the default branch.

## Baseline + execution

Result: Passed
Evidence: `check --base HEAD` passed in a clean checkout. Required [hard-eng](https://github.com/sgaabdu4/hard-eng/actions/runs/49586759524) and [canary](https://github.com/sgaabdu4/hard-eng/actions/runs/49586759576) jobs passed on the fetched `develop` head.
Execution: Implement #1359, then #1360, then #1362. Run focused checks for each fix and review the combined change with `challenge`.

## Risks + recovery

The guard must preserve ordinary decisions on a linked worktree. The updater must preserve edits and commits already in progress.

## ux_reference

N/A — no visual change.

## Verification

Result: Pending
Evidence: Pending the regressions, comparison and hook benchmark.
E2E: N/A — command line and filesystem behavior exercised with real Git worktree fixtures.
Real service: N/A — the changed checks and update placement operate on local files and Git worktrees.
AI calls: N/A — no change to model calls.
Delivery target: Merge
Delivery: Pending — required remote proof on the integrated change.
