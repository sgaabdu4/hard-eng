# Hard Eng runs its heavy checks in CI by default, and each performance test once

Status: Complete

## Outcome + scope

Slice F: a project that has the Hard Eng CI workflow and the history secret gate leaves the full pre-push and local check to CI without a hand-written key. Slice G: an agent runs only the tests it writes or fixes; a plan accepts a passing CI run of the same commit as the proof of the full browser suite. Slice H: a package with a performance gate leaves the files that gate runs out of its tests gate, so each runs once. Non-goals: reading branch protection, look captures, any change to a project that set `"local"`.

## Sources + coverage

Sources: N/A — the request is the maintainer's chat message ("From now on it should just be CI please") and the brief; no other source.

## Repository context

Owners: `.hooks/shipping.py` (policy keys), `.hooks/ci_jobs.py` (`load_checked_policy`, `ci_check_gap`), `.hooks/ship_actions.py` (`base_leaves_checks_to_ci`), `.hooks/process_group.py` (`ci_owns_checks`, `policy_at`), `.hooks/ci_setup.py` (`adapt_ci`, writes the planned gates file), `.hooks/plan_runs.py` (`E2E:` line), `.hooks/shipping.py` `_checks` (the call `ship ready` makes for required check runs).
Same cause: N/A — new behavior, no earlier fix of this cause.
Single source: N/A — the default has one owner, `ci_jobs.py`, which `load_checked_policy` and the two other readers of the key call; the workflow judge `ci_check_gap` is split into a load step and one judge step that disk and revision reads share; the required-check judge is `shipping._checks`, which the plan check reuses.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the maintainer approved this work in the brief (5 Dec 2026). Build only; no push, PR or merge.

## Acceptance + steps

- [x] New install with the CI workflow and the history gate writes `"pre_push_checks": "ci"` into an existing shipping block that lacks the key → `tests/test_ci_default.py::test_setup_writes_ci_when_it_installs_the_workflow`.
- [x] Key absent with the workflow and the history gate behaves as `"ci"` for the working tree and for a pushed revision and the remote base tip → `tests/test_ci_default.py::test_an_absent_key_with_the_ci_requirements_behaves_as_ci` and, through pre-push, `tests/test_push_check_default.py::test_a_policy_without_the_key_leaves_the_check_to_ci_when_the_base_has_the_workflow`.
- [x] Key absent without the workflow, without the history gate or without PyYAML stays `"local"` and prints one line naming what is missing → `tests/test_ci_default.py::test_an_absent_key_without_the_ci_requirements_prints_one_line_naming_what_is_missing`, `tests/test_ci_default.py::test_an_absent_key_without_the_ci_requirements_stays_local`.
- [x] An explicit `"local"` stays local even when the CI requirements hold → `tests/test_ci_default.py::test_an_explicit_local_stays_local_when_the_requirements_hold`.
- [x] A branch cannot switch the default on for its own push: the remote tip is judged from its own tree → `tests/test_ci_default.py::test_the_remote_tip_is_judged_from_its_own_tree` and `tests/test_push_check_default.py::test_a_branch_that_adds_the_workflow_does_not_leave_its_own_push_to_ci`.
- [x] A plan `E2E: Passed — CI <run URL> on <sha>` is accepted when the run passed on HEAD, or on an earlier commit that only plan files differ from → `tests/test_plan_ci_proof.py::test_a_passing_run_on_the_head_commit_is_accepted`.
- [x] A run on another commit is refused → `tests/test_plan_ci_proof.py::test_a_run_on_another_commit_is_refused`.
- [x] A failed run, an unfinished run and a run whose required check was skipped are refused → `tests/test_plan_ci_proof.py::test_a_run_that_did_not_pass_is_refused` and `tests/test_plan_ci_proof.py::test_a_run_whose_required_check_was_skipped_or_failed_is_refused`.
- [x] Skill and reference text tell an agent to run only the tests it writes or fixes and to cite the CI run for the full suite → `tests/test_skill_links.py::test_distributed_skill_links_resolve`: the new `#cited-ci-run` link resolves; the skill size tests and the tests that name an edited path pass.
- [x] The tests gate leaves out the performance files, per tool → `tests/test_perf_split.py::test_pytest_ignores_the_performance_folder`, `::test_deno_ignores_the_performance_folder`, `::test_bun_ignores_the_file_that_the_performance_script_runs` and `::test_dart_lists_the_other_test_files`: pytest and Deno add `--ignore`, bun adds `--path-ignore-patterns` for a plain `bun test` script, Dart lists the other test files.
- [x] A command that cannot leave them out, or has no test file left, runs unchanged and says so; a related run, a non-tests gate and a package without a performance gate are untouched → `tests/test_perf_split.py::test_a_bun_script_that_is_not_plain_bun_test_is_left_alone_and_said_so`, `::test_dart_with_no_test_file_left_runs_unchanged_and_says_so` and `::test_a_package_without_a_performance_gate_and_a_related_run_keep_their_command`.
- [x] The runner applies it after the filter guards → `tests/test_perf_split.py::test_the_runner_runs_the_tests_gate_without_the_performance_files`.

## Baseline + execution

Result: Passed
Evidence: Starting command `.venv/bin/python -m pytest tests/test_shipping_policy.py tests/test_push_check.py tests/test_gate_runner_ci_owned.py tests/test_pre_push_challenge_and_speed.py` on develop 26b05f456: 208 passed in 329 s (a few edits began mid-run).
Execution: One builder, this checkout. Slice F first, then slice G.

## Risks + recovery

A project that omits the key and had a workflow the judge reads as unsafe stays on `"local"` and sees one line with the reason. `"ci"` written by setup for a project whose update holds the workflow back would make `check` refuse; setup writes the key only with the planned workflow. Recovery: set `"local"` in the project; a revert restores today's default.

## ux_reference

N/A — no visible UI; hook output, policy and skill text only.

## Verification

Result: Passed
Evidence: Slice H: 10 passed in `tests/test_perf_split.py`; real pytest, Deno, bun and Dart on 8 small layouts (a folder and a single file each): 8 of 8 agree (the rewritten run runs exactly the non-performance tests). Slices F and G: 817 passed in 540 s over the tests of both slices and the tests that name an edited path. Coverage of this repository's own tests gate without `tests/performance`: not checked (the run was stopped; CI runs it). Static gates (`all_static.py`): 16 pass. `hot-paths`: 0 findings. Policy load time, 60 interleaved runs: explicit `"ci"` 55.95 to 56.06 ms, explicit `"local"` 13.86 to 14.00 ms, key absent 13.80 to 46.00 ms (it now judges the workflows, then skips the heavy gates).
E2E: N/A — no user interface; `tests/test_push_check.py` runs the real pre-push path with a real snapshot checkout for a project that omits the key.
Real service: N/A — no outside service is called by a test or by the default; the plan check reads CI only when a plan cites a run, through the `gh` call that `ship ready` makes.
Retro: (1) Escaped bug: none found on the base branch. (2) None — the 1000-line file limit left no room in shipping.py, so the resolver lives in process_group.py and ci_default.py.
