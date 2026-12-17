# Format-only changes are not visible UI changes

Status: Complete

## Outcome + scope

Refs #1414. The local UI evidence check, the challenge start, `ship --status` and `look prepare` do not count a UI file whose change only the project's Biome formatter made. Every other visible change still counts as before. The update proof rebuild inside `check` plans under the gate's own command limit, so a slow formatter cannot leave an update unproven; the installer's own plan keeps its 60 s limit and 45 s formatter budget.
Refs #1418. The bump judge reads `overrides`, `resolutions` and `pnpm.overrides` in `package.json`, so a version-only edit there counts as a dependency bump; an added, removed or renamed key, or a version that turns into an object, still needs a plan.
Refs #1420. A pub lock hash that gains or loses its quotes on a version move is part of the bump.
Journeys: Push a branch whose UI files only changed by a Biome reformat, with a plan that gives no UX reference.

## Sources + coverage

Sources: [Issue #1414](https://github.com/sgaabdu4/hard-eng/issues/1414) and [issue #1418](https://github.com/sgaabdu4/hard-eng/issues/1418) and [issue #1420](https://github.com/sgaabdu4/hard-eng/issues/1420) read in full, and the coordinator's brief.
Reviewer: N/A — one short source.
Deliverables: None.

- Format-only reformat: In scope — a Biome-only reformat of a UI file
- Changed text in a reformat: In scope — The same reformat with one changed JSX text character still fails.
- No formatter: In scope — A reformat of a file type that Biome does not format stays visible.
- Normal path cost: In scope — A check that passes never starts the formatter.
- Dart and Swift formatters: Proposal — Dart and Swift reformats stay visible, because the report is a Biome reformat and only the Biome format gate is read; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- Local PR text, ship and mock first: In scope — and ship skip a format-only reformat and still judge one changed JSX text character.
- Overrides in the bump judge: In scope — beside a dependency bump, and a nested npm override leaf, count as a bump (#1418).
- Pub lock hash quotes in the bump judge: In scope — A pub lock hash that gains or loses its quotes when its entry's version moves counts as a bump
- CI PR text: Proposal — the CI `pr-text` check keeps reading GitHub's file list with no project formatter, and keeps skipping the update branch; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Repository context

Owners: `.hooks/local_ui_proof.py` owns the local check that pre-push, `check` and the look step call, and `shown_context`, the one filter that the push check, `look_first` in `.hooks/challenge_host.py` (challenge start and `ship --status`) and `head_evidence` in `.hooks/ui_needs.py` (`look prepare`) share. `.hooks/update_gates.py` owns the Biome scopes of the format gate and the formatter run. `.hooks/update_runner.py` owns the throwaway worktree. `.hooks/update.py` (`update_plan`) runs setup's plan under the limit its caller sets; `.hooks/update_gates.py` (`base_plan`, `formatter_deadline`) gives the proof rebuild the gate limit; `setup.py` reads the formatter deadline from it.
Same cause: `.hooks/ui_proof.py` decides visibility from the diff lines only. A joined union type or a quote change in a `.tsx` file is a changed markup line, so it counts. Every reader that turns changed UI files into a verdict now asks `format_only_names` in `.hooks/local_ui_proof.py` once a visible file would make it act: the push check (`.hooks/local_ui_proof.py:470`), the challenge start and `ship --status` (`.hooks/challenge_host.py:184`), `look prepare` (`.hooks/ui_needs.py:372`), mock first (`.hooks/plan_order.py:403`), local `pr-text` (`.hooks/pr_text.py:549`), and ship on GitHub and GitLab (`.hooks/ship_scope.py:613`, `.hooks/gitlab_ship.py:680`). The proof rebuild shared the installer's fixed 45 s formatter budget (`setup.py`, `STARTED + 45`), so on a busy machine `check` printed `could not prove the update` and judged the updater commit as ordinary changes. Left alone: `.hooks/local_ui_proof.py:171` judges uncommitted edits against HEAD only for capture freshness, after a visible file already needs captures; the CI `pr-text` path (`.hooks/pr_text.py:783` from `ui_problems`) reads GitHub's file list with no project formatter and skips the update branch.
Single source: The Biome scopes come from `biome_scopes` and the run from `format_biome_scopes`, as in the formatter update of #1354. Biome comes from the shared tool store through `provision_batch`.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: The coordinator's brief authorizes the plan, the red test commit and the fix commit, and the joined #1418 and #1420 commits. The coordinator controls review, push and publication.

## Acceptance + steps

- [x] Regression: a Biome-only reformat of a UI file on a plan with an N/A `ux_reference` passes the local check. `tests/test_format_only_ui.py::test_a_formatter_only_reformat_is_not_a_visible_change` covers a joined union type and a quote change.
- [x] The same reformat with one changed JSX text character still fails. `tests/test_format_only_ui.py::test_a_reformat_with_changed_jsx_text_is_still_visible`.
- [x] A reformat of a file type that Biome does not format stays visible. `tests/test_format_only_ui.py::test_a_file_that_biome_does_not_format_stays_visible`.
- [x] A check that passes never starts the formatter. `tests/test_format_only_ui.py::test_a_passing_check_never_runs_the_formatter`.
- [x] The base text is formatted with the head's Biome config, not the base's. `tests/test_format_only_ui.py::test_the_base_text_is_formatted_with_the_heads_formatter_config` has the old config at the base and the new config at the head.
- [x] The challenge start prints no look line, `ship --status` lists no `look` step, and `look prepare` asks for no route on a format-only branch; all readers share one formatter run. `tests/test_format_only_ui.py::test_the_challenge_start_asks_for_no_look_on_a_format_only_branch`, `tests/test_format_only_ui.py::test_ship_status_lists_no_look_step_on_a_format_only_branch`, `tests/test_format_only_ui.py::test_look_prepare_asks_for_no_route_on_a_format_only_branch` and `tests/test_format_only_ui.py::test_every_reader_reuses_one_formatter_run`; `tests/test_format_only_ui.py::test_a_text_change_in_a_reformat_still_asks_for_look_at_the_challenge_start` keeps a text change visible.
- [x] Mock first, local `pr-text` and ship skip a format-only reformat and still judge one changed JSX text character. `tests/test_format_only_ui.py::test_mock_first_skips_a_format_only_reformat`, `tests/test_format_only_ui.py::test_mock_first_still_judges_a_reformat_with_changed_jsx_text`, `tests/test_format_only_ui.py::test_local_pr_text_asks_no_screen_evidence_for_a_format_only_reformat`, `tests/test_format_only_ui.py::test_local_pr_text_still_asks_screen_evidence_for_changed_jsx_text`, `tests/test_format_only_ui.py::test_ship_asks_no_screen_evidence_for_a_format_only_reformat` and `tests/test_format_only_ui.py::test_ship_still_asks_screen_evidence_for_changed_jsx_text`.
- [x] The proof rebuild plans under the gate limit and its formatter is not stopped at 45 s; the installer's plan keeps 60 s and still stops a slow formatter at 45 s. `tests/test_update_proof_limit.py::test_the_proof_rebuild_plans_under_the_gate_limit`, `tests/test_update_proof_limit.py::test_a_caller_sets_the_plan_limit_and_setup_reads_it`, `tests/test_update_proof_limit.py::test_a_slow_formatter_in_the_proof_rebuild_is_not_stopped_at_45_seconds`, `tests/test_update_proof_limit.py::test_the_installers_plan_keeps_its_sixty_second_limit` and `tests/test_update_proof_limit.py::test_a_slow_formatter_in_the_installers_plan_still_stops_at_45_seconds`.
- [x] A version-only edit under npm `overrides`, yarn `resolutions` or `pnpm.overrides` beside a dependency bump, and a nested npm override leaf, count as a bump (#1418). `tests/test_dependency_versions.py::test_a_version_only_bump_needs_no_plan_from_anyone` cases "npm overrides beside dependencies", "yarn resolutions beside dependencies", "pnpm overrides beside dependencies" and "nested npm overrides leaf".
- [x] An added, removed or renamed overrides key, or an overrides version replaced by an object, still needs a plan (#1418). `tests/test_dependency_versions.py::test_a_bump_that_adds_removes_or_touches_more_still_needs_a_plan` cases "added overrides key", "removed overrides key", "renamed overrides key" and "overrides version replaced by an object".
- [x] A pub lock hash that gains or loses its quotes when its entry's version moves counts as a bump; the same quote change at an unchanged version, and a version that changes its quotes with a bump, still need a plan (#1420). `tests/test_dependency_versions.py::test_a_lock_bump_with_its_urls_and_hashes_needs_no_plan` cases "pub hash gains quotes" and "pub hash loses quotes"; `tests/test_dependency_versions.py::test_a_lock_change_beyond_versions_needs_a_plan` cases "pub hash gains quotes at the same version", "pub hash loses quotes at the same version" and "pub version that changes its quotes with a bump".
- [x] A file is judged format-only only against a real base before the head: a point equal to the head, an empty point or a point that names no commit gives no format-only file and starts no formatter, a file unchanged since the point is not format-only, and a file added on the branch stays visible. `tests/test_format_only_ui.py::test_a_point_equal_to_the_head_finds_no_format_only_file`, `tests/test_format_only_ui.py::test_a_point_that_names_no_commit_finds_no_format_only_file`, `tests/test_format_only_ui.py::test_a_file_unchanged_since_the_point_is_not_format_only`, `tests/test_format_only_ui.py::test_a_file_added_on_the_branch_stays_visible`, `tests/test_format_only_ui.py::test_the_local_readers_keep_every_file_when_the_point_is_the_head` and `tests/test_ui_capture_match.py::test_unchanged_pair_uses_pr_base_sha_after_merge`.
- [x] When ship's retry also fails, it raises its own refusal, which names only the files that really changed, the same files that local `pr-text` names; a refusal about no file reads the same after the retry; a missing base keeps every file and starts no formatter. `tests/test_format_only_ui.py::test_the_retry_refusal_is_raised_when_the_retry_also_fails`, `tests/test_format_only_ui.py::test_ship_and_local_pr_text_name_only_the_really_changed_file`, `tests/test_format_only_ui.py::test_a_refusal_about_no_file_reads_the_same_after_the_retry` and `tests/test_format_only_ui.py::test_a_missing_base_keeps_every_file_and_starts_no_formatter`.
- [x] HE Learn escaped-bug step: `tests/test_format_only_ui.py::test_a_formatter_only_reformat_is_not_a_visible_change` names the escaped case.

## Baseline + execution

Result: Passed
Evidence: The branch starts from origin/develop c641489064. Hard Eng and Canary passed on that commit in CI.
Execution: One builder. Plan commit, then the red tests commit, then the fix commit. Then focused tests, hook work on all entries, and the Complete gate.

## Risks + recovery

The formatter can be missing, fail or run too long. Then the file stays visible and the first problem is reported unchanged. The run uses a throwaway worktree of HEAD and never writes in the checkout.

## ux_reference

N/A — this change has no screen or interaction design.

## Verification

Result: Passed
Evidence: Both regressions failed before the fix and named `src/App.tsx` as visible. The 3 reader tests, and then the mock first, local `pr-text` and ship tests, failed before their fixes. The 16 tests in `tests/test_format_only_ui.py` pass. The 38 test files that use a changed hook module pass (1,156 tests). Real Biome 2.6.11 and the check agree on 6 of 6 hand inputs: a union join with a quote change, a JSX text change, a CSS reformat, a CSS value change, a LESS reformat and an attribute change. CI found that a merged PR whose base data has no commit compared every file with itself; `tests/test_ui_capture_match.py::test_unchanged_pair_uses_pr_base_sha_after_merge` failed and the new point tests failed before the fix. Tests picked by module and entry point: every file in `tests/` that names `shipping`, `ship_scope`, `ui_proof`, `local_ui_proof`, `plan_order`, `ui_quality`, `ui_capture` or `format_only`, or calls `verify(`, `ui_evidence(`, `look_first`, `mock_first`, `local_body_problems` or `head_evidence`, run with Biome installed: 188 files in two halves passed before the review fix (4,058 and 2,830 tests). The review then found that ship's first refusal still counted the format-only files; the new retry tests failed before that fix. After it, `tests/test_format_only_ui.py` and `tests/test_ui_capture_match.py` pass (112 tests), and the 58 test files that reach ship's retry through `shipping.verify`, the ship command, `ship_scope._ui_evidence` or `gitlab_ship._verify_gitlab_files` pass (2,425 tests).
E2E: Passed — on a sealed copy of an installed project's held update branch, its installed hooks refused the push and named 12 UI files. With these hooks all 12 files are format-only, and the check, the challenge start, `ship --status` and `look prepare` ask for nothing, with one formatter run. With these hooks committed on that branch, its real pre-push hook passed a dry-run push to a local remote. On a sealed copy, the installer with these hooks and its own 60 s and 45 s limits built the update branch in 73 s, and `check --base` on that branch, in local and CI mode, proved the update and left out freshness. `tests/test_dependency_versions.py` passes (99 tests); on the copy, an installed project's dependency repair of 27 files has 26 version-only files under the joined judge; the last one, a lock file, adds packages.
Real service: N/A — the check calls no outside service.
AI calls: N/A — the check is deterministic.
Retro: `tests/test_format_only_ui.py::test_a_formatter_only_reformat_is_not_a_visible_change` covers the escaped case. Dart, Swift and the CI PR text check still count reformatted files as visible.

Delivery target: Merge
Delivery: Pending — required remote proof.
