# A Semgrep retry scans only the files that are left

Status: Complete

## Outcome + scope

When a Semgrep scan ran out of time on some files, the next scan is the first command, unchanged, plus Semgrep's own `--include=/<path from the Git root>` for each left file, so it scans those files and not the whole package. Its report folds into the first report, which keeps its scope. Measured reason: the timeouts are Semgrep taint fixpoint timeouts with a limit of 0.2 s of wall clock per function, so under CPU load they hit random files, and an idle rescan of the same files usually passes. On one package of 1,237 files with 90 rules, a scan took 43 s idle, 332 s under heavy load and 74 s under light load; installed projects reported security gate runs of about 2,000 s with no findings. A retry of one or two files costs seconds. Non-goals: a new mode, option or stored state; a change to which files fail (a file fails only when no scan analysed it in full) or to the count of three scans. A gate command that has its own `--include` retries unchanged, at today's cost, because Semgrep joins `--include` options and an added one widens the scan.

## Sources + coverage

Sources: N/A — the maintainer's request of 2026-12-05 to cut CI and Mac load ("speed, O(1), efficiency, no regression").

## Repository context

Owners: `run_settled` in `.hooks/gate_runner.py` runs the scans and holds the first report; `.hooks/semgrep_report.py` owns the report checks and `merge_retry`; `.hooks/hot_paths.py` owns `semgrep_retry_command`, which uses `semgrep_args_start` of `.hooks/gate_schedule.py` (renamed from a private name) to find where the arguments begin. It takes the scan folder and, only when it adds includes, asks Git once (`show_prefix`, with `git_prefix` for excludes on top of it) for each left file's own folder, and builds each include as `/<prefix><file name>`. The spelling comes from Git, so a report path such as `../x.py`, an absolute path in other letter case, or a file in a submodule (its own Git root) selects its file. A folder that Git cannot read retries the scan unchanged.
Same cause: the full rescan came in with the 2026-12-01 rescan change; no other place reruns a whole scan for timeouts. An earlier version of this change rewrote the command's target and output options; review found that it misread `-o<path>`, `--json-output=`, `--project-root` and `uvx` forms, so the retry now reads and removes no option.
Single source: the command reader stays `semgrep_args_start` and `_semgrep_scan_args`; no second copy. `settle` is removed; `merge_retry` is the one place that folds reports.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous. The maintainer's request of 2026-12-05 asked for this change, and the coordinator chose the include route and the unchanged retry for a gate with its own include after the real-tool facts below. No push or PR in this step.
Design note: Semgrep keeps explicit file targets under `--include`, so a gate that names files retries those files plus the left files, not the package. The retry rewrites no target, because the first version misread option forms when it did.

## Acceptance + steps

- [x] The retry is the first command with one include, anchored at the project root, for each left file inserted after `scan`, and the merged report passes `semgrep_complete` → `tests/test_semgrep_rescan.py::test_the_retry_is_the_first_command_plus_one_include_for_each_left_file`.
- [x] The command parts after `scan` stay as they were for `uvx`, a command with `--project-root`, `-o<path>`, `--project-root`, a target named `--include` and no Semgrep command; a gate with its own include retries unchanged → `tests/test_semgrep_rescan.py::test_the_retry_command_only_adds_an_include_for_each_left_file` and `tests/test_semgrep_rescan.py::test_a_gate_with_its_own_include_retries_unchanged_because_semgrep_joins_includes`.
- [x] A left file name with glob characters is escaped, and the include starts at the Git root, not the package folder, also for a report path such as `../x.py`, an absolute path through a link, a file in a nested repository, and a folder that Git cannot read → `tests/test_semgrep_rescan.py::test_each_include_is_anchored_at_the_project_root_below_the_package_folder`, `tests/test_semgrep_rescan.py::test_a_report_path_outside_the_package_folder_gets_the_include_from_the_project_root`, `tests/test_semgrep_rescan.py::test_a_file_in_a_nested_repository_gets_the_include_from_its_own_root`, `tests/test_semgrep_rescan.py::test_an_absolute_report_path_through_a_link_gets_the_include_from_git`, `tests/test_semgrep_rescan.py::test_a_scan_folder_that_git_cannot_read_retries_unchanged` and `tests/test_semgrep_rescan.py::test_a_left_file_name_with_glob_characters_is_escaped`.
- [x] A retry clears a timeout only when it exited 0, its log is complete and its own report lists the file as scanned and as a timing target; the first report comes back exactly when the retry hits the time limit or leaves no readable report; the errors of the retry stay and a warning that both scans report is kept once → `tests/test_semgrep_rescan.py::test_a_retry_that_does_not_cover_the_file_clears_no_timeout`, `tests/test_semgrep_rescan.py::test_a_retry_that_hits_the_time_limit_puts_the_first_report_back`, `tests/test_semgrep_rescan.py::test_the_errors_of_a_full_retry_for_other_files_stay_in_the_report`, `tests/test_semgrep_rescan.py::test_a_warning_that_both_scans_report_is_kept_once`.
- [x] The merged report keeps the first scan's scope and every field; only the left files change their timeout state, and a retry result or timeout for another file is ignored → `tests/test_semgrep_rescan.py::test_the_merged_report_keeps_the_scope_and_every_field_of_the_first_scan` and `tests/test_semgrep_rescan.py::test_a_retry_changes_only_the_files_that_it_was_asked_for`.
- [x] A file that no scan analysed in full still fails, and the message counts the scans → `tests/test_semgrep_rescan.py::test_a_file_that_every_scan_ran_out_of_time_on_fails_and_the_message_counts_the_scans` and `tests/test_semgrep_rescan.py::test_a_file_that_no_rescan_scanned_is_not_settled`.
- [x] A finding in the retry fails the gate with that finding; a retry that leaves no report keeps the first report and its timeouts, and a retry report with malformed JSON puts the first report back as its exact text, formatting included → `tests/test_semgrep_rescan.py::test_a_finding_in_the_rescan_fails_the_gate_with_that_finding`, `tests/test_semgrep_rescan.py::test_a_rescan_that_stops_early_leaves_a_report_that_still_names_the_timeout_and_no_log_of_the_scan_before`, `tests/test_semgrep_rescan.py::test_an_unreadable_retry_report_leaves_the_first_report_unchanged`.
- [x] Scans that one more scan cannot settle, and scans with no timeout, run once → `tests/test_semgrep_rescan.py::test_a_scan_that_one_more_scan_cannot_settle_fails_with_no_second_scan` and `tests/test_semgrep_rescan.py::test_a_scan_with_no_timeout_runs_once`.

## Baseline + execution

Result: Passed
Evidence: develop 517bebaa4. The reworked tests of the first version failed before that version existed; this version replaced its helper and tests.
Execution: One builder, this session.

## Risks + recovery

The first report is held in memory (a string, so no new path is written) while the retry writes the configured path, which already has the containment check, so no new path is written. The merged report is the first report with the retry's results and errors for left files added, the timeouts of left files that the retry scanned replaced by the retry's own, and nothing else changed. An unreadable retry report, or a retry that raises at the time limit, puts the first report text back exactly. Revert the commits to return to the full rescan.

## ux_reference

N/A — check output only; no visible UI.

## Verification

Result: Passed
Evidence: Real-tool comparison, Semgrep 1.187.0 through `uvx semgrep@1.187.0 scan --metrics off --json --time --quiet --config r.yml` in a scratch folder with `a.py`, `b.py`, `sub/c.py`, `other/a.py` and `we[i]rd.py`, each holding one finding. (a) `--include a.py .` scans only `a.py` (also `other/a.py`, because a name without a slash matches at any depth); `--include /a.py .` scans only `a.py`; `--include other/a.py .` only that file; `--include 'we\[i\]rd.py'` the one file, while the unescaped form scans none; two includes scan both files. (b) Hard Eng's exclude still narrows: `--exclude b.py --include a.py --include b.py .` scans only `a.py`, and `--exclude sub --include a.py .` only `a.py`; but a gate's own `--include '*.py'` plus `--include a.py` scans every `.py` file, so includes join and an added one widens. (c) The report of each filtered run lists the filtered files only, in `paths.scanned` and `time.targets`. `semgrep_retry_command` run on 5 inputs against the real tool (one left file, two left files, a bracket name, a gate with `--exclude=/b.py`, a gate with its own include): 5 of 5 agree with the facts above, the last one scanning the full scope as designed. Round 2, real Semgrep 1.187.0 in a Git repository with `pkg/a.py`, `pkg/b.py`, `pkg/sub/c.py` and `top.py`, run from `pkg`: `--include=/a.py .` scans no file (Semgrep anchors at the Git root); `--include=/pkg/a.py .` scans only `a.py`; `semgrep_retry_command` with the `git_prefix` `pkg/` for `a.py` and `sub/c.py` scans exactly those two, and with a gate's own `--exclude=/pkg/b.py` for `a.py` and `b.py` scans only `a.py`. Round 3, from `pkg` with `--project-root .`: `--include=/pkg/a.py .` scans no file and `--include=/a.py .` scans only `a.py`, so a Git-root include selects nothing under that option; the helper therefore leaves a command with `--project-root` (either spelling) unchanged, and the real run of that command scans all three package files as designed. A wrapper such as `env -- semgrep scan --include=*.py .` is found by the unit test, from the argument start. Round 5 and 6, Semgrep 1.187.0 in a Git repository with `pkg/a.py`, `pkg/sub/c.py`, `pkg/z.py`, `.hooks/x.py`, `.hooks/y.py` and a submodule `tool/x.py`, run from `pkg` or `.hooks` (the folder is not named `tests`, which Semgrep skips by default): the first version's include `/pkg/../.hooks/x.py` scans no file. `semgrep_retry_command` on 9 inputs against the real tool (a file in the folder, a nested file, a sibling folder target with `../.hooks/x.py`, a sibling and the own folder, an absolute folder target, `./z.py`, a submodule target by relative and by absolute path, and an absolute target spelled `HARD-ENG-WT` on this case-insensitive disk): 9 of 9 retries scan exactly the left file. Real report shape: two real Semgrep 1.187.0 reports with timeout entries of 1,237 files each have `results`, `errors`, `paths.scanned`, `skipped_rules`, `time.fixpoint_timeouts` (entries with `location.path`), `time.targets`, `time.total_bytes` and other fields; `merge_retry` reads and changes only the first five and keeps the rest. Commands: `uv run --frozen pytest -q tests/test_semgrep_rescan.py` 23 passed; the focused set `tests/test_semgrep_rescan.py tests/test_hot_paths.py tests/test_gate_speed.py tests/test_gate_limits.py` plus every test file that names `gate_schedule`: 499 passed; all 16 static gates, `hot-paths` and the performance Semgrep rules pass on the four changed hook files.
E2E: N/A — no user journey changes.
Real service: N/A — the change calls no outside service.
Retro: (1) the first version rewrote the command's options and review found five forms it misread → `tests/test_semgrep_rescan.py::test_the_retry_command_only_adds_an_include_for_each_left_file` holds the forms, and the retry now reads no option.
Delivery target: PR
Delivery: Pending — required remote proof.
