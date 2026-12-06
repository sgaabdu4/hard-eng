# Hard Eng runs its heavy checks in CI by default, and each performance test once

Status: Complete

## Outcome + scope

Slice F: setup, and so an update, writes `"pre_push_checks": "ci"` when the project has the Hard Eng CI workflow and the history secret gate; an absent key stays `"local"` with one printed line, and no hook judges it. Slice G: an agent runs only the tests it writes or fixes; a plan accepts a passing CI run of the same commit as the proof of the full browser suite. Slice H: a package with a performance gate leaves the files that gate runs out of its tests gate, so each runs once. Non-goals: reading branch protection, look captures, any change to a project that set `"local"`.

## Sources + coverage

Sources: N/A — the request is the maintainer's chat message ("From now on it should just be CI please") and the brief; no other source.

## Repository context

Owners: `.hooks/ci_jobs.py` (`load_checked_policy`, the workflow judge `workflow_gap`), `.hooks/ci_setup.py` (`configure_ci`, writes the planned gates file), `.hooks/ci_default.py` (`write_push_checks`), `.hooks/plan_runs.py` (`E2E:` line), `.hooks/shipping.py` `_checks` (the call `ship ready` makes for required check runs).
Same cause: N/A — new behavior, no earlier fix of this cause.
Single source: N/A — the workflow judge `workflow_gap` in `ci_jobs.py` is the one judge that `load_checked_policy` (explicit `"ci"`) and setup share; the required-check judge is `shipping._checks`, which the plan check reuses.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the maintainer approved this work in the brief (5 Dec 2026). Build only; no push, PR or merge.

## Acceptance + steps

- [x] New install with the CI workflow and the history gate writes `"pre_push_checks": "ci"` into an existing shipping block that lacks the key → `tests/test_ci_default.py::test_setup_writes_ci_when_it_installs_the_workflow`; beside a workflow that the project already has → `tests/test_ci_default.py::test_setup_writes_ci_beside_an_existing_check_workflow`; a planned workflow counts and a planned removal does not → `tests/test_ci_default.py::test_a_planned_workflow_counts_and_a_planned_removal_does_not`.
- [x] Setup leaves the key out without the history gate, with the history scan off, for GitLab, with an explicit `"local"`, or when no workflow runs the check → `tests/test_ci_default.py::test_setup_leaves_the_key_alone_when_the_requirements_do_not_hold` and `::test_setup_leaves_the_key_alone_when_no_workflow_runs_the_check`.
- [x] No hook judges an absent key: it reads as `"local"` and `check` prints one line that names what setup writes; an explicit key prints nothing → `tests/test_ci_default.py::test_an_absent_key_reads_as_local_and_prints_one_line_naming_what_setup_writes` and `::test_an_explicit_key_prints_nothing`.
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

A project that omits the key stays on `"local"` until setup writes it, and sees one line. `"ci"` written by setup for a project whose update holds the workflow back would make `check` refuse; setup writes the key only with the planned workflow. Recovery: set `"local"` in the project; a revert restores today's default.

## ux_reference

N/A — no visible UI; hook output, policy and skill text only.

## Verification

Result: Passed
Evidence: Slice H: 10 passed in `tests/test_perf_split.py`; real pytest, Deno, bun and Dart on 8 small layouts (a folder and a single file each): 8 of 8 agree (the rewritten run runs exactly the non-performance tests). Slices F and G: 817 passed in 540 s over the tests of both slices and the tests that name an edited path. Coverage of this repository's own tests gate without `tests/performance`: not checked (the run was stopped; CI runs it). Static gates (`all_static.py`): 16 pass. `hot-paths`: 0 findings. Hook timing (compiled, interleaved, alternating order, 30 runs, develop hooks vs this branch): Stop median 1369 vs 1366 ms; pre-push median 2976 vs 2955 ms. Policy load for a missing key 15.2 vs 15.1 ms; explicit local 23.3 vs 23.9 ms; explicit ci 69.7 vs 58.8 ms. Slice F focused tests: 323 passed. Rule text (he-build, e2e, plan-checks, checks.md, PLAN template): Writing Great Skills Reader, one fresh subagent, 4 rounds with the same reader; round 1 quoted 13 sentences to reword, round 2 left 8, round 3 left 2, round 4 clean for all five files; he-build kept at 7995 of 8000 bytes by moving meaning to the E2E skill and checks.md; text tests 304 passed. Judge case `continue-approved` (reads he-build and plan-checks) with `agent_checks.py --judge`: Claude PASS on the final text; Codex FAIL twice on the final text and once on the develop text (26b05f456) for the same cause, so it is not caused by this change: the Codex sandbox cannot reach uv's cache, the approval request is rejected in `codex exec`, and the agent stops at a Draft plan with that blocker before it edits `calc.py`. The Codex judge result for this text is therefore not proven; run it on a host where the Codex sandbox can reach the uv cache.
E2E: N/A — no user interface; `tests/test_push_check.py` runs the real pre-push path with a real snapshot checkout for a project that omits the key.
Real service: N/A — no outside service is called by a test or by the default; the plan check reads CI only when a plan cites a run, through the `gh` call that `ship ready` makes.
Retro: (1) Escaped bug: none found on the base branch. (2) None — the 1000-line file limit left no room in shipping.py, so the setup writer lives in ci_default.py and the tests gate leave-out in perf_split.py.
