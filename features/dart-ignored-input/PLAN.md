# The Dart pre-fix tree gets an ignored input file that no generator writes

Status: Ready

## Outcome + scope

The pre-fix tree of a Dart regression test gets the checkout's copy of each git-ignored Dart file of the package that no generator owns: it is not a gen-l10n output, no `part` line or same-name source drives it, and the checkout's build_runner record does not list it as written. A package with no build_runner, or with a readable record that does not list the file, gets the copy at once. A package with build_runner and no readable record gets one full build_runner build first, and then a copy of each such file that is still missing in the tree. A two-dot file with no same-name source, which already gets a full build, also gets a copy after the build when it is still missing. Non-goals: ignored files of other kinds (assets, settings files), other languages, and any change to how a generated file is copied or made.
Journeys: N/A — Hard Eng has no app screens; the change is in the regression proof of the full check.

## Sources + coverage

Sources: issue #1504, read in full; the coordinator's brief for #1504 of 19 Dec, read in full; the coordinator's note of 19 Dec on the reporting project (build_runner in the package, no record proven at check time), read in full
Reviewer: none yet; the coordinator runs the first review round after the rebase onto develop
Deliverables: None

- Issue #1504 and brief ruling 1, an ignored Dart file that no generator owns is an input; ruling 2c and the coordinator's note, the reporting project has build_runner and no proven record: In scope — Regression: the pre-fix tree gets the checkout's copy of an ignored Dart file that no generator writes, after one full build_runner build when the package has build_runner and no readable build record
- Brief ruling 2a, a package with no build_runner: In scope — An ignored Dart input in a package with no build_runner is copied, starts no tool, and is named with the other copies
- Brief ruling 2b, a package with build_runner and a readable record that does not list the file: In scope — An ignored Dart input that a readable build record does not list is copied and starts no tool
- Brief ruling 2c, a one-dot generator output must not reach the tree from the fixed checkout: In scope — A one-dot file that the full build writes, in a package with build_runner and no readable build record, is the built file, not the checkout's copy
- Brief ruling 4, a two-dot input with no same-name source: In scope — An ignored two-dot Dart file with no same-name source that the full build leaves missing is copied after the build
- Brief ruling 5, the build_version case of #1474: In scope — A one-dot output that the readable build record lists still gets its full build, and an unlisted one-dot file beside it is copied
- Brief ruling 5, the slang case of #1474: In scope — A package with ignored outputs that no same-name source drives still gets one full build
- Brief ruling 3, one copy path: In scope — Logic: each input goes through the `copy` callback and the lists of copied files, so a run that cannot start names it with the other copies
- Brief ruling 2c, the direction for an unreadable record: In scope — Logic: with build_runner and no readable record, the full build runs first, and a file is copied only when it is still missing in the tree
- Brief ruling 4, scope: In scope — Logic: only Dart files are copied as inputs; ignored files of other kinds are a stated limit
- Brief, real proof: In scope — Logic: a real Flutter fixture with build_runner, no build record and an ignored one-dot options file that the app imports could not start before the fix and is red by assertion after it
- Brief, real proof of the kept case: In scope — Logic: a real Flutter fixture whose ignored one-dot file is a build_runner output with a record still gets it built, not copied
- Brief, the Regression test overlays the pre-fix tree: In scope — Logic: the Regression test file imports no module that the fix adds

## Repository context

Owners: `.hooks/regression_dart_tree.py` (`_written`, `_unnamed`, `_ignored_outputs`, `prepare_generated`: what a Dart pre-fix tree needs from the checkout); `tests/test_regression_red_dart_tree.py` (the Regression tests, which run on the pre-fix tree); `tests/test_regression_red_dart_tree_review.py` (the other cases).
Same cause: the pre-fix tree is a `git worktree add`, so it holds tracked files only. Searched `_ignored_outputs`, `_unnamed` and `_written`: an ignored one-dot Dart file was skipped unless the record listed it, and a two-dot file with no same-name source got a full build and no copy. `ship_actions.link_local_files` already links ignored local files into a new task worktree; it serves the ship path, not this tree. Earlier fix: #1474, which stated this case as a limit.
Single source: which ignored Dart files a generator writes → `generated_marks.localization_output`, `_links` and `_written`; the copy → the `copy` callback of `prepare_generated`, with its lists.

## Decisions + authorization

Blockers: None
Decision: `_written` gives None when the record is missing, unreadable or of another shape, and a set when it reads, so "not listed" is told apart from "no record" (brief ruling 2).
Decision: with build_runner and no readable record, the full build runs first and a file that is still missing is copied after it (brief ruling 2c, made firm by the coordinator's note). A copy before the build would put a one-dot generator output of the fixed checkout into the tree, and build_runner refuses a file it would write that is already there. A file still missing after a full build of the pre-fix sources is not a build_runner output of that commit.
Decision: a file that a readable record lists is never copied, also when the build leaves it missing, so a generator output of the fixed checkout cannot reach the tree.
Decision: the change stays in `.hooks/regression_dart_tree.py`. A copied input joins the existing lists, so the pass warning calls it a generated file that may be stale when Dart sources differ; that wording stays (brief ruling 3, no second path).
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator's brief for #1504 of 19 Dec.
Hosts: the full check runs in every host and in CI.

## Acceptance + steps

- [ ] Regression: the pre-fix tree gets the checkout's copy of an ignored Dart file that no generator writes, after one full build_runner build when the package has build_runner and no readable build record → `tests/test_regression_red_dart_tree.py::test_the_pre_fix_tree_copies_an_ignored_dart_input_after_one_full_build`
- [ ] An ignored Dart input in a package with no build_runner is copied, starts no tool, and is named with the other copies → `tests/test_regression_red_dart_tree_review.py::test_an_ignored_dart_input_in_a_package_without_build_runner_is_copied`
- [ ] An ignored Dart input that a readable build record does not list is copied and starts no tool → `tests/test_regression_red_dart_tree_review.py::test_an_ignored_dart_input_that_the_build_record_does_not_list_is_copied`
- [ ] A one-dot file that the full build writes, in a package with build_runner and no readable build record, is the built file, not the checkout's copy → `tests/test_regression_red_dart_tree_review.py::test_a_one_dot_file_that_the_full_build_writes_is_not_copied`
- [ ] An ignored two-dot Dart file with no same-name source that the full build leaves missing is copied after the build → `tests/test_regression_red_dart_tree_review.py::test_a_two_dot_input_that_the_full_build_leaves_missing_is_copied`
- [ ] A one-dot output that the readable build record lists still gets its full build, and an unlisted one-dot file beside it is copied → `tests/test_regression_red_dart_tree_review.py::test_a_one_dot_output_that_the_asset_graph_lists_gets_a_full_build`
- [ ] A package with ignored outputs that no same-name source drives still gets one full build → `tests/test_regression_red_dart_tree.py::test_an_output_with_no_same_name_source_makes_one_full_build_of_its_package`
- [ ] Logic: each input goes through the `copy` callback and the lists of copied files, so a run that cannot start names it with the other copies → N/A — code read of `prepare_generated`; the no-build_runner test reads the list
- [ ] Logic: with build_runner and no readable record, the full build runs first, and a file is copied only when it is still missing in the tree → N/A — the Regression test and the one-dot build test prove both sides
- [ ] Logic: only Dart files are copied as inputs; ignored files of other kinds are a stated limit → N/A — the scan pattern is the package's `*.dart`, unchanged
- [ ] Logic: a real Flutter fixture with build_runner, no build record and an ignored one-dot options file that the app imports could not start before the fix and is red by assertion after it → N/A — real run with no network but loopback, recorded in Verification
- [ ] Logic: a real Flutter fixture whose ignored one-dot file is a build_runner output with a record still gets it built, not copied → N/A — real run with no network but loopback, recorded in Verification
- [ ] Logic: the Regression test file imports no module that the fix adds → N/A — the regression proof of the plan's rows reads 0 problems

## Baseline + execution

Result: Passed
Evidence: develop d916714573 passed CI (Hard Eng run 50428438853, Canary run 50428438861)
Execution: one builder in the #1474 worktree, branch `fix/dart-ignored-input-1219` from `origin/develop`; this plan, then the failing tests as their own commit, then the fix; real Flutter proof; focused checks; no `challenge` and no push, as the coordinator orders the rebase and the review. Escaped bug: develop had no test of an ignored Dart file that no generator writes; #1474 stated it as a limit ("Ignored files that no generator writes ... are not in this change"), so its checks and review held it out of scope. The gate that should have caught it is the test gate of the regression proof; the Regression test of this plan now guards it.

## Risks + recovery

- A package with build_runner and no readable record now gets one full build when it holds an ignored one-dot Dart file, 15 s to 40 s on the fixtures of #1474. Recovery: revert the change.
- A file that a full build of the pre-fix sources does not write, but that a builder of the fixed checkout wrote, is copied when no readable record lists it. The pre-fix code does not import a file that its own build does not write, so only a test of the fix can reach it.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending — filled after the tests, the real runs and the checks.
E2E: N/A — full check logic; the tests run the real tree preparation on a git worktree.
Real service: N/A — the proof reads local files and calls no service.
AI calls: N/A — no AI or paid-media call.

Delivery target: Merge
Delivery: Pending — the coordinator rebases the branch after #1475, runs the review, pushes it, opens the PR and lands it.
