# The pre-fix run of a Dart regression test can start in a Flutter project

Status: Draft

## Outcome + scope

The pre-fix tree of a Dart regression test gets `.dart_tool/package_graph.json`, a copy of each git-ignored build_runner or gen-l10n file whose source in the tree equals the checkout's, and a new build of each one whose source differs, made by the project's own build_runner or `flutter gen-l10n`, so the test runs on the pre-fix code; a tree that cannot be made, or a run that cannot start, is refused with "could not start" and the tool's first error line. Non-goals: ignored files that no generator writes, and the other languages.
Journeys: N/A — Hard Eng has no app screens; the change is in the regression proof of the full check.

## Sources + coverage

Sources: [Issue #1474](https://github.com/sgaabdu4/hard-eng/issues/1474) with its comment, read in full; [Issue #1291](https://github.com/sgaabdu4/hard-eng/issues/1291) with its comment, read in full; the coordinator's brief for #1474 of 17 Dec, its facts message and its ruling on plan eb333b7763 (R6 to R11), read in full
Reviewer: Pending — the coordinator starts the second reader on this plan commit; this builder starts no subagent
Deliverables: None

- Issue #1474 cause 1 and brief R1, `package_graph.json` beside `package_config.json`: In scope — Regression: the pre-fix tree gets `package_graph.json` beside `package_config.json`, and a project with no graph file gets none
- Issue #1474 cause 2, brief R2, the coordinator's facts message and ruling R6, a copy of each generated file whose source matches: In scope — Regression: the pre-fix tree gets a copy of each ignored build_runner and gen-l10n file whose source matches, and starts no tool
- Ruling R7 and R8, a generated file whose source differs is made in the tree and never copied: In scope — Regression: the pre-fix tree makes each ignored build_runner and gen-l10n file whose source differs, with `flutter gen-l10n` first, then build_runner with one build filter for each output, then the copies
- Ruling R7, decide from the project's own files, lazy, one count of process starts for each case: In scope — Regression: the pre-fix tree makes each ignored build_runner and gen-l10n file whose source differs, with `flutter gen-l10n` first, then build_runner with one build filter for each output, then the copies
- Ruling R7 and R10, a generator that fails, stops at the time limit or is not listed is refused, never red: In scope — Regression: a generator that fails, stops at the time limit or is missing refuses each test of its package with "could not start", the generator's name and its first error line, and no test runs
- Issue #1474 suggestion and brief R3, "could not start" apart from "ran and passed": In scope — Regression: a Dart run that cannot start is refused with "could not start" and the tool's first error line
- Brief R3, never weaker: In scope — A loader error is never a red verdict, and a Dart test that passes is still refused as a pass
- Brief R4 and ruling R7, no copy or generator writes into the main checkout, and no generator reaches the network: In scope — Logic: a real build_runner and `flutter gen-l10n` run in a pre-fix tree of a Flutter fixture, with no network, makes the missing files and leaves the main checkout's `git status --porcelain --ignored` unchanged
- Brief R5 and ruling R11, ignored files that no generator writes, and the other languages: Proposal — a later plan owns them; this plan fixes only the Dart generated files; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md), coordinator ruling R11 on plan eb333b7763
- Brief limits, hooks no slower: In scope — Logic: `hook_work.py --base origin/develop` reads "counts head <= base: yes" for each entry
- Issue #1291, generated code order in update PRs: Proposal — read for its decision on generated code only; the update PR path is not changed; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)

## Repository context

Owners: `.hooks/regression_red.py` (`prepare_deps`, `_run_group`, `_prepare_flutter_ios`: the pre-fix tree); new `.hooks/regression_dart_tree.py` (what a Dart pre-fix tree needs from the checkout, as `regression_swift.py` owns the SwiftPM tree; `_copy_dart_package_config` moves there); `.hooks/ship_actions.py` (`written_by_generator`, `_same_bytes`: which ignored Dart files a tool writes); `.hooks/dart_pubspec.py` (`_load_pubspec_dicts`, the pubspec reader with a uv fallback when PyYAML is missing); `.hooks/regression_reports.py` (`judge_outcome`: the refusal text); `.hooks/dart_test_report.py` (`unstructured_reason`: the tool's own words when no test ran). build_runner 2.17.2 `lib/src/build_plan/build_plan.dart` (`_createClean`: a clean build deletes each existing declared output) and `lib/src/build_plan/build_packages_loader.dart` (reads `package_config.json` and `package_graph.json`).
Same cause: the pre-fix tree is a `git worktree add` with hooks off, so it holds tracked files only. Searched `prepare_deps` and its callers. Found in code: ignored Dart files that no generator writes but a test imports (`ship_actions.link_local_files` copies them into a new task worktree, never into this tree). The other languages were not proved in code; ruling R11 leaves both to a later plan (Proposal row). Earlier fix: #1291 item 2 runs `generated` gates first in update PRs; it helped there, and this tree never ran them.
Single source: which ignored Dart files a generator writes → `ship_actions.written_by_generator`, split so its gen-l10n part is `ship_actions.localization_output`; byte equality → `ship_actions._same_bytes`; pubspec reading → `dart_pubspec._load_pubspec_dicts`; the tool's own words → `dart_test_report.plain_lines`, shared with `unstructured_reason`; safe copy → `regression_red.overlay_entry`, passed in.

## Decisions + authorization

Blockers: None
Decision: R2 takes (a), copy, for each file whose source matches (R6), and (b), generation, only for each file whose source differs (R7). Hard Eng's own process starts: one `git ls-files` for each Dart package and two for each gen-l10n package; then 0 tool starts when every file is copied, 1 `flutter gen-l10n` for each gen-l10n package with a differing source, and 1 `dart` for each package with a differing part. build_runner then starts its own children (the kernel compile of its build script, the script, and `stat` on macOS). Seconds for both cases are measured after the hold and recorded in Verification.
Decision: a build_runner output `<dir>/<stem>.<kind>.dart` matches when the tree's `<dir>/<stem>.dart`, which holds the `part` line, has the same bytes as the checkout's. A gen-l10n output matches when the tracked `l10n.yaml` and `.arb` files of its package are the same list with the same bytes in both. An ignored file whose source the checkout lacks, such as an output under `.dart_tool`, is skipped. A differing file is never copied (R8).
Decision: generation decides from the tree's own files, not from a gate: build_runner runs when the package's `pubspec.yaml` lists `build_runner` in `dev_dependencies` or `dependencies`; gen-l10n runs for a package with an `l10n.yaml`. build_runner runs as `dart --packages=<tree package_config.json> <build_runner folder from that file>/bin/build_runner.dart build --build-filter=<output>`, one filter for each output, in the package folder. It skips `dart run`, so pub never checks or resolves packages and never reaches the network. gen-l10n runs as `flutter gen-l10n` with `managed_command`, in the folder of the `l10n.yaml`.
Decision: order in the tree: gen-l10n output first (copied or made), because builders resolve types against it; then build_runner; then the copies of the matching parts. On a clean build, build_runner 2.17.2 deletes each existing file that a builder declares as an output (`build_plan.dart`, `_createClean`), so a part copied first would be deleted and not made again under a build filter.
Decision: a generator that exits non-zero, cannot start or passes the time limit refuses each test of its package with "could not start", the generator's command and its first error line, and none of those tests runs, so a generator fault is never a red verdict. The time limit is the `timeout` that `prepare_deps` gets; at the limit `run_in_group` stops the generator's process group. A package with a differing part and no listed build_runner, or with no build_runner in its `package_config.json`, is refused the same way and names the file.
Decision: limits. A generator may also read other files, such as a type that a field names; the match reads only the file that holds the `part` line. A stale copy most often fails to compile, and a loader error is never a red verdict. The ignored list comes from the checkout, so a source that the fix deletes or renames has no output there. A package with `generate: true` and no `l10n.yaml` is not seen as gen-l10n output (`written_by_generator` needs the file). With no PyYAML, the pubspec reader uses its uv worker, and `main_localization_file` uses the default file name.
Decision: branch `fix/dart-red-tree-1217` from `origin/develop`; a task PR with "Refs #1474" into develop, and the coordinator releases develop to main (R9).
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
Hosts: the full check runs in every host and in CI.

## Acceptance + steps

- [ ] Regression: the pre-fix tree gets `package_graph.json` beside `package_config.json`, and a project with no graph file gets none → `tests/test_regression_red_dart_tree.py::test_the_pre_fix_tree_gets_the_dart_package_graph`, fixed in `.hooks/regression_red.py` and `.hooks/regression_dart_tree.py`
- [ ] Regression: the pre-fix tree gets a copy of each ignored build_runner and gen-l10n file whose source matches, and starts no tool → `tests/test_regression_red_dart_tree.py::test_the_pre_fix_tree_copies_generated_dart_files_whose_source_matches`, fixed in `.hooks/regression_red.py`, `.hooks/regression_dart_tree.py` and `.hooks/ship_actions.py`
- [ ] Regression: the pre-fix tree makes each ignored build_runner and gen-l10n file whose source differs, with `flutter gen-l10n` first, then build_runner with one build filter for each output, then the copies → `tests/test_regression_red_dart_tree.py::test_the_pre_fix_tree_makes_generated_dart_files_whose_source_differs`, fixed in `.hooks/regression_red.py` and `.hooks/regression_dart_tree.py`
- [ ] Regression: a generator that fails, stops at the time limit or is missing refuses each test of its package with "could not start", the generator's name and its first error line, and no test runs → `tests/test_regression_red_dart_tree.py::test_a_failed_dart_generator_refuses_each_test_of_its_package`, fixed in `.hooks/regression_red.py`, `.hooks/regression_dart_tree.py` and `.hooks/dart_test_report.py`
- [ ] Regression: a Dart run that cannot start is refused with "could not start" and the tool's first error line → `tests/test_regression_red_dart_tree.py::test_a_dart_run_that_cannot_start_names_the_tool_error`, fixed in `.hooks/regression_reports.py` and `.hooks/dart_test_report.py`
- [ ] A loader error is never a red verdict, and a Dart test that passes is still refused as a pass → `tests/test_regression_red_dart_tree.py::test_a_dart_run_that_cannot_start_names_the_tool_error`
- [ ] The other languages keep "did not run and fail" → `tests/test_regression_red.py`, `tests/test_regression_red_round12.py`
- [ ] Logic: a real build_runner and `flutter gen-l10n` run in a pre-fix tree of a Flutter fixture, with no network, makes the missing files and leaves the main checkout's `git status --porcelain --ignored` unchanged → N/A — run by hand after the hold, recorded in Verification with the first error lines of both causes
- [ ] Logic: `hook_work.py --base origin/develop` reads "counts head <= base: yes" for each entry → N/A — measured with `hook_work.py`, recorded in Verification

## Baseline + execution

Result: Passed
Evidence: develop d5d898f6e5 passed CI (Hard Eng run 50061587995, Canary run 50061588213)
Execution: one builder in this worktree; the plan, then every failing Regression test before the first fix commit, then one fix commit each for the package graph, the copies, the generation, the generator refusal and the run refusal; no run until the coordinator's "resume"; then the real build_runner run first, the tests, `hook_work.py --base origin/develop` and `challenge`; Complete with `--base origin/develop`.

## Risks + recovery

- A copied part whose other inputs changed could compile and change what the pre-fix code does. Most such copies fail to compile, which is never a red verdict. Recovery: revert the change.
- build_runner in a large project can take tens of seconds for each pre-fix tree. It runs only when a needed part's source differs, and only for those outputs.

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
