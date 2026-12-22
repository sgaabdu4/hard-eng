# A Semgrep gate stopped at its limit says what was slow

Status: Ready

## Outcome + scope

A Semgrep gate stopped at its limit says which rules and files were slow in a complete scan of the same run, or that the scanner gave no times. Non-goals: a new option, a new flag of the scanner, a longer limit and any change to `gate_runner.py`, `tool_setup.py` or `process_group.py`.
Journeys: N/A — only the terminal output of a check changes; no screen and no message channel.

## Sources + coverage

Sources: Issue #1390 and its comment, read in full; builder brief for batch 46 with the coordinator notes for this wave, read in full; coordinator rulings of 21 Dec 2026 on the batch 46 report, read in full; review round 2 record of this batch and the coordinator's message of 22 Dec 2026, read in full; review record of this branch and the coordinator's ruling on it of 22 Dec 2026, read in full.
Reviewer: A second reader read only the sources folder and a copy of the draft plan of this batch, and its repairs for this part are in these rows. No second reader read this shorter plan. A review of the built branch found 3 faults, and the rows for rules K1 to K3 repair them.
Deliverables: None

- #1390 and brief part 2, first find what the scanner writes: In scope — Find out with the real scanner what it writes when it is asked to stop before the kill
- #1390 suggestion 2 and brief part 2, at the limit: In scope — At the limit the output names up to 10 slow rules and files, or says that the scanner gave no times and names the number of files
- Brief part 2, the gate: In scope — the gate still fails
- Brief part 2, a scan in time: In scope — A scan that ends in time gives the same report and the same exit code as on the base
- Brief, limits, the gate limit: In scope — the gate keeps its limit
- Brief, limits, a flag that slows each scan needs a ruling: In scope — no flag is added, as no flag gives times for a stopped scan
- Brief, limits, a kill that only `process_group.py` can handle: In scope — the limit reaches `run_settled` as its time-out error
- Brief, ends, a closed table for each part: In scope — Every combination of facts E, F and G gives one stated result
- Brief, ends, printed lines: In scope — Each line that a fix prints has a test of its words
- Brief, ends, old stops: In scope — No check becomes weaker and no existing test expectation changes
- Brief, ends, hooks: In scope — Added work runs only in the fixed case
- Coordinator message, 22 Dec 2026, a passing run: In scope — A passing run compiles no more patterns than before
- Coordinator repair 1, the loose match of the tool name: In scope — An argument named `semgrep` of another tool does not count
- AGENTS.override.md, code that reads what another tool prints: In scope — The finished code reads the output of the real scanner
- Coordinator ruling, 22 Dec 2026, K1: In scope — The time of a file is the sum of its passes, from one reader
- Coordinator ruling, 22 Dec 2026, K2: In scope — Only the launched tool decides, and a command that cannot be read is not Semgrep
- Coordinator ruling, 22 Dec 2026, K3: In scope — The new lines reach the person and never the debt judge
- A Semgrep gate stopped at its limit is not treated as unjudged, so recorded lines print as fixed, a fault of the starting code that this plan leaves open for its own issue: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1390 suggestion 1, a Semgrep budget of its own with a clean stop, not built because a stopped scan writes nothing and the brief asks for the output at the limit: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1390 suggestion 2 and Problem, time-outs inside a scan that ends in time, such as the ones on untouched files in CI, open, as the brief keeps the report of a scan that ends in time: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- Brief, why part 2, each rescan gets the full limit again, open, as the brief says for part 2 to keep the total limit of the gate: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- A `uvx` command that `uvx_request` cannot read, such as one with `--from` or another option before the tool name, is not read as a Semgrep run, open: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- Coordinator ruling, 21 Dec 2026: a gate run that its caller stopped from outside with an empty log (#1390, comment of 17 Dec), which `adopt` then listed as a check that must pass: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)

## Repository context

Owners: `.hooks/semgrep_report.py` `run_settled` starts Semgrep for the gate and owns the new code, and `pass_times` reads the times of a report. `tests/test_semgrep_rescan.py` holds the runs of that function. `.hooks/sandbox_uv_cache.py` `uvx_request` names the tool that `uvx` starts, and `.hooks/command_words.py` `tool_name` names the program of a direct call. `.hooks/debt.py` `real_lines` gives the debt judge its lines, and `.hooks/scan_findings.py` holds the first words of a stopped-scan line.
Same cause: #1390 — the #998 and #1154 changes gave rescans for files that ran out of time and helped that form, not the kill at the gate limit. A gate of another tool that stops at its limit already names its recent passes and its command.
Single source: the words of a `uvx` command are read in `uvx_request` only, and the times of a report in `pass_times` only.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's brief authorizes local changes and commits on this branch. The coordinator owns review, push and delivery.

## Acceptance + steps

The limit rule reads three facts. E: a Semgrep gate is stopped at its limit. F: a complete report of this run holds times. G: the scan log names a file count. E and F: name up to 10 files and up to 10 rules, slowest first. E, no F, G: say that the scanner gave no times and name the count. E, no F, no G: say that it gave no times and no count. Else all exactly as on the base; the gate fails in each E case.

- [ ] Logic: Find out with the real scanner what it writes when it is asked to stop before the kill (brief, part 2): no flag is added, as no flag gives times for a stopped scan, and the limit reaches `run_settled` as its time-out error → N/A — a fact about the outside tool: SIGINT, SIGTERM and SIGKILL on a real 1,500 file scan each left no report file
- [ ] Logic: At the limit the output names up to 10 slow rules and files, or says that the scanner gave no times and names the number of files, and the gate still fails (brief, part 2; facts E to G) → `tests/test_semgrep_rescan.py::test_a_scan_stopped_at_the_limit_says_it_gave_no_times_and_names_the_file_count` and `tests/test_semgrep_rescan.py::test_a_rescan_stopped_at_the_limit_names_the_slowest_rules_and_files`
- [ ] Logic: A scan that ends in time gives the same report and the same exit code as on the base, and the gate keeps its limit (brief, part 2) → `tests/test_semgrep_rescan.py::test_the_merged_report_keeps_the_scope_and_every_field_of_the_first_scan` and `tests/test_semgrep_rescan.py::test_a_scan_with_no_timeout_runs_once`
- [ ] Logic: Every combination of facts E, F and G gives one stated result, and Each line that a fix prints has a test of its words (brief, ends) → `tests/test_semgrep_rescan.py::test_a_stopped_gate_names_only_what_its_facts_allow` and `tests/test_semgrep_rescan.py::test_a_fault_behind_the_limit_still_names_it_and_another_gate_prints_nothing`
- [ ] Logic: No check becomes weaker and no existing test expectation changes (brief, ends) → `tests/test_semgrep_rescan.py::test_a_finding_in_the_rescan_fails_the_gate_with_that_finding`, `tests/test_semgrep_rescan.py::test_a_scan_that_one_more_scan_cannot_settle_fails_with_no_second_scan` and `tests/test_gate_timeouts.py::test_a_gate_that_stops_at_its_limit_names_its_recent_passes_and_its_command`
- [ ] Logic: A passing run compiles no more patterns than before. Added work runs only in the fixed case (coordinator message, 22 Dec 2026; brief, ends); the one step outside it is that the debt judge tests each line of a failed gate with a record for the first words of a stopped-scan line (ruling K3) → `tests/test_semgrep_rescan.py::test_a_passing_run_compiles_only_the_form_patterns`
- [ ] Logic: An argument named `semgrep` of another tool does not count as a Semgrep run (coordinator repair 1) → `tests/test_semgrep_rescan.py::test_only_the_launched_tool_makes_a_command_a_semgrep_run`
- [ ] Logic: The finished code reads the output of the real scanner: its file count line and the times of its report (AGENTS.override.md) → N/A — runs of the outside tool; Verification records each input and its result
- [ ] Logic: The time of a file is the sum of its passes, from one reader (ruling K1) → `tests/test_semgrep_rescan.py::test_the_time_of_a_file_is_the_sum_of_its_passes` and `tests/test_semgrep_rescan.py::test_a_stopped_rescan_ranks_each_file_by_the_sum_of_its_passes`
- [ ] Logic: Only the launched tool decides, and a command that cannot be read is not Semgrep (ruling K2) → `tests/test_semgrep_rescan.py::test_only_the_launched_tool_makes_a_command_a_semgrep_run`
- [ ] Logic: The new lines reach the person and never the debt judge (ruling K3) → `tests/test_semgrep_rescan.py::test_the_debt_judge_does_not_count_the_lines_of_a_stopped_scan`
- [ ] Regression: a Semgrep gate stopped at its limit named no rule, no file and no file count. `tests/test_semgrep_rescan.py::test_a_scan_stopped_at_the_limit_says_it_gave_no_times_and_names_the_file_count` and `tests/test_semgrep_rescan.py::test_a_rescan_stopped_at_the_limit_names_the_slowest_rules_and_files` fail before the fix of `.hooks/semgrep_report.py`

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --quick --plan-stage Draft` exited 0 on the starting code `e4bdb1862` with only this plan added (`baseline.log`: secret scan PASS; no package read the change).
Execution: One builder: the failing tests, then the fix. The coordinator runs the review through `challenge`.

## Risks + recovery

#1378 left this batch: review round 2 found faults on its kept-store path, and the stop rule of the coordinator's ruling applies. The slow names come from the last complete scan of the same gate run, not from the stopped scan, and the line says so. A first scan that is stopped has no times, so it names only the file count. The count is read from the scanner's own status line; another wording gives the line with no count. Not checked: macOS and Windows. Revert the fix commit to restore the base.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: First build: 20 new tests failed before the fix and 44 passed (`red.log`). Review rules: before their fixes, the K1 tests failed 2 of 2 (`red-k1.log`), the K2 rows 9 of 22 (`red-k2.log`) and the K3 test 2 of 2 (`red-k3.log`). The test files of each caller (a Semgrep gate run, the stop path of the gate runner, the debt judge on a gate log), 146 files: 6604 passed and 1 failed, `test_xccov_coverage_fails_for_a_production_file_missing_from_the_report`, which needs `swiftc` and also fails on `develop` (`callers2.log`, `four-develop.log`). An earlier run of them found that the stopped-gate tests left `./security` in the set of stopped gates, so 3 later tests in the same process failed; the test helper now puts that state back. After the branch moved to a later `develop`, the callers gave 148 files: 6752 passed and 9 failed (`callers3.log`). Run again as nine tests only, 7 of the 9 pass, and the 8 that need no `swiftc` pass in one process after `test_semgrep_rescan.py` (`nine-head.log`, `leak-eight.log`); the `swiftc` test also fails on `develop`; `test_plain_restore_cleans_up_on_sigterm` also failed 2 of 16 times alone in this checkout and 0 of 14 times in a clone of this branch and of `develop` (`sigterm.log`), and the browser modules import none of the changed modules. With the counter of `hook_work.py` in fresh processes, `develop` and this branch compile the same number of times: `debt` 93, `semgrep_report` 120, `gate_runner` 276, `hot_paths` 231, the command of a lint gate 507 (`hook-counts.log`). One added module pattern gave 3 more, and the count test failed (`mutation.log`). With the real `semgrep` 1.187.0 and a private package store: the file count of the status line for 1, 3 and 40 files and no count with `--quiet`, and a scan of 1,500 files stopped at 12 s, which wrote no report and got the no-times line, 9 of 9 inputs (`real-scan4.log`); with the shipped rules, two files had two entries each, and the summed file and rule times agree with the report, 4 of 4 (`real-passes.log`). Of 7 `uvx` forms with the real tool, the 3 that name Semgrep as the tool are read as Semgrep and the form that starts `python` is not; the 3 with `--from` or `--quiet` that start the scanner are not read, the stated limit (`real-forms.log`). The speed rules on the changed hook files: 0 findings.
E2E: N/A — no user journey changes; the real scanner is the runtime proof.
Real service: N/A — no deployed service; the runs of the real scanner are on this computer.
AI calls: N/A — no model calls.
Retro: The fault was on the base branch and no test held a stopped scan. The prevention is the regression tests of this plan, red before the fix, at the tests gate; no rule text and no new check.

Delivery target: Merge
Delivery: Pending — required remote proof.
