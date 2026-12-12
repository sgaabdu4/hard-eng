# Local Controls gitignore check and verified proofs for #1016 and #948

Status: Draft

## Outcome + scope

Refuse gitignored `Controls:` paths (new-part mockup images and reused shared parts, including symlinks to gitignored repository files) in local plan checks so local `check` matches pre-push without adding work to any hook (#948 item 1). Record verified develop proofs for all parts of #1016 (fixed by PRs #1180 and #1210) and the remaining parts of #948 (items 2a, 3, 4a, 4b done by PR #1229; item 2b cross-run clone cache declined), so this PR closes both #1016 and #948. Non-goals: a cross-run clone cache for scaffold checks, or changes to files owned by other builders (update code, ship, trello-coordinator, or unrelated plan-check rules).
Journeys: N/A — command-line plan validation rule; no product UI or cross-channel user journey.

## Sources + coverage

Sources: hard-eng issue #1016 with its comment, read in full; hard-eng issue #948 (no comments), read in full; hard-eng PR #1229, read in full; the coordinator's brief, the common builder brief of 2026-12-12 and the coordinator's Option A ruling of 2026-12-12, read in full; #948 item 2 cross-run clone cache for the scaffold check, excluded by the coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
Reviewer: Pending
Deliverables: None

- #1016 problem 1 and suggestion 1, unreadable scan report prints the read error: In scope — Already fixed on develop (PR #1180): a failed scan whose report cannot be read names the read error
- #1016 problem 2 and suggestion 2, check --commit-secrets names the pre-push check step: In scope — Already fixed on develop (PR #1180): a failing pre-push check under check --commit-secrets says it is not the commit secret scan
- #1016 problem 3 and suggestion 3, Stop summary lists the first lines of each failing gate: In scope — Already fixed on develop (PR #1180): the Stop summary lists the first lines of each failing gate
- #1016 problem 4 and suggestion 4, freshness refusal names holds beside the separate PR: In scope — Already fixed on develop (PR #1180): a stale dependency's failure text names the hold beside the separate PR
- #1016 problem 4, suggestion 4 and comment, hold on a version range / release series: In scope — Already fixed on develop (PR #1210): a freshness hold covers a release series such as 5.*
- #1016 suggestion 5, no hook gets slower and Stop text grows only on failure: In scope — Already fixed on develop (PRs #1180, #1210) and preserved here: no hook adds work, and Stop text grows only on a failure
- #948 item 1, local check and pre-push agree by refusing a gitignored Controls path locally too, with a failing test first: In scope — Local plan check refuses a gitignored Controls mockup image or reused shared part while accepting tracked and unignored paths
- #948 item 1 and coordinator brief, zero added hook work proved by hook_work: In scope — Checking gitignored Controls paths reuses the held listing, skips pre-push snapshots and adds no hook work on session, stop, pre-push or guard
- #948 item 2, Stop hook prints only the scaffold check result without submodule clone lines: In scope — Already fixed on develop (PR #1229): a submodule update that works prints nothing
- #948 item 2, one run reuses fetched source trees and local skill submodules: In scope — Already fixed on develop: one run fetches each source pair once and reuses the current tree's skill submodules for the previous tree
- #948 item 2, cross-run clone cache for the scaffold check: Proposal — decline a cross-run clone cache because one run already reuses its clones (`source_trees.shared` and `submodules.reuse_submodules`) and an update runs rarely, so a cross-run cache adds machinery for little gain; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md), coordinator Option A ruling of 2026-12-12
- #948 item 3, ship on a release PR from a detached HEAD names the branch to check out: In scope — Already fixed on develop (PR #1229): ship from a detached HEAD or another branch names the branch to check out
- #948 item 4, Trello list names with brackets match exactly: In scope — Already fixed on develop (verified by PR #1229): configured Trello list names with brackets match exactly
- #948 item 4, Trello missing needs label fails with the label name: In scope — Already fixed on develop (PR #1229): a Trello needs label missing from the board fails with its name before any write
- Controls gitignore scope (mockups, reused parts, symlinks, force-tracked and untracked non-ignored files): Proposal — refuse gitignored mockup images, gitignored reused shared parts and symlinks whose target is gitignored, while accepting force-tracked files matching .gitignore and untracked non-ignored files locally; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md), coordinator Option A ruling of 2026-12-12
- Zero-hook-work ignore lookup design: Proposal — reuse `generated_marks.held_listing` and `listed_paths` on `check` runs, skip on `pre_push_snapshot` (a clean commit checkout where ignored files cannot exist), and call `git check-ignore -q -- <path>` only on a listing miss or standalone non-snapshot check; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md), coordinator Option A ruling of 2026-12-12
- Keep ship's tracked_problem refusal wording: Proposal — check `is_tracked` before `is_ignored` in `part_problem` when `tracked=True`, so `ship` still refuses any untracked reused part with "not a tracked file"; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md), coordinator Option A ruling of 2026-12-12
- Close both issues from this PR: Proposal — write `Closes #1016` and `Closes #948` in the PR body because every part of #1016 is already proved on develop by PRs #1180 and #1210, and every part of #948 is fixed, already done by PR #1229, or declined; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md), coordinator Option A ruling of 2026-12-12

## Repository context

Owners: `.hooks/plan_controls.py` (`mockup_problem`, `part_problem`, `controls_problem`, new `is_ignored` helper); read-only owner of the cached repository listing `.hooks/generated_marks.py` (`held_listing`, `listed_paths`, `pre_push_snapshot`, `repository_top`); tests in `tests/test_plan_controls.py`.
Same cause: Earlier PR #1229 left #948 item 1 open (no effect on this item) after review rounds rejected adding a per-entry Git process on the Stop path or a second plan selection pass. Searched every `is_file()` / `exists()` call across `.hooks/plan*.py`: both `mockup_problem` (`.hooks/plan_controls.py:79`) and `part_problem` (`.hooks/plan_controls.py:108`) checked only on-disk existence locally, letting gitignored files pass local `check` and fail pre-push; both are fixed here through one helper. Other plan path checks (`plans.py`, `plan_parent.py`) already read `git ls-files --cached --others --exclude-standard`; `plan_order.py` `Proposed:` images intentionally live in a gitignored folder per `branch-checks.md`.
Single source: `generated_marks.held_listing` and `generated_marks.listed_paths` own the cached non-ignored repository file listing; `plan_controls.is_ignored` is the single helper that checks both `mockup_problem` and `part_problem` paths against it (falling back to `git check-ignore -q -- <path>` only on a miss or standalone non-snapshot call).

## Decisions + authorization

Blockers: Second reader review of Sources + coverage is pending (coordinator runs the second reader).
Handoff: Clarification
Authority: Autonomous — coordinator brief and Option A ruling of 2026-12-12 ("Option A. Build #948 part 1 in `.hooks/plan_controls.py` with the zero-hook-work `held_listing` fix, failing test first, and prove with hook_work that every entry reads 'counts head <= base: yes'... Then plan, send me the plan path and commit for the second reader, and build after Ready."); standing words "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md).

## Acceptance + steps

- [ ] Logic: Local plan check refuses a gitignored Controls mockup image or reused shared part while accepting tracked and unignored paths (covers a gitignored mockup, a mockup inside a gitignored directory, a gitignored reused part, a symlink to a gitignored mockup, an untracked non-ignored mockup, a force-tracked mockup matching `.gitignore`, and parity with `plan_in_push_snapshot`; #948 item 1 and Proposal "Controls gitignore scope") → `tests/test_plan_controls.py::test_local_plan_check_refuses_a_gitignored_controls_path`
- [ ] Regression: local `validate_plan` accepted a gitignored `Controls:` mockup image and reused shared part that pre-push refused; `tests/test_plan_controls.py::test_local_plan_check_refuses_a_gitignored_controls_path` fails before the fix in `.hooks/plan_controls.py` and passes after it
- [ ] Logic: Checking gitignored Controls paths reuses the held listing, skips pre-push snapshots and adds no hook work on session, stop, pre-push or guard (Proposal "Zero-hook-work ignore lookup design") → `tests/test_plan_controls.py::test_controls_ignore_check_uses_the_held_listing_without_running_git` + `hook_work.py --base origin/develop` with every entry reading `counts head <= base: yes`
- [ ] Logic: `tracked_problem` still refuses an untracked or gitignored reused part with "not a tracked file" (Proposal "Keep ship's tracked_problem refusal wording") → `tests/test_plan_controls.py::test_the_full_gate_refuses_a_reused_part_that_git_does_not_track`
- [x] Already fixed on develop (PR #1180): a failed scan whose report cannot be read names the read error (#1016 item 1) → `tests/test_scan_findings.py::test_a_failed_scan_whose_report_cannot_be_read_names_the_read_error`, `tests/test_report_findings.py::test_a_missing_or_unreadable_report_names_the_read_error`
- [x] Already fixed on develop (PR #1180): a failing pre-push check under check --commit-secrets says it is not the commit secret scan (#1016 item 2) → `tests/test_push_text_checks.py::test_a_changed_line_text_finding_is_refused_before_the_push_when_ci_runs_the_full_check`
- [x] Already fixed on develop (PR #1180): the Stop summary lists the first lines of each failing gate (#1016 item 3) → `tests/test_failed_gates.py::test_the_stop_summary_lists_the_first_lines_of_every_failing_gate`, `tests/test_failed_gates.py::test_each_other_failing_gate_shows_its_own_reason`, `tests/test_failed_gates.py::test_every_other_failing_gate_keeps_a_bounded_excerpt`, `tests/test_failed_gates.py::test_a_reason_over_several_lines_and_a_colored_excerpt_reach_the_summary`, `tests/test_failed_gates.py::test_a_debt_refusal_after_a_failed_exit_keeps_its_adopt_line`, `tests/test_stop_checks.py::test_failure_reason_lists_failed_gates_and_starts_at_the_first_error`
- [x] Already fixed on develop (PR #1180): a stale dependency's failure text names the hold beside the separate PR (#1016 item 4) → `tests/test_freshness_steps.py::test_a_stale_dependency_names_the_hold_beside_the_separate_pr`
- [x] Already fixed on develop (PR #1210): a freshness hold covers a release series such as 5.* (#1016 item 4 and comment) → `tests/test_freshness_holds.py::test_a_hold_on_a_series_holds_each_release_in_it`, `tests/test_freshness_holds.py::test_a_series_hold_names_a_dotted_prefix`
- [ ] Already fixed on develop (PRs #1180, #1210) and preserved here: no hook adds work, and Stop text grows only on a failure (#1016 suggestion 5) → N/A — measured by `hook_work.py --base origin/develop` on an installed project (all entries `counts head <= base: yes`); Stop summary formatting in `.hooks/failed_gates.py` is untouched
- [x] Already fixed on develop (PR #1229): a submodule update that works prints nothing (#948 item 2) → `tests/test_submodules.py::test_a_submodule_update_that_works_prints_nothing`
- [x] Already fixed on develop: one run fetches each source pair once and reuses the current tree's skill submodules for the previous tree (#948 item 2) → `tests/test_source_trees.py::test_every_round_of_one_run_takes_the_trees_from_the_first_fetch`, `tests/test_submodules.py::test_previous_revision_tree_takes_its_submodules_from_the_current_tree`
- [x] Already fixed on develop (PR #1229): ship from a detached HEAD or another branch names the branch to check out (#948 item 3) → `tests/test_shipping.py::test_ready_from_another_checkout_names_the_branch_to_check_out`, `tests/test_gitlab_ship.py::test_gitlab_ship_from_a_detached_head_names_the_branch_to_check_out`
- [x] Already fixed on develop (verified by PR #1229): configured Trello list names with brackets match exactly (#948 item 4) → N/A — verified on develop by PR #1229 (`features/small-faults-948/PLAN.md`), where configured `lists` ("Doing [Dev]", "Testing (Staging)") routed cards to the exact list IDs; `trello-coordinator` is untouched here
- [x] Already fixed on develop (PR #1229): a Trello needs label missing from the board fails with its name before any write (#948 item 4) → `tests/test_trello_coordinator.py::test_a_needs_label_missing_from_the_board_fails_before_any_write`

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --base origin/develop --plan-stage Draft` on base `origin/develop` `c6239c58c` with this plan: exit 0 (`secrets-history` and `secrets-files` passed; no package reads the plan-only change). Existing proof tests on `c6239c58c` for #1016 and #948 landed parts: 32 passed in 187.36s.
Execution: Single builder on branch `fix/gate-messages-small-faults` from `origin/develop` `c6239c58c`. Commit 1: this Draft plan (sent to coordinator for second reader). Fold reader findings, set Ready. Commit 2: failing regression tests in `tests/test_plan_controls.py`. Commit 3: fix in `.hooks/plan_controls.py`. Code-defect review runs through `challenge --local`; hook cost verified with `hook_work.py`; Complete gate runs before push. Expect a 1-line rebase on `.hooks/plan_controls.py` after PR #1209 merges.

## Risks + recovery

A local `check` could fail a plan that previously passed locally (and would have failed pre-push) when its `Controls:` line names a gitignored file; the error message tells the user to move the file to a tracked path or remove the ignore rule. No stored state changes. Recovery: revert the fix commit in `.hooks/plan_controls.py`.

## ux_reference

N/A — command-line plan validation rule; no screen or visual UI changes.

## Verification

Result: Pending
Evidence: Pending — build starts after Ready.
E2E: N/A — Hard Eng CLI plan validation rule with no user journey; fixture tests run `validate_plan` and `plan_in_push_snapshot` directly.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call is added or changed.
Retro: Pending — fill at task end before setting Status: Complete.

Delivery target: Merge
Delivery: Pending — required remote proof.
