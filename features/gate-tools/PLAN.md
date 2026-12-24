# A gate runs the tool that it names, and leaves nothing behind (#1422, #1383, #1404, #1412)

Status: Ready

## Outcome + scope

An update records the findings of a package script gate whose pinned tool moved, when Hard Eng can read the script as that one tool. A full check names the native tools that it prepared, refuses a Fallow report that another version wrote, and says which program is missing when a gate ends with exit 127; that gate still fails. A run with an Apple gate stops with the step for the user while Xcode waits for its first-launch step. A gate that stops at its limit also stops each daemon and browser that is proved to come from it. Non-goals: a reader for shell scripts, a version rule for tools that a project installs itself, and a change of any time limit.
Journeys: N/A — Hard Eng has no app screens; only gate runs and printed lines change.

## Sources + coverage

Sources: issue #1422 with its comment, read in full; issue #1383 with its comment, read in full; issue #1404, read in full; issue #1412, read in full
Reviewer: a second reader read only the four issues and this plan. Lacking: the refusal and the printed line for the tools other than Fallow and the native ones, whether exit 127 still fails, and the two Xcode commands. Wrong: two rows of #1383 shown as whole that are partial, the reasons to put off the session end of pytest and the comparison on real projects, "one stated result", the dropped test of a script with two tools, a missing package file named as a wish of the issue, and "leaves no daemon" with no limit. No source: six rules, now named as decisions of the builder. Unclear: six places, such as ticked boxes in a Draft and a baseline that passed beside a refusal. Each point is repaired below.
Deliverables: None

- Issue #1422, a script gate with a moved pin is changed: In scope — a package script that Hard Eng runs as its own pinned tool is changed when that pin moved
- Issue #1422, a script gate whose tool pin did not move is not: In scope — a script whose tool pin did not move is not changed
- Issue #1422, a script that does not exist is not changed and does not raise: In scope — a script that does not exist is not changed and does not raise
- Issue #1422, comment, "a closed list of launcher forms that the gate check accepts today, taken from the gate check's own code": In scope — a package script that Hard Eng runs as its own pinned tool is changed when that pin moved
- Issue #1422, comment, "Every form outside the list gets one stated result", and its direction: In scope — a script form outside the list counts as no tool
- Issue #1422, "a script that runs two tools is changed when either pin moved": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); not built: such a script is a chain, which is outside the closed list that the later comment asks for, so it counts as no tool. The comment does not say that this test falls away. It stays open in the issue.
- Issue #1422, comment, "One read of each `package.json` per run": In scope — each package file is read one time for all its script gates
- Issue #1422, comment, "Before the first review: a comparison on sealed copies of real projects": Later — coordinator — Authority: "Installed projects and agent sessions stay on the Mac: installed projects are private, so public CI logs would name them" (AGENTS.override.md); not run yet, because it needs copies of private projects. It is owed before the first code review through `challenge`.
- Issue #1383, suggestion 1, and its comment, the version and path of each tool, the part for native tools: In scope — prints the version and the path of each native tool that it prepared
- Issue #1383, suggestion 1, and its comment, the version and path of each other tool: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); not built: a tool that `uvx` starts has its exact version in its command and gets no path line, and a tool that the project installs has no pin of Hard Eng. The quick check of Stop prints no line.
- Issue #1383, suggestion 2, and its comment, the refusal, the part for Fallow: In scope — a Fallow report that another version wrote is refused
- Issue #1383, suggestion 2, and its comment, the refusal for each other tool: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); not built, for the reasons in the decision "only Fallow" below. The part for React Doctor stays open.
- Issue #1383, suggestion 3, a missing tool is reported as missing, with the install step: In scope — a gate that ends with exit 127 because a program is missing says so, with the install step
- Issue #1383, suggestion 3, "not as a gate failure": Later — coordinator — Authority: "Gates stay required even if Hard Eng/updater fails." (AGENTS.md); not chosen: the gate did not run, so the check still fails. Only the words change.
- Issue #1404, suggestion 1, `xcodebuild -checkFirstLaunchStatus` before an Apple gate: In scope — a run with an Apple gate asks Xcode one time before its first gate
- Issue #1404, suggestion 2, stop at once and print `sudo xcodebuild -runFirstLaunch`: In scope — an Xcode that is not ready stops the run with the step for the user
- Issue #1404, suggestion 3, other projects pay nothing: In scope — a run with no Apple gate does not ask Xcode
- Issue #1412, a gate timeout stops each daemon of the gate: In scope — a gate that stops at its limit also stops each daemon and each browser that is proved to come from it
- Issue #1412, "stop each daemon whose data folder sits under the gate's temp folder": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); not chosen as the proof: a folder name in a command line can be typed by any person. A mark in the environment takes its place as the proof.
- Issue #1412, "a test that times out a gate with a live browser session": In scope — the same holds for a real agent-browser session with its real browser
- Issue #1412, "at pytest session end": Later — coordinator — Authority: "Before adding files, dependencies or machinery, state the current requirement and why the existing code or a direct command is insufficient." (AGENTS.override.md); the issue asks for it, and it is not built. The issue did not check if a normal pass leaves a session, and this change did not measure it. `tests/conftest.py` already closes the shared browser of the capture tests there. It stays open in the issue.

## Repository context

Owners: `.hooks/command_words.py` (the forms of a gate that runs a judged tool, and the package file), `.hooks/tool_setup.py` (the pins, and which command Hard Eng starts), `.hooks/update_gates.py` (`changed_gate_keys`), `.hooks/debt.py` (which output is never an old finding), `.hooks/semgrep_report.py` (`run_settled`, the one place that runs a gate), `.hooks/swift_setup.py` (Apple), `.hooks/gitleaks_scan.py` (`run_gate_command`, the environment of a gate). Two new small modules: `.hooks/tool_copies.py`, because `.hooks/tool_setup.py` had 997 of the 1,000 lines that a file may have, and `.hooks/gate_leftovers.py`, so that its code loads only after a time-out. `.hooks/process_group.py` has room and starts each gate, so it holds the mark of a gate run and the call for exit 127.
Same cause: #1422 has the same root as the Biome path, which follows a script by its own code; both now read the package file through one function. Searched `.hooks/` for `tool_name(word)`, `package_script_invocation(`, `TimeoutExpired`, `returncode == 127` and `FirstLaunch`: no other place compares a gate with moved pins, reads exit 127 or asks Xcode.
Single source: the accepted script forms stay in `direct` and `managed_scanner_command`, which the gate check and the gate run already use; `manifest_scripts` in `.hooks/command_words.py` is the one reader of the scripts that a gate command names. The older function of the same name in `.hooks/e2e_ports.py` reads no file: it takes a text that its callers hold, for other rules.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the maintainer ordered the open issues of this repository to be fixed and left design choices to the builder. Scope: one pull request into `develop`.

- Decision (#1422): the list is the code that starts the gate. `direct` holds the forms for fallow and gitleaks, and `managed_scanner_command` those for dart-decimate and react-doctor. When they turn a script into a tool, Hard Eng runs its own pinned copy, so a moved pin changes that gate.
- Decision (#1422): a folder with no package file is handled like a script that does not exist. The issue names only the script; this case is from the builder.
- Decision (#1422): each script form outside the list has one result: it counts as no tool. The gate is then changed only for a reason that counted before, such as a moved tool in the gate's own command or a changed entry. The direction is on purpose. A wrong hit lets an unchanged gate record new debt, and nobody sees it. A miss fails the update pull request, and everybody sees it. So a chain, a wrapper such as `env`, a nested shell, a script that starts a script and a script file are not followed. A script with two tools is a chain, so the test that the issue asks for it is not built.
- Decision (#1383): for each Fallow command that Hard Eng can read, it starts its own pinned copy. An old copy in a package folder runs only when the gate hides Fallow in a command that Hard Eng cannot read, such as a shell with a chain. For such a gate, the Fallow report names the version that wrote it. That proof needs no reading of scripts.
- Decision (#1383): the rule table. The report has another version: refused, whatever the exit code. The report has the pinned version, no version or cannot be read: as before; no source states these three, so they are a decision of the builder. A command that Hard Eng starts as its own Fallow: not read again. A gate with no Fallow `report` entry: not judged.
- Decision (#1383): only Fallow. For dart-decimate, a Dart scan gate that Hard Eng cannot read is already refused before it starts, and a readable one runs the pinned copy. A readable React Doctor gate runs the pinned copy too. One that Hard Eng cannot read is not refused, because this code knows no version in its report; that is a gap. A project may install its own TypeScript or Biome on purpose, and a refusal there would stop correct projects.
- Decision (#1383): the gate with the missing program still ends as failed, because it proved nothing. The name of the program comes from the last such line in the output, in the words that real shells, Bun, `env` and `xargs` print. That way to find it is a decision of the builder.
- Decision (#1383): the refusal and the missing-tool note are never old findings to record, like a Semgrep scan that did not finish. Else an install could record a wrong run as debt, and a later check would pass.
- Decision (#1383): the version and path lines come from each run that prepares native tools and is not quick, such as a full check, `adopt` or a push. The quick check of Stop prints nothing new.
- Decision (#1404): an Apple gate is a gate whose command holds `xcodebuild` or `simctl`. The question is asked at the place where a check and `adopt` both start their gates. So an `adopt` that hung before now stops with the step, and it records no finding.
- Decision (#1404), two cases that no source states, from the builder: an Xcode that gives no answer in 120 seconds counts as not ready. On a machine with no `xcodebuild` nothing is asked, and the gate gives its own error as before.
- Decision (#1412): the proof that a process belongs to the gate is a variable in its environment that holds the random folder name of that one gate run. Only the gate sets it, so only a process that the gate started can carry it. Each process that a proved process started is proved too, because a browser can write over its own environment. A process with neither is not stopped. The issue suggests the data folder under the gate's temp folder as the sign. The builder does not take it: a folder name in a command line is no proof, because any person can type it.

## Acceptance + steps

- [x] Regression: an update did not count a script gate whose tool moved → `tests/test_update_script_gates.py::test_a_script_that_hard_eng_runs_as_a_pinned_tool_is_changed_when_that_pin_moved`. The fix changes `.hooks/command_words.py`, `.hooks/project_setup.py` and `.hooks/update_gates.py`.
- [x] Regression: a gate passed with an old Fallow copy, and a missing tool was not named → `tests/test_tool_copies.py::test_a_fallow_copy_of_another_version_is_refused_with_both_versions_and_its_path`, `tests/test_tool_copies.py::test_a_missing_tool_is_called_missing_with_its_step_and_is_never_recorded`. The fix changes `.hooks/tool_copies.py`, `.hooks/scan_findings.py`, `.hooks/semgrep_report.py`, `.hooks/debt.py`, `.hooks/tool_setup.py` and `.hooks/process_group.py`.
- [x] Regression: an Apple gate started while Xcode waited for its first-launch step → `tests/test_first_launch.py::test_an_apple_gate_stops_the_check_with_the_step_before_any_gate_runs`. The fix changes `.hooks/swift_setup.py` and `.hooks/gate_runner.py`.
- [x] Regression: a daemon outlived a gate that stopped at its limit → `tests/test_gate_leftovers.py::test_a_gate_stopped_at_its_limit_leaves_no_daemon_and_no_browser`. The fix changes `.hooks/gate_leftovers.py`, `.hooks/gitleaks_scan.py` and `.hooks/process_group.py`.
- [x] Logic: a package script that Hard Eng runs as its own pinned tool is changed when that pin moved → `tests/test_update_script_gates.py::test_a_script_that_hard_eng_runs_as_a_pinned_tool_is_changed_when_that_pin_moved`
- [x] Logic: a script whose tool pin did not move is not changed → `tests/test_update_script_gates.py::test_a_script_whose_tool_pin_did_not_move_is_not_changed`
- [x] Logic: a script form outside the list counts as no tool, so the gate is changed only for a reason that counted before → `tests/test_update_script_gates.py::test_each_form_outside_the_accepted_list_keeps_the_result_of_the_gate_words`
- [x] Logic: a script that does not exist is not changed and does not raise → `tests/test_update_script_gates.py::test_a_script_that_does_not_exist_is_not_changed_and_does_not_raise`
- [x] Logic: a gate in a folder with no package file is not changed and does not raise (a decision of the builder, #1422) → `tests/test_update_script_gates.py::test_a_folder_with_no_package_file_is_not_changed_and_does_not_raise`
- [x] Logic: each package file is read one time for all its script gates → `tests/test_update_script_gates.py::test_each_package_file_is_read_one_time_for_all_its_script_gates`
- [x] Logic: a full check prints the version and the path of each native tool that it prepared → `tests/test_tool_copies.py::test_a_check_prints_the_version_and_the_path_of_each_tool_it_prepared`
- [x] Logic: a Fallow report that another version wrote is refused; the line holds both versions and the path of the copy, or says that Hard Eng cannot see the copy from the gate's folder → `tests/test_tool_copies.py::test_a_fallow_copy_of_another_version_is_refused_with_both_versions_and_its_path`, `tests/test_tool_copies.py::test_a_copy_outside_the_folders_of_the_gate_is_said_to_be_unseen`
- [x] Logic: a report of the pinned version, of no version or that cannot be read keeps its result (a decision of the builder, #1383) → `tests/test_tool_copies.py::test_a_fallow_report_of_the_pinned_version_or_of_no_version_passes`, `tests/test_tool_copies.py::test_a_report_that_cannot_be_read_keeps_its_own_error`
- [x] Logic: a gate that ends with exit 127 because a program is missing says so, with the install step, and the check still fails → `tests/test_tool_copies.py::test_a_missing_tool_is_called_missing_with_its_step_and_is_never_recorded`, `tests/test_tool_copies.py::test_a_missing_program_that_hard_eng_does_not_pin_gets_the_install_step`
- [x] Logic: the missing program is read from the words of real shells, and no other line names one (a decision of the builder, #1383) → `tests/test_tool_copies.py::test_the_missing_program_is_read_from_the_words_of_each_real_shell`, `tests/test_tool_copies.py::test_only_the_words_of_a_missing_program_name_one`
- [x] Logic: a run with an Apple gate asks Xcode one time before its first gate, with `xcodebuild -checkFirstLaunchStatus` → `tests/test_first_launch.py::test_a_ready_xcode_is_asked_one_time_and_the_gates_run`
- [x] Logic: an Xcode that is not ready stops the run with the step for the user, `sudo xcodebuild -runFirstLaunch` → `tests/test_first_launch.py::test_an_apple_gate_stops_the_check_with_the_step_before_any_gate_runs`, `tests/test_first_launch.py::test_a_recording_stops_too_and_records_no_apple_finding`
- [x] Logic: an Xcode that gives no answer stops the run with the same step (a decision of the builder, #1404) → `tests/test_first_launch.py::test_an_xcode_that_does_not_answer_stops_the_check`
- [x] Logic: a run with no Apple gate does not ask Xcode → `tests/test_first_launch.py::test_a_check_with_no_apple_gate_does_not_ask_xcode`
- [x] Logic: a machine with no Xcode keeps the error of the gate (a decision of the builder, #1404) → `tests/test_first_launch.py::test_a_machine_with_no_xcode_keeps_the_error_of_the_gate`
- [x] Logic: a gate that stops at its limit also stops each daemon and each browser that is proved to come from it → `tests/test_gate_leftovers.py::test_a_gate_stopped_at_its_limit_leaves_no_daemon_and_no_browser`
- [x] Logic: the same holds for a real agent-browser session with its real browser → `tests/test_gate_leftovers.py::test_a_real_browser_session_does_not_outlive_its_gate`
- [x] Logic: a process that has no mark of this gate run, and that no marked process started, is not stopped, also when its command line names the gate's folder (a decision of the builder, #1412) → `tests/test_gate_leftovers.py::test_only_a_process_that_carries_the_mark_of_the_gate_is_stopped`, `tests/test_gate_leftovers.py::test_the_mac_list_counts_only_what_follows_the_command`
- [x] Logic: a stopped gate with no process left prints nothing new (a decision of the builder, #1412) → `tests/test_gate_leftovers.py::test_a_gate_with_no_process_left_says_nothing`

## Baseline + execution

Result: Passed
Evidence: `check --static` on the starting code: all 6 gates passed. The command then stopped at one plan rule, because an earlier branch of this local join had left its own plan at Ready. That refusal is about the text of that plan, and no gate and no code of this change caused it.
Execution: one builder, then the second reader, then a reviewer with no context through `challenge`. Order: this plan, then for each issue the failing tests and the fix. The boxes are ticked because the code is built and its focused tests passed. The plan is not Complete, because the proof named under Verification is still owed.

## Risks + recovery

- Existing tests: no expected value changes. The callers of the changed functions are found with `grep -rln "<function>" tests/`.
- Shared reach: `.hooks/gate_runner.py` and `.hooks/process_group.py` get a few lines here, and other issues of this branch change the same two files.
- Cost: a passing gate gets one more variable and loads no new module. A full check resolves the path of each prepared tool one more time. A run with an Apple gate starts `xcodebuild` one time.
- New stops: an Apple run on a machine where Xcode is not ready, and a Fallow gate whose report comes from another version. Both need the comparison on real projects. It is owed before the first code review, as the comment of #1422 asks, and it is not run yet.
- Limit: no Mac and no Xcode were used. The tests use a fake `xcodebuild`, and the Mac form of the process list is tested on written lines only.
- Limit: a process that got a clean environment, and whose parent ended before the limit, carries no proof, so it stays. A process whose environment this user may not read stays too, unless a proved process started it.
- Limit: only a stop at the limit does this. A gate that passes or fails by itself stops no daemon.
- Recovery: revert the fix commit of the issue; no stored state changes.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: the four new test files pass, 56 tests. Each Regression row fails on the code before its fix. The focused files of the changed functions pass, except tests that also fail on the starting code. `check --static` passes. `check --quick` passes each gate and still stops at the commit order, which it measures over the whole local join of unlanded branches; measured from the start of this branch the order is clean. `hook_work.py`: Stop, session and guard do no more work; pre-push has one more import and four more file opens for the tool line, no more process starts, and its CPU time is inside the control band. Still owed: the comparison on real projects and `challenge`.
E2E: N/A — no user journey; runs of the check, of a gate and of a real browser session prove the changes in the test files above.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: the first fix of #1412 put a random value into the environment that a gate gets, and a test of another owner that compares two such environments failed; the mark is now set where the process starts. The focused tests of a shared function found it, so no new rule is needed.

Delivery target: Merge
Delivery: Pending — required remote proof.
