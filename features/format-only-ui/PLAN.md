# Format-only changes are not visible UI changes

Status: Ready

## Outcome + scope

Refs #1414. The local UI evidence check does not count a UI file whose change only a formatter made. Every other visible change still fails as before.
Journeys: Push a branch whose UI files only changed by a Biome reformat, with a plan whose `ux_reference` is N/A.

## Sources + coverage

Sources: [Issue #1414](https://github.com/sgaabdu4/hard-eng/issues/1414) read in full, and the coordinator's brief.
Reviewer: N/A — one short source.
Deliverables: None.

- Format-only reformat: In scope — a file whose base text, run through the project's Biome format gate, equals its head text, is not visible.
- Changed text in a reformat: In scope — any changed string, JSX text, attribute or style value keeps the file visible.
- No formatter: In scope — a file that no Biome scope formats stays visible.
- Normal path cost: In scope — the formatter runs only after the check finds a problem.
- Dart and Swift formatters: Out of scope — the report is a Biome reformat; these files stay visible.
- PR text and ship checks: Out of scope — the update PR skips CI PR text, and the update path calls neither check.

## Repository context

Owners: `.hooks/local_ui_proof.py` owns the local check that pre-push, `check` and the look step call. `.hooks/update_gates.py` owns the Biome scopes of the format gate and the formatter run. `.hooks/update_runner.py` owns the throwaway worktree.
Same cause: `.hooks/ui_proof.py` decides visibility from the diff lines only. A joined union type or a quote change in a `.tsx` file is a changed markup line, so it counts.
Single source: The Biome scopes come from `biome_scopes` and the run from `format_biome_scopes`, as in the formatter update of #1354. Biome comes from the shared tool store through `provision_batch`.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: The coordinator's brief authorizes the plan, the red test commit and the fix commit. The coordinator controls review, push and publication.

## Acceptance + steps

- [ ] Regression: a Biome-only reformat of a UI file on a plan with an N/A `ux_reference` passes the local check. `tests/test_format_only_ui.py::test_a_formatter_only_reformat_is_not_a_visible_change` covers a joined union type and a quote change.
- [ ] The same reformat with one changed JSX text character still fails. `tests/test_format_only_ui.py::test_a_reformat_with_changed_jsx_text_is_still_visible`.
- [ ] A reformat of a file type that Biome does not format stays visible. `tests/test_format_only_ui.py::test_a_file_that_biome_does_not_format_stays_visible`.
- [ ] A check that passes never starts the formatter. `tests/test_format_only_ui.py::test_a_passing_check_never_runs_the_formatter`.
- [ ] HE Learn escaped-bug step: the regression test above names the escaped case.

## Baseline + execution

Result: Passed
Evidence: The branch starts from origin/develop dfe50f6079. Hard Eng and Canary passed on that commit in CI.
Execution: One builder. Plan commit, then the red tests commit, then the fix commit. Then focused tests, hook work on all entries, and the Complete gate.

## Risks + recovery

The formatter can be missing, fail or run too long. Then the file stays visible and the first problem is reported unchanged. The run uses a throwaway worktree of HEAD and never writes in the checkout.

## ux_reference

N/A — this change has no screen or interaction design.

## Verification

Result: Pending
Evidence: Pending.
E2E: Pending.
Real service: N/A — the check calls no outside service.
AI calls: N/A — the check is deterministic.
Retro: Pending.

Delivery target: Merge
Delivery: Pending — PR checks and merge on develop.
