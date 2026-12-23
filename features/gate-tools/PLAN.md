# A gate runs the tool that it names, and leaves nothing behind (#1422, #1383, #1404, #1412)

Status: Draft

## Outcome + scope

An update records the findings of a package script gate whose pinned tool moved. A check names the copies of the tools that it prepared, refuses a Fallow copy of another version, and calls a missing tool missing. An Apple gate does not start while Xcode waits for its first-launch step. A gate that stops at its limit leaves no browser behind. Non-goals: a reader for shell scripts, a version rule for tools that a project installs itself, and a change of any time limit.
Journeys: N/A — Hard Eng has no app screens; only gate runs and printed lines change.

## Sources + coverage

Sources: issue #1422 with its comment, read in full; issue #1383 with its comment, read in full; issue #1404, read in full; issue #1412, read in full
Reviewer: Pending
Deliverables: None

- Issue #1422, a script gate with a moved pin is changed: In scope — a package script that Hard Eng runs as its own pinned tool is changed when that pin moved
- Issue #1422, a script gate whose tool pin did not move is not: In scope — a script whose tool pin did not move is not changed
- Issue #1422, a script that does not exist is not changed and does not raise: In scope — a script or a package file that does not exist is not changed and does not raise
- Issue #1422, comment, "a closed list of launcher forms that the gate check accepts today, taken from the gate check's own code": In scope — a package script that Hard Eng runs as its own pinned tool is changed when that pin moved
- Issue #1422, comment, "Every form outside the list gets one stated result", which also covers a script that runs two tools: In scope — each other script form keeps the result of the gate's own words
- Issue #1422, comment, "One read of each `package.json` per run": In scope — each package file is read one time for all its script gates
- Issue #1422, comment, a comparison on sealed copies of real projects before the first review: Later — coordinator — Authority: "installed projects are private, so public CI logs would name them" (AGENTS.override.md)
- Issue #1383, suggestion 1, and its comment, the version and path of each tool: In scope — the full check prints the version and the path of each native tool that it prepared
- Issue #1383, suggestion 2, and its comment, the refusal: In scope — a Fallow report that another version wrote is refused with both versions and the path
- Issue #1383, suggestion 3, a missing tool: In scope — a gate that ends with exit 127 because a program is missing says so, with the install step
- Issue #1404, suggestion 1, the status question before an Apple gate: In scope — a run with an Apple gate asks Xcode one time before its first gate
- Issue #1404, suggestion 2, stop at once with the step: In scope — an Xcode that is not ready, or gives no answer, stops the run with the step for the user
- Issue #1404, suggestion 3, other projects pay nothing: In scope — a run with no Apple gate does not ask Xcode
- Issue #1412, a gate timeout stops each daemon of the gate: In scope — a gate that stops at its limit leaves no daemon and no browser that it started
- Issue #1412, "a test that times out a gate with a live browser session": In scope — the same holds for a real agent-browser session with its real browser
- Issue #1412, "at pytest session end": Later — coordinator — Authority: "Optional improvements + extra infra only on explicit request; never for robustness/best practice/future needs." (AGENTS.md)

## Repository context

Owners: `.hooks/command_words.py` (the forms of a gate that runs a judged tool, and the package file), `.hooks/tool_setup.py` (the pins, and which command Hard Eng starts), `.hooks/update_gates.py` (`changed_gate_keys`), `.hooks/debt.py` (which output is never an old finding), `.hooks/semgrep_report.py` (`run_settled`, the one place that runs a gate), `.hooks/swift_setup.py` (Apple), `.hooks/gitleaks_scan.py` (`run_gate_command`, the environment of a gate). Two new small modules: `.hooks/tool_copies.py`, because `.hooks/tool_setup.py` has 997 lines, and `.hooks/gate_leftovers.py`, because `.hooks/process_group.py` is in the work of another branch and the code must load only after a time-out.
Same cause: #1422 has the same root as the Biome path, which follows a script by its own code; both now read the package file through one function. Searched `.hooks/` for `tool_name(word)`, `package_script_invocation(`, `TimeoutExpired`, `returncode == 127` and `FirstLaunch`: no other place compares a gate with moved pins, reads exit 127 or asks Xcode.
Single source: the accepted script forms stay in `direct` and `managed_scanner_command`, which the gate check and the gate run already use; `manifest_scripts` in `.hooks/command_words.py` is the one reader of a package file for scripts.

## Decisions + authorization

Blockers: The second reader has not run, because this builder may start no other agent. Question for the coordinator: who runs the second reader, which gets only the four issues and this plan? After its result is on the `Reviewer:` line, the plan can go to Ready.
Handoff: Clarification
Authority: Autonomous — the maintainer ordered the open issues of this repository to be fixed and left design choices to the builder. Scope: one pull request into `develop`.

- Decision (#1422): the list is the code that starts the gate. `direct` holds the forms for fallow and gitleaks, and `managed_scanner_command` those for dart-decimate and react-doctor. When they turn a script into a tool, Hard Eng runs its own pinned copy, so a moved pin changes that gate.
- Decision (#1422): each form outside the list keeps the result of the gate's own words, so it is mostly not changed. A wrong hit lets an unchanged gate record new debt, and nobody sees it. A miss fails the update pull request, and everybody sees it. So a chain, a wrapper such as `env`, a nested shell, a script that starts a script and a script file are not followed. The two-tool test of the issue is replaced by this rule, as the later comment asks.
- Decision (#1383): Hard Eng already starts its own pinned copy for each form that it can read, so an old copy in a package folder can run only behind a command that it cannot read. There the Fallow report names the version that wrote it. That proof needs no reading of scripts.
- Decision (#1383): the rule table. The report has another version: refused, whatever the exit code. The report has the pinned version, no version or cannot be read: as before. A command that Hard Eng starts as its own Fallow: not read again.
- Decision (#1383): only Fallow. A project may install its own TypeScript or Biome on purpose, and a refusal there would stop correct projects.
- Decision (#1383): the refusal and the missing-tool note are never old findings to record, like a Semgrep scan that did not finish. Else an install could record a wrong run as debt, and a later check would pass.
- Decision (#1383): the version and path lines are printed only by a full check, after it prepared the tools. The quick check of Stop prints nothing new.
- Decision (#1404): an Apple gate is a gate whose command holds `xcodebuild` or `simctl`. The question is asked before the first gate, so an adoption that hangs today stops too and records nothing. No `xcodebuild` on the machine: as before.
- Decision (#1412): the proof that a process belongs to the gate is a variable in its environment that holds the random folder name of that one gate run. Only the gate sets it, so only a process that the gate started can carry it. Each process that a proved process started is proved too, because a browser can write over its own environment. A folder name in a command line is no proof, because any person can type it.

## Acceptance + steps

- [x] Regression: an update did not count a script gate whose tool moved → `tests/test_update_script_gates.py::test_a_script_that_hard_eng_runs_as_a_pinned_tool_is_changed_when_that_pin_moved`. The fix changes `.hooks/command_words.py`, `.hooks/project_setup.py` and `.hooks/update_gates.py`.
- [x] Regression: a gate passed with an old Fallow copy, and a missing tool was not named → `tests/test_tool_copies.py::test_a_fallow_copy_of_another_version_is_refused_with_both_versions_and_its_path`, `tests/test_tool_copies.py::test_a_missing_tool_is_called_missing_with_its_step_and_is_never_recorded`. The fix changes `.hooks/tool_copies.py`, `.hooks/scan_findings.py`, `.hooks/semgrep_report.py`, `.hooks/debt.py`, `.hooks/tool_setup.py` and `.hooks/process_group.py`.
- [x] Regression: an Apple gate started while Xcode waited for its first-launch step → `tests/test_first_launch.py::test_an_apple_gate_stops_the_check_with_the_step_before_any_gate_runs`. The fix changes `.hooks/swift_setup.py` and `.hooks/gate_runner.py`.
- [x] Regression: a daemon outlived a gate that stopped at its limit → `tests/test_gate_leftovers.py::test_a_gate_stopped_at_its_limit_leaves_no_daemon_and_no_browser`. The fix changes `.hooks/gate_leftovers.py`, `.hooks/gitleaks_scan.py` and `.hooks/process_group.py`.
- [x] Logic: a package script that Hard Eng runs as its own pinned tool is changed when that pin moved → `tests/test_update_script_gates.py::test_a_script_that_hard_eng_runs_as_a_pinned_tool_is_changed_when_that_pin_moved`
- [x] Logic: a script whose tool pin did not move is not changed → `tests/test_update_script_gates.py::test_a_script_whose_tool_pin_did_not_move_is_not_changed`
- [x] Logic: each other script form keeps the result of the gate's own words → `tests/test_update_script_gates.py::test_each_form_outside_the_accepted_list_keeps_the_result_of_the_gate_words`
- [x] Logic: a script or a package file that does not exist is not changed and does not raise → `tests/test_update_script_gates.py::test_a_script_that_does_not_exist_is_not_changed_and_does_not_raise`, `tests/test_update_script_gates.py::test_a_folder_with_no_package_file_is_not_changed_and_does_not_raise`
- [x] Logic: each package file is read one time for all its script gates → `tests/test_update_script_gates.py::test_each_package_file_is_read_one_time_for_all_its_script_gates`
- [x] Logic: the full check prints the version and the path of each native tool that it prepared → `tests/test_tool_copies.py::test_a_check_prints_the_version_and_the_path_of_each_tool_it_prepared`
- [x] Logic: a Fallow report that another version wrote is refused with both versions and the path → `tests/test_tool_copies.py::test_a_fallow_copy_of_another_version_is_refused_with_both_versions_and_its_path`, `tests/test_tool_copies.py::test_a_copy_outside_the_folders_of_the_gate_is_said_to_be_unseen`
- [x] Logic: a report of the pinned version, of no version or that cannot be read keeps its result → `tests/test_tool_copies.py::test_a_fallow_report_of_the_pinned_version_or_of_no_version_passes`, `tests/test_tool_copies.py::test_a_report_that_cannot_be_read_keeps_its_own_error`
- [x] Logic: a gate that ends with exit 127 because a program is missing says so, with the install step → `tests/test_tool_copies.py::test_a_missing_tool_is_called_missing_with_its_step_and_is_never_recorded`, `tests/test_tool_copies.py::test_a_missing_program_that_hard_eng_does_not_pin_gets_the_install_step`
- [x] Logic: the missing program is read from the words of real shells, and no other line names one → `tests/test_tool_copies.py::test_the_missing_program_is_read_from_the_words_of_each_real_shell`, `tests/test_tool_copies.py::test_only_the_words_of_a_missing_program_name_one`
- [x] Logic: a run with an Apple gate asks Xcode one time before its first gate → `tests/test_first_launch.py::test_a_ready_xcode_is_asked_one_time_and_the_gates_run`
- [x] Logic: an Xcode that is not ready, or gives no answer, stops the run with the step for the user → `tests/test_first_launch.py::test_an_apple_gate_stops_the_check_with_the_step_before_any_gate_runs`, `tests/test_first_launch.py::test_an_xcode_that_does_not_answer_stops_the_check`, `tests/test_first_launch.py::test_a_recording_stops_too_and_records_no_apple_finding`
- [x] Logic: a run with no Apple gate does not ask Xcode, and a machine with no Xcode keeps the error of the gate → `tests/test_first_launch.py::test_a_check_with_no_apple_gate_does_not_ask_xcode`, `tests/test_first_launch.py::test_a_machine_with_no_xcode_keeps_the_error_of_the_gate`
- [x] Logic: a gate that stops at its limit leaves no daemon and no browser that it started → `tests/test_gate_leftovers.py::test_a_gate_stopped_at_its_limit_leaves_no_daemon_and_no_browser`
- [x] Logic: the same holds for a real agent-browser session with its real browser → `tests/test_gate_leftovers.py::test_a_real_browser_session_does_not_outlive_its_gate`
- [x] Logic: a process without the mark of this gate run is never stopped, also when its command line names the gate's folder → `tests/test_gate_leftovers.py::test_only_a_process_that_carries_the_mark_of_the_gate_is_stopped`, `tests/test_gate_leftovers.py::test_the_mac_list_counts_only_what_follows_the_command`
- [x] Logic: a stopped gate with no process left prints nothing new → `tests/test_gate_leftovers.py::test_a_gate_with_no_process_left_says_nothing`

## Baseline + execution

Result: Passed
Evidence: `check --static` on the starting code: 6 PASS and no failed gate; its one refusal is that a plan of an earlier branch of this local join is still Ready.
Execution: one builder, then the second reader of the coordinator, then a reviewer with no context through `challenge`. Order: this plan, then for each issue the failing tests and the fix.

## Risks + recovery

- Existing tests: no expected value changes. The callers of the changed functions are found with `grep -rln "<function>" tests/`.
- Shared reach: `.hooks/gate_runner.py` gets one line and `.hooks/process_group.py` a few, because another branch works in them.
- Cost: a passing gate gets one more variable and loads no new module. A full check resolves the path of each prepared tool one more time. A run with an Apple gate starts `xcodebuild` one time.
- New stops: an Apple run on a machine where Xcode is not ready, and a Fallow gate whose report comes from another version. Both need the comparison on real projects before they land.
- Limit: no Mac and no Xcode were used. The tests use a fake `xcodebuild`, and the Mac form of the process list is tested on written lines only.
- Limit: a process that got a clean environment, and whose parent ended before the limit, carries no proof, so it stays.
- Limit: a tool that `uvx` starts has its exact version in its command and no path line.
- Recovery: revert the fix commit of the issue; no stored state changes.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: the four new test files pass, 56 tests. Each Regression row fails on the code before its fix. The focused files of the changed functions pass, except tests that also fail on the starting code. `check --static` passes. `check --quick` passes each gate and still stops at the commit order, which it measures over the whole local join of unlanded branches; measured from the start of this branch the order is clean. `hook_work.py`: Stop, session and guard do no more work; pre-push has one more import and four more file opens for the tool line, no more process starts, and its CPU time is inside the control band. Still owed: the second reader, the comparison on real projects and `challenge`.
E2E: N/A — no user journey; runs of the check, of a gate and of a real browser session prove the changes in the test files above.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: the first fix of #1412 put a random value into the environment that a gate gets, and a test of another owner that compares two such environments failed; the mark is now set where the process starts. The focused tests of a shared function found it, so no new rule is needed.

Delivery target: Merge
Delivery: Pending — required remote proof.
