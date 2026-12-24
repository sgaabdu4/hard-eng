# Backlog batch 88: one slow changed test file no longer decides the time of a CI run (#1711, #1494, faster tests)

Status: Complete

## Outcome + scope

A changed test file loads two CI test jobs one time each instead of one job two times, the join names each test file whose stored time is wrong together with the right number, an update repairs the old job limit, and the slowest test files need less time. Non-goals: fewer tests, a higher limit, a red join because of a slow job, a change of the browser tool, and a second job for the regression proofs.
Journeys: N/A — no person uses a screen or a message here; CI jobs run tests.

## Sources + coverage

Sources: issue #1711 with its comments read in full; issue #1494 with its comments read in full; the takeover brief of the faster tests of 23 Dec 2026 with its plan read in full
Reviewer: A second reader read the sources and this plan in full. It found ten open points with no row, four rows that said more than their source and six weak proof lines. Each has its row or its repair here.
Deliverables: None

- #1711, the second run of a changed test file makes its own job slow: In scope — runs in the job with the least work
- #1711, the slowest job within 15% of the mean, and one run before and one after: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the first hosted runs after the landing give the numbers, and the issue stays open until then.
- #1711, a stored time from one run only: In scope — says when it got one run only
- #1711, why the time of one file differs up to three times between jobs: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); no cause is known; the join compares a file with the other files of its job, so a slow runner gives no false line.
- #1711, a name before the push for a file with no time: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); a local time is not a CI time, so the join gives the first true number.
- #1494, the regression proofs in the load of a job, and a split by kind of test: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the issue names both as later steps.
- #1711, a job that has only a second run and no test file of its own: In scope — goes back to the job of its file
- #1711, the Dart tools of a job follow the files that it runs: In scope — installs Dart for a second run too
- #1711, a second run that fails in another job names the job of the first run: In scope — names the job of the first run
- #1711, a new test file has only a guessed weight: In scope — the join prints the file with the number to store
- #1711, the full clone of the join job: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the measure in the issue of 22 Dec 2026: "No change is planned for it."
- #1494, the join fails with the refresh command: In scope — the join prints the file with the number to store
- #1494, the update path replaces the old generated job limit: In scope — replaces a job limit that is exactly the old generated number
- #1494, any other limit is the choice of the project: In scope — keeps every other number
- #1494, the "over the time budget" report of a stopped job: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); commit `0e0f29062` on `develop` gave the job more time than its gate, so the gate stops first and names itself.
- #1494, the automatic refresh of the stored times: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the issue says that a refresh from one run does not make the split safe, so the join prints the lines and a person or agent stores them.
- Faster tests, the shared page helper: In scope — a test page that breaks 400 ms after its load
- Faster tests, the three page forms that the brief adds: In scope — image-set, marquee and background
- Faster tests, the prepared update projects: In scope — The update tests pass and need less time
- Faster tests, only the two test commits, and the landing before #1407: In scope — with unchanged expected results
- Faster tests, new stored times after them: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the brief of 23 Dec 2026: "Store the new shard times from CI runs with this change, not from a local machine." No such run exists before the push.

## Repository context

Owners: `.hooks/shards.py` (the split), `.hooks/zone_rerun.py` (the second run), `.hooks/shard_times.py` (new: the stored times, moved out of `.hooks/shards.py`), `.hooks/ci_setup.py` `workflow_budget` and `.hooks/gate_times.py` (the job limit), `tests/ui_capture.py` and `tests/conftest.py` (the test helpers)
Same cause: #1689 made a changed file count twice, which helps when the stored time is right. #1752, #1773 and the later refresh changed the job count and the stored times; each helped until the next slow file. Batch 58 gave a new workflow the longer limit and left an existing one. Searched `.hooks` for `second_run_files`, `shard_weights`, `split(` and `rerun_behind_utc`: the split of a job and its Dart check are the only two places that divide test files, and both now use one function. GitLab jobs call the same code.
Single source: one function divides the first and the second runs. The old and the new job limit stay side by side in `.hooks/gate_times.py`. `LIMITS` in `.hooks/ui_measure.py` stays the only place of the 500 ms.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the maintainer's handover of 23 Dec 2026 asks for all open issues and says "Decide design questions yourself."; the coordinator owns the review, the push and the delivery.

- Cause of the 690 s job of 22 Dec 2026 (run 51139000031, job 1), from its log and a replay of its split: the changed file had a stored time of 409 s of work. Its second run took 204 s on 4 workers, which is about 816 s of work. The split gave the job 761 s for the first run and 409 s for the second. The file was two times slower than its stored time, and the job paid that error two times.
- Decision: the second run is its own item of the split, so a wrong stored time costs each of two jobs one time. No stored time can be right for a file that the branch just made slower.
- Decision: the join warns and does not fail. Runner speed differs up to 1.6 times for the same tests, so a limit on job time would stop good branches, and a red join costs the full round that this work wants to save.
- Decision: the join compares each file with the other files of its job, so a slow runner alone gives no warning. It names a file when the extra time is more than 15% of the mean job, the target of #1711.
- Decision: with fewer than three other files in its job, a file is named only when it took more than 1.6 times what the split expects. The job then gives no measure of its runner, and 1.6 is the known spread of runner speed.
- Decision: the join prints the lines to store and no download step. The stored number is scaled to the other stored times.
- Decision: only the shared test helper skips the wait of the browser tool, and only for a test page that has nothing that can load, run or move. The tool keeps its full wait.

## Acceptance + steps

- [x] Regression: the second run of a changed test file runs in the job with the least work at its turn, not in the job of its first run; fixed in `.hooks/shards.py` and `.hooks/zone_rerun.py` → `tests/test_shard_second_run.py::test_the_second_run_of_a_slow_changed_file_is_in_another_job`
- [x] Logic: a job never has only a second run; with no file to spare, that run goes back to the job of its file → `tests/test_shard_second_run.py::test_a_second_run_does_not_stand_alone_in_a_job`
- [x] Logic: while a job has a file to spare, no job runs a file two times and no job is empty: a job with only a second run takes the first run of that file, else the smallest file of a job with files to spare → `tests/test_shard_second_run.py::test_no_job_runs_a_file_two_times_while_another_job_can_give_a_file`
- [x] Logic: the impact step installs Dart for a second run too → `tests/test_shard_split_safe.py::test_the_dart_check_of_a_shard_follows_the_list_that_the_shard_runs`
- [x] Logic: each changed file gets one second run over all jobs, for each form of the repository path → `tests/test_shard_split_safe.py::test_every_form_of_the_repository_path_gets_the_answer_of_its_real_path`
- [x] Logic: each changed file runs two times for many job counts, also when all files changed → `tests/test_shard_second_run.py::test_each_changed_file_runs_two_times_and_no_job_has_only_a_second_run`
- [x] Logic: a second run that fails in another job names the job of the first run → `tests/test_shard_second_run.py::test_a_failed_second_run_names_the_job_of_the_first_run`
- [x] Logic: a failed second run says "this job" for a file that first ran in the same job → `tests/test_shard_second_run.py::test_a_failed_second_run_names_this_job_for_a_file_that_first_ran_here`
- [x] Logic: when the test command cannot take the changed files, the job of the first run says that the second run is left out → `tests/test_shard_second_run.py::test_a_command_that_cannot_take_the_files_says_so_in_the_job_of_the_first_run`
- [x] Regression: the join prints the file with the number to store when a test file is much slower than its stored time or has none; fixed in `.hooks/shard_times.py` and `.hooks/shards.py` → `tests/test_shard_second_run.py::test_the_join_names_a_slow_file_with_the_number_to_store`
- [x] Logic: a slow runner, a small difference and a project with no stored times give no line → `tests/test_shard_second_run.py::test_the_join_is_silent_when_the_stored_times_hold`
- [x] Regression: an update replaces a job limit that is exactly the old generated number, in the one-job, the split and the Apple form; fixed in `.hooks/ci_setup.py` and `.hooks/gate_times.py` → `tests/test_shard_workflow.py::test_an_update_replaces_only_the_old_generated_job_limit`
- [x] Logic: an update keeps every other number, and the join job keeps 5 → `tests/test_shard_workflow.py::test_an_update_replaces_only_the_old_generated_job_limit`
- [x] Logic: an update keeps the limit of a job that the project added itself, also when it is named `checks` or `apple` → `tests/test_shard_workflow.py::test_an_update_keeps_the_limit_of_a_job_that_the_project_added`
- [x] Logic: a test page that breaks 400 ms after its load is still found broken → `tests/test_ui_capture_sharing.py::test_a_page_that_breaks_after_its_load_still_gets_the_full_quiet_time`
- [x] Logic: a page with image-set, marquee and background gets the full wait, and a still page skips it → `tests/test_ui_capture_sharing.py::test_the_helper_knows_each_page_form_that_can_change`
- [x] Logic: `shard-times` says when it got one run only → `tests/test_shard_split_safe.py::test_shard_times_names_each_file_with_no_recorded_time`
- [x] Logic: the tool still waits while the layout moves after load → `tests/test_ui_frames_browser.py::test_capture_waits_while_the_layout_still_shifts_after_load`
- [x] The test files that use the shared page helper pass with unchanged expected results → N/A — a run of all of them proves it; the result is in Verification
- [x] The update tests pass and need less time → N/A — a time is no fixed test result; the times are in Verification
- [x] No hook entry gets an import, a file open, a process start or a pattern compile → N/A — the count of `hook_work.py` is in Verification

## Baseline + execution

Result: Passed
Evidence: On `adc93c13c` the replay of run 51139000031 gives job 1 a load of 761 s plus 409 s, with both runs of `tests/test_printed_steps.py`; the job took 690 s against a mean of 393 s.
Execution: One builder. Order: this plan, the faster tests, the second run, the join line, the job limit. The review runs through `challenge` on the machine of the coordinator.

## Risks + recovery

- A second run now starts in a job that has not run the file before. It uses the same command, folder and settings; only the file list differs.
- When the first run fails, the second run can fail in another job too. The message names the job of the first run.
- The stored times stay old until CI runs with the faster tests exist. The split is then a little uneven; the join line names the files that matter.
- A project that wrote the old number by hand gets the new limit. The gate still stops at its own limit.
- Regression proofs still run in the job of the first run and are not in its load (72 s in the measured job).
- A new test page could change after its load in a way that the helper does not name. Its test then sees the page too early; projects are not affected.
- Recovery: revert the commit of the part; no stored data changes.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: 120 test files (all that use the shared page helper, all update tests and all that read the CI setup) gave 4,456 passed and 15 failed. The same 15 fail on `origin/develop` on the same cloud machine: `tests/test_update_run_cost.py` (13), one of `tests/test_gate_speed.py` and one of `tests/test_swift.py`. The shard tests with `tests/test_gitleaks_env.py` gave 783 passed.
Review round 1: a command such as `pytest --rootdir=.` left the second run out in every job with no line. Its new test failed before the repair and passes after it; the shard tests and `tests/test_gitleaks_env.py` gave 292 passed.
Red proof: all three Regression tests fail on the tree before their fix, `bad: 0`.
Replay of run 51139000031 with the true time of the slow file: the slowest job goes from 1,989 s to 1,580 s of work, at a mean of 1,222 s (1.63 to 1.29 times).
Faster tests: 283 captures of still pages with and without the wait gave 0 differences, 9.6 s against 3.5 s for one capture. Two update test files: 151 s before, 133 s after.
Checks: the rest shard passed all gates but two. `source-freshness` cannot read GitHub from this machine (HTTP 403), and `freshness` asks for a newer `types-pyyaml`, which its own change brings.
Hook work against `origin/develop`: session, guard, stop and pre-push print "counts head <= base: yes; CPU difference inside the control band: yes".
Not checked: the independent review, a real CI run, and the whole test suite on one machine.
E2E: N/A — no user journey; the pull request run is the proof of the jobs.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — none.
Retro: Escaped bug: a job took 690 s because it paid a wrong stored time two times. The tests of the split held the double load of one job as right → `tests/test_shard_second_run.py::test_the_second_run_of_a_slow_changed_file_is_in_another_job` holds the two jobs.

Delivery target: Merge
Delivery: Pending — the pull request run.
