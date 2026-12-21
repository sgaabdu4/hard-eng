# The test split stays safe when test files are new, changed or run twice

Status: Ready

## Outcome + scope

The split of the pytest tests over CI shards counts a changed test file for each time CI runs it, weighs a test file with no recorded time by the 90th percentile of the recorded times instead of by its bytes, and `shard-times` names each test file with no recorded time. Non-goals: the check in the job that joins the shard reports, the "over the time budget" report, the automatic refresh of the times file, why one group took 475 s, any workflow file, the number of shards and the job time limit.
Journeys: N/A — command output and lists of test files only; no person uses a screen or a message.

## Sources + coverage

Sources: Issue #1494 (`1494.md`), read in full; the coordinator's builder brief of 21 Dec 2026 for batch 34 (`builder-brief.md`), read in full.
Reviewer: A second reader (the `reasoning` role, one agent) read only `1494.md`, `builder-brief.md` and a copy of this plan. It found missing rows (the prediction before the push of suggestion 1; the 80% bar; a project with no rerun; no clock, network or random source; the counts of process starts and file reads; no new check; no baseline; small edits; the plan check; one issue per commit; the assertion rule; the empty list; `CI=true`; the handover; the report items; what the skill asks), four wrong rows (the rule-choice row claimed the bar, the suggestion 1 row quoted the wrong brief words, the kind-of-file row, the forms row), and acceptance lines that proved less than their row (the claim "lowest mean" while byte size is lower, the commit order, a second copy of the rule that gives equal answers, the process-start condition, an old-stops test that pins the changed weighing, "see Verification", byte weights against "never its byte size"). Repaired: added each row and line; the replay table now holds every rule for every replay and says that no rule reaches 80% in the replay of the committed file, with the rule taken as the builder's choice for the coordinator to rule on; "lowest mean" now covers only the rules that read recorded times; the old-stops tests are the refusal tests; the byte fallback with no times is stated; the rename is dropped; the order keeps three test commits before the fix commits and says why. Not changed: the reader's point that two tests could pass with a second copy of the rule stays covered by the diff inspection that the row names.
Deliverables: None

- #1494 comments, gap 1 and brief part 1: In scope — on a branch, a changed test file that CI runs a second time in its shard job counts twice in the split
- Brief part 1, base push and no rerun: In scope — on a base push, with no second run, the weights stay as they are
- Brief part 1, a project with no such rerun: In scope — with no base to compare, no second run happens and the weights stay as they are
- Brief part 1, a command that the second run cannot narrow: In scope — A command that the second run cannot narrow counts each file once.
- Brief part 1, one place: In scope — The split asks `changed_test_files` of `.hooks/zone_rerun.py`, the function that the second run asks, and writes no second copy of the rule.
- Brief part 1, a file the second run leaves out: In scope — a changed file that the second run leaves out counts once
- #1494 problem and suggestion 2, brief part 2: In scope — A test file with no recorded time weighs the 90th percentile (nearest rank) of the recorded times, never its byte size.
- #1494 suggestion 2, the weight by the kind of the file: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "Its weight no longer comes from its byte size. It comes from the recorded times alone, for example a high percentile of them."
- Brief part 2, choose by measurement and the 80% bar: In scope — The replay table of this plan shows, for each candidate rule and each replay, the heaviest shard in worker seconds and the projected job seconds; no candidate stays below 80% of the job limit in the replay of the committed file
- #1494 comments, one-line change moves most files, brief part 2: In scope — A change of one byte in a test file moves no file to another shard.
- Brief limits, pure function: In scope — Two runs on one commit give equal lists on every shard job.
- Brief limits, no network, clock or random choice: In scope — The split reads no clock, no network and no random source.
- Brief limits, unchanged inputs: In scope — For every input other than a file with no recorded time and a changed test file on a branch, the lists equal those of the base branch.
- #1494 comments, gap 2 and brief part 3: In scope — `shard-times` names each test file with no recorded time, with a count, when it writes the file and when it is asked.
- Brief part 3, printed lines: In scope — Every printed line has a test of its words.
- Brief part 3, new option: In scope — No new option in `.hooks/deliver.py`.
- Brief limits, hooks: In scope — No hook gets slower: the plan says which paths call the changed functions.
- Brief limits, hooks, one read: In scope — The split and the second run read the change list once.
- Brief part 1, every reader of the split: In scope — The Dart check of a numbered shard follows the list that the shard runs.
- Brief limits, counts: In scope — The report counts the process starts and the file reads of `part_command` before and after the fix.
- Brief limits, files: In scope — No change to a workflow file, to the number of shards or to the job time limit.
- Brief ends, the forms that a source names: In scope — The brief names the forms of the second run (python-tests, dart-tests and lcov-tests in `.hooks/zone_rerun.py`); shards split pytest only
- #1494 suggestion 1, the prediction and the refusal before the push: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "Not in this batch, each as a row that the plan check accepts" (the brief names no row for the prediction before the push; it is the same kind of check as the next row and blocks in every project; the names of the files with no time are part 3)
- #1556 point 1, the check in the job that joins the shard reports: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "the check in the job that joins the shard reports, which fails with the refresh command when a shard passes a share of the job limit (#1494, open point 1). It blocks in every project, so it needs a comparison on the installed projects first;"
- #1494 suggestion 4, report for a cancelled job whose tests passed: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "the report "over the time budget" for a cancelled job whose tests all passed (#1494, suggestion 4);"
- #1494 suggestion 3, automatic refresh: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "an automatic refresh of the times file from a run (#1494, suggestion 3);"
- #1556 not checked, the 475 s group: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "why one group took 475 s with an equal test load (#1494, not checked)."
- Brief, the issue stays open: In scope — Refs #1494 in every commit message; no closing word.
- Brief ends, smallest change: In scope — The smallest change at the owner of the fault.
- Brief ends, no new check, option or dependency: In scope — No new check, no new option, no new dependency.
- Brief ends, no weaker check: In scope — No check becomes weaker. Name the tests that prove the old stops still stop.
- Brief ends, no suppression: In scope — No suppression, no skip marker, no ignore comment, no allowlist entry, no baseline.
- Brief ends, small edits: In scope — Never rewrite a whole file: small exact edits.
- Brief ends, printed lines: In scope — Every line that a fix prints has a test of its words.
- Brief ends, forms an issue names: In scope — Where an issue names more than one form, list the forms and give each a test row or a row that says it is open.
- Brief ends, hook work: In scope — No hook becomes slower. Added work is allowed only when it is the fix itself and runs only in the fixed case.
- Brief ends, privacy: In scope — No project, client or person name and no local path in a test, the plan, a commit message or a fixture.
- Brief ends, dead code: In scope — Remove dead old code only in the functions you touch, and only with proof that nothing calls it.
- Brief ends, comments: In scope — No code comment unless one terse line of "why" is needed.
- Brief where, handover: In scope — Keep the handover note current after each part.
- Brief flow 2, second reader: In scope — A second reader runs before the first code commit.
- Brief flow 3, plan check: In scope — Run the plan check, then commit the plan alone as the first commit.
- Brief flow 3 to 4, order: In scope — The plan is the first commit, then each test commit that is red on the unchanged code, then each fix commit.
- Brief flow 4, one issue: In scope — One issue, one test commit, one fix commit.
- Brief flow 4, assertions: In scope — A failing assertion must not print a mapping built from the process environment: assert on the one value.
- Brief flow 3, escaped bug: In scope — The regression test is the prevention; no new rule text and no new check.
- Brief flow 3, what the skill asks: In scope — If the skill asks for more than a test, name what it asks in the report and do not build it.
- Brief flow 5, empty list: In scope — Guard an empty list: never run `pytest` with no file argument.
- Brief flow 5 to 6, checks: In scope — Run only the focused tests after each fix; run static, quick and the rest shard once at the end.
- Brief flow 6, findings and CI: In scope — Repair every finding in its own commit, also one that is not from your change; run each changed test file one time with `CI=true`.
- Brief flow 7: In scope — Stop and report. Do not push. Do not open a pull request. Do not run `challenge`. Leave `Status: Ready`.
- Brief commit count and file size: In scope — At most 16 commits; no file passes 1,000 lines.
- Brief report: In scope — The report lists the head and the commit count, each red test with one line of its failing output, fix commits, files, focused passes, hook reach, faults gone or open in words for the issue with "partly fixed", reader findings and changes, static and quick exit codes with log paths, the commit order line, drops and what was not checked.

## Repository context

Owners: `.hooks/shards.py` holds the split (`split`, `shard_weights`, `scaled_weights`, `part_command`, `shard_times_command`). `.hooks/zone_rerun.py` holds the rule for the second run (`changed_test_files`, `shard_files`, `rerun_behind_utc`); `.hooks/gate_runner.py` `after_run` starts it when a tests gate passes and a freshness base is set. `.hooks/deliver.py` only calls `shard_times_command`.
Same cause: #1462 and #1559 (issue #1556) refreshed `hard-eng.shard-times.json`; each helped for one run only, because the weights of files with no time and the unseen second run stay in the split. Batch 33 refreshes the file again and does not touch the cause. Searched the callers of `shard_weights`, `scaled_weights`, `split` and `changed_test_files` in `.hooks/` and `tests/`: `part_command` (every shard job), `shard_needs_dart` (the impact step of each shard job and the push seed of the mise cache; for a numbered part it weighs, so it must count the second run like the split), `shard_times_command` (manual). The GitLab form reads only `shard_count`. Fixed here: all three places.
Single source: the rule for the second run stays in `changed_test_files`; the split calls it. The weight of a file with no time has one owner, `scaled_weights`, used by the split and by `shard-times`; it keeps its name, because a rename is no part of the fault. Searched `.hooks/`, `tests/`, `.agents/skills/` and `docs/` for other copies of the byte scaling and of the second-run rule; none found.
Rule choice: the replay uses the data of batch 33, two hosted runs of 21 Dec (12 shards, 4 workers each, job limit 600 s, so 80% is 480 s). Projected job seconds = heaviest shard in worker seconds / 4 + the largest part of a job that is no test (118 s), the loads of every row count the second run of a changed file, and the weights of every row but the base count it twice. The measured seconds of the 18 and 20 Dec events are not in the data folder, so those two replays use the 21 Dec seconds of run 1 with the weights file as it stood before the refresh of each date; they are stand-ins. The sizes and the weights file are those of the commit that each run tested (5506f8924 for run 1, 12ee3ad55 for run 2); the base split of that tree gives the 12 lists that the run used, for both runs, and it gave 615.3 s on run 1 (the real job took 588 s) and 517.1 s on run 2 (real 513 s). Each cell is worker seconds / projected job seconds.
- Base (byte size, counted once): run 1 2016 / 615.3; run 2 1597 / 517.1; stand-in 20 Dec 2256 / 675.3; stand-in 18 Dec 2653 / 774.7.
- Byte size (the base rule, not allowed): run 1 1747 / 548.0; run 2 1498 / 492.4; 20 Dec 2052 / 624.2; 18 Dec 1980 / 606.3.
- Median: run 1 1881 / 581.5; run 2 1465 / 484.1; 20 Dec 1688 / 533.3; 18 Dec 2112 / 639.3.
- 75th percentile: run 1 1762 / 551.9; run 2 1617 / 522.1; 20 Dec 1582 / 506.8; 18 Dec 2506 / 737.7.
- 90th percentile: run 1 1750 / 548.8; run 2 1453 / 481.0; 20 Dec 1669 / 528.5; 18 Dec 2049 / 623.5.
- 95th percentile: run 1 1837 / 570.6; run 2 1554 / 506.3; 20 Dec 1987 / 608.1; 18 Dec 1956 / 600.3.
- 99th percentile: run 1 2065 / 627.7; run 2 1785 / 564.0; 20 Dec 2141 / 646.6; 18 Dec 2039 / 621.1.
- Maximum: run 1 2336 / 695.4; run 2 1735 / 551.6; 20 Dec 2148 / 648.3; 18 Dec 2317 / 690.5.
- Result: no rule stays below 480 s in any replay of the committed file, so the brief's bar is not met. The gap is mostly the stale weights of recorded files (the biggest under-estimates are recorded browser test files, which batch 33 refreshes) and the size of the few largest files. With every recorded file set to its measured seconds, run 1 / run 2 give: median 476.6 / 469.5; 75th 475.2 / 467.1; 90th 497.5 / 451.8; 95th 492.7 / 489.4; 99th 586.4 / 521.5; maximum 655.5 / 559.9. Over 400 trials with 2, 5 and 10 random new test files, each also changed, the share of trials below 480 s is: median 88.5 / 74.5 / 52.8%; 75th 88.5 / 74.5 / 52.8%; 90th 91.2 / 79.2 / 54.0%; 95th 93.2 / 82.2 / 15.2%; 99th 98.5 / 0.0 / 0.0%; maximum 99.2 / 0.0 / 0.0%.
- Rule taken: the 90th percentile, nearest rank, of the recorded times. Of the rules that read the recorded times alone it has the lowest mean projected time over the two committed replays (514.9 s; median 532.8, 75th 537.0, 95th 538.5, 99th 596.0, maximum 623.5) and it is never the worst in the trials; the median, 75th and 90th rules cannot be told apart by this data. The 95th rule is better with few new files and collapses with ten; the 99th and the maximum are better with two new files and collapse with five. This choice is the builder's, not the data's: the report asks the coordinator to rule. Scripts and logs are outside the repository.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the batch brief of 21 Dec 2026 assigns local commits and checks to the builder. The coordinator owns review, push and delivery.

## Acceptance + steps

- [ ] Regression: on a branch, a changed test file that CI runs a second time in its shard job counts twice in the split; on a base push, with no second run, the weights stay as they are; with no base to compare, no second run happens and the weights stay as they are. (#1494 gap 1, brief part 1) → `tests/test_shard_split_safe.py::test_a_changed_test_file_counts_twice_on_a_branch` fails on the unchanged code (the lists are the ones of the single weight) and passes after the fix. A base push has no second run when no changed test file is left against its base, which the same test sets up as a base with no change and as an empty base. Fixed file `.hooks/shards.py`.
- [ ] Logic: The split asks `changed_test_files` of `.hooks/zone_rerun.py`, the function that the second run asks, and writes no second copy of the rule. (Brief part 1, one place) → `tests/test_shard_split_safe.py::test_a_file_the_second_run_leaves_out_counts_once` checks a changed file that is no test file, a deleted file and a changed file in another folder; diff inspection for a second copy.
- [ ] Logic: a changed file that the second run leaves out counts once. (Brief part 1) → `tests/test_shard_split_safe.py::test_a_file_the_second_run_leaves_out_counts_once`.
- [ ] Logic: A command that the second run cannot narrow counts each file once. (Brief part 1, a command that the second run cannot narrow) → `tests/test_shard_split_safe.py::test_a_command_the_second_run_cannot_narrow_counts_each_file_once` uses a gate command with `--rootdir`, which `narrowed_command` refuses and `require_default_settings` does not; it fails on the code of the first fix and passes after the second fix, which changes `.hooks/shards.py`.
- [ ] Regression: A test file with no recorded time weighs the 90th percentile (nearest rank) of the recorded times, never its byte size. (#1494 problem and suggestion 2, brief part 2) → `tests/test_shard_split_safe.py::test_a_file_with_no_recorded_time_weighs_the_90th_percentile` fails on the unchanged code (the weight follows the byte size) and passes after the fix. A times file with no time of any file of the project, and no times file, keep the byte weights of the base branch, as the table row below checks. Fixed file `.hooks/shards.py`.
- [ ] Logic: The replay table of this plan shows, for each candidate rule and each replay, the heaviest shard in worker seconds and the projected job seconds; no candidate stays below 80% of the job limit in the replay of the committed file. (Brief part 2) → N/A — the table and the reason for the rule taken are in Repository context, and the report asks the coordinator to rule on it; the scripts and logs are outside the repository.
- [ ] Logic: A change of one byte in a test file moves no file to another shard. (#1494 comments, brief part 2) → `tests/test_shard_split_safe.py::test_one_changed_byte_moves_no_file`, for each file of a made-up set, with a recorded set and a set with new files.
- [ ] Logic: Two runs on one commit give equal lists on every shard job. (Brief limits, pure function) → `tests/test_shard_split_safe.py::test_two_runs_on_one_commit_give_equal_lists_on_every_shard` runs `part_command` twice for each shard in a fresh project folder of one commit, each time with its own change set read from git, and compares the lists.
- [ ] Logic: The split reads no clock, no network and no random source. (Brief limits, no network, clock or random choice) → `tests/test_shard_split_safe.py::test_two_runs_on_one_commit_give_equal_lists_on_every_shard` sets `time.time`, `random.random` and `socket.socket` to fail while it runs; diff inspection for any other source.
- [ ] Logic: For every input other than a file with no recorded time and a changed test file on a branch, the lists equal those of the base branch. (Brief limits, unchanged inputs) → `tests/test_shard_split_safe.py::test_unchanged_families_keep_the_lists_of_the_base_branch` is one table: all files recorded, one grown file, a base push with no changed file, a changed file with no base, no times file at all, a times file with a file that no longer exists; each expected list was printed by a run of the base code. The rows with one new file and with one changed recorded file on a branch hold the new lists.
- [ ] Regression: `shard-times` names each test file with no recorded time, with a count, when it writes the file and when it is asked. (#1494 gap 2, brief part 3) → `tests/test_shard_split_safe.py::test_shard_times_names_each_file_with_no_recorded_time` and `tests/test_shard_split_safe.py::test_shard_times_asked_with_no_run_names_each_file` fail on the unchanged code (no name and no count) and pass after the fix. Fixed file `.hooks/shards.py`.
- [ ] Logic: Every printed line has a test of its words. Every line that a fix prints has a test of its words. (Brief part 3, printed lines) → the two tests above and `tests/test_shard_split_safe.py::test_shard_times_names_nothing_when_every_file_has_a_time` compare the whole output, the summary line and the line that names the files; `tests/test_shard_workflow.py::test_shard_times_writes_the_mean_of_the_runs_and_names_a_file_no_run_has` only keeps the written file.
- [ ] Logic: No new option in `.hooks/deliver.py`. (Brief part 3, new option) → N/A — `runs` already takes none or many folders; `.hooks/deliver.py` is not changed.
- [ ] Logic: No hook gets slower: the plan says which paths call the changed functions. (Brief limits, hooks) → N/A — `part_command` runs in `check --shard N` of CI and in a local `check --shard N`; `shard_weights` runs there and in `shard_needs_dart`, which runs in `impact_tools` (called by `.hooks/ci_jobs.py` for the impact step of a shard job and by `.hooks/ci_mise_cache.py` for the push seed) and weighs for a numbered part, so those two callers now pass the base to `.hooks/ci_setup.py` (`impact_tools`) and the Dart check counts the second run (`tests/test_shard_split_safe.py::test_the_dart_check_of_a_shard_follows_the_list_that_the_shard_runs`); `shard_times_command` runs by hand. No Stop, pre-push, session or guard path calls the split; `.hooks/zone_rerun.py` (`changed_test_files`) is called by the second run of every full check, so the fix there reaches the pre-push and Stop paths that run a tests gate; the coordinator times the hooks. A check stops its `listings` scope before the gates start, so the split would read the change list a second time; the fix keeps the list in the `references` scope for the split and the second run (`tests/test_shard_split_safe.py::test_the_split_and_the_second_run_read_the_change_list_once`). The second run then reads the list taken when the gate starts, not the list after the tests ran. A failed shard job pays the one read too.
- [ ] Logic: The split and the second run read the change list once. (Brief limits, hooks, one read) → `tests/test_shard_split_safe.py::test_the_split_and_the_second_run_read_the_change_list_once` counts the calls of `changed_files` over three `part_command` calls and one `changed_test_files` call; it fails on the code of the first fix and passes after the second fix, which changes `.hooks/shards.py` and `.hooks/zone_rerun.py`.
- [ ] Logic: The Dart check of a numbered shard follows the list that the shard runs. (Brief part 1, every reader of the split) → `tests/test_shard_split_safe.py::test_the_dart_check_of_a_shard_follows_the_list_that_the_shard_runs` makes the second shard the one that holds a changed Dart test file; it fails on the code of the second fix and passes after the third fix, which changes `.hooks/shards.py`, `.hooks/ci_setup.py`, `.hooks/ci_jobs.py` and `.hooks/ci_mise_cache.py`.
- [ ] Logic: The report counts the process starts and the file reads of `part_command` before and after the fix. (Brief limits, counts) → N/A — a script outside the repository counts the `subprocess` starts and the file opens of `part_command` on the base tree and on the head tree; the numbers go in the report.
- [ ] Logic: No change to a workflow file, to the number of shards or to the job time limit. (Brief limits, files) → N/A — inspect the diff for `.github/`, `hard-eng.gates.json` and `shards`.
- [ ] Logic: The brief names the forms of the second run (python-tests, dart-tests and lcov-tests in `.hooks/zone_rerun.py`); shards split pytest only. (Brief ends, the forms that a source names) → `tests/test_shard_split_safe.py::test_a_file_the_second_run_leaves_out_counts_once` covers python-tests; `tests/test_shards.py::test_shards_need_a_direct_pytest_command` keeps `require_pytest` refusing a gate that is not pytest, so dart-tests and lcov-tests never reach the split and their weights stay as they are.
- [ ] Logic: Where an issue names more than one form, list the forms and give each a test row or a row that says it is open. (Brief ends, forms an issue names) → N/A — #1494 names no form beyond the three kinds of the second run in the row above and the two readers of the weight (`part_command`, `shard_times_command`), which have the tests above; `shard_needs_dart` is the third reader of the split and has the test of the hook row.
- [ ] Logic: No new check, no new option, no new dependency. (Brief ends, no new check, option or dependency) → N/A — inspect the diff for `hard-eng.gates.json`, `.hooks/deliver.py`, `pyproject.toml` and `uv.lock`.
- [ ] Logic: No suppression, no skip marker, no ignore comment, no allowlist entry, no baseline. (Brief ends, no suppression) → N/A — inspect the diff.
- [ ] Logic: Never rewrite a whole file: small exact edits. (Brief ends, small edits) → N/A — inspect the diff of each changed file.
- [ ] Logic: Refs #1494 in every commit message; no closing word. (Brief, the issue stays open) → N/A — inspect `git log`.
- [ ] Logic: The smallest change at the owner of the fault. (Brief ends, smallest change) → N/A — inspect the diff for new modules, options, dependencies and unrelated edits.
- [ ] Logic: No check becomes weaker. Name the tests that prove the old stops still stop. (Brief ends, no weaker check) → `tests/test_shard_local.py::test_a_local_check_of_a_shard_gate_refuses_what_tracked_files_hold` and `tests/test_shards.py::test_shards_need_a_direct_pytest_command` keep the refusals of `require_no_path`, `require_default_settings` and `require_pytest`; `tests/test_shard_workflow.py::test_the_shards_that_ci_runs_split_evenly` (the real split of this repository) keeps the balance bound; no suppression, skip or allowlist is added.
- [ ] Logic: No hook becomes slower. Added work is allowed only when it is the fix itself and runs only in the fixed case. (Brief ends, hook work) → N/A — see the hook row above; the report names the paths.
- [ ] Logic: No project, client or person name and no local path in a test, the plan, a commit message or a fixture. (Brief ends, privacy) → N/A — inspect the patch and the history; a failing assertion prints one value, never a mapping of the environment.
- [ ] Logic: Remove dead old code only in the functions you touch, and only with proof that nothing calls it. (Brief ends, dead code) → N/A — the byte scaling in `scaled_weights` is replaced in place; `grep` shows no other caller.
- [ ] Logic: No code comment unless one terse line of "why" is needed. (Brief ends, comments) → N/A — inspect the diff.
- [ ] Logic: Keep the handover note current after each part. (Brief where, handover) → N/A — inspect `HANDOVER.md` in the batch folder.
- [ ] Logic: A second reader runs before the first code commit. (Brief flow 2, second reader) → N/A — one subagent of the `reasoning` role reads only `sources/` and a copy of this plan; its findings are on the `Reviewer:` line.
- [ ] Logic: Run the plan check, then commit the plan alone as the first commit. (Brief flow 3, plan check) → N/A — `check --plan-stage Ready` passes on this plan, and the first commit holds only this plan.
- [ ] Logic: The plan is the first commit, then each test commit that is red on the unchanged code, then each fix commit. (Brief flow 3 to 4, order) → N/A — the order check prints `order: None`. The Regression check fails a test that is added in or after the first commit that changes a fixed file of its row, and the three rows share `.hooks/shards.py`, so the three test commits come before the first fix commit; each test's red output is kept in the logs.
- [ ] Logic: One issue, one test commit, one fix commit. (Brief flow 4, one issue) → N/A — inspect `git log`: each of the three parts has one test commit and one fix commit.
- [ ] Logic: A failing assertion must not print a mapping built from the process environment: assert on the one value. (Brief flow 4, assertions) → N/A — inspect the new tests; no assertion compares a mapping of `os.environ`.
- [ ] Logic: The regression test is the prevention; no new rule text and no new check. (Brief flow 3, escaped bug) → N/A — he-learn asks for the failing case at the gate that should have caught it (the tests gate); the three Regression rows are that case.
- [ ] Logic: If the skill asks for more than a test, name what it asks in the report and do not build it. (Brief flow 3, what the skill asks) → N/A — the skill asks, after the failing case, for a skill or rule change when no gate can catch the bug; a test catches this one, so the report names that and nothing is built.
- [ ] Logic: Guard an empty list: never run `pytest` with no file argument. (Brief flow 5, empty list) → N/A — each focused run lists the files found by `command grep -rn` first and stops when the list is empty.
- [ ] Logic: Run only the focused tests after each fix; run static, quick and the rest shard once at the end. (Brief flow 5 to 6, checks) → N/A — the logs of each run are in the batch folder; results go in Verification when the branch is finished.
- [ ] Logic: Repair every finding in its own commit, also one that is not from your change; run each changed test file one time with `CI=true`. (Brief flow 6, findings and CI) → N/A — inspect `git log` and the `CI=true` log of each changed test file.
- [ ] Logic: Stop and report. Do not push. Do not open a pull request. Do not run `challenge`. Leave `Status: Ready`. (Brief flow 7) → N/A — inspect the branch and the plan state.
- [ ] Logic: At most 16 commits; no file passes 1,000 lines. (Brief commit count and file size) → N/A — count the commits and the lines of each changed file; the new tests go in a new file because `tests/test_shard_workflow.py` has 899 lines.
- [ ] Logic: The report lists the head and the commit count, each red test with one line of its failing output, fix commits, files, focused passes, hook reach, faults gone or open in words for the issue with "partly fixed", reader findings and changes, static and quick exit codes with log paths, the commit order line, drops and what was not checked. (Brief report) → N/A — inspect the final message.

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --plan-stage Draft` at 4975f45be exited 0 (the plan alone selects no package; both secret scans passed). The focused shard tests `tests/test_shards.py`, `tests/test_shard_workflow.py` and `tests/test_shard_local.py` passed 187 tests on the unchanged code. The replay of the 21 Dec runs on the unchanged split gave 605.7 s and 517.1 s projected (real 588 s and 513 s).
Execution: One builder reproduces each fault with a red test first, then fixes it. The coordinator runs the independent review through `challenge`.

## Risks + recovery

The brief says that no second run happens on a push to the base branch. The workflow sets `BASE_SHA` to `github.event.before` on a push, and `after_run` has no check of the event, so a test file that a push changes is run a second time; the split follows the second run, not the branch name (read from `.hooks/ci_jobs.py` and `.hooks/gate_runner.py`; the two runs of the replay were pull requests, so no run of a push was read). The report names this conflict for the coordinator to rule on.
A weight that is too high for many files can leave a shard light; the weights file stays the owner of real times, so the next refresh restores balance. The split ignores byte size, so a project with a times file of few entries gets a coarse percentile; a project with no times file keeps the byte weights. Recovery: revert the fix commit of the part.

## ux_reference

N/A — no visual surface changes.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — local command with no interactive journey.
Real service: N/A — no outside service is called.
AI calls: N/A — no change to model calls.
Retro: Escaped bug #1494 belongs at the tests gate: a test of the split over a made-up set of files with a new file, a changed file and one grown file fails on the revision with the bug, and the regression tests added here are the prevention. No new rule text and no new check.
Delivery target: Merge
Delivery: Pending — required remote proof.
