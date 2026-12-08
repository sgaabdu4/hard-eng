# A Semgrep time-out on an unchanged file uses its stored clean result

Status: Complete

## Outcome + scope

Semgrep stops the taint analysis of a function after 0.2 s of wall clock, so under CPU load it times out on random files. The gate then fails on files that a change did not touch (#998). Now the per-file store in `gate_cache.py` holds the clean result of each complete analysis, keyed by the file's bytes, the rules, the Semgrep tool and the scan options. The main gain is the key change: unchanged files stay out of the scan after a hook change, so they cannot time out. A file that times out and has a stored clean result under the same key uses that result, and the gate output names it; with the key change this fires only for files that the scan does not leave out: the smallest kept file, names that fail `SAFE_NAME`, and every file when the exclude list would pass 200,000 bytes. CI now saves the store after a failed job too, so a rerun after time-outs scans only the files with no clean result. The time-out message names machine load and each file's time in the first scan. Non-goals: a new store or service; a change to the count of three scans.

## Sources + coverage

Sources: hard-eng issue #998, read in full; the task owner's brief for #998, read in full; the task owner's rulings on the second reader's points, read in full
Reviewer: a second reader (a separate agent) read the sources and this plan in one round on `c7e1fc1f6`: no soundness hole (each input that reaches Semgrep is in the per-file key; only clean, complete results are stored), 11 points, each ruled by the task owner and fixed: the hook probe, the CI save after a failed job, the key wording, the tool identity, the reuse scope, the 6 scanned files, the first-scan time, the gate-cache row title, the per-file hook check limit, 3 coverage rows and the real-project row.
Deliverables: None

- #998 problem 1, a timed-out file gets up to 3 scans on the same busy runner, then the gate fails: In scope — A file that times out with a stored clean result under the same key passes and the output names it
- #998 problem 2, the only hint names big text tables: In scope — The time-out message names machine load and each file's time in the first scan
- #998 suggestion 1, use the base result for an unchanged file that the base scan recorded clean, and say so: In scope — A file that times out with a stored clean result under the same key passes and the output names it
- #998 suggestion 2, a changed file that times out keeps the failure: In scope — Near misses fail: a changed file, a changed rule file, a changed tool identity, a stored time-out, a stored finding
- #998 suggestion 3, name runner load and print each file's scan time: In scope — The time-out message names machine load and each file's time in the first scan
- #998 suggestion 4, CI only, so no hook gets slower: In scope — Logic: the change makes no hook slower
- Brief fix 1, a per-file result of each complete analysis, keyed by bytes, rule files, Semgrep version and scan options, in `gate_cache` if it fits: In scope — A changed hook module runs the gate but leaves out files that passed with the same rules, tool and bytes
- Brief fix 2, a timed-out file with a stored result under the same key uses it; the output names it; a stored finding still fails: In scope — A file that times out with a stored clean result under the same key passes and the output names it
- Brief fix 3, no stored result keeps today's retries, then fails: In scope — A file with no stored result that times out in all 3 scans still fails
- Brief fix 4, the hint names machine load and prints each file's scan time: In scope — The time-out message names machine load and each file's time in the first scan
- Brief fix 5, decide from evidence whether the store can skip unchanged files before the scan: In scope — A changed hook module runs the gate but leaves out files that passed with the same rules, tool and bytes
- Brief fix 6, CI keeps the store on the same path: In scope — CI restores the record of passed gates before the checks and saves it after them even when they fail, on GitHub and GitLab
- Brief fix 7, hooks no slower: In scope — Logic: the change makes no hook slower
- Brief proof, timing two runs each side with the cache removed for the first run, files scanned counted: In scope — Timing: the security gate on this repository, no change and one changed hook file
- Ruling 1, prove that no hook loads the changed modules, and trace the Stop and session paths: In scope — Logic: the change makes no hook slower
- Ruling 2, save the store after a failed security job on GitHub and GitLab, on the same path, and a saved key on a rerun is a warning: In scope — CI restores the record of passed gates before the checks and saves it after them even when they fail, on GitHub and GitLab
- Ruling 2, the generated workflow and the GitLab job text get a failing test first; an installed workflow is upgraded: In scope — An installed workflow with the old record step gains the restore and save steps once
- Ruling 2, an installed workflow from before the Fallow report step, which came before the record, is upgraded too: In scope — An old workflow that ends with the check step gains the Fallow report step and the record steps
- Ruling 2, every upgrade path of an installed workflow gets both record steps once: In scope — The docs-only and SDK upgrades of a real old workflow give it the restore and save steps once
- Ruling 4, the near miss is the tool identity, not the version: In scope — Near misses fail: a changed file, a changed rule file, a changed tool identity, a stored time-out, a stored finding
- Ruling 7, the printed scan time is from the first scan: In scope — The time-out message names machine load and each file's time in the first scan
- Ruling 10, a run that failed only on time-outs records its clean files: In scope — A run that failed only on time-outs records its clean files, so the next run scans the timed-out file
- Ruling 10, a time-out that names no file records nothing: In scope — A run with a time-out that names no file records nothing, so the next run scans every file
- Ruling 10, a clean report that failed for another reason records nothing: In scope — A run that failed with a clean report for another reason, a refused log or a non-zero exit, records nothing
- Ruling 11, the real-project comparison: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); the task owner runs it on the release branch

## Repository context

Owners: `.hooks/gate_cache.py` (the store, its keys and the record of a run); `.hooks/semgrep_report.py` (the report checks, the time-out list and its message). `.hooks/gate_runner.py` is at the 1000-line limit, so it changes by one name at most.
Same cause: the store already leaves out files with a recorded pass (`left_out`), but its per-file key holds the bytes of every hook module. Each 8 Dec builder log that timed out begins with "Checking every package: .hooks/<file> changes how every package is checked" and has no "Semgrep cache:" line, so the key was new and every file was scanned. A Hard Eng update in an installed project does the same once.
Single source: one store, `<git common dir>/hard-eng/gate-cache`; the whole-gate key keeps the hook bytes, since the verdict runs through hook code; the per-file key drops them, since Semgrep's result for a file does not depend on hook code. Current hook code still judges the current report, but a stored or left-out file is not in it, so it skips the hook checks on the report. Today the only per-file hook check, `refuse_hidden_deferrals`, reads partly parsed files, and those are never stored. A later per-file hook check must widen the per-file key.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

Recording: a failed run records its clean files only when the report check failed it on named time-outs; that check runs only after exit 0, a passed log and a report with no finding, no error other than a partly parsed file and no skipped rule. A run with a finding, a refused log, a non-zero exit or a time-out that names no file records nothing. A whole-gate pass is recorded only for a passing gate.

## Acceptance + steps

- [x] A changed hook module runs the gate but leaves out files that passed with the same rules, tool and bytes → `tests/test_gate_cache.py::test_a_changed_hook_module_runs_the_gate_but_leaves_out_files_that_passed`, which replaces `test_a_changed_hook_module_scans_every_file`. The old test protected this: a hook change never reuses a recorded pass. The whole-gate key still holds the hook bytes, so the gate runs (2 scans in the new test). The per-file key holds every input Semgrep gets: after the key is taken, only file-narrowing options (`--exclude`, `--include`) are added to the command, and no `SEMGREP_*` variable is set or removed; hook code adds only `UV_CACHE_DIR` to the environment (`gitleaks_scan.run_gate_command`, `tool_setup.scanner_uv_env`)
- [x] A file that times out with a stored clean result under the same key passes and the output names it → `tests/test_gate_cache.py::test_a_time_out_on_a_file_with_a_stored_clean_result_passes_and_names_the_file`
- [x] Near misses fail: a changed file, a changed rule file, a changed tool identity, a stored time-out, a stored finding (the hash of each package record in the Semgrep environment) → `tests/test_gate_cache.py::test_a_time_out_fails_without_a_stored_clean_result_for_the_same_bytes_and_rules`
- [x] A file with no stored result that times out in all 3 scans still fails → `tests/test_semgrep_rescan.py::test_a_file_that_every_scan_ran_out_of_time_on_fails_and_the_message_counts_the_scans`
- [x] A run that failed only on time-outs records its clean files, so the next run scans the timed-out file → `tests/test_gate_cache.py::test_a_run_that_failed_only_on_time_outs_records_its_clean_files`
- [x] A run with a time-out that names no file records nothing, so the next run scans every file → `tests/test_gate_cache.py::test_a_run_with_a_time_out_that_names_no_file_records_nothing`
- [x] A run that failed with a clean report for another reason, a refused log or a non-zero exit, records nothing → `tests/test_gate_cache.py::test_a_run_that_failed_with_a_clean_report_for_another_reason_records_nothing`
- [x] The time-out message names machine load and each file's time in the first scan → `tests/test_report_findings.py::test_a_semgrep_timeout_names_each_file_its_scan_time_machine_load_and_the_step`
- [x] CI restores the record of passed gates before the checks and saves it after them even when they fail, on GitHub and GitLab → `tests/test_shard_workflow.py::test_only_the_job_that_runs_the_cached_gates_keeps_their_record_and_saves_it_after_a_failure`, `tests/test_gitlab_ci.py::test_the_gitlab_job_that_runs_the_cached_gates_keeps_their_record` and `tests/test_ci_setup.py::test_generated_ci_timeout`. Same path, `.git/hard-eng/gate-cache`. GitHub: `actions/cache/restore` before the checks, `actions/cache/save` after them with `if: always()`; save turns a failure, a key saved already included, into a warning (`src/saveImpl.ts` lines 75 to 76 at the pinned commit `55cc8345`). GitLab: `cache: when: always`
- [x] An installed workflow with the old record step gains the restore and save steps once → `tests/test_shard_workflow.py::test_an_installed_workflow_with_the_old_record_step_gains_the_restore_and_save_steps_once`, one job and split
- [x] An old workflow that ends with the check step gains the Fallow report step and the record steps → `tests/test_shard_workflow.py::test_a_workflow_from_before_the_fallow_report_step_gains_it`, one job and split. The test first built its old form from the new template, so it held the save step; the real old form has no record step, as the record came on 2026-12-06 and the Fallow step on 2026-11-19. On that form the upgrade stopped with `ValueError` (no step after the check step), and its save step would have kept the Fallow step out
- [x] The docs-only and SDK upgrades of a real old workflow give it the restore and save steps once → `tests/test_workflow_migration.py::test_old_workflow_gains_docs_only_steps` and `tests/test_ci_setup.py::test_existing_workflow_gains_sdk_for_package_added_later`, both on old forms with no record steps. Review round 5 found that `migrate_docs_path` copied only the restore step and `migrate_affected_tools` copied a second save step; both now copy a template with no record steps, and `migrate_gate_record`, the only place that adds them, runs when either is missing
- [x] Logic: the change makes no hook slower → N/A — probed and timed, not a test: the hook entry modules `agent_hooks`, `failures`, `polling` and `previews` load none of `semgrep_report`, `hot_paths`, `gate_cache`, `reports`, `shards`, `ci_setup` or `gitlab_ci` at import (`python3 -X importtime`). The Stop hook runs `check --quick`, and `agent_hooks` imports `reports` inside its functions; traced with `PYTHONPROFILEIMPORTTIME=1`, that check loads `reports`, `semgrep_report`, `hot_paths`, `ci_setup` and `gitlab_ci`, not `gate_cache` or `shards`. The change adds no module-level import to any of them; their import times are under Verification. No hook was timed end to end
- [x] Timing: the security gate on this repository, no change and one changed hook file → N/A — timed in a sealed clone, not a test; numbers under Verification. Recorded only after the clean rerun: the first changed-hook pair ran each step twice at once and is void

## Baseline + execution

Result: Passed
Evidence: Base develop `38e253f67`. The failing tests came first in their own commit, and 7 failed on the develop code for the intended reasons: the hook change test left no file out (`[]`); both reuse cases and the near-miss control `none` failed the gate on the time-out of `b.py`; the time-out-only failure left no file out on the next run (`[]`); both message cases still named only text tables. The 5 other near-miss cases failed the gate, as they must on both sides.
Execution: one builder; failing tests, then the fix, in one commit each.

## Risks + recovery

A Semgrep result that depends on more than the file's bytes, the rules, the tool, the options and the ignore files would make a stored result wrong; Semgrep OSS taint analysis is per file, and `--pro`, `--project-root` and `--baseline-commit` are already not cached. In CI the key change means a Hard Eng update no longer rescans unchanged files, and the save after a failed job keeps the clean files for the rerun. A GitHub rerun of the same commit finds its key saved already, so it restores the first attempt's store and cannot save its own; the next commit restores the newest store by prefix. A stored or left-out file skips the current hook checks on the report; see Single source. Recovery: revert the commits; delete `.git/hard-eng/gate-cache`.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Tests: 60 files, each test file that names `gate_cache`, `semgrep_report`, `validate_semgrep`, `timed_out`, `run_settled`, `ci_setup`, `gitlab_ci`, `shards`, the workflow template or the record step, plus `tests/test_reports.py`: 2,771 passed on the head, twice: before and after the review round 5 fix. `ruff format` and `ruff check` passed; Semgrep `performance.yaml` and `python.yaml` on the 5 changed hook files (`gate_cache.py`, `semgrep_report.py`, `shards.py`, `ci_setup.py`, `gitlab_ci.py`) found nothing. Quick check 7 of 7 and static check 5 of 5 passed against `origin/develop` on the head; the static security gate left out the files that passed before and took 11.5 s, then 43.9 s after the round 5 fix. An earlier static run failed on `.hooks/fallow_report.py`, which ran out of time in all 3 scans at load about 150 on a new key; the rerun left 659 files out and passed. Independent review (`challenge --local`, a fresh Claude session; Codex and Antigravity were over quota): round 1 found 1 must fix (a time-out that names no file recorded every file as clean) and 2 plan rows; each is fixed, the first with a failing test; round 2 and round 3 were clean. A last check found that a refused log or a non-zero exit with a clean report also recorded files; that is fixed with a failing test first. After the reader rulings, round 5 found that two older upgrade paths copied one record step on their own (docs-only: the restore step only; SDK: a second save step); fixed with failing tests on real old forms first. Round 6, from the branch point, was clean on `b79a0ee73`. Hooks: the change adds no module-level import. Import self time, compiled, develop against the head, in turns, at load about 117, 100 runs each, medians in µs: `semgrep_report` 1506.5 and 1522.0, `hot_paths` 1000.0 and 1043.5, `reports` 821.0 and 809.0, `ci_setup` 1459.0 and 1493.0, `gitlab_ci` 977.0 and 987.5, `shards` 956.5 and 962.0, `gate_cache` 1032.0 and 1067.0; two earlier rounds of 30 runs swung by up to 321 µs either way, so these are within noise. Timing, sealed clones of this repository (develop `38e253f67` and the fix), only the security gate through `run_gate`, store removed before the first run, sides in turns, load 73 to 294 (the Mac was busy throughout): first run, base failed on 4 files that ran out of time in all 3 scans (598.5 s, 661 files scanned), fix passed after 2 retries (1149.2 s, 661 files); no change, base failed twice on time-outs as it had recorded nothing (724.4 s and 663.0 s, 661 files each), fix skipped the gate (2.9 s and 2.1 s, 0 files); one changed hook file, base passed (531.1 s and 394.3 s, 661 files each), fix passed (45.4 s and 40.4 s, 6 files each, 659 of 3664 listed files left out). The 6 files are the changed hook file, the smallest kept file and the 4 top-level files that the gate command names one by one (`setup.py`, `new_project.py`, `release_canary.py`, `official_skills.py`): Semgrep scans a target that the command names even when an exclude names it. The worktree's last static run shows the same 4 in its report beside the changed files and the kept file. The base no-change rows are failures, not a warm base: base also skips the gate after a pass. The timed fix is the tree of commit `a85feb27f`; later commits change only what a failed run records.
E2E: N/A — no user journey; the tests drive the real security gate through `run_gate` with a stand-in for Semgrep.
Real service: N/A — the change calls no outside service; Semgrep runs locally, and the registry fetch is unchanged.
AI calls: N/A — the change adds no AI call.

Delivery target: Merge
Delivery: Pending — required remote proof.
