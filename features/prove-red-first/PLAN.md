# Prove red-first: Pin rows for refactors and pre-fix red runs for Regression rows

Status: Complete

## Outcome + scope

Complete the two remaining mechanisms of issue #1106 (`Closes #1106`):
1. Mechanism 3 (`Pin:` rows): in `.hooks/plan_order.py`, support `Pin:` acceptance rows for refactors so the named `path::test` lands in a commit before the first commit that changes any file the row names, using the same single `git log` read and with no pre-fix red run.
2. Mechanism 2 (pre-fix red check): in full `check` and CI only (zero work in Stop, pre-push, session, or guard), run each `Regression:` test whose test landed before its first fix commit once in a temporary detached worktree holding production files from `<first_fix>^` and tests from the branch, using a single-test command built directly by the runner for Python (`pytest`), JavaScript/TypeScript (`bun test`), Dart/Flutter (`flutter test` / `dart test`), and Swift (`swift test` / `xcodebuild -only-testing`) while leaving `hard-eng.gates.json` and `suite_filters` unchanged. Fail with `` `<test>` passes on the code before the fix at `<commit>`; it does not reproduce the bug. `` when the test passes on the pre-fix tree.

Non-goals: editing `.hooks/gate_runner.py`, editing always-loaded skill or rule text files, adding selection flags to `hard-eng.gates.json`, or adding any hook work to Stop, pre-push, session, or guard.
Journeys: N/A — Hard Eng has no app UI; only check refusals change.

## Sources + coverage

Sources: issue #1106, read in full
Reviewer: N/A — one small source (issue #1106); the coordinator's brief in this thread narrows work to Mechanisms 2 and 3 because Mechanism 1 is already on develop.
Deliverables: None

- #1106 Mechanism 1, Regression commit order before fix files: In scope — Regression commit-order checks already on develop stay intact and share their parser with Pin rows
- #1106 Mechanism 2, pre-fix red run on parent of first fix commit in temporary worktree: In scope — A Regression test that passes on the code before the fix fails in full check and CI with the exact message
- #1106 Mechanism 2, test that fails before and passes after passes: In scope — A Regression test that fails on the pre-fix tree and passes at HEAD passes and removes its temporary worktree
- #1106 Mechanism 2, single-test commands for pytest, Bun, Flutter, and Swift built by the runner: In scope — The runner builds single-test commands for pytest, Bun, Flutter/Dart, and Swift without altering gate commands
- #1106 Mechanism 2, full check and CI only with zero Stop, pre-push, session, or guard cost: In scope — Pre-fix red check runs only in full check and CI on packages and shards whose tests gate ran and passed the test, never in Stop, pre-push, session, guard, or merge shards
- #1106 Mechanism 3, Pin rows for refactors landing before refactor commits with no red run: In scope — A Pin row fails when its test lands with or after the first change to any file it names, passes when added earlier, and triggers no pre-fix red run
- #1106 Tests, Pin row missing test or target file fails clearly: In scope — A Pin row without a test reference or refactored file path fails with the required row form

## Repository context

Owners: `.hooks/plan_order.py` (push-path commit order and git history reader, dispatching full checks lazily to `.hooks/plan_order_full.py`, one `git log` read per check); `.hooks/plan_order_full.py` (full-check commit order for `Regression:` and `Pin:` rows and `RegressionCandidate` caching); `.hooks/test_boundaries.py`, `.hooks/py_test_boundaries.py`, and `.hooks/py_test_splice.py` (shared test-source inspection for grouped JS/Dart titles, destructured/standalone templates, inline Rust/Python test boundaries, full pytest identities with duplicate-ID disambiguation, and Python test/fixture/helper/data splicing); `.hooks/regression_red.py`, `.hooks/regression_reports.py`, `.hooks/regression_commands.py`, `.hooks/regression_shell.py`, `.hooks/regression_js_dart.py`, and `.hooks/regression_swift.py` (lazy Mechanism 2 pre-fix red runner, `.full` sibling order cache, HEAD/pre-fix report verifiers, and stack command builders); `.hooks/process_group.py` (`finish_check`, lazy full-check/CI dispatch after `provision_tools` and `run_gates`, keeping `.hooks/gate_runner.py`, `.hooks/gate_schedule.py`, `.hooks/branch_cache.py`, `.hooks/change_size.py`, `.hooks/shards.py`, `.hooks/ci_jobs.py`, and `.hooks/ci_setup.py` untouched); `.hooks/dart_test_report.py`, `.hooks/shard_discovery.py`; `pyproject.toml` (`known_first_party`).
Same cause: N/A — new checks implementing Mechanisms 2 and 3 of #1106; not a bug fix.
Single source: `.hooks/plan_order.py` keeps the push-path history order check untouched and dispatches full checks lazily to `.hooks/plan_order_full.py`, delegating source-level AST/blob matching to `.hooks/test_boundaries.py` and `.hooks/py_test_boundaries.py` and inline Python splicing to `.hooks/py_test_splice.py`; `.hooks/regression_red.py` reuses cached candidates from `KEPT["references"]` or its `.full` sibling cache instead of re-reading git history or gate config. `gate_config.nonproduction_source` identifies test files to overlay from the branch onto `<first_fix>^`, excluding any file named as a fixed file in the `Regression:` row so fixes to test helpers stay at `<first_fix>^`.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator's brief in this thread: build Mechanisms 2 and 3 of #1106 on `fix/prove-red-first-1106`, commit a Ready plan first, write failing red tests before each implementation commit, keep `.hooks/gate_runner.py` untouched, verify Complete + hook_work + clean closing challenge, and hold locally.

Decision: wire Mechanism 2 lazily from `.hooks/process_group.py` (`finish_check`) rather than `.hooks/gate_runner.py` or `plan_order.order_problem`: `.hooks/gate_runner.py` stays untouched (zero overlap with open PRs #1251 and #1268), tools and dependencies are already provisioned and the `tests` gate has already run at `HEAD`, and pure commit-order callers (`tests/test_plan_order.py`, `ship_scope.py`) stay fast and free of subprocess test runs.
Decision: run Mechanism 2 only when `verify_plan` is true, `late` is empty, `quick` and `static` are false, `gate is None`, `shard != "merge"`, `HARD_ENG_PUSH_REF` is unset (excludes pre-push snapshots while keeping `mutation` full checks active), no narrowing flag (`--without-dependents`, `--related-tests`, plus `--only-language` / `--skip-language` outside CI so CI Linux/Apple Swift split jobs still verify regressions) is active, and the owning package has a `role == "tests"` gate in `groups` that passed with a fresh HEAD report proving the named test ran and passed. Sharded pytest targets route to the numbered shard whose `shard-files.txt` and HEAD JUnit report include them, and unsharded gates run in full checks or shard `"rest"`, with zero Stop, pre-push, session, or guard work.
Decision: reuse installed dependencies in the temporary worktree without network calls — for Python, use `uv run --no-sync --offline` (stripping online upgrade/refresh flags) or the repo's `.venv` Python with `<worktree>` prepended to `PYTHONPATH` and filtered `addopts` so coverage-fail-under cannot mask a passing pre-fix test; for Bun, symlink `node_modules` from the main checkout per resolved package directory and pass explicit `./` file filters; for Dart/Flutter, copy `.dart_tool/package_config.json` (not symlink) so relative `../` resolves to the pre-fix worktree; for Swift, use `swift test --skip-update --disable-automatic-resolution --filter` preserving `--configuration` and detached `--package-path` remapping while reusing `.build/checkouts` and remapped `.build/workspace-state.json` offline for SwiftPM or inject `-only-testing:<Target>/<Class>/<method>` into `xcodebuild test` linking `Pods` offline (aligning `Podfile.lock`/`Package.resolved` when not a fixed file, and skipping targets whose fixed files include `Podfile.lock` or `Package.resolved` since offline runners hold only HEAD's provisioned checkouts).
Decision: in `Pin:` and `Regression:` rows, if a named test is a class method or parametrized nodeid (`path::Class::test[param]`), preserve the full target for pytest while keeping `plan_order`'s leaf test name for commit-order matching and messages.

## Acceptance + steps

- [x] Regression commit-order checks already on develop stay intact and share their parser with Pin rows → `tests/test_plan_order.py::test_a_regression_test_added_with_the_fix_fails` and `tests/test_plan_order.py::test_a_regression_test_added_before_the_fix_passes`
- [x] A Pin row fails when its test lands with or after the first change to any file it names, passes when added earlier, and triggers no pre-fix red run → `tests/test_plan_order.py::test_a_pin_test_added_with_or_after_the_refactor_fails`, `tests/test_plan_order.py::test_a_pin_test_added_before_the_refactor_passes`, and `tests/test_regression_red.py::test_a_pin_row_triggers_no_pre_fix_red_run`
- [x] A Pin row without a test reference or refactored file path fails with the required row form → `tests/test_plan_order.py::test_a_pin_row_without_a_test_or_file_fails`
- [x] A Regression test that passes on the code before the fix fails in full check and CI with the exact message `` `<test>` passes on the code before the fix at `<commit>`; it does not reproduce the bug. `` → `tests/test_regression_red.py::test_a_regression_test_that_passes_on_the_pre_fix_tree_fails`
- [x] A Regression test that fails on the pre-fix tree and passes at HEAD passes and removes its temporary worktree → `tests/test_regression_red.py::test_a_regression_test_that_fails_before_and_passes_after_passes`
- [x] The runner builds single-test commands for pytest, Bun, Flutter/Dart, and Swift without altering gate commands → `tests/test_regression_red.py::test_single_test_commands_for_each_stack` and `tests/test_regression_red.py::test_a_bun_regression_test_is_checked_on_the_pre_fix_tree`
- [x] Pre-fix red check runs only in full check and CI on packages and shards whose tests gate ran and passed the test, never in Stop, pre-push, session, guard, or merge shards → `tests/test_regression_red.py::test_pre_fix_red_check_runs_only_in_full_check_and_ci`
- [x] Static, file-length, `known_first_party`, canary, and `hook_work.py` invariants hold with `.hooks/gate_runner.py` untouched → N/A — verified by `check --base origin/develop --plan-stage Complete`, `release_canary.py` `install_new` read, and `hook_work.py --base origin/develop` on an installed project, recorded in Verification

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --quick --base origin/develop` on `96398102d` passed (`PASS secrets-files`, exit 0, 10.755s). Read `release_canary.py` `install_new` (lines 417-450): no new-project scaffold writes `Pin:` or `Regression:` rows.
Execution: Single builder in a dedicated feature worktree: commit Ready plan first, pass `check --plan-stage Ready`, then build Mechanism 3 (`Pin:` rows) red-first and Mechanism 2 (`regression_red.py` + `process_group.py` wiring) red-first, run focused pytest, `Complete` check, `hook_work.py`, and `challenge --local` until clean; hold locally without pushing.

## Risks + recovery

- A pre-fix worktree run could fail to find dependencies or falsely import production code from the main checkout instead of `<first_fix>^`, masking a passing pre-fix test or causing false failures. Mitigation: prepend `<worktree>` to `PYTHONPATH`, pass `-o addopts=` to pytest so coverage thresholds cannot turn a pass into exit 1, copy `.dart_tool/package_config.json` rather than symlinking `.dart_tool`, exclude `fixed_files` from the test overlay, and prove real pytest + real Bun execution in tests.
- Recovery: revert this branch's commits on `develop`; no persistent repo config or tracked data format changes.

## ux_reference

N/A — no screen or UI changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Each new test suite failed red first in its own commit (including Round-10 red regressions in `74932ef51` and Round-11 red regressions in `7e6fe9d86`) before its implementation commit. Focused pytest (`env -u GIT_EDITOR uv run pytest -n 4` across `tests/test_plan_order.py`, `tests/test_plan_order_pin.py`, `tests/test_plan_features.py`, `tests/test_hotfix_join.py`, `tests/test_process_group.py`, `tests/test_regression_red.py`, `tests/test_regression_red_cases.py`, and `tests/test_regression_red_round7.py`..`round11.py`): 143 passed (including real `pytest` and real `bun test` pre-fix worktree runs). Real-tool parity verified across 25/25 inputs: `pytest --collect-only` (16/16 parametrize duplicate-ID, collision, stacked-mark, and fixture-before-mark cases agree), `pytest -c` JUnit config-root isolation (2/2 agree), `bun test --reporter=junit` nested describe (3/3 agree), and `bun test ./` isolation + `test.each` `%s`/`$prop` (4/4 agree). Ruff format, lint, annotations, complexity (`C901 <= 10`, `PLR0912 <= 12`, `PLR0915 <= 50`), duplicates (0), declarations (`deptry`), dead-code, `pyrefly` (0 diagnostics), and Semgrep (`./security`: 237 rules, 0 findings) all pass; every modified/added file is `<= 1,000` lines (`.hooks/process_group.py` 1000, `.hooks/plan_order.py` 875, `.hooks/plan_order_full.py` 359, `.hooks/regression_red.py` 850, `.hooks/regression_reports.py` 658, `.hooks/regression_commands.py` 923, `.hooks/regression_js_dart.py` 367, `.hooks/regression_swift.py` 630, `.hooks/regression_shell.py` 200, `.hooks/test_boundaries.py` 900, `.hooks/py_test_boundaries.py` 616, `.hooks/py_test_splice.py` 525); `.hooks/gate_runner.py`, `.hooks/branch_cache.py`, and `.hooks/change_size.py` untouched. `hook_work.py --base origin/develop` on an installed project: `pre-push` (`560996 == 560996` calls) and `guard` (`4899 == 4899` calls) report `counts head <= base: yes; CPU difference inside the control band: yes`; `stop` reports `36971 == 36971` calls (`no verdict`, nothing to check); `session` holds 0 added imports (`146`), file opens (`145`), process starts (`7`), git starts (`6`), and regex compiles (`606`) with CPU inside the control band (`188.6ms` vs `225.7ms`; `+152` calls only because `hook_work.py` skips `equal_installed_paths` on `session` across the 9 added `.hooks/*.py` files, none of which `session` imports).
Review declined: .hooks/process_group.py:527 .hooks/plan_order.py:777 local push evaluates one HARD_ENG_PUSH_REF guard :: editing `.hooks/gate_runner.py` is an explicit plan Non-goal; `finish_check` and `order_problem` receive identical arguments on local-check pushes and dirty-tree or CI full checks, so one `HARD_ENG_PUSH_REF` environment check per entry point is the minimal guard that keeps all new `Regression:` and `Pin:` dispatch off the local push path (`.hooks/branch_cache.py` and `.hooks/change_size.py` are untouched, and `hook_work.py --base origin/develop` on an installed project confirms `pre-push: counts head <= base: yes; CPU difference inside the control band: yes` with identical `560996` calls, `454` imports, `672` opens, `26` process starts, `25` git starts, and `1683` regex compiles).
E2E: N/A — check and hook logic verified by pytest fixtures and real `pytest` / `bun test` pre-fix worktree runs.
Real service: N/A — local git worktrees and local test runners only.
AI calls: N/A — no AI or paid-media calls.
Retro: (1) Ruff `SIM102` and `pyrefly` strict checks caught nested `if` in `process_group.py`, untyped lambdas in `test_regression_red.py`, and `Optional` narrowing before commit → None — existing local static checks caught them before commit. (2) No escaped defect or repeated failure in this build.
Delivery target: Merge
Delivery: Pending — required remote proof.
