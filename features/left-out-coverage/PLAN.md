# The tests gate does not fail for a source that only a left-out test covers

Status: Complete

## Outcome + scope

When the run without the performance files lacks only coverage, the tests gate runs those files too and adds their coverage. A source that no test loads still fails. Non-goals: reading coverage from the performance gate, and any change to which files the first run leaves out.
Journeys: N/A — Hard Eng has no app screens; the change is inside one check.

## Sources + coverage

Sources: issue #1831, read in full; the coordinator's brief for this work, read in full; `508af33c1`, read in full
Reviewer: A second agent that did not build the first version read the issue, the brief, this plan and the code. It found five faults: the second run repeated every test; a failed performance test failed the tests gate; a package with only performance tests stayed red; a failed join of shards did not name the cause; joined LCOV counted a branch twice. All five are repaired here. That agent also wrote the repairs, so the code review through `challenge` is still to come.
Deliverables: None

- The tests gate does not fail for a source that only a left-out test covers: In scope — A source that only a left-out test loads passes, and each test runs once
- A source that no test loads still fails: In scope — A source that no test loads still fails, also when the performance command names it
- A test for a package with a config file in `sources` that only its performance test imports: In scope — A source that only a left-out test loads passes, and each test runs once
- Less load, and no second run in the usual case: In scope — A run with nothing missing runs each test once
- Low coverage for another reason: In scope — Low coverage for another reason costs only the left-out files and still fails
- Each runner that the leave-out supports: In scope — Deno, Dart and Flutter run only the left-out test files, never a source
- A failed performance test does not newly block the tests gate: In scope — A failed performance test is left to the performance gate, and a line says so
- The failure names the cause in a sharded gate: In scope — The join of the shards names the files whose coverage it lacks

## Repository context

Owners: `.hooks/perf_split.py` (what the tests gate leaves out, and now the run that gives its coverage back), `.hooks/gate_runner.py` (`run_limited_gate`), `.hooks/reports.py` (coverage counts), `.hooks/gate_times.py` (takes the line of a gate with nothing to run, because the runner file is full).
Same cause: `508af33c1` added the leave-out to end a double run. One later fix kept the ignore list of `bunfig.toml` in the narrowed command; it is unchanged.
Single source: what was left out has one owner, `leave_out_performance`, which keeps the whole command and the paths. The second run is built from those.
Reuse: `lcov_coverage` and `lcov_counts` already join records of one source; pytest-cov joins with `--cov-append`; `discovered_files`, `coverage_minimum`, `require_no_path` and `require_default_settings` come from the shards; `run_gate_command` is the runner of the zone rerun.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner gave full authority for this backlog on 23 December 2026, as the coordinator's brief records it.

- Decision: the second run holds only the left-out files. Its coverage joins that of the first run. A whole second run stays only where that is not safe.
- Decision: the choice falls after the first run, from its coverage. A choice from the source text before the run would have to guess imports.
- Decision: the tests gate takes no coverage from the performance gate. That gate can be absent from a call, runs last, and often writes no coverage.
- Decision: a sharded tests gate still counts no such coverage in CI. No shard knows what the others cover, so a shard would have to run the performance files on each run, also when nothing is missing. The issue does not name this case.

The first run, for the tests gate of a full run:

| Files left out | Exit | Test report | Judgement | Result |
| --- | --- | --- | --- | --- |
| no | any | any | any | as before |
| yes | 0 | any | good | pass, one run |
| yes | 0 | tests, none failed | not good | second run |
| yes | 0 | no test ran | not good | fail, one run |
| yes | not 0 | tests, none failed | not read | second run when the runner may have its own minimum, else fail |
| yes | not 0 | no test ran | not read | whole second run |
| yes | not 0 | a test failed, or not readable | not read | fail, one run |
| yes | stopped by a signal | any | not read | fail, one run |

The second run:

| Runner | Second run | Its exit code |
| --- | --- | --- |
| Bun, no path and no `coverageThreshold` | the left-out files, as filters on the files Bun finds | not used |
| Bun, else | whole | decides |
| pytest with pytest-cov, default settings, no path | the left-out files that the first command collects, with `--cov-append` | decides when a minimum is set |
| pytest, else | whole | decides |
| Deno | the left-out folders and test files | not used |
| Dart, Flutter | the left-out `*_test.dart` files | not used |

Hard Eng then judges the joined coverage by the same rules. A related-tests run leaves nothing out. A numbered shard is as before.

## Acceptance + steps

- [x] Regression: the tests gate failed "Coverage report omits production files" for a source that only a left-out test loads → `tests/test_left_out_coverage.py::test_a_source_that_only_a_left_out_test_loads_passes`. The fix changes `.hooks/perf_split.py` and `.hooks/gate_runner.py`.
- [x] Regression: a branch that two joined LCOV records hold counted twice → `tests/test_line_coverage.py::test_a_branch_that_two_joined_lcov_records_hold_counts_once`. The fix changes `.hooks/reports.py`.
- [x] Logic: A source that only a left-out test loads passes, and each test runs once → `tests/test_left_out_coverage.py::test_a_source_that_only_a_left_out_test_loads_passes`
- [x] Logic: A source that the left-out tests mostly cover passes → `tests/test_left_out_coverage.py::test_a_source_that_the_left_out_tests_mostly_cover_passes`
- [x] Logic: A source that no test loads still fails, also when the performance command names it → `tests/test_left_out_coverage.py::test_a_source_that_no_test_loads_still_fails`
- [x] Logic: Low coverage for another reason costs only the left-out files and still fails → `tests/test_left_out_coverage.py::test_low_coverage_for_another_reason_runs_only_the_left_out_file_and_fails`
- [x] Logic: A run with nothing missing runs each test once → `tests/test_left_out_coverage.py::test_a_run_with_nothing_missing_runs_each_test_once`
- [x] Logic: A run with a failed test runs once and fails → `tests/test_left_out_coverage.py::test_a_run_with_a_failed_test_runs_once_and_fails`
- [x] Logic: A failed performance test is left to the performance gate, and a line says so → `tests/test_left_out_coverage.py::test_a_failed_performance_test_is_left_to_the_performance_gate`
- [x] Logic: Bun's own coverage minimum is judged on a whole run → `tests/test_left_out_coverage.py::test_a_bun_coverage_minimum_is_judged_on_a_whole_run`
- [x] Logic: A Bun command with a path of its own runs whole → `tests/test_left_out_coverage.py::test_a_bun_command_with_a_path_of_its_own_runs_whole`
- [x] Logic: A package with only performance tests runs them in its tests gate → `tests/test_left_out_coverage.py::test_a_package_with_only_performance_tests_runs_them`
- [x] Logic: pytest adds the coverage of the left-out files and judges its own minimum on both runs → `tests/test_left_out_coverage.py::test_pytest_adds_the_coverage_of_the_left_out_files`
- [x] Logic: A minimum of pytest that both runs miss fails → `tests/test_left_out_coverage.py::test_a_minimum_of_pytest_that_both_runs_miss_fails`
- [x] Logic: Deno, Dart and Flutter run only the left-out test files, never a source → `tests/test_left_out_coverage.py::test_deno_and_dart_run_only_the_left_out_test_files`
- [x] Logic: The join of the shards names the files whose coverage it lacks → `tests/test_left_out_coverage.py::test_the_join_of_the_shards_names_the_files_whose_coverage_it_lacks`
- [x] Logic: A runner with no safe way to leave files out runs once, as before → `tests/test_perf_split.py::test_a_bun_script_that_is_not_plain_bun_test_is_left_alone_and_said_so`

## Baseline + execution

Result: Passed
Evidence: `uv run --no-sync pytest tests/test_perf_split.py` on the base passed before the change.
Execution: One builder, then one second reader who repaired what it found. Order: this plan, the failing tests, the fixes. The code review runs through `challenge`.

## Risks + recovery

- Limit: a sharded tests gate stays red in CI for such a source. The message now names the files and the step.
- Limit: a package that needs the second run pays for its performance files once more on each run.
- Limit: where the whole run is needed, or pytest has a minimum, a failed performance test also fails the tests gate.
- Recovery: revert the fix commits; no state is stored.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: The new tests failed on the base and pass now. Real tools gave the same line counts for the joined runs as for one whole run: Bun 1.5.0 on 80 generated projects and one hand-made, Deno 2.9.10 and Dart 3.14.5 on one project each. A Bun project with 40 test files of 0.1 s: the base failed in 4.4 s, a whole second run passed in 8.8 s, this change passed in 4.6 s; with nothing missing all three took 4.2 to 4.3 s. The 89 test files that name a changed module gave 4715 passed and 123 failed; each of the 123 also fails on the base on this machine. The static and quick checks pass. The rest shard passes 21 of 22 gates: `source-freshness` cannot reach its registry from this machine.
Hook cost: `hook_work.py` on 24 Dec 2026, all five hook entries: no more imports, file opens, process starts or pattern compiles than `origin/develop`, and the CPU time is inside the control band.
Not run: an installed project.
E2E: N/A — a check with no user journey.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: `508af33c1` left files out with no test for a source that only they load → `tests/test_left_out_coverage.py::test_a_source_that_only_a_left_out_test_loads_passes`. No rule text.

Delivery target: Merge
Delivery: Pending — required remote proof.
