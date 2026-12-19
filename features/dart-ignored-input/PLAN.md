# The Dart pre-fix tree gets an ignored input file that no generator writes

Status: Ready

## Outcome + scope

The pre-fix tree of a Dart regression test gets the checkout's copy of each git-ignored Dart file of the package that no generator owns: it is not a gen-l10n output, no `part` line or same-name source drives it, and the checkout's build_runner record does not list it as written. A package with no build_runner gets the copy with no tool start, after any build that another output needs; a package with a readable record that does not list the file gets the copy at once. A package with build_runner and no readable record gets one full build_runner build first, and then a copy of each such file that is still missing in the tree. A two-dot file with no same-name source, which already gets a full build, also gets a copy after the build when it is still missing. Non-goals: ignored files of other kinds (assets, settings files), other languages, and any change to how a generated file is copied or made.
Journeys: N/A — Hard Eng has no app screens; the change is in the regression proof of the full check.

## Sources + coverage

Sources: issue #1504, read in full; the coordinator's brief for #1504 of 19 Dec, read in full; the coordinator's note of 19 Dec on the reporting project (build_runner in the package, no record proven at check time), read in full
Reviewer: second reader (Claude), 19 Dec, round 1 — 11 points: 1 MUST FIX, 5 SHOULD FIX, 5 notes; fixed: the three changed #1474 tests each have a Decision with what they protected (MUST FIX); the build-failure risk is in Risks; the Outcome no longer says a package with no build_runner copies "at once"; the launch refusal has a test; ruling 6 and the process items each have a row; the narrowing of ruling 4 is stated; the escaped-bug step no longer names a gate that was never meant to catch it; the unsupported build_runner and timing claims are gone or measured; the Owners line names the two helpers; an unreadable record and one of another shape have a test
Deliverables: None

- Issue #1504 and brief ruling 1, an ignored Dart file that no generator owns is an input; ruling 2c and the coordinator's note, the reporting project has build_runner and no proven record: In scope — Regression: the pre-fix tree gets the checkout's copy of an ignored Dart file that no generator writes, after one full build_runner build when the package has build_runner and no readable build record
- Brief ruling 2a, a package with no build_runner: In scope — An ignored Dart input in a package with no build_runner is copied, starts no tool, and is named with the other copies
- Brief ruling 2b, a package with build_runner and a readable record that does not list the file: In scope — An ignored Dart input that a readable build record does not list is copied and starts no tool
- Brief ruling 2c, a one-dot generator output must not reach the tree from the fixed checkout: In scope — A one-dot file that the full build writes, in a package with build_runner and no readable build record, is the built file, not the checkout's copy
- Brief ruling 4, a two-dot input with no same-name source: In scope — An ignored two-dot Dart file with no same-name source that the full build leaves missing is copied after the build
- Brief ruling 5, the build_version case of #1474: In scope — A one-dot output that the readable build record lists still gets its full build, and an unlisted one-dot file beside it is copied
- Brief ruling 5, the slang case of #1474: In scope — A package with ignored outputs that no same-name source drives still gets one full build
- Brief ruling 3 and the issue's suggestion, one copy path, and a run that cannot start names the input: In scope — A Dart test command that cannot launch names a copied ignored input with the other copies
- Brief ruling 2, a missing, unreadable or other-shape record proves nothing: In scope — An unreadable build record or one of another shape counts as no record
- Brief ruling 6, the smallest change: In scope — Logic: the change stays in `.hooks/regression_dart_tree.py`
- Brief process, plan first, the failing test as its own commit, and the HE Learn escaped-bug step: In scope — Order: the plan, then the failing tests as their own commit, then the fix; the escaped-bug step says why #1474 held this case out and what now stops the class
- Brief process, the end checks and the regression proof helper: In scope — Checks: the test files that reach the changed module, `check --quick`, `check --static`, the security and performance gates, and the regression proof helper with 0 problems
- Brief process, no `challenge` and no push: In scope — Delivery order: no `challenge` and no push by the builder; the coordinator rebases after #1475, runs the review and ships
- Brief process, the HOLD file, one heavy run at a time, stops by own PID, the handover and turn-end files: In scope — Way of working: no run while the HOLD file exists; one heavy run at a time; a run is stopped only by its own PID; HANDOVER and TURN-ENDED stay current
- Brief process, the public repository: In scope — Privacy: fixtures have neutral names; code, tests, plan and commits hold no project, client or person name and no private path
- Brief ruling 2c, the direction for an unreadable record: In scope — Logic: with build_runner and no readable record, the full build runs first, and a file is copied only when it is still missing in the tree
- Brief ruling 4, scope: In scope — Logic: only Dart files are copied as inputs; ignored files of other kinds are a stated limit
- Brief, real proof: In scope — Logic: a real Flutter fixture with build_runner, no build record and an ignored one-dot options file that the app imports could not start before the fix and is red by assertion after it
- Brief, real proof of the kept case: In scope — Logic: a real Flutter fixture whose ignored one-dot file is a build_runner output with a record still gets it built, not copied
- Brief, the Regression test overlays the pre-fix tree: In scope — Logic: the Regression test file imports no module that the fix adds

## Repository context

Owners: `.hooks/regression_dart_tree.py` (`_written`, `_unnamed`, `_ignored_outputs`, `_undriven`, `_copy_missing`, `prepare_generated`: what a Dart pre-fix tree needs from the checkout); `tests/test_regression_red_dart_tree.py` (the Regression tests, which run on the pre-fix tree); `tests/test_regression_red_dart_tree_review.py` (the other cases).
Same cause: the pre-fix tree is a `git worktree add`, so it holds tracked files only. Searched `_ignored_outputs`, `_unnamed` and `_written`: an ignored one-dot Dart file was skipped unless the record listed it, and a two-dot file with no same-name source got a full build and no copy. `ship_actions.link_local_files` already links ignored local files into a new task worktree; it serves the ship path, not this tree. Earlier fix: #1474, which stated this case as a limit.
Single source: which ignored Dart files a generator writes → `generated_marks.localization_output`, `_links` and `_written`; the copy → the `copy` callback of `prepare_generated`, with its lists.

## Decisions + authorization

Blockers: None
Decision: `_written` gives None when the record is missing, unreadable or of another shape, and a set when it reads, so "not listed" is told apart from "no record" (brief ruling 2).
Decision: with build_runner and no readable record, the full build runs first and a file that is still missing is copied after it (brief ruling 2c, made firm by the coordinator's note). A copy before the build would put a one-dot generator output of the fixed checkout into the tree. A file still missing after a full build of the pre-fix sources is not a build_runner output of that commit.
Decision: a file that a readable record lists is never copied, also when the build leaves it missing, so a generator output of the fixed checkout cannot reach the tree. This narrows ruling 4, which copies each loose file still missing after the build, by ruling 1's own words: a listed file is a generator output, not an input.
Decision: three tests of #1474 change with the new rule. `test_a_one_dot_output_that_the_asset_graph_lists_gets_a_full_build` protected "an unlisted one-dot file is skipped"; it now proves the listed file is still built and the unlisted options file beside it is copied (ruling 5 keeps the build). `test_an_output_with_no_same_name_source_alone_is_made_and_refused_only_on_a_generator_error` protected "a loose output that a build leaves missing is not copied"; it now proves the copy after a build that ends well, and no copy after a failed or timed-out build (ruling 4). The no-copies case of `test_a_dart_test_command_that_cannot_launch_could_not_start` had two stale gen-l10n files in a checkout with no `l10n.yaml`, which the new rule copies as inputs; the case now removes them, so it still proves a refusal with no copies.
Decision: the change stays in `.hooks/regression_dart_tree.py`. A copied input joins the existing lists, so the pass warning calls it a generated file that may be stale when Dart sources differ; that wording stays (brief ruling 3, no second path).
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator's brief for #1504 of 19 Dec.
Hosts: the full check runs in every host and in CI.

## Acceptance + steps

- [x] Regression: the pre-fix tree gets the checkout's copy of an ignored Dart file that no generator writes, after one full build_runner build when the package has build_runner and no readable build record → `tests/test_regression_red_dart_tree.py::test_the_pre_fix_tree_copies_an_ignored_dart_input_after_one_full_build`, fixed in `.hooks/regression_dart_tree.py`
- [x] An ignored Dart input in a package with no build_runner is copied, starts no tool, and is named with the other copies → `tests/test_regression_red_dart_tree_review.py::test_an_ignored_dart_input_in_a_package_without_build_runner_is_copied`
- [x] An ignored Dart input that a readable build record does not list is copied and starts no tool → `tests/test_regression_red_dart_tree_review.py::test_an_ignored_dart_input_that_the_build_record_does_not_list_is_copied`
- [x] A one-dot file that the full build writes, in a package with build_runner and no readable build record, is the built file, not the checkout's copy → `tests/test_regression_red_dart_tree_review.py::test_a_one_dot_file_that_the_full_build_writes_is_not_copied`
- [x] An ignored two-dot Dart file with no same-name source that the full build leaves missing is copied after the build → `tests/test_regression_red_dart_tree_review.py::test_a_two_dot_input_that_the_full_build_leaves_missing_is_copied`
- [x] A one-dot output that the readable build record lists still gets its full build, and an unlisted one-dot file beside it is copied → `tests/test_regression_red_dart_tree_review.py::test_a_one_dot_output_that_the_asset_graph_lists_gets_a_full_build`
- [x] A package with ignored outputs that no same-name source drives still gets one full build → `tests/test_regression_red_dart_tree.py::test_an_output_with_no_same_name_source_makes_one_full_build_of_its_package`
- [x] A Dart test command that cannot launch names a copied ignored input with the other copies → `tests/test_regression_red_dart_tree_review.py::test_a_dart_test_command_that_cannot_launch_could_not_start`
- [x] An unreadable build record or one of another shape counts as no record → `tests/test_regression_red_dart_tree_review.py::test_an_unreadable_build_record_counts_as_no_record`
- [x] Logic: the change stays in `.hooks/regression_dart_tree.py` → N/A — the branch diff touches no other code file
- [x] Order: the plan, then the failing tests as their own commit, then the fix; the escaped-bug step says why #1474 held this case out and what now stops the class → N/A — the commit order and the Execution line
- [x] Checks: the test files that reach the changed module, `check --quick`, `check --static`, the security and performance gates, and the regression proof helper with 0 problems → N/A — recorded in Verification
- [x] Delivery order: no `challenge` and no push by the builder; the coordinator rebases after #1475, runs the review and ships → N/A — the Delivery line below records it
- [x] Way of working: no run while the HOLD file exists; one heavy run at a time; a run is stopped only by its own PID; HANDOVER and TURN-ENDED stay current → N/A — a way of working, recorded in Verification with its slips
- [x] Privacy: fixtures have neutral names; code, tests, plan and commits hold no project, client or person name and no private path → N/A — a read of the diff
- [x] Logic: with build_runner and no readable record, the full build runs first, and a file is copied only when it is still missing in the tree → N/A — the Regression test and the one-dot build test prove both sides
- [x] Logic: only Dart files are copied as inputs; ignored files of other kinds are a stated limit → N/A — the scan pattern is the package's `*.dart`, unchanged
- [x] Logic: a real Flutter fixture with build_runner, no build record and an ignored one-dot options file that the app imports could not start before the fix and is red by assertion after it → N/A — real run with no network but loopback, recorded in Verification
- [x] Logic: a real Flutter fixture whose ignored one-dot file is a build_runner output with a record still gets it built, not copied → N/A — real run with no network but loopback, recorded in Verification
- [x] Logic: the Regression test file imports no module that the fix adds → N/A — the regression proof of the plan's rows reads 0 problems

## Baseline + execution

Result: Passed
Evidence: develop d916714573 passed CI (Hard Eng run 50428438853, Canary run 50428438861)
Execution: one builder in the #1474 worktree, branch `fix/dart-ignored-input-1219` from `origin/develop`; this plan, then the failing tests as their own commit, then the fix; real Flutter proof; focused checks; no `challenge` and no push, as the coordinator orders the rebase and the review. Escaped bug: develop had no test of an ignored Dart file that no generator writes. #1474 stated it as a limit ("Ignored files that no generator writes ... are not in this change"), so no gate was meant to catch it and its review held it out of scope. What now stops this class: the rule copies every ignored Dart file of the package that no generator owns, and the Regression test, the four case tests and the launch refusal case guard it.

## Risks + recovery

- A package with build_runner and no readable record now gets one full build when it holds an ignored one-dot Dart file, also one that no test imports: 28.7 s and 14.9 s on the two real fixtures. A builder error or the time limit in that build now refuses the test with "could not start" and the builder's line, where before the tree had no build and no copy. Recovery: revert the change.
- A file that a full build of the pre-fix sources does not write, but that a builder of the fixed checkout wrote, is copied when no readable record lists it. Such a file holds output of the fixed code; a red verdict still needs the test to fail on the pre-fix tree.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Linux, Flutter 3.50.2, Dart 3.14.2, no network but loopback for the real runs. Red first: on the code of develop d916714573 with the Test commit 565e637dd, the 7 new or changed cases fail by assertion (the Regression test, the four case tests, the build_version test and the slang test), and the two cases of 414f09619 (the launch refusal with an input and the two unreadable records) fail by assertion on that code in a scratch tree. On 689220344 the two Dart tree test files give 58 passed. Real runs on a gen-l10n and build_runner fixture whose `lib/total_view.dart` imports an ignored `lib/options.dart`, with no build record in the checkout: the hooks of develop d916714573 end "could not start" with "Error when reading 'lib/options.dart': No such file or directory" in 7.3 s; the hooks of 689220344 run one full build_runner build (28.7 s), copy the file, and the test is red by assertion ("Total: 2" not found), 36.3 s in all, with no problem. On the build_version fixture, whose ignored `lib/src/version.dart` is a build_runner output: with its record, one full build and the built '1.0.0', red by assertion, 19.3 s; with the record moved away, the same, 19.4 s, so the output is built, not copied from the fixed checkout. In each run the checkout's git status is unchanged. On 414f09619: the 13 test files that import `regression_red` or `regression_dart_tree` give 142 passed (4 workers); `check --quick`, `check --static`, `check --gate security` (237 rules, 0 findings) and `check --gate performance` with `--plan-stage Ready --base origin/develop`, and hot-paths on the changed hook module (0 findings) pass; after a run of `tests/test_regression_red_dart_tree.py` with `--junitxml`, the regression proof helper against origin/develop reads 1 candidate and "problems: 0". The second reader's round is on the Reviewer line. Slips: a 2-second red run overlapped another builder's static check; a 3-second test run started at the moment the HOLD file appeared (02:41:03Z), as the command printed the file and did not stop; every later run stopped on the file. Not checked: the whole test suite (CI runs it); CI; a review round (the coordinator runs it after the rebase); hook timing; an ignored file of another kind; a real project.
E2E: N/A — full check logic; the tests run the real tree preparation on a git worktree.
Real service: N/A — the proof reads local files and calls no service.
AI calls: N/A — no AI or paid-media call.

Delivery target: Merge
Delivery: Pending — the coordinator rebases the branch after #1475, runs the review, pushes it, opens the PR and lands it.
