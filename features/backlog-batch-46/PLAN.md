# A Semgrep gate stopped at its limit says what was slow

Status: Complete

## Outcome + scope

A Semgrep gate stopped at its limit says which rules and files were slow in a complete scan of the same run, or that the scanner gave no times. Non-goals: a new option, a new flag of the scanner, a longer limit and any change to `gate_runner.py`, `tool_setup.py` or `process_group.py`.
Journeys: N/A — only the terminal output of a check changes; no screen and no message channel.

## Sources + coverage

Sources: Issue #1390 and its comment, read in full; builder brief for batch 46 with the coordinator notes for this wave, read in full; coordinator rulings of 21 Dec 2026 on the batch 46 report, read in full; review round 2 record of this batch and the coordinator's message of 22 Dec 2026, read in full; review record of this branch and the coordinator's ruling on it of 22 Dec 2026, read in full; coordinator correction of 22 Dec 2026 on the point about broken rule times, read in full; closed check record of this branch and the coordinator's ruling on it of 22 Dec 2026, read in full.
Reviewer: A second reader read only the sources folder and a copy of the draft plan of this batch, and its repairs for this part are in these rows. No second reader read this shorter plan. A review of the built branch found 3 faults, and the rows for rules K1 to K3 repair them. A second review of the repaired branch found none. One more repair followed from a point that the reviewer left out, and the row for rule P holds it. The closed check then found 2 code faults and 3 wrong plan sentences; the row for rule P2 and new sentences repair them.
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
- Coordinator correction, 22 Dec 2026, rule P: In scope — On every path that `develop` has, the result for a report is the same as on `develop`, whatever the `rules` and `match_times` values are
- Coordinator ruling after the closed check, 22 Dec 2026, rule P2: In scope — no value of the time fields raises out of the report reader
- A Semgrep gate stopped at its limit is not treated as unjudged, so recorded lines print as fixed, a fault of the starting code that this plan leaves open for its own issue: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1390 suggestion 1, a Semgrep budget of its own with a clean stop, not built because a stopped scan writes nothing and the brief asks for the output at the limit: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1390 suggestion 2 and Problem, time-outs inside a scan that ends in time, such as the ones on untouched files in CI, open, as the brief keeps the report of a scan that ends in time: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- Brief, why part 2, each rescan gets the full limit again, open, as the brief says for part 2 to keep the total limit of the gate: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- A `uvx` command that `uvx_request` cannot read, such as one with `--from` or another option before the tool name, is not read as a Semgrep run, open: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- Coordinator ruling, 21 Dec 2026: a gate run that its caller stopped from outside with an empty log (#1390, comment of 17 Dec), which `adopt` then listed as a check that must pass: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)

## Repository context

Owners: `.hooks/semgrep_report.py` `run_settled` starts Semgrep for the gate and owns the new code, `scan_times` reads the file times of a report and `scan_costs` reads its rule times. `tests/test_semgrep_rescan.py` holds the runs of that function. `.hooks/sandbox_uv_cache.py` `uvx_request` names the tool that `uvx` starts, and `.hooks/command_words.py` `tool_name` names the program of a direct call. `.hooks/debt.py` `real_lines` gives the debt judge its lines, and `.hooks/scan_findings.py` holds the first words of a stopped-scan line.
Same cause: #1390 — the #998 and #1154 changes gave rescans for files that ran out of time and helped that form, not the kill at the gate limit. A gate of another tool that stops at its limit already names its recent passes and its command.
Single source: the words of a `uvx` command are read in `uvx_request` only, the file times of a report in `scan_times` only and its rule times in `scan_costs` only.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's brief authorizes local changes and commits on this branch. The coordinator owns review, push and delivery.

## Acceptance + steps

The limit rule reads three facts. E: a Semgrep gate is stopped at its limit. F: a complete report of this run holds times. G: the scan log names a file count. E and F: name up to 10 files and up to 10 rules, slowest first. E, no F, G: say that the scanner gave no times and name the count. E, no F, no G: say that it gave no times and no count. Else all exactly as on the base; the gate fails in each E case.

- [x] Logic: Find out with the real scanner what it writes when it is asked to stop before the kill (brief, part 2): no flag is added, as no flag gives times for a stopped scan, and the limit reaches `run_settled` as its time-out error → N/A — a fact about the outside tool: SIGINT, SIGTERM and SIGKILL on a real 1,500 file scan each left no report file
- [x] Logic: At the limit the output names up to 10 slow rules and files, or says that the scanner gave no times and names the number of files, and the gate still fails (brief, part 2; facts E to G) → `tests/test_semgrep_rescan.py::test_a_scan_stopped_at_the_limit_says_it_gave_no_times_and_names_the_file_count` and `tests/test_semgrep_rescan.py::test_a_rescan_stopped_at_the_limit_names_the_slowest_rules_and_files`
- [x] Logic: A scan that ends in time gives the same report and the same exit code as on the base, and the gate keeps its limit (brief, part 2) → `tests/test_semgrep_rescan.py::test_the_merged_report_keeps_the_scope_and_every_field_of_the_first_scan` and `tests/test_semgrep_rescan.py::test_a_scan_with_no_timeout_runs_once`
- [x] Logic: Every combination of facts E, F and G gives one stated result, and Each line that a fix prints has a test of its words (brief, ends) → `tests/test_semgrep_rescan.py::test_a_stopped_gate_names_only_what_its_facts_allow` and `tests/test_semgrep_rescan.py::test_a_fault_behind_the_limit_still_names_it_and_another_gate_prints_nothing`
- [x] Logic: No check becomes weaker and no existing test expectation changes (brief, ends) → `tests/test_semgrep_rescan.py::test_a_finding_in_the_rescan_fails_the_gate_with_that_finding`, `tests/test_semgrep_rescan.py::test_a_scan_that_one_more_scan_cannot_settle_fails_with_no_second_scan` and `tests/test_gate_timeouts.py::test_a_gate_that_stops_at_its_limit_names_its_recent_passes_and_its_command`
- [x] Logic: A passing run compiles no more patterns than before. Added work runs only in the fixed case (coordinator message, 22 Dec 2026; brief, ends); the one step outside it is that the debt judge tests each line of a failed gate with a record for the first words of a stopped-scan line (ruling K3) → `tests/test_semgrep_rescan.py::test_a_passing_run_compiles_only_the_form_patterns`
- [x] Logic: An argument named `semgrep` of another tool does not count as a Semgrep run (coordinator repair 1) → `tests/test_semgrep_rescan.py::test_only_the_launched_tool_makes_a_command_a_semgrep_run`
- [x] Logic: The finished code reads the output of the real scanner: its file count line and the times of its report (AGENTS.override.md) → N/A — runs of the outside tool; Verification records each input and its result
- [x] Logic: The time of a file is the sum of its passes, from one reader (ruling K1) → `tests/test_semgrep_rescan.py::test_the_time_of_a_file_is_the_sum_of_its_passes` and `tests/test_semgrep_rescan.py::test_a_stopped_rescan_ranks_each_file_by_the_sum_of_its_passes`
- [x] Logic: Only the launched tool decides, and a command that cannot be read is not Semgrep (ruling K2) → `tests/test_semgrep_rescan.py::test_only_the_launched_tool_makes_a_command_a_semgrep_run`
- [x] Logic: The new lines reach the person and never the debt judge (ruling K3) → `tests/test_semgrep_rescan.py::test_the_debt_judge_does_not_count_the_lines_of_a_stopped_scan`
- [x] Logic: On every path that `develop` has, the result for a report is the same as on `develop`, whatever the `rules` and `match_times` values are (rule P); only the stopped path reads rule times; the seconds of a file stay the sum of its passes (ruling K1) → `tests/test_semgrep_rescan.py::test_a_finished_scan_with_a_broken_time_field_fails_as_before` and `tests/test_semgrep_rescan.py::test_a_stopped_scan_with_a_broken_report_says_it_gave_no_times`
- [x] Logic: On each path that `develop` has, no value of the time fields raises out of the report reader (rule P2), and on the stopped path a number that is too large to add gives the FAIL line and the no-times line → `tests/test_semgrep_rescan.py::test_a_run_time_too_large_to_add_on_another_file_keeps_the_time_out_message` and `tests/test_semgrep_rescan.py::test_a_stopped_rescan_after_a_number_too_large_to_add_says_it_gave_no_times`
- [x] Regression: a Semgrep gate stopped at its limit named no rule, no file and no file count. `tests/test_semgrep_rescan.py::test_a_scan_stopped_at_the_limit_says_it_gave_no_times_and_names_the_file_count` and `tests/test_semgrep_rescan.py::test_a_rescan_stopped_at_the_limit_names_the_slowest_rules_and_files` fail before the fix of `.hooks/semgrep_report.py`

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --quick --plan-stage Draft` exited 0 on the starting code `e4bdb1862` with only this plan added (`baseline.log`: secret scan PASS; no package read the change).
Execution: One builder: the failing tests, then the fix. The coordinator runs the review through `challenge`.

## Risks + recovery

#1378 left this batch: review round 2 found faults on its kept-store path, and the stop rule of the coordinator's ruling applies. A first scan that is stopped has no times, so the line says so and names the file count. When the second or the third scan is stopped, the slow names come from the first scan, as a rescan adds no times to the report; the line calls it the complete scan before it. Times that hold a number too large to add give the no-times line. The count is read from the scanner's own status line; another wording gives the line with no count. Not checked: macOS and Windows. Revert the fix commits to restore the base.

- Known limit: a program whose name is `semgrep` or `pysemgrep` followed by a character that is not a letter, a digit, `_` or `-`, such as `semgrep.sh` or `semgrep~`, counts as Semgrep.
- Known limit of the base: when a number too large to add is the time of the timed-out file itself, the gate ends in an `OverflowError`, on `develop` and on this branch.
- Known limit: a `run_time` of `-0.0` on the timed-out file prints as `0.0 s`, and `develop` prints `-0.0 s`. The scanner writes no such value.
- Known limit: a `run_time` that is text, null or missing drops that file from the line, by the same filter as on `develop`, and the line names the other files. A `run_time` of `inf` or `nan` prints as `inf s` or `nan s`, and with `nan` the order of the files is not reliable.
- Known limit: when a third scan is stopped, the times are those of the first scan, and the line calls it the complete scan before it.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On `f8516fc88`, over `develop` at `56a211d87`: static passed 5 gates, quick 7, the Complete plan check 7 and the rest shard 22, each with exit 0 (`repair8/static.log`, `repair8/quick.log`, `repair8/plan.log`, `repair8/rest.log`); the commit order check printed `order: None` (`repair8/order.log`); with `CI=true`, eleven test files of the change and its callers gave 493 passed (`repair8/eleven.log`); the replay tool gave 2 red regression rows and 0 bad (`repair8/red-replay.log`). On the earlier head `3e28ca98b`, the coordinator's run gave static 5, quick 7, rest 22 and 490 passed in the same eleven files (`coord-close2.log`). On `69c7d2909`, over `develop` at `4f1898b46`: `test_semgrep_rescan.py` gave 86 passed; format, lint and type checks and the speed rules on `semgrep_report.py` each exited 0 (`green-rule-p.log`); the commit order check printed `order: None` (`order-rule-p.log`); the replay tool gave 2 red regression rows and 0 bad (`red-replay.log`). On the earlier head `a7bfec12e`: static passed 5 gates, quick 7 and the rest shard 22, each with exit 0 (`static.log`, `quick.log`, `rest.log`); the commit order check printed `order: None` (`order.log`); with `CI=true`, `test_semgrep_rescan.py` and `test_gate_timeouts.py` gave 79 passed (`changed-ci.log`).
Review: two rounds through `challenge`, then one more repair from a point that the reviewer left out, then a closed check. The closed check ran in the session of round 2, in the builder's model family. It read `3e28ca98b` and gave 4 must fix and 1 worth fixing (`record-close1.txt`): 2 were code, repaired by rule P2, and 3 were plan text, repaired here. A second closed check in the same session read `b3210a779`: the five points were closed, and it gave 1 must fix, a `run_time` of `-0.0` that prints as `0.0 s`, which the coordinator ruled a stated limit (`record-close2.txt`). Round 1 on `4f87d69fc` by Gemini Hydrogen through `agy`, not the builder's model family: the record marks 5 lines must fix and 1 worth fixing (`record-n1.txt`), which the coordinator's ruling counted as 2 must fix and 1 worth fixing, all repaired (`coordinator-rulings-n1.md`). Round 2 on `a7bfec12e` by a new Claude Sonnet 5.6 session, the builder's model family: clean, 0 must fix and 0 worth fixing (`record-n2.txt`); it ran no test.
Red before the fixes: in the first build, 20 failed and 44 passed (`red.log`). The 76-test file of `a7bfec12e`, run on `4f87d69fc`: 13 failed, 63 passed (`red-on-n1.log`). The file has 86 tests at `69c7d2909` and 89 at `f8516fc88`. The coordinator's replay: the test commits of K1, K2 and K3 gave 2, 9 and 2 failed, and `a7bfec12e` gave 76 passed (`redk-06afaf7cd.log`, `redk-712e875b8.log`, `redk-513680bda.log`, `redk-a7bfec12e.log`); the replay tool gave 2 red regression rows and 0 bad (`red-a7bf.log`).
Rule P: on `develop` the gate fails for all five broken reports: a missing or null `rules` key is refused before any time is read, and a broken `match_times` value gets the time-out message (`rows-on-develop.log`, 5 passed). Before the fix those three rows failed with a type error line: 3 failed, 83 passed (`red-rule-p.log`). The stopped path gives the no-times line for all five, before and after the fix.
Rule P2: the reviewer's three inputs failed with `OverflowError` before the fix, 3 failed and 86 passed (`repair8/red-rule-p2.log`), and 89 passed after it (`repair8/green-rule-p2.log`). On `develop` the first gives the time-out message, the other two give the FAIL line of the stopped command, and the same number on the timed-out file raises (`repair8/probe-develop.log`). A sweep of 90 reports, 18 values in 5 places, gave the same finished-scan result on `develop` and on the files of `f8516fc88`, and no raise on the stopped path (`repair8/sweep.log`).
Caller tests (a Semgrep gate run, the stop path of the gate runner, the debt judge on a gate log): before the branch moved to later `develop` commits, 146 files gave 6604 passed and 1 failed, `test_xccov_coverage_fails_for_a_production_file_missing_from_the_report`, which needs `swiftc` and also fails on `develop` (`callers2.log`, `four-develop.log`). On `32ef9a6a7`, 148 files gave 6752 passed and 9 failed (`callers3.log`). Run again on `c503912e2` as nine tests only, 7 passed, and the 8 that need no `swiftc` passed in one process after `test_semgrep_rescan.py`, 84 passed (`nine-head.log`, `leak-eight.log`). `test_plain_restore_cleans_up_on_sigterm` also failed 2 of 16 times alone in this checkout and 0 of 14 times in a clone of this branch and of `develop` (`sigterm.log`); the cause is not known, and the browser modules import none of the changed modules. An earlier caller run found that the stopped-gate tests left `./security` in the set of stopped gates, so 3 later tests in the same process failed (`pollution.log`); the test helper now puts that state back.
Hook work: with the counter of `hook_work.py` in fresh processes, `develop` at `4f1898b46` and `c503912e2`, which differs from `a7bfec12e` only in this plan, compile the same number of times: `debt` 93, `semgrep_report` 120, `gate_runner` 276, `hot_paths` 231, the command of a lint gate 507 (`hook-counts.log`). One added module pattern in the first build gave 123 for `semgrep_report`, 234 for `hot_paths` and 510 for the lint gate, and the count test failed (`hook-counts.log` of that build, `mutation.log`). The coordinator's `hook_work.py` run on `a7bfec12e`: for stop, pre-push, session, guard and guard-sibling, the counts were not above the base and the CPU difference was inside the control band (`hook-timing-a7bf.log`). The coordinator's run on `3e28ca98b` gave the same for all five entries (`coord-close2.log`). The speed rules on the changed hook files, before the branch moved: 0 findings (`hot-paths.log`).
Real `semgrep` 1.187.0 with a private package store: SIGINT, SIGTERM and SIGKILL, each at two times in a scan of 1,500 files, 6 of 6 left no report file (`real-signals-report.log`). In the first build, 9 of 9 inputs agreed: the file count of the status line for 1, 3 and 40 files and no count with `--quiet`, the file names and rule count of four reports, and a scan of 1,500 files stopped at 12 s, which got the no-times line (`real-scan4.log`). With the shipped rules, two files had two entries each, and the summed file and rule times agree with the report, 4 of 4 (`real-passes.log`). Of 7 `uvx` forms, the 3 that name Semgrep as the tool are read as Semgrep and the form that starts `python` is not; the 3 with `--from` or `--quiet` that start the scanner are not read, the stated limit (`real-forms.log`).
Not checked: a gate stopped at its limit from start to end through the check runner; a real rescan stopped with times from a real report; the caller tests on `a7bfec12e`; a direct Semgrep call with the real tool; the 148 caller test files and hook work on `f8516fc88`; macOS and Windows.
E2E: N/A — no user journey changes; the real scanner is the runtime proof.
Real service: N/A — no deployed service; the runs of the real scanner are on this computer.
AI calls: N/A — no model calls.
Retro: The fault was on the base branch and no test held a stopped scan → the regression tests of this plan, red before the fix, at the tests gate; no rule text and no new check. Review round 1 found 3 faults that no test of the first build held → rules K1 to K3, each with a test. The new tests left a stopped gate in module state, and static, quick and rest run no tests gate → the test helper puts the state back; the run of each caller's test files found it. One reader for both kinds of time put rule times on a path that did not read them → rule P, with a row for each broken field. A number too large to add ended the gate in a traceback, which the closed check found → rule P2, with a row for each of its inputs.

Delivery target: Merge
Delivery: Pending — required remote proof.
