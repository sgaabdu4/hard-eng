# Fix base_blocked GitLab skip and new-release upgrade deadlock (#1298)

Status: Ready

## Outcome + scope

Enable `base_blocked` (owned by `.hooks/update_notices.py`) on both GitHub and GitLab so a repair PR/MR targeting `update_base` can ship ahead of a failing verified `hard-eng/update` PR/MR when every failed check also fails on `origin/<base>`, when `origin/<base>` has no `hard-eng.debt.json` yet, or when `origin/<base>` runs an older Hard Eng revision than `hard-eng/update`, while keeping all task-PR gates strictly enforced and rejecting any tampered, stale, non-update, canceled, or skipped-required-check update PR/MR. Non-goals: weakening `HE-NO-SWITCH-OFF`, `HE-DEBT-SHRINK-ONLY`, or task-PR gates (`Complete` plan, `challenge`, required CI checks), or changing `update-pr` publishing behavior.
Journeys: N/A — no user-facing or cross-channel product journey; this fixes Hard Eng CLI shipping freshness checks and git hooks.

## Sources + coverage

Sources: issue #1298 (no comments), read in full
Reviewer: Independent plan reader checked issue #1298 against this plan and hook owners; flagged GitLab target-branch/cross-project test coverage, task-PR gate coverage row, `no_debt` vs `older_base` test isolation, `base_first_note` wording/precedence, `test_ship_freshness.py` monkeypatch seam, `allow_failure`/cancellation/ordering guards, and `carry_gitlab_gate_cache` job-fetch deduplication — all incorporated into this Ready plan.
Deliverables: None

- Issue #1298 root cause 1, GitLab unconditional skip in `base_blocked` and target-branch checks: In scope — GitLab repair MR targeting base ships ahead of a failing verified `hard-eng/update` MR and refuses mismatched target branches or cross-project MRs
- Issue #1298 root cause 2, new-release-only failure deadlock on GitHub and GitLab: In scope — GitHub and GitLab repair PR/MR ships ahead of a failing verified `hard-eng/update` when `origin/<base>` has `hard-eng.debt.json` and passes on an older Hard Eng revision
- Issue #1298 root cause 2, first `hard-eng.debt.json` (`UPDATE_ALONE`) deadlock: In scope — Repair PR/MR ships ahead of a failing verified same-revision `hard-eng/update` when `origin/<base>` passes and has no `hard-eng.debt.json` yet
- Issue #1298 existing `#1224` base-failing behavior preserved: In scope — Existing base-failing check comparison continues to allow a repair PR/MR on GitHub and GitLab and refuses when base passes on a same-revision repair with existing debt
- Issue #1298 constraint, verified-update purity and anti-loophole enforcement: In scope — Tampered, stale, self-targeted, canceled, allow-failure-only, or skipped-required-check `hard-eng/update` PR/MR stays blocked on both GitHub and GitLab
- Issue #1298 constraint, task-PR gates stay enforced on repair PR/MR: In scope — `ship_actions.run` still runs `stage_proof` and `pass_review` on GitHub and GitLab repair PR/MRs unblocked by `base_first_note`
- Issue #1298 constraint, accurate `base_first_note` directing `update-pr` rerun: In scope — `base_first_note` reports base-failing, missing-debt-file, or newer-revision failure reasons accurately (with base-failing precedence) and directs rerunning `update-pr` (with post-merge refresh steps) after merge

## Repository context

Owners: `.hooks/update_notices.py` (`base_blocked`, `_base_blocked_detail`, `_verified_update_tree`, `_commits_pure`, `_valid_update_debt`, `_github_blocked_pr`, `_github_update_failed_checks`, `_github_base_failed_checks`, `base_first_note`), `.hooks/debt_change.py` (`git_blob_mode`, `verified_update_files`, `update_alone`, `deleted_path_edits`), `.hooks/gitlab_tools.py` (`gitlab_open_mr`, `gitlab_mr_check_state`, `_mr_head_target`, `_mr_newest_pipeline_jobs`, `_mr_pipeline_jobs`, `_latest_jobs_by_name`, `gitlab_sharded_hard_eng_prereqs`, `gitlab_mr_failed_jobs`, `gitlab_base_failed_jobs`, `gitlab_blocked_mr`, `carry_gitlab_gate_cache`), `.hooks/update_pr.py` (old GitHub-only `base_blocked` deleted), `.hooks/forge.py` (`gitlab_mr`, `parse_gitlab_mr_url`, `gitlab_origin`, `pr_address`).
Same cause: Earlier `#1224` commits (`5bf599115`, `71308ab8f`, `3d48756e1`, `63738dd2f`) added `base_blocked` for GitHub base-failing checks only (helped base-broken GitHub repos, left GitLab returning `None` unconditionally and deadlocked new-release-only failures). Searched `.hooks/` for every `detect_forge.*gitlab`, `BASE_FIRST`, and `UPDATE_BRANCH` site: `update_pr.next_step`, `update_pr._has_open_update`, `update_pr._publish_pull_request`, `shipping.passed_branch_point`, `stale_updates.py`, `pr_text.py`, and `ci_usage.py` already handle GitLab; `base_blocked` is the only remaining GitLab skip and freshness deadlock owner.
Single source: `update_notices._base_blocked_detail` is the single freshness-exemption judge consumed one-way by `update_notices.base_first_note` and `update_notices.base_blocked` with zero top-level import cycles and zero new direct 2-cycles; `debt_change.verified_update_files` and `debt_change.deleted_path_edits` (with `git_blob_mode` regular-mode enforcement) are shared one-way by `debt_change.update_alone` and `update_notices`; `gitlab_tools._mr_head_target`, `_mr_newest_pipeline_jobs`, and `_latest_jobs_by_name` are the single MR-pipeline job collectors shared by `gitlab_mr_check_state`, `gitlab_mr_failed_jobs`, and `carry_gitlab_gate_cache`; `gitlab_tools.gitlab_sharded_hard_eng_prereqs` and `_uses_default_gitlab_ci` prove managed sharded `.gitlab-ci.yml` prerequisites; base check selection reuses `shipping.origin_repository`, `shipping._push_runs`, `shipping.newest_run`, and `gitlab_ship._pipelines_for_revision`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — coordinator task authorizes planning, independent plan reader review, red-first regression tests, implementation, local verification, and PR body drafting on `fix/base-blocked-gitlab-1298` (holding locally without pushing or opening a PR).

## Acceptance + steps

- [ ] GitLab repair MR targeting base ships ahead of a failing verified `hard-eng/update` MR and refuses mismatched target branches or cross-project MRs → `tests/test_base_blocked.py::test_gitlab_repair_mr_ships_ahead_of_failing_verified_update_mr` + `tests/test_base_blocked.py::test_gitlab_refuses_mismatched_target_or_cross_project_mr` + `tests/test_base_blocked.py::test_gitlab_sharded_pipeline_allows_shard_failure_and_refuses_true_skip`
- [ ] GitHub and GitLab repair PR/MR ships ahead of a failing verified `hard-eng/update` when `origin/<base>` has `hard-eng.debt.json` and passes on an older Hard Eng revision → `tests/test_base_blocked.py::test_github_repair_pr_ships_ahead_of_new_release_upgrade_failure` + `tests/test_base_blocked.py::test_gitlab_repair_mr_ships_ahead_of_failing_verified_update_mr` + `tests/test_base_blocked.py::test_upgrade_allows_scan_empty_debt_deletion_and_base_push_suite_selection`
- [ ] Repair PR/MR ships ahead of a failing verified same-revision `hard-eng/update` when `origin/<base>` passes and has no `hard-eng.debt.json` yet → `tests/test_base_blocked.py::test_repair_ships_ahead_when_base_lacks_debt_file`
- [ ] Existing base-failing check comparison continues to allow a repair PR/MR on GitHub and GitLab and refuses when base passes on a same-revision repair with existing debt → `tests/test_ship_freshness.py::test_shipping_goes_on_when_the_update_pr_fails_only_where_the_base_fails` + `tests/test_ship_freshness.py::test_shipping_still_refuses_when_the_update_pr_fails_a_check_the_base_passes` + `tests/test_base_blocked.py::test_gitlab_same_revision_repair_with_debt_requires_base_failure`
- [ ] Tampered, stale, self-targeted, canceled, allow-failure-only, or skipped-required-check `hard-eng/update` PR/MR stays blocked on both GitHub and GitLab → `tests/test_base_blocked.py::test_tampered_or_invalid_update_refuses_base_blocked` + `tests/test_base_blocked.py::test_github_retries_cancellation_and_explicit_origin_repository` + `tests/test_base_blocked.py::test_valid_waiting_hop_allows_base_blocked` + `tests/test_base_blocked.py::test_real_verified_update_passes_and_amended_install_refuses`
- [ ] `ship_actions.run` still runs `stage_proof` and `pass_review` on GitHub and GitLab repair PR/MRs unblocked by `base_first_note` → `tests/test_base_blocked.py::test_repair_pr_and_mr_still_enforce_ship_gates_and_review`
- [ ] `base_first_note` reports base-failing, missing-debt-file, or newer-revision failure reasons accurately (with base-failing precedence) and directs rerunning `update-pr` (with post-merge refresh steps) after merge → `tests/test_base_blocked.py::test_base_first_note_explains_reason_and_update_pr_rerun`
- [ ] Regression: `base_blocked` skips GitLab unconditionally and refuses new-release-only or first-debt failures when `origin/<base>` passes; `tests/test_base_blocked.py::test_gitlab_repair_mr_ships_ahead_of_failing_verified_update_mr`, `tests/test_base_blocked.py::test_github_repair_pr_ships_ahead_of_new_release_upgrade_failure`, and `tests/test_base_blocked.py::test_repair_ships_ahead_when_base_lacks_debt_file` fail before the fix in `.hooks/update_pr.py`, `.hooks/update_notices.py`, `.hooks/debt_change.py`, and `.hooks/gitlab_tools.py` and pass after it

## Baseline + execution

Result: Passed
Evidence: Base `origin/develop` `687ee7d567dd41972c0ee36d43dad72e625d63dd` has passing `Hard Eng` push CI (`https://github.com/sgaabdu4/hard-eng/actions/runs/49158343535`) and passing `Hard Eng`, `Canary`, `PR text`, and `Release source` PR checks. Local baseline focused suites (`tests/test_ship_freshness.py`, `tests/test_update_freshness.py`, `tests/test_update_pr.py`, `tests/test_update_pr_refusal.py`, `tests/test_update_pr_hygiene.py`, `tests/test_update_runner.py`, `tests/test_gitlab_ship.py`, `tests/test_shipping.py`) passed all 264 tests (`env -u GIT_EDITOR uv run pytest -n auto`).
Execution: Single builder; commit order is (1) Ready plan after independent plan reader check and `check --plan-stage Ready`, (2) red-first failing regression tests in `tests/test_base_blocked.py`, (3) root-cause fix across `.hooks/update_pr.py`, `.hooks/update_notices.py`, and `.hooks/gitlab_tools.py` plus pure-update fixture update in `tests/test_ship_freshness.py` (keeping every changed file <= 1,000 lines), (4) focused pytest, `hook_work.py`, `check --plan-stage Complete`, and `challenge --local` until clean, with Complete plan updated on the final verified commit.

## Risks + recovery

- A loose `base_blocked` exemption could let an attacker bypass Hard Eng freshness (`HE-NO-SWITCH-OFF`) by tampering with `hard-eng/update`, cancelling its CI run, using an `allow_failure` warning job, skipping a required check, downgrading revisions, reusing a stale pre-repair failure after `origin/<base>` moves, or targeting the update PR/MR itself. Recovery: require `origin/hard-eng/update` to match the open PR/MR head SHA, sit directly on current `origin/<base>` tip (`holds(root, tip, head)`), match `rev_base == installed_revision(root)`, contain at least one generated commit and zero merge or non-generated commits (with `RECORD_SUBJECT` limited to `{DEBT_FILE}`), match `update_wrote(..., whole=True)` (proving upstream CI verification, revision ordering via `ordered`, and exact file bytes), hold valid non-waiting pure-update debt if `hard-eng.debt.json` changed, have a real non-canceled non-allow-failure CI failure with zero skipped/allow-failure required checks, and never match the task PR/MR itself; revert the fix commit if needed.
- Adding top-level imports or work to hook modules could regress Stop or pre-push hook budgets. Recovery: keep all new imports lazy inside `update_notices.py` and `gitlab_tools.py` functions that only run during `ship` freshness checks; verify with `hook_work.py --base origin/develop` (`counts head <= base: yes`).

## ux_reference

N/A — no visible UI change; Hard Eng shipping freshness logic and hooks only.

## Verification

Result: Pending
Evidence: Pending — red-first test run, focused pytest suites, `hook_work.py`, local `check --base origin/develop --plan-stage Complete`, and closing `challenge --local` run during build.
E2E: N/A — Hard Eng CLI and hook rules with no user journey; verified via real git repository tests, `check`, and `hook_work.py`.
Real service: N/A — no outside service called.
AI calls: N/A — no AI call added or changed.
Review declined: .hooks/update_notices.py:467 .hooks/update_notices.py:469 upgrade and first-debt paths do not prove the task diff fixes the update failure :: Issue #1298 specifies the three exact conditions (`failed <= on_base`, no base `hard-eng.debt.json`, or older base Hard Eng revision) matching `#1224` because static analysis cannot decide whether a code diff fixes a new-release tool failure without running CI's upgraded toolchain, and `holds(root, tip, head)` limits the exemption to one base commit before `update-pr` must rebuild and re-test `hard-eng/update`.
Review declined: .hooks/update_notices.py:201 .hooks/update_notices.py:223 verify update debt by running a full judge_update scan during ship :: Same-revision first-debt rejection (`rev_update == rev_base`), recordability and `never_recorded` checks, symmetric `changed_gate_keys` / hook-change delta checks, regular-file mode checks, and schedule checks are enforced statically in `.hooks/update_notices.py`; running a full `judge_update` repo scan (`UPDATE_SCAN_SECONDS = 1800` in `.hooks/update_pr.py:54`) inside `ship`'s read-only freshness check is infeasible without running full builds or requiring CI's upgraded toolchains locally (`.agents/skills/he-ship/references/checks.md:38`).
Review declined: .hooks/update_gates.py:67 relocated debt proof forms a transitive cycle update_notices -> debt_update -> update_gates -> update -> update_notices :: `.hooks/update_gates.py` is unchanged from `origin/develop` and the Round-2 direct `update_gates <-> debt_update` cycle is gone; top-level imports have zero cycles and direct 2-cycles match `origin/develop` (`687ee7d`). On `origin/develop`, 212 of 266 hook modules (including `update`, `update_notices`, `update_pr`, `update_runner`, `update_gates`, `debt`, `debt_update`, `debt_change`, `debt_rules`, `ship_actions`, `deliver`, `gate_runner`, and `gate_config`) already form one strongly connected component (`update -> update_notices -> update_pr -> update` and `debt_update -> update_runner -> update_notices` / `ship_actions` / `deliver` all predate this branch), so any caller reachable from `ship_actions.run` or `update.freshness_notice` that reuses `debt_update` rather than duplicating it sits inside that pre-existing SCC unless unrelated core hook modules are refactored out of scope; function-local imports in `.hooks/update_notices.py` are also required to keep `pre-push`/`session`/`guard` hook work counts <= base.
Retro: Pending — will be written at task end before setting Status: Complete.

Delivery target: Merge
Delivery: Pending — required remote proof.
