# Exclude unedited historical Complete plans from pr-text ux_reference checks

Status: Complete

## Outcome + scope

Exclude historical `Status: Complete` plans whose only change is formatting or acceptance test-reference repointing (`plan_tests.plan_text_unchanged`) when `pr-text` validates `ux_reference`, and unify the same exclusion rule across `pr_text.py`, `gitlab_ship.py`, `ship_scope.py`, and `challenge.py`. Non-goals: weakening `ux_reference` checks on added, non-Complete, or edited plans, changing `local_ui_proof.py` browser/look proof rules, or changing PR body size/diagram checks.

## Sources + coverage

Sources: N/A — GitHub issue #796 and the task brief are the only sources; verified directly against `.hooks/pr_text.py`, `.hooks/local_ui_proof.py`, `.hooks/change_size.py`, `.hooks/plan_tests.py`, `.hooks/gitlab_ship.py`, `.hooks/ship_scope.py`, and `.hooks/challenge.py`.
Deliverables: None

## Repository context

Owners:
- `.hooks/plan_tests.py` (`plan_words`, `words_without_acceptance_refs`, `plan_text_unchanged`, and the new `plan_item_unchanged`) owns the rule for unchanged historical plans (moved from `.hooks/change_size.py` to keep `change_size.py` under `HE-FILE-LENGTH`).
- `.hooks/change_size.py` (`unedited_plans`, `reformatted_plans`, `held_text`) reuses `.hooks/plan_tests.py` for local branch plan filtering.
- `.hooks/pr_text.py` (`_plan_reference_problems`, `_ui_form_problems`, `ui_problems`, `pull_problem`, `ready_problem`, `_local_pr_text`, `_local_changed_files`) owns GitHub and local PR text checks.
- `.hooks/gitlab_ship.py` (`_gitlab_before_reader`, `gitlab_mr_text_problem`) owns GitLab MR text checks.
- `.hooks/ship_scope.py` (`plan_in`) owns delivered-stage plan detection.
- `.hooks/challenge.py` (`_edited_complete_plan`, `declined_findings`) owns pre-push challenge plan detection.

Same cause: Earlier fix `c5c07f7a8` ("Treat an old Complete plan that only repoints test names as no plan of the change") helped `local_ui_proof.py` (via `unedited_plans`) and `ship_scope.py` (`plan_in`), but did not cover `pr_text.py` (GitHub remote, local `--body-file`, and GitLab MR callers) or `challenge.py` (`_edited_complete_plan` still used `plan_words` alone, and `declined_findings` read all diffed plans). Searched every caller of `plans_reference_problem`, `reference_problem`, `is_plan_path`, `unedited_plans`, `plan_text_unchanged`, and `plan_words` across `.hooks/`; all affected callers are updated together here.
Single source: Unchanged historical plan detection lives only in `.hooks/plan_tests.py` (`plan_text_unchanged` and `plan_item_unchanged`, re-exported by `.hooks/change_size.py`). Searched `.hooks/` for copies: `.hooks/challenge.py` had a `plan_words` copy in `_edited_complete_plan`, and `.hooks/ship_scope.py` duplicated item status/rename lookup in `plan_in`; both now call `.hooks/plan_tests.py`, and `.hooks/pr_text.py` and `.hooks/gitlab_ship.py` share `_ui_form_problems` calling `plan_item_unchanged`.

## Decisions + authorization

Blockers: None
Handoff: None
Authority: Autonomous: the coordinator brief authorized fixing GitHub issue #796 on a worktree branch and opening a PR to `develop` without merging.
- Review declined: .hooks/plan_tests.py:221 final-arrow tail masking :: outside the documented `<behavior> → <proof>` acceptance heuristic; after the final `→` on a checkbox row, distinguishing a prose-embedded proof reference (such as `features/capture-freshness/PLAN.md:88` `refuse; <test> still refuses`) from an unarrowed second requirement (`; the smoke job must run <test>`) requires natural-language semantics and contradicts round 4's finding. Superseded by #987 (`features/repoint-backtick/PLAN.md`): every name that the missing-test check reads may now repoint, the other words stay strict, and a new name must exist.
- Review declined: .hooks/plan_tests.py:212 inter-arrow proof reference after prose :: outside the documented `<behavior> → <proof>` acceptance heuristic; between two arrows, distinguishing explanatory proof prose (`(proved by <test>)`) from requirement prose (`(runs <test> in smoke)`) requires natural-language semantics, and keeping unmatched inter-arrow prose strict fails closed rather than bypassing `ux_reference` or `challenge`; all 1,643 real post-arrow test references across repository plans already pass. Superseded by #987 (`features/repoint-backtick/PLAN.md`): every name that the missing-test check reads may now repoint, the other words stay strict, and a new name must exist.

## Acceptance + steps

- [x] Remote GitHub `pr-text` (`pr_text_command`, `event_problem`, and `ready_problem`) excludes a historical `Status: Complete` plan with only acceptance test-ref updates (or renames with test-ref updates) beside an active UI plan, without querying base contents for added plans → `tests/test_repointed_old_plans.py::test_pr_text_remote_excludes_repointed_historical_complete_plan_beside_active_ui_plan`.
- [x] Remote GitHub `pr-text` resolves `merge_base_commit.sha` via `/compare/` once per PR so target-branch edits to an old plan after the branch point do not falsely reject a test-ref-only repoint, and fails closed when `/compare/` fails or lacks `merge_base_commit.sha` → `tests/test_repointed_old_plans.py::test_pr_text_remote_reads_historical_plan_from_merge_base_when_base_tip_diverged` and `tests/test_repointed_old_plans.py::test_pr_text_remote_fails_closed_when_compare_cannot_resolve_merge_base`.
- [x] Acceptance test-ref normalization masks every test name that the missing-test check reads, before or after each clause's `→` arrow (handling multi-clause semicolon rows as well as trailing prose), and a changed word on the row is still caught; this supersedes the first rule here, which kept a name before an arrow strict (#987, `features/repoint-backtick/PLAN.md`) → `tests/test_repointed_old_plans.py::test_every_test_name_on_a_row_repoints_and_its_words_stay_strict`.
- [x] Local `pr-text --body-file` excludes a test-ref-only historical `Status: Complete` plan matching `local_ui_proof.py`, while still refusing prose edits, added not-applicable Complete plans, non-Complete plans, and `UI appearance: unchanged` with no active plan → `tests/test_repointed_old_plans.py::test_pr_text_local_body_file_excludes_repointed_historical_complete_plan_and_keeps_strict_guards`.
- [x] Remote `pr-text` still refuses real prose edits, `Ready`→`Complete` edits, format-only non-Complete plans, added not-applicable plans, non-plan files renamed to plan paths, missing/unreadable base copies, and `UI appearance: unchanged` when only unedited historical plans exist → `tests/test_repointed_old_plans.py::test_pr_text_remote_strict_guards_catch_edited_added_non_complete_missing_base_and_no_active_plan`.
- [x] GitLab `gitlab_mr_text_problem` excludes a test-ref-only historical `Status: Complete` plan and fails closed on edited plans or missing base SHA → `tests/test_repointed_old_plans.py::test_gitlab_mr_text_excludes_repointed_historical_complete_plan_and_enforces_strict_guards`.
- [x] Pre-push `challenge` (`enforce_push_challenge` and `declined_findings`) ignores modified or renamed test-ref-only historical `Status: Complete` plans while still catching real edits → `tests/test_repointed_old_plans.py::test_push_challenge_and_declined_findings_ignore_repointed_historical_complete_plan`.

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`4fb525bc7`), `uv sync --locked && uv run --no-sync pytest tests/test_pr_text.py tests/test_repointed_old_plans.py tests/test_local_ui_proof.py tests/test_gitlab_ship.py tests/test_pre_push_challenge_and_speed.py tests/test_ui_visible.py tests/test_ui_native_set.py tests/test_ui_quality.py` passed (398 passed).
Execution: One builder in an isolated worktree: wrote red repro tests first, implemented `plan_item_unchanged` and updated `pr_text.py`, `gitlab_ship.py`, `ship_scope.py`, and `challenge.py`, then ran focused suites, static/quick/Complete checks, and `challenge`.

## Risks + recovery

Comparing full head and base blobs (`read_before` at `base_sha` or local git refs) avoids patch-truncation bypasses and fails closed whenever base content is missing or unreadable. Only `Status: Complete` historical plans (`complete_only=True` in `pr_text.py`) are ever excluded; added, copied, non-Complete, and edited plans stay judged, and an empty active plan list still runs `reference_problem("", visible, body, note)`. Recovery: revert the merge commit on `develop`.

## ux_reference

N/A — Python hook logic in `.hooks/` has no user interface.

## Verification

Result: Passed
Evidence: Escaped-bug red proof on unpatched `origin/develop` (`4fb525bc7`): `uv run --no-sync pytest tests/test_repointed_old_plans.py --tb=short` failed 5/9 tests (remote `pr-text`, local `--body-file`, and GitLab `gitlab_mr_text_problem` failed with the not-applicable `ux_reference` refusal; remote `only-historical-unchanged-plan-no-active` silently passed; `enforce_push_challenge` raised `has no independent review`). After round-1 implementation: focused 12-file suite passed 610/610 and extra plan-ownership/UI-evidence suite passed 194/194. Round-1 `challenge` (Codex at `d370bdaf6`) reported 3 findings (GitHub merge-base vs base tip, `normalize_acceptance_line` pre-arrow masking, and renamed historical plans in `challenge.py`); each failed red first (`3 failed, 8 passed`) and passed after repair (`419 passed`). Round-2 `challenge` (Codex at `78d6d1020`) reported 2 findings (fail closed on `/compare/` failure, and multi-arrow rows); each failed red first (`2 failed, 10 passed`) and passed (`466 passed`). Round-3 (`9c7955c1f`), round-4 (`186c8e764`), and round-5 (`0a73c782f`) findings refined `normalize_acceptance_line` into `_leading_proof_span` (ending inter-arrow proof runs at `;`) + `_normalize_final_tail` and recorded two explicit `Review declined:` heuristic boundaries; verified against all 1,643 real post-arrow test references in repository plans (0 missed) and pre-arrow/inter-arrow edit attacks, with tests, `--quick`, and `--static` green.
E2E: N/A — CLI and hook logic with no interactive UI journey; tests exercise real git repositories, `pr_text_command`, `event_problem`, `ready_problem`, `gitlab_mr_text_problem`, and `enforce_push_challenge`.
Real service: Passed — GitHub: read-only `gh api -H "Accept: application/vnd.github.raw" "repos/sgaabdu4/hard-eng/contents/features/update-race/PLAN.md?ref=4fb525bc7"` returned the raw `Status: Complete` plan text, the same endpoint for `features/nonexistent-796/PLAN.md?ref=4fb525bc7` returned HTTP 404 (matching our fail-closed `None` path), and `gh api "repos/sgaabdu4/hard-eng/compare/main...develop"` returned `merge_base_commit.sha` (`655725a0a4e2eccc1094de563fedc99cd7fe48b1`, status `diverged`); no GitLab test instance is configured in this environment, so GitLab `gitlab_raw_file` uses the unchanged pre-existing endpoint format.
Retro: Escaped bug #796 happened because `pr_text.py` and `challenge.py` did not share `plan_text_unchanged` when judging changed plan files; moved the shared comparison helpers into `.hooks/plan_tests.py` (`plan_item_unchanged` and `plan_text_unchanged`) and wired every caller (`tests/test_repointed_old_plans.py::test_pr_text_remote_excludes_repointed_historical_complete_plan_beside_active_ui_plan` and siblings). Local checks caught ruff formatting, `SIM102`, `C901`, pyrefly typing, `HE-FILE-LENGTH` on `.hooks/change_size.py`, and plan-text formatting; existing mechanical gates caught every item immediately. Round-1 and round-2 `challenge` reviews caught five subtler edge cases: GitHub merge-base vs base tip, failing closed when `/compare/` cannot resolve merge-base (`tests/test_repointed_old_plans.py::test_pr_text_remote_fails_closed_when_compare_cannot_resolve_merge_base`), pre-arrow and multi-clause normalization (superseded by #987, `features/repoint-backtick/PLAN.md`: a name before an arrow now repoints, and the words of the row stay strict, as `tests/test_repointed_old_plans.py::test_every_test_name_on_a_row_repoints_and_its_words_stay_strict` holds), and renamed historical plans in `challenge.py` (`tests/test_repointed_old_plans.py::test_push_challenge_and_declined_findings_ignore_repointed_historical_complete_plan`); each now has a regression test.

Delivery target: Merge
Delivery: Pending — quick/static/Complete checks, local `challenge`, PR to `develop`, and CI.
