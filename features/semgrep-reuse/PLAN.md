# A Semgrep time-out on an unchanged file uses its stored clean result

Status: Draft

## Outcome + scope

Semgrep stops the taint analysis of a function after 0.2 s of wall clock, so under CPU load it times out on random files. The gate then fails on files that a change did not touch (#998). Now the per-file store in `gate_cache.py` holds the clean result of each complete analysis, keyed by the file's bytes, the rules, the Semgrep tool and the scan options. A file that times out and has a stored clean result under the same key uses that result, and the gate output names it. Unchanged files stay out of the scan after a hook change, so they cannot time out. The time-out message names machine load and each file's scan time. Non-goals: a new store or service; a change to the count of three scans; a change to the shipped CI cache steps.

## Sources + coverage

Sources: hard-eng issue #998, read in full; the task owner's brief for #998, read in full
Reviewer: Pending
Deliverables: None

- #998 problem 1, a timed-out file gets up to 3 scans on the same busy runner, then the gate fails: In scope — A file that times out with a stored clean result under the same key passes and the output names it
- #998 problem 2, the only hint names big text tables: In scope — The time-out message names machine load and each file's scan time
- #998 suggestion 1, use the base result for an unchanged file that the base scan recorded clean, and say so: In scope — A file that times out with a stored clean result under the same key passes and the output names it
- #998 suggestion 2, a changed file that times out keeps the failure: In scope — Near misses fail: a changed file, a changed rule file, a changed tool, a stored time-out, a stored finding
- #998 suggestion 3, name runner load and print each file's scan time: In scope — The time-out message names machine load and each file's scan time
- #998 suggestion 4, CI only, so no hook gets slower: In scope — Logic: no hook loads the changed code
- Brief fix 1, a per-file result of each complete analysis, keyed by bytes, rule files, Semgrep version and scan options, in `gate_cache` if it fits: In scope — A changed hook module runs the gate but leaves out files that passed with the same rules, tool and bytes
- Brief fix 2, a timed-out file with a stored result under the same key uses it; the output names it; a stored finding still fails: In scope — A file that times out with a stored clean result under the same key passes and the output names it
- Brief fix 3, no stored result keeps today's retries, then fails: In scope — A file with no stored result that times out in all 3 scans still fails
- Brief fix 4, the hint names machine load and prints each file's scan time: In scope — The time-out message names machine load and each file's scan time
- Brief fix 5, decide from evidence whether the store can skip unchanged files before the scan: In scope — A changed hook module runs the gate but leaves out files that passed with the same rules, tool and bytes
- Brief fix 6, CI keeps the store on the same path: In scope — Logic: CI keeps the store on the path it uses today
- Brief fix 7, hooks no slower: In scope — Logic: no hook loads the changed code
- Brief proof, timing two runs each side with the cache removed for the first run, files scanned counted: In scope — Timing: the security gate on this repository, no change and one changed hook file

## Repository context

Owners: `.hooks/gate_cache.py` (the store, its keys and the record of a run); `.hooks/semgrep_report.py` (the report checks, the time-out list and its message). `.hooks/gate_runner.py` is at the 1000-line limit, so it changes by one name at most.
Same cause: the store already leaves out files with a recorded pass (`left_out`), but its per-file key holds the bytes of every hook module. Each 8 Dec builder log that timed out begins with "Checking every package: .hooks/<file> changes how every package is checked" and has no "Semgrep cache:" line, so the key was new and every file was scanned. A Hard Eng update in an installed project does the same once.
Single source: one store, `<git common dir>/hard-eng/gate-cache`; the whole-gate key keeps the hook bytes, since the verdict runs through hook code; the per-file key drops them, since Semgrep's result for a file does not depend on hook code, and current hook code still judges the current report.

## Decisions + authorization

Blockers: Reviewer: Pending — the task owner starts the second reader
Handoff: Clarification
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

Recording: a failed run records its clean files only when the report check failed it on named time-outs; that check runs only after exit 0, a passed log and a report with no finding, no error other than a partly parsed file and no skipped rule. A run with a finding, a refused log, a non-zero exit or a time-out that names no file records nothing. A whole-gate pass is recorded only for a passing gate.

## Acceptance + steps

- [x] A changed hook module runs the gate but leaves out files that passed with the same rules, tool and bytes → `tests/test_gate_cache.py::test_a_changed_hook_module_runs_the_gate_but_leaves_out_files_that_passed`, which replaces `test_a_changed_hook_module_scans_every_file`. The old test protected this: a hook change never reuses a recorded pass. The whole-gate key still holds the hook bytes, so the gate runs (2 scans in the new test). The per-file key holds every input Semgrep gets: the command is not changed after the key is taken, and hook code adds only `UV_CACHE_DIR` to its environment (`gitleaks_scan.run_gate_command`, `tool_setup.scanner_uv_env`)
- [x] A file that times out with a stored clean result under the same key passes and the output names it → `tests/test_gate_cache.py::test_a_time_out_on_a_file_with_a_stored_clean_result_passes_and_names_the_file`
- [x] Near misses fail: a changed file, a changed rule file, a changed tool, a stored time-out, a stored finding → `tests/test_gate_cache.py::test_a_time_out_fails_without_a_stored_clean_result_for_the_same_bytes_and_rules`
- [x] A file with no stored result that times out in all 3 scans still fails → `tests/test_semgrep_rescan.py::test_a_file_that_every_scan_ran_out_of_time_on_fails_and_the_message_counts_the_scans`
- [x] A run that failed only on time-outs records its clean files, so the next run scans the timed-out file → `tests/test_gate_cache.py::test_a_run_that_failed_only_on_time_outs_records_its_clean_files`
- [x] A run with a time-out that names no file records nothing, so the next run scans every file → `tests/test_gate_cache.py::test_a_run_with_a_time_out_that_names_no_file_records_nothing`
- [x] A run that failed with a clean report for another reason, a refused log or a non-zero exit, records nothing → `tests/test_gate_cache.py::test_a_run_that_failed_with_a_clean_report_for_another_reason_records_nothing`
- [x] The time-out message names machine load and each file's scan time → `tests/test_report_findings.py::test_a_semgrep_timeout_names_each_file_its_scan_time_machine_load_and_the_step`
- [x] Logic: CI keeps the store on the path it uses today → N/A — read, not a test: `.github/hard-eng.yml` caches `.git/hard-eng/gate-cache`; `gitlab_ci.py` `GATE_RECORD` caches the same path
- [x] Logic: the change makes no hook slower → N/A — timed, not a test: `reports.py` and `hot_paths.py` import `semgrep_report`, and the change adds no module-level import to it; its import time is under Verification. No hook itself was timed
- [x] Timing: the security gate on this repository, no change and one changed hook file → N/A — timed in a sealed clone, not a test; numbers under Verification. Recorded only after the clean rerun: the first changed-hook pair ran each step twice at once and is void

## Baseline + execution

Result: Passed
Evidence: Base develop `38e253f67`. The failing tests came first in their own commit, and 7 failed on the develop code for the intended reasons: the hook change test left no file out (`[]`); both reuse cases and the near-miss control `none` failed the gate on the time-out of `b.py`; the time-out-only failure left no file out on the next run (`[]`); both message cases still named only text tables. The 5 other near-miss cases failed the gate, as they must on both sides.
Execution: one builder; failing tests, then the fix, in one commit each.

## Risks + recovery

A Semgrep result that depends on more than the file's bytes, the rules, the tool, the options and the ignore files would make a stored result wrong; Semgrep OSS taint analysis is per file, and `--pro`, `--project-root` and `--baseline-commit` are already not cached. In CI the gain comes from the key change: a Hard Eng update no longer rescans unchanged files. Whether the GitHub and GitLab cache steps keep the store after a failed job was not checked here; a local run keeps it. Recovery: revert the commits; delete `.git/hard-eng/gate-cache`.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Tests: 14 files that name `gate_cache`, `semgrep_report`, `validate_semgrep`, `timed_out` or `run_settled`, plus `tests/test_reports.py`: 780 passed on the fix; `tests/test_gate_cache.py` 43 passed on the head after the type fix. `ruff format` and `ruff check` passed; Semgrep `performance.yaml` and `python.yaml` on the 2 changed hook files found nothing. Quick check 7 of 7 and static check 5 of 5 passed against `origin/develop`; the first static run failed on `.hooks/fallow_report.py`, which ran out of time in all 3 scans at load about 150 (message: "scan time 27.9 s ... machine load is the usual cause"); the rerun left 659 of 3664 listed files out and passed. Independent review (`challenge --local`, a fresh Claude session; Codex and Antigravity were over quota): round 1 found 1 must fix (a time-out that names no file recorded every file as clean) and 2 plan rows; each is fixed, the first with a failing test; round 2 and round 3 were clean. A last check found that a refused log or a non-zero exit with a clean report also recorded files; that is fixed with a failing test first. Hooks: the change adds no module-level import; `import semgrep_report`, compiled, both sides in turns, 80 runs each, two rounds, self time 1593.5 and 1590.5 µs before, 1648.0 and 1579.5 µs after, at load about 130. Timing, sealed clones of this repository (develop `38e253f67` and the fix), only the security gate through `run_gate`, store removed before the first run, sides in turns, load 73 to 294 (the Mac was busy throughout): first run, base failed on 4 files that ran out of time in all 3 scans (598.5 s, 661 files scanned), fix passed after 2 retries (1149.2 s, 661 files); no change, base failed twice on time-outs as it had recorded nothing (724.4 s and 663.0 s, 661 files each), fix skipped the gate (2.9 s and 2.1 s, 0 files); one changed hook file, base passed (531.1 s and 394.3 s, 661 files each), fix passed (45.4 s and 40.4 s, 6 files each, 659 of 3664 listed files left out). The base no-change rows are failures, not a warm base: base also skips the gate after a pass. The timed fix is the tree of commit `a85feb27f`; later commits change only what a failed run records.
E2E: N/A — no user journey; the tests drive the real security gate through `run_gate` with a stand-in for Semgrep.
Real service: N/A — the change calls no outside service; Semgrep runs locally, and the registry fetch is unchanged.
AI calls: N/A — the change adds no AI call.

Delivery target: Merge
Delivery: Pending — required remote proof.
