# Run the Semgrep scan again when it runs out of time on a file

Status: Complete

## Outcome + scope

The security gate no longer fails on a machine that is busy. When a Semgrep scan is complete in every other way, and its report says that the analysis of some files ran out of time, the gate runs the same command again, up to three scans in all, with Semgrep's own include option for each left file (superseded design: the same command, unchanged; see `features/semgrep-rescan-left-files/PLAN.md`). A file fails the gate only when no scan analysed it in full. A later scan that has a finding or an error fails the gate the way a first scan does. Before, any such timeout failed the gate with "run the same check again", and which file tripped it changed from run to run. Non-goals: any Semgrep limit, which rules run, and the report rules for findings, errors and skipped analysis. No rule is looser: a file that no complete scan analysed in full still fails the gate.

## Sources + coverage

Sources: the check logs of three failed runs of the security gate, read in full: three runs in a row of the static check on one unchanged commit of this repository failed on three different sets of unrelated files, each with a scan that ended with 0 findings.
Reviewer: N/A — one source
Deliverables: None

- A file that ran out of time and is analysed in full by another scan does not fail the gate: In scope — A file that one scan ran out of time on passes when the next scan analyses it
- A file that never gets a full analysis still fails the gate: In scope — A file that every scan ran out of time on fails and the message counts the scans
- Another scan can only add proof, never hide a finding: In scope — A finding in a later scan fails the gate with that finding

## Repository context

Owners:
- `.hooks/gate_runner.py` (`run_limited_gate`) runs the scan of the security gate; `run_settled` (new) is its one call, and it runs the gate's command again when the rule says so.
- `.hooks/semgrep_report.py` (new module) owns the Semgrep report: `validate_semgrep` moved here from `.hooks/reports.py`, which imports it, as it does for the other scanners that have their own module. Its checks other than the timeout are now `semgrep_complete`. `timed_out` reads which files a scan ran out of time on and which it analysed in full, and `merge_retry` (which replaced `settle`) folds a retry report into the first, so only files that no scan analysed in full keep their timeout.

Same cause: Semgrep gives the analysis of each function a short limit on the wall clock, and it reports each file where that limit was hit under `fixpoint_timeouts`. With many scan jobs on a machine that also runs other work, the limit is hit on files that are analysed in full on a quiet machine. `validate_semgrep` treated every such entry as a failure of the gate. The rule behind it is right, because a file that was not analysed in full was not checked. The fault is that one scan under load was the only evidence that the gate looked at. Searched the other scanner reports that the gate judges: none has a limit on the clock that the gate reads.

Decision: the gate gets its own second evidence, with no new way to run Semgrep. After a scan that exits 0, the gate asks whether the scan is complete but for timeouts that name files: its report passes every check of `validate_semgrep` other than the timeout, and its log passes the log check. If so, the gate runs the same command again, at most three scans in all (superseded: the retry adds `--include=/<file>` for each left file, or repeats the command when it has its own include; see `features/semgrep-rescan-left-files/PLAN.md`). Each such scan adds the files that it scanned and did not run out of time on to the files analysed in full. The scans stop when every file that the newest scan ran out of time on is among them, or after the third scan. Before each further scan the gate empties the log and holds the first report in memory; the retry writes the configured path and `merge_retry` folds it into the held report. The normal path then judges the newest scan: its exit code, its log, its findings against the debt record, its errors and its skipped analysis. Before that judgement, `merge_retry` leaves in its timeout list only the files that no scan analysed in full. A scan with a finding, an error, skipped analysis, a file list that does not match, a log with no summary or a timeout that names no file starts no further scan and is no proof for any file.

A first form of this change scanned only the named files again, with one job, and merged those reports into the first. Its independent review found five faults, all in the code that built the second command and merged the reports. That form was cut out, not patched: the gate now builds no command and merges no report. The review of the second form found three faults, all fixed here: an earlier scan was trusted without the checks of the report and the log, the log and the report of an earlier scan stayed in place for the next one, and the report kept a list that nothing read, which is removed. The review of that fix found that the rule and the report check then imported each other from two modules; both now live in one module.
Single source: `semgrep_complete` in `.hooks/semgrep_report.py` is the one set of checks, for a scan that the rule counts and for the final judgement; `timed_out` beside it decides whether one more scan can settle a report.

Escaped bug: the fault is on `main`. The tests of the timeout rule (`tests/test_reports.py`, `tests/test_report_findings.py`) prove that a timeout fails the gate and none asked what a second run of the same scan says. A check whose result changes between two runs of the same commit had no test. The new tests give the gate a stand-in scanner whose second answer differs from its first.

## Decisions + authorization

Blockers: None
Handoff: None
Authority: Autonomous: the maintainer asked in session for the Hard Eng faults that block installed projects to be fixed and released.

## Acceptance + steps

- [x] A file that one scan ran out of time on passes when the next scan analyses it (the retry adds an include for only that file; see `features/semgrep-rescan-left-files/PLAN.md`) → `tests/test_semgrep_rescan.py::test_the_retry_is_the_first_command_plus_one_include_for_each_left_file`
- [x] The retry report folds into the first, so the first scan's scope and fields stay → `tests/test_semgrep_rescan.py::test_the_merged_report_keeps_the_scope_and_every_field_of_the_first_scan`
- [x] A file that every scan ran out of time on fails and the message counts the scans → `tests/test_semgrep_rescan.py::test_a_file_that_every_scan_ran_out_of_time_on_fails_and_the_message_counts_the_scans`
- [x] A finding in a later scan fails the gate with that finding → `tests/test_semgrep_rescan.py::test_a_finding_in_the_rescan_fails_the_gate_with_that_finding`
- [x] A scan that one more scan cannot settle fails with no second scan → `tests/test_semgrep_rescan.py::test_a_scan_that_one_more_scan_cannot_settle_fails_with_no_second_scan`
- [x] A retry that stops early leaves the first report, whose timeout still fails the gate, and no log of the scan before → `tests/test_semgrep_rescan.py::test_a_rescan_that_stops_early_leaves_a_report_that_still_names_the_timeout_and_no_log_of_the_scan_before`
- [x] A file that an earlier scan did not scan is not settled by that scan → `tests/test_semgrep_rescan.py::test_a_file_that_no_rescan_scanned_is_not_settled`
- [x] A scan with no timeout runs once → `tests/test_semgrep_rescan.py::test_a_scan_with_no_timeout_runs_once`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`0da8c35f6`), the `Hard Eng` and `Canary` workflows passed.
Execution: One builder session, tests first; the coordinator read the change and wrote this plan.

## Risks + recovery

- Another scan costs time: each one is a scan of only the left files (a full scan when the gate has its own include) under the gate's own time limit, so a gate whose files keep timing out can take up to three times that limit before it fails.
- A file that is truly too heavy for the analysis still fails, after three scans, with the same advice as before and the count of scans.
- The rule trusts that Semgrep lists a file that it ran out of time on among its scanned files and its timing targets. Eight real scans run at once gave no timeout, so no real report of that kind was read here. If Semgrep leaves such a file out, the rule starts no further scan and the gate fails as before.
- The later scans run under the same load as the first. The three failed runs each named one to four files, and no file twice, so one file is not likely to be hit in all three scans. A machine so loaded that the same file is hit three times still fails.
- A scan with a finding starts no further scan, so a project whose scan always reports findings that its debt record accepts gets no help from this change: a timeout there fails the gate on the first scan, as before. To help it the gate would have to merge the findings of several scans, which is the part that was cut.
- Why the limit is hit more often than before was not found. The fix does not depend on the cause.
- An installed project was said to fail the same way in CI, on four unrelated test files. Its log was not read here, so it is no proof for this plan.

Recovery: revert the commit on `develop`.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Red first: on the code of `origin/develop`, six of the thirteen test cases failed and seven passed; the seven that passed guard behaviour that already held (one scan when there is no timeout, and the six kinds of scan that one more scan cannot settle). After the change the thirteen pass, and with them the test files of the reports, the gate runner, the scan options and the debt rule.
E2E: N/A — no interactive journey; the tests run the gate with a stand-in for the scanner.
Real service: N/A — the change calls no outside service.
Retro: The gate judged one scan and told the person to run it again, which made the person the retry loop. A check that says "run the same check again" should run it again itself and fail only when the answer holds. The first form of the fix built a second kind of scan to save time, and each part of that was a new place to be wrong; the same command run again needs no such part. Look for other messages of that kind before the next report.

Delivery target: Merge
Delivery: Pending — quick, static and Complete checks, `challenge`, PR to `develop`, CI, then a release to `main`.
