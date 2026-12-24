# One time limit holds for a whole gate, and each wait after a kill ends (#1329)

Status: Complete

## Outcome + scope

A gate has one limit for all that it runs, a stop in the first of two runs stays visible, and a killed command cannot hold the check. Non-goals: a higher limit, a new option, a load check, a queue, a second try of a gate that timed out.
Journeys: N/A — no person uses a screen or a message here; agents run a command.

## Sources + coverage

Sources: issue #1329 (`issue-1329.md`), read in full; the batch plan line (`batch-plan.md`), read in full; the coordinator's rulings for this branch, read in full; the shared builder rules (`shared-rules.md`), read in full
Reviewer: a second reader read the issue, this plan and the code after the first build, with probes on the base and on the branch. It found four faults in the code: the second run paid for the preparation of the first run; a tests gate stopped at its limit when no test file had changed, because the rest was asked for too early; the package analysis paid for the preparation of the changed Dart files; and a gate that stopped in the first run did not fail when the second run found a recorded pass. It found one false sentence here: the pass over the limit was not below one second, because each layer rounded again. It named three steps whose limit no test held, and one more wait without an end, in the version check of the tools. Each has a row below
Deliverables: None

- #1329 fault 1, "A Semgrep retry (`run_settled`)": In scope — each Semgrep retry takes what is left of the gate's limit
- #1329 fault 1, "each TypeScript project check (`run_projects`)": In scope — each TypeScript project takes what is left of the gate's limit
- #1329, "One deadline per gate for the whole command, with each run, retry and project taking what is left.": In scope — the steps of one gate share its limit
- #1329, "A hit names the gate and the limit.": In scope — a project with no time left does not start, and the hit names the limit
- Rulings, "a hit names the gate and the limit", in the FAIL line: In scope — the PASS and FAIL lines say that the limit is for the gate
- #1329, "No limit is raised.": In scope — the second run takes what the first run left, and the next check starts with a new limit
- #1329 fault 2, "a first-run timeout is never shown, and the second run gets a new full limit": In scope — a gate that stopped in the first run stays stopped after the second
- #1329 fault 3, "`process.communicate()` after a kill in `process_group.run_in_group`": In scope — the wait after a kill ends when a child holds the pipe
- #1329 fault 3, the same wait after the kill of a tool that does not answer `--version`: In scope — the version check of a tool ends when a child holds the pipe
- #1329 fault 3, "the uv restart in `tool_setup.ensure_python_runtime`": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the rulings ask for a Limit when it costs a process start, and it does; see Risks
- #1329 fault 4, "passes only when the local uv cache already holds PyYAML": In scope — the named test passes with no network, an empty uv cache and a `python3` with no PyYAML
- #1329, "when a gate times out and its files equal a recorded clean run, rerun it once on its own after the other gates end": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); a gate that timed out has used its whole limit, so nothing is left for a second try
- #1329, "print the last good time": In scope — the note of a stopped gate prints its recent passing times, as on the base
- #1329, "No load check and no queue.": In scope — the steps of one gate share its limit

## Repository context

Owners: `.hooks/gate_times.py` owns gate limits and has room; `.hooks/gate_runner.py` runs a gate; `.hooks/semgrep_report.py` has the retries; `.hooks/untrusted_input.py` reads the TypeScript settings; `.hooks/debt.py` starts the second run; `.hooks/process_group.py` kills a group; `.hooks/zone_rerun.py` runs the changed test files again; `.hooks/tool_setup.py` asks each tool for its version.
Same cause: #1195 and #1778 dealt with the record of a stopped gate; both helped, and neither shared the limit. Each function in `.hooks` that a gate gives `timeout` was read. Fixed too: the changed Dart files, which run before the package analysis, and the settings that TypeScript prints for each project. The steps that stay are in Risks.
Single source: `time_left` in `.hooks/gate_times.py` is the one owner of "what is left of a limit", and `kill_group` there the one owner of the kill of a group, which was in two places; `drained` there is the one owner of the wait after a kill, which was in three. Paths searched: `.hooks`, `tests`, `.agents`, `docs`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the maintainer's instruction of 23 December 2026 to fix all open issues; the coordinator owns review, push and delivery.
Decision: each function that starts several commands takes its `timeout` as one limit for all of them. No function gets a new meaning for its caller.
Decision: the limit starts when the command of the gate is ready. The preparation before it (the settings that Hard Eng judges) keeps a limit of its own, as on the base, because `tests/test_gate_limits.py::test_a_slow_start_is_not_a_stop_at_the_limit` holds that a slow start is not a stop.
Decision: only runs count against the limit: from the moment that the command is ready until the gate ends. The preparation of the first run, and that of the changed Dart files, takes nothing from a later run.
Decision: the recorded time of a package analysis leaves out the changed Dart files, as on the base.
Decision: the second run of `settled_run` counts the seconds that the gate ran in the first run, not the time that other gates took between them.
Decision: the words "per command" in the PASS and FAIL lines become "per gate", because they would be false now.
Decision: each layer hands on the exact rest, with no rounding. Only the message of a stopped gate rounds it up to whole seconds, one time.
Decision: the wait after a kill is 5 seconds. A killed group ends at once; only a child that left the group can hold the pipe longer.

### Closed tables

All else is as on the base.

| A gate starts a command after its preparation | Result |
| --- | --- |
| time is left | the command gets the exact seconds that are left |
| no time is left | it does not start; the gate stops at its limit |
| no time is left, and the gate has no more command to start | the gate keeps its result |

| Second run of `settled_run` | Mark | Limit |
| --- | --- | --- |
| the gate stopped in the first run | stays; the gate fails | what is left |
| the gate stopped in the first run, and the second finds a recorded pass | stays; the gate fails | no run |
| the gate did not stop | none, unless the second run stops | what is left |
| the gate did not run in the first run | none, unless the second run stops | full |

| After a kill | Result |
| --- | --- |
| the pipe closes within 5 seconds | as on the base |
| a child outside the group holds the pipe | the check goes on with the output that it read |

## Acceptance + steps

- [x] Regression: each Semgrep retry takes what is left of the gate's limit → `tests/test_gate_deadline.py::test_a_semgrep_retry_takes_what_is_left`; fixed file `.hooks/semgrep_report.py`
- [x] Regression: each TypeScript project takes what is left of the gate's limit → `tests/test_gate_deadline.py::test_each_typescript_project_takes_what_is_left`; fixed file `.hooks/gate_runner.py`
- [x] Regression: a project with no time left does not start, and the hit names the limit → `tests/test_gate_deadline.py::test_a_project_with_no_time_left_does_not_start_and_names_the_limit`; fixed file `.hooks/gate_runner.py`
- [x] Regression: each read of a TypeScript config takes what is left → `tests/test_gate_deadline.py::test_each_read_of_a_typescript_config_takes_what_is_left`; fixed file `.hooks/untrusted_input.py`
- [x] Regression: the steps of one gate share its limit → `tests/test_gate_deadline.py::test_the_steps_of_one_gate_share_its_limit`; fixed file `.hooks/gate_runner.py`
- [x] Regression: the package analysis takes what the changed Dart files left → `tests/test_gate_deadline.py::test_the_package_analysis_takes_what_the_changed_dart_files_left`; fixed file `.hooks/gate_runner.py`
- [x] Regression: a gate that stopped in the first run stays stopped after the second → `tests/test_gate_deadline.py::test_a_gate_that_stopped_in_the_first_run_stays_stopped_after_the_second`; fixed file `.hooks/debt.py`
- [x] Regression: the second run takes what the first run left, and the next check starts with a new limit → `tests/test_gate_deadline.py::test_the_second_run_takes_what_the_first_run_left_and_the_next_check_starts_new`; fixed file `.hooks/debt.py`
- [x] Regression: the wait after a kill ends when a child holds the pipe → `tests/test_gate_deadline.py::test_the_wait_after_a_kill_ends_when_a_child_holds_the_pipe`; fixed file `.hooks/process_group.py`
- [x] Logic: a tests gate with no changed test file keeps its pass when its time is over → `tests/test_gate_deadline.py::test_a_gate_with_no_changed_test_file_keeps_its_pass_when_its_time_is_over`
- [x] Regression: the second coverage run of a tests gate takes what is left → `tests/test_gate_deadline.py::test_the_second_coverage_run_takes_what_is_left`; fixed file `.hooks/perf_split.py`
- [x] Regression: the version check of a tool ends when a child holds the pipe → `tests/test_gate_deadline.py::test_the_version_check_of_a_tool_ends_when_a_child_holds_the_pipe`; fixed file `.hooks/tool_setup.py`
- [x] Logic: a slow preparation takes nothing from the second run → `tests/test_gate_deadline.py::test_a_slow_preparation_takes_nothing_from_the_second_run`
- [x] Logic: the preparation of the changed Dart files takes nothing from the package analysis → `tests/test_gate_deadline.py::test_the_preparation_of_the_changed_dart_files_takes_nothing_from_the_package_analysis`
- [x] Logic: a gate that stopped in the first run fails when the second finds a recorded pass → `tests/test_gate_deadline.py::test_a_gate_that_stopped_fails_when_the_second_run_finds_a_recorded_pass`
- [x] Logic: the layers of a gate add nothing to its limit, and the message names whole seconds → `tests/test_gate_deadline.py::test_the_layers_of_a_gate_add_nothing_to_its_limit`
- [x] Logic: the rerun behind UTC takes what is left → `tests/test_gate_deadline.py::test_the_rerun_behind_utc_takes_what_is_left`
- [x] Logic: the shard command takes what is left → `tests/test_gate_deadline.py::test_the_shard_command_takes_what_is_left`
- [x] Logic: the scanner check takes what is left → `tests/test_gate_deadline.py::test_the_scanner_check_takes_what_is_left`
- [x] Logic: a slow preparation is not a stop at the limit, as on the base → `tests/test_gate_limits.py::test_a_slow_start_is_not_a_stop_at_the_limit`
- [x] Logic: the PASS and FAIL lines say that the limit is for the gate → `tests/test_time_signal.py::test_a_gate_result_line_names_its_limit`
- [x] Logic: the named test passes with no network, an empty uv cache and a `python3` with no PyYAML → `tests/test_debt_change.py::test_an_update_scan_that_cannot_reach_github_records_only_with_the_parents_answer`
- [x] Logic: the note of a stopped gate prints its recent passing times, as on the base → `tests/test_gate_timeouts.py::test_a_gate_that_stops_at_its_limit_names_its_recent_passes_and_its_command`
- [x] Regression: a run that a busy machine held back takes nothing from the runs after it, and its line names whole seconds (#1436, second reader) → `tests/test_busy_machine.py::test_a_run_that_a_busy_machine_held_back_leaves_the_rest_its_time`, `tests/test_busy_machine.py::test_a_project_after_one_that_a_busy_machine_held_back_starts`, `tests/test_busy_machine.py::test_a_gate_that_a_busy_machine_holds_back_goes_on_and_passes`; fix in `.hooks/gate_times.py`

## Baseline + execution

Result: Passed
Evidence: On the code of the base the first 11 cases of the new test file fail, each for the stated fault. The named test fails there with an empty uv cache, no network and a `python3` with no PyYAML.
Execution: One builder. Order: this plan, all red tests, then one fix commit for each fault. After the second reader: its rows, all red tests, then one fix commit for each fault.

## Risks + recovery

- Existing tests: the words of the limit change by the Decision. Old: `limit 30s per command`. New: `limit 30s per gate`. Reason: the limit is now for the whole gate. Files: `tests/test_time_signal.py`, `tests/test_temp_budget.py`.
- A gate whose steps together pass the limit now stops, also when each step alone was below it. Its next run gets the full budget, as after each time-out.
- A second run after fixed files can stop because the first run used the time. A new `adopt` then starts from the fixed files with a new limit.
- Existing tests: `rerun_behind_utc` gets a function that answers the seconds left, not a number. Old: `(120, "HEAD")`. New: `(lambda: 120, "HEAD")`. Reason: it asks only when the rerun starts. No expected value changes. Files: `tests/test_gitleaks_env.py`, `tests/test_shard_split_safe.py`.
- Existing test: `tests/test_capture_freshness.py` holds the list of the names from other hook files that the tool setup of a capture uses. The list gets `drained`. A capture calls it only after a tool gave no answer to `--version`, so it changes no image and `.hooks/gate_times.py` is not a file that takes the image.
- Old stops that stay: `tests/test_debt_time_limit.py`, `tests/test_gate_limits.py`, `tests/test_gate_timeouts.py` and `tests/test_semgrep_rescan.py` keep their expected values.
- Cost on hook paths: a few clock reads for each gate; no new import, file read or process start. See Verification.
- Limit: the restart through uv has no limit of Hard Eng. The restart replaces the process, and uv stays the parent of the whole check, so an alarm would end the check too. A limit needs one more uv start before the restart. That start would slow each hook on a machine whose uv is newer than its cached PyYAML. With a cached PyYAML the restart uses no network. Without one, uv's own limits hold: with an index that never answers, uv 0.11.32 stopped by itself after 126 seconds.
- Limit: a gate can use up to its limit for the preparation and its limit again for the runs. In the preparation the TypeScript config reads share one limit. The Fallow and Dart Decimate settings and the judged copies start several short tool calls, and each call gets the whole limit, as on the base. The package list gets the time that was left when its step began.
- Limit: a gate can pass its limit by the time that its last command needs to end after the kill, which is at most 5 seconds, and by the work of Hard Eng itself after that command, such as the read of a report.
- Limit: a child that left the group lives on after the kill, as on the base. Only the wait for it ends.
- Limit: when a tool call with its own shorter limit times out in the first run, the gate keeps the mark and fails, also when the second run passes.
- Boundary: nothing outside the project is read or written.
- Recovery: revert the fix commits. No stored form changes.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On the code after the second reader, against `base-1329`: `check --static` and `--quick` exit 0. In the rest shard 21 gates pass and `source-freshness` fails, because the registry answers this machine with HTTP 403. The red proof gives 11 RED and 0 bad, and the CI form of the regression check proves all 11. The probes of the second reader give the stated results. With the full limit put back in the rerun behind UTC, in the shard command or in the scanner check, one test fails each time. The 150 test files that name a changed function gave 7,407 passed and 12 failed. Two of the 12 were the list in `tests/test_capture_freshness.py`, which now names the new function; that file passes. The other 10 fail on the base on this machine too. The hook cost run has a verdict for all five hooks, pre-push included: no count is above the base, and the CPU time is inside the noise.
Owed: the independent review through `challenge`, and the CI run.
E2E: N/A — no user journey; the tests run gates, a real process group and `adopt` on real Git repositories.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — none.
Retro: The first tests moved the clock only in runs, never in a preparation, so they did not show what the second run paid for. The new tests move it in both. The false bound came from rounding in more than one layer; one test now holds the sum of the layers. No new rule is needed.

Delivery target: Merge
Delivery: Pending — the CI run of the pull request.
