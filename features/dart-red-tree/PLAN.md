# The pre-fix run of a Dart regression test can start in a Flutter project

Status: Draft
Hotfix: "You plan and build one hotfix for Hard Eng (public repo sgaabdu4/hard-eng). A project waits on it." — the coordinator's brief for #1474, 17 Dec
Follow-up: features/red-tree-ignored-files/PLAN.md

## Outcome + scope

The pre-fix tree of a Dart regression test gets `.dart_tool/package_graph.json` and each git-ignored build_runner and gen-l10n file whose source in the tree equals the source in the checkout, so the test runs on the pre-fix code; a run that cannot start is refused with "could not start", the tool's first error line and each generated file that was not copied. Non-goals: running the project's code generation in the tree, ignored files that no generator writes, and the other languages (all in the follow-up plan).
Journeys: N/A — Hard Eng has no app screens; the change is in the regression proof of the full check.

## Sources + coverage

Sources: [Issue #1474](https://github.com/sgaabdu4/hard-eng/issues/1474) with its comment, read in full; [Issue #1291](https://github.com/sgaabdu4/hard-eng/issues/1291) with its comment, read in full; the coordinator's brief for #1474 of 17 Dec and its message of 17 Dec, read in full
Reviewer: Pending — the coordinator owns the second reader; this builder starts no subagent
Deliverables: None

- Issue #1474 cause 1 and brief R1, `package_graph.json` beside `package_config.json`: In scope — Regression: the pre-fix tree gets `package_graph.json` beside `package_config.json`, and a project with no graph file gets none
- Issue #1474 cause 2, brief R2 and the coordinator's message, build_runner parts and gen-l10n output in the tree: In scope — Regression: the pre-fix tree gets each ignored build_runner and gen-l10n file whose source matches, and lists each one whose source differs
- Issue #1474 suggestion, a generated file must match the pre-fix source that drives it: In scope — Regression: the pre-fix tree gets each ignored build_runner and gen-l10n file whose source matches, and lists each one whose source differs
- Issue #1474 suggestion and brief R3, "could not start" apart from "ran and passed": In scope — Regression: a Dart run that cannot start is refused with "could not start", the tool's first error line and the generated files not copied
- Brief R3, never weaker: In scope — A loader error is never a red verdict, and a Dart test that passes is still refused as a pass
- Brief R4, no copy escapes the tree or writes into the main checkout: In scope — Regression: the pre-fix tree gets each ignored build_runner and gen-l10n file whose source matches, and lists each one whose source differs
- Brief R5, the same cause in the other languages: In scope — the `Same cause:` line names each place and the follow-up plan owns it
- Brief limits, hooks no slower: In scope — Logic: `hook_work.py --base origin/develop` reads "counts head <= base: yes" for each entry
- Issue #1291, generated code order in update PRs: In scope — read for the decision on generated code; the update PR path is not changed

## Repository context

Owners: `.hooks/regression_red.py` (`_copy_dart_package_config`, `prepare_deps`, `_run_group`, `_run_one_target`: the pre-fix tree); `.hooks/ship_actions.py` (`written_by_generator`, `_same_bytes`: which ignored Dart files a tool writes); `.hooks/regression_reports.py` (`judge_outcome`: the refusal text); `.hooks/dart_test_report.py` (`unstructured_reason`: the tool's own words when no test ran).
Same cause: the pre-fix tree is a `git worktree add` with hooks off, so it holds tracked files only. Searched `prepare_deps` and its callers for each language. Other places: ignored Dart files that no generator writes but a test imports (`link_local_files` copies them into new task worktrees, not into this tree); ignored generated Python modules, such as a version file that a build backend writes; ignored generated JavaScript or TypeScript sources outside `node_modules`; ignored generated Swift sources. A part whose own source the fix changes needs the project's code generation in the tree. `features/red-tree-ignored-files/PLAN.md` owns all of them. Earlier fix: #1291 item 2 runs `generated` gates first in update PRs; it helped there, and this tree never ran them.
Single source: which ignored Dart files a generator writes → `ship_actions.written_by_generator`, split so the gen-l10n part is `ship_actions.localization_output`; byte equality → `ship_actions._same_bytes`; the tool's own words → `dart_test_report.plain_lines`, shared with `unstructured_reason`; safe copy → `regression_red.overlay_entry` and `safe_dest`.

## Decisions + authorization

Blockers: None
Decision: R2 takes (a), copy. Cost: one `git ls-files` per Dart package, two more per gen-l10n package, file reads and no tool start. Option (b) starts the project's code generation: build_runner (one `dart` process that compiles and starts its build script) and `flutter gen-l10n` (one `flutter` process), for each pre-fix tree; the Dart template has no `generated` gate, so many projects give (b) no command. Seconds for both are measured after the hold, on a copy of an installed project, and recorded in Verification.
Decision: a build_runner output `<dir>/<stem>.<kind>.dart` matches when the tree's `<dir>/<stem>.dart` has the same bytes as the checkout's; that file holds the `part` line. A gen-l10n output matches when the tracked `l10n.yaml` and `.arb` files of its package are the same list with the same bytes in both. A file under `.dart_tool` or `build` is never copied.
Decision: when the source differs, the file is not copied; the run most often cannot start, and the refusal names each such file and its source, so it does not blame the test. A fix that changes the file that holds the `part` line is then refused until the follow-up plan runs code generation for that case.
Decision: a generator may also read other files, such as a type that a field names; the check reads only the file that holds the `part` line. A stale copy most often fails to compile, a loader error is never a red verdict, so the proof is never weaker.
Decision: branch `fix/dart-red-tree-1217` from `origin/develop`, as the coordinator's brief says; `AGENTS.override.md` names `hotfix/<slug>` from `main` for a hotfix, so the coordinator picks the release path.
Decision: the hotfix stays within 6 changed files and 200 changed lines; plan files do not count.
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
Hosts: the full check runs in every host and in CI.

## Acceptance + steps

- [ ] Regression: the pre-fix tree gets `package_graph.json` beside `package_config.json`, and a project with no graph file gets none → `tests/test_regression_red_dart_tree.py::test_the_pre_fix_tree_gets_the_dart_package_graph`, fixed in `.hooks/regression_red.py`
- [ ] Regression: the pre-fix tree gets each ignored build_runner and gen-l10n file whose source matches, and lists each one whose source differs → `tests/test_regression_red_dart_tree.py::test_the_pre_fix_tree_gets_generated_dart_files_whose_source_matches`, fixed in `.hooks/regression_red.py` and `.hooks/ship_actions.py`
- [ ] Regression: a Dart run that cannot start is refused with "could not start", the tool's first error line and the generated files not copied → `tests/test_regression_red_dart_tree.py::test_a_dart_run_that_cannot_start_names_the_tool_error`, fixed in `.hooks/regression_reports.py`, `.hooks/dart_test_report.py` and `.hooks/regression_red.py`
- [ ] A loader error is never a red verdict, and a Dart test that passes is still refused as a pass → `tests/test_regression_red_dart_tree.py::test_a_dart_run_that_cannot_start_names_the_tool_error`
- [ ] The other languages keep "did not run and fail" → `tests/test_regression_red.py`, `tests/test_regression_red_round12.py`
- [ ] Logic: `hook_work.py --base origin/develop` reads "counts head <= base: yes" for each entry → N/A — measured with `hook_work.py`, recorded in Verification
- [ ] Logic: the first error line and the copied files agree with a real Flutter 3.50 run on a fixture for both causes → N/A — compared by hand after the hold, recorded in Verification

## Baseline + execution

Result: Passed
Evidence: develop d5d898f6e5 passed CI (Hard Eng run 50061587995, Canary run 50061588213)
Execution: one builder in this worktree; plan, then the three failing tests, then one fix commit each for R1, R2 and R3; no run until the coordinator's "resume"; then the tests, `hook_work.py --base origin/develop`, the real Flutter compare and `challenge`; Complete with `--base origin/develop`.

## Risks + recovery

- A stale generated file that compiles could change what the pre-fix code does. The part source check covers the common generators; recovery: revert the hotfix, and the follow-up plan runs code generation instead.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending — the build records it
E2E: N/A — full check logic; the tests run the real tree preparation on a git worktree.
Real service: N/A — the proof reads local files and calls no service.
AI calls: N/A — no AI or paid-media call.
Retro: Pending — the build runs it

Delivery target: PR
Delivery: Pending — required remote proof.
