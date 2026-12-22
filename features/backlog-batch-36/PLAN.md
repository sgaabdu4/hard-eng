# Write the test shard times from three runs

Status: Complete

## Outcome + scope

Write only `hard-eng.shard-times.json` from three CI runs, taking for each file the mean of the runs that have a time for it, so that the noise of one hosted runner does not decide the split. Non-goals: any change to `.hooks/shards.py`, a change of the count of jobs, a longer job limit and a warning line when `shard-times` gets one run.
Journeys: N/A — only CI test assignments change.

## Sources + coverage

Sources: Issue #1494 and its comments, read in full; an investigation of job 2 of run 50899566637, second-hand, read in full; builder brief for batch 36, read in full; two coordinator rulings of 21 Dec 2026, on the acceptance rule and on the second reader and lock rule, read in full; the coordinator note after review round 1, read in full.
Reviewer: A second reader, before review round 1, read only this plan and the four sources of that time. It found 17 points: missing rows for the loads after the change, the process rules, the content of the PR text and the judging rule; 1714.2 s in the table against 1788.3 s for the real job 2; a claim of a mean of three runs for each file that is not true for one file; the commit count; no symptom; second-hand numbers not repeated; words that claimed more than a replay shows. Repaired. Kept: the `Later` status of the non-goal rows, in which it found no fault, and commit `492103811`, which holds the same data file as the commit that the investigation names.
Deliverables: None

- #1494, weights that let one job pass far above the others: In scope — The data file holds, for each file, the mean of the runs that have a time for it
- Investigation, a fix with no code change from weights of more than one run: In scope — The data file holds, for each file, the mean of the runs that have a time for it
- Coordinator ruling, the data file from all three runs: In scope — The data file holds, for each file, the mean of the runs that have a time for it
- Coordinator ruling, which runs may judge a weight set: In scope — A run judges a weight set only when it did not help to make that set
- Brief, step 4, the measures again after the change: In scope — The 12 job loads before and after the change are in this plan and in logs
- Brief, steps 1 and 2, the stop rules: In scope — No stop rule of steps 1 and 2 applied
- Brief and both rulings, limits on the branch: In scope — The branch holds at most 5 commits, with no push, pull request or `challenge` run by the builder
- Coordinator note after review round 1, the rebase: In scope — The builder rebases once, on the coordinator's order, and keeps a branch at the old head
- Coordinator note after review round 1, the numbers: In scope — Each number in the plan and the PR text has a line in a log or a source file
- Brief, public text: In scope — The plan, commit messages and PR text name no project, client or person and no local path
- Brief, step 8, and the second ruling, the lock rule: In scope — The static, quick and rest checks take the shared lock, and a run of up to five test files takes none
- Second ruling, one second reader: In scope — One read-only second reader reads only this plan and the four sources
- Brief, step 9, what the PR text holds: In scope — The PR text has a summary first with `Refs #1494`, two diagrams, the replay numbers, folded limits, `Undo:` and `Not checked:`
- Brief, step 1, the check of how `shard-times` joins run folders: In scope — `shard-times` takes more than one run folder and joins them by the mean
- Brief, steps 2 and 3, the run reports and the measures before the change: In scope — Each run folder holds all 12 jobs, and the measures before the change are in a log
- Brief, step 4, and the ruling, the acceptance rule: In scope — On runs A and B the heaviest job list with the "other 2" weights is lower than with the committed weights
- Coordinator ruling, the heaviest list against the mean list: In scope — The plan gives the heaviest list divided by the mean list for each run and weight set
- Coordinator ruling, row C: In scope — Row C is a stated limit, because the committed weights are that run's own times
- Coordinator ruling, the run B limit: In scope — The limit that run B used more worker time than A or C, cause not checked, is in the plan and the PR text
- Brief, step 7, proof of the acceptance rows: In scope — each test file that reads the weights passes with its own `--basetemp`
- Brief, step 7, no padding: In scope — Add no test only to fill a row, and weaken no check
- Brief, step 6, commit order: In scope — The data commit changes only the data file, every other commit changes only the plan, and each commit message has `Refs #1494`
- Brief, steps 8 and 9, gates and PR text: In scope — The static, quick and rest checks exit 0, the commit-order check prints `order: None` and the PR text prints PASS
- #1494, the prevention check, the double count of a changed test file, the names of files with no time, a weight by kind of file, the report of a job over its budget and the refresh from PR reports: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- Brief and investigation, a split that keeps browser files and other files apart, or any other change to `.hooks/shards.py`: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- Brief, step 5, a change of the count of jobs, non-goal: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- Brief, step 5, a longer job limit, non-goal: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- Brief, step 5, a warning line when `shard-times` gets one run, non-goal: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)

## Repository context

Owners: `.hooks/shards.py` `shard_times_command` (line 195) reads each run folder (line 215) and takes the mean time of each file (lines 217 to 222). `scaled_weights` (line 163) sizes a file with no time. `split` (line 126) gives the largest file first to the lightest job.
Same cause: N/A — this change is a data refresh from measured CI runs and changes no code.
History: Commit `a99ef75db` took every weight from the mean of two runs. The two later refreshes, `277acfe70` and `492103811`, each used one run.
Single source: `git ls-files '*shard-times.json'` finds only the root file.

Runs: A is 50899566637, B is 50902142795 and C is 50888378763.

Symptom: in run A, the first run with the committed weights, test job 2 took 542 s of the 600 s limit. The other 11 test jobs took 291 to 427 s (`jobs-A.log`).

Cause: the committed weights are the times of one run. All 597 equal the times of run C (`origin.log`). Such weights carry the speed of the runner that each file met: `tests/test_update_pr.py` took 485.1 s in run C and 750.3 s in run A. Job 2 also ran slow in run A: 47 of its 50 files were slower than their weight, with a median of 1.478 times (`repeat.log`; the investigation gives 1.411). So run A's times carry that noise too. The investigation also says that job 2 held more CPU-heavy files. That is not repeated here, and this change does not act on it.

A run judges a weight set only when it did not help to make that set (coordinator ruling of 21 Dec 2026). The table gives the worker seconds of the heaviest job list, and in brackets that number divided by the mean list of the run. "Other 2" means weights from the mean of the two runs that are not in the row. The "Mean of 3" column is not proof, because A, B and C helped to make those weights.

| Run | Committed weights | Other 2 weights | Change | Mean of 3 (written) |
| --- | --- | --- | --- | --- |
| A | 1714.2 (1.38) | 1419.8 (1.14) | -17.2% | 1343.6 (1.08) |
| B | 1676.6 (1.24) | 1496.5 (1.11) | -10.7% | 1464.9 (1.08) |
| C | 1249.6 (1.00) | 1431.9 (1.15) | +14.6% | 1422.1 (1.14) |

The mean list is the total worker time of the run divided by 12 jobs. With the committed weights the heaviest list of runs A and B is job 2. The replay splits the 598 test files of `aa1445486`. Run A split 597, so its real job 2 held other files. It took 1788.3 s of worker time (`repeat.log`), which is 1.4389 times the mean list of 1242.814 s (`job2-ratio.log`).

The replay numbers here hold for the test files of `aa1445486`. The branch was then rebased, and three test files had changed on `develop`. The one file with no committed weight is weighed by its size against the other files, so its weight went from 27947 ms to 27869 ms (`cause.log`) and the committed split moved. On the rebased files the same replay gives the committed weights 1687.9 s on A and 1667.7 s on B. It gives the "other 2" weights 1419.8 s and 1498.5 s, which is -15.9% and -10.1% (`replay-rebased.log`). The written split did not move (`after.log` and `after-rebased.log` are the same).

The 12 job loads in worker seconds, before (`before.log`) and after (`after.log`). Each list carries 1249.6 s of committed weight before and 1280.5 s of written weight after.

| Job | Before A | Before B | Before C | After A | After B | After C |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | 1148.4 | 1317.7 | 1249.6 | 1343.6 | 1383.2 | 1114.9 |
| 2 | 1714.2 | 1676.6 | 1221.6 | 1235.0 | 1348.0 | 1258.6 |
| 3 | 1148.7 | 1243.9 | 1249.6 | 1287.2 | 1275.0 | 1277.4 |
| 4 | 1340.3 | 1198.6 | 1249.6 | 1198.5 | 1464.9 | 1178.2 |
| 5 | 1100.3 | 1393.5 | 1249.6 | 1318.5 | 1352.5 | 1170.6 |
| 6 | 1169.3 | 1646.0 | 1249.6 | 1195.8 | 1436.7 | 1209.1 |
| 7 | 1298.9 | 1164.1 | 1249.6 | 1292.4 | 1265.4 | 1283.7 |
| 8 | 1280.2 | 1305.6 | 1249.6 | 1140.1 | 1279.4 | 1422.1 |
| 9 | 1260.6 | 1453.0 | 1249.6 | 1207.3 | 1345.3 | 1289.0 |
| 10 | 1391.9 | 1402.7 | 1249.6 | 1165.5 | 1423.5 | 1252.6 |
| 11 | 958.5 | 935.4 | 1249.6 | 1256.7 | 1329.6 | 1255.3 |
| 12 | 1102.3 | 1479.6 | 1249.6 | 1273.2 | 1313.1 | 1255.3 |

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the brief authorizes local checks, a plan commit, a data commit and plan-only commits, at most 5 in all. The first coordinator ruling of 21 Dec 2026 replaces the acceptance rule of step 4; the second allows one second reader. The coordinator note after review round 1 orders a repair of the text and one rebase. The coordinator owns review and delivery.

## Acceptance + steps

- [x] Logic: `shard-times` takes more than one run folder and joins them by the mean (brief, step 1) → `tests/test_shard_workflow.py::test_shard_times_writes_the_mean_of_the_runs_and_scales_a_file_no_run_has`
- [x] Logic: No stop rule of steps 1 and 2 applied (brief, steps 1 and 2) → N/A — `shard-times` takes more than one folder, and each of the three run folders holds 12 jobs (`before.log`).
- [x] Logic: Each run folder holds all 12 jobs, and the measures before the change are in a log (brief, steps 2 and 3) → N/A — the reports belong to hosted runs, and the repository does not hold them (`before.log`).
- [x] Logic: The 12 job loads before and after the change are in this plan and in logs (brief, step 4) → N/A — see the table in Repository context, `before.log` and `after.log`.
- [x] Logic: The data file holds, for each file, the mean of the runs that have a time for it (brief and ruling) → N/A — a data refresh has no honest failing test. `shard-times` printed `Wrote 598 weights to hard-eng.shard-times.json: 598 from times, 0 scaled by size, 0 removed.` (`shard-times.log`).
- [x] Logic: A run judges a weight set only when it did not help to make that set (coordinator ruling) → N/A — see the replay table.
- [x] Logic: On runs A and B the heaviest job list with the "other 2" weights is lower than with the committed weights (coordinator ruling of 21 Dec 2026) → N/A — the proof is the replay table, from hosted reports (`replay.log`).
- [x] Logic: The plan gives the heaviest list divided by the mean list for each run and weight set (coordinator ruling) → N/A — see the replay table (`ratios.log`).
- [x] Logic: Row C is a stated limit, because the committed weights are that run's own times (coordinator ruling) → N/A — see Risks + recovery.
- [x] Logic: The limit that run B used more worker time than A or C, cause not checked, is in the plan and the PR text (coordinator ruling) → N/A — see Risks + recovery and read the PR text.
- [x] Logic: The splitter reads the weights, and each test file that reads the weights passes with its own `--basetemp` (brief, step 7). A search of `tests/` for the file name, `shard_weights` and `SHARD_TIMES` finds two test files → `tests/test_shard_workflow.py::test_the_shards_that_ci_runs_split_evenly`, `tests/test_shard_workflow.py::test_discover_test_files_matches_pytest_collection_and_limits_dart_to_dart_shards`, `tests/test_shard_workflow.py::test_shard_weights_balance_by_committed_times_and_scale_unknown_files` and `tests/test_shard_local.py::test_stdlib_discovery_matches_pytest_collection_and_falls_back_when_ambiguous`. On `3e8eed19f` the two files passed 66 and 18 tests (`final-test_shard_workflow.log`, `final-test_shard_local.log`).
- [x] Logic: Add no test only to fill a row, and weaken no check (brief, step 7) → N/A — inspect the branch diff: it holds the plan and the data file only.
- [x] Logic: The data commit changes only the data file, every other commit changes only the plan, and each commit message has `Refs #1494` (brief, step 6) → N/A — inspect each commit.
- [x] Logic: The static, quick and rest checks exit 0, the commit-order check prints `order: None` and the PR text prints PASS (brief, steps 8 and 9) → N/A — each command ran on `3e8eed19f` with exit 0 (`counts.log`, `final-order.log`, `final-pr-text.log`).
- [x] Logic: The branch holds at most 5 commits, with no push, pull request or `challenge` run by the builder (brief and both rulings) → N/A — count the commits over `origin/develop`.
- [x] Logic: The builder rebases once, on the coordinator's order, and keeps a branch at the old head (coordinator note after review round 1) → N/A — see `rebase.log` and the list of branches.
- [x] Logic: Each number in the plan and the PR text has a line in a log or a source file (coordinator note after review round 1) → N/A — see `numbers.md` in the batch records.
- [x] Logic: The plan, commit messages and PR text name no project, client or person and no local path (brief, rules) → N/A — read each one; the repository is public.
- [x] Logic: The static, quick and rest checks take the shared lock, and a run of up to five test files takes none (brief, step 8, and second ruling) → N/A — read the commands of the run.
- [x] Logic: One read-only second reader reads only this plan and the four sources (second ruling) → N/A — see the `Reviewer:` line.
- [x] Logic: The PR text has a summary first with `Refs #1494`, two diagrams, the replay numbers, folded limits, `Undo:` and `Not checked:` (brief, step 9) → N/A — read the PR text; the `pr-text` check does not prove each part.

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --quick --plan-stage Draft` passed on `aa1445486` with only this plan untracked (`baseline.log`). No package reads a plan, so it ran the secret scan only. On the same starting code, `tests/test_shard_workflow.py` passed 66 tests (`base-test_shard_workflow.log`) and `tests/test_shard_local.py` passed 18 (`base-test_shard_local.log`).
Execution: One builder commits this plan, then commits the file that `shard-times` wrote, then runs the tests and gates. The coordinator runs the review through `challenge`.

## Risks + recovery

- Row C cannot judge the change. The committed weights are run C's own times, so they fit that run almost perfectly. The written weights failed the brief's first rule there: the heaviest job list with them is 1422.1 s against 1249.6 s, which is 13.8% more, and the limit was 5%.
- The "other 2" weights are not the written file. No run outside A, B and C has judged the written file.
- The replay is a calculation from measured file times. It assumes that a file takes the same time in any job.
- Run B used more worker time than A or C: 8.7% more than A and 8.3% more than C on the same files (`repeat.log`). The total worker seconds are 16216.8 for B, 14913.8 for A and 14966.9 for C (`ratios.log`). The one file that only run B measured took 1.0 s, so it does not make the gap. The cause is not checked.
- The seconds are worker seconds from test reports, not job times. Job times with the new weights are not checked.
- `tests/test_production_conditions.py` has a time in run B only.
- Issue #1494 says that the weights do not count the second run of changed test files. This branch changes no test.

Recovery: revert the data commit to restore the old split.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On `3e8eed19f`, the head before the last plan commit: `tests/test_shard_workflow.py` passed 66 tests and `tests/test_shard_local.py` passed 18; `check --static` passed 5 gates, `check --quick` 7 and `check --shard rest` 22, each with exit 0 (`counts.log`); the commit order check printed `order: None` (`final-order.log`); `pr-text` printed PASS. A replay of measured file times supports the split (Repository context).
Review: two rounds by another model family. Round 1 on `2639ad265` had 3 `must fix` lines for two numbers with no log, and 2 `worth fixing` lines on wording (`review-2639.txt`). All were on text of this branch; none was on the data file, and the record gives no other origin. Round 2 on `3e8eed19f` is clean, with no open finding (`review-3e8e.txt`).
Hook work: N/A — no hook code changes; the branch changes only the data file and this plan.
E2E: N/A — no user journey changes.
Real service: N/A — the split reads a local data file and calls no outside service.
AI calls: N/A — no model calls.
Retro: The rule of step 4 judged the committed weights on the run that made them, so the build stopped → None — the rule was in a one-time brief, not in this repository; the coordinator ruling replaced it. The Ready check refused the plan because no second reader had run and the brief forbade one → `tests/test_plan_coverage.py::test_a_ready_plan_fails_on_a_gap_in_its_coverage_part` (HE-SOURCE-COVERAGE). The same run refused one coverage row whose words differed in one capital letter → the same test. The second reader found 17 points in the draft → `.hooks/plan_coverage.py` requires that reader (HE-SOURCE-COVERAGE). Review round 1 found numbers that their cited logs did not hold and two claims that were too wide → `.agents/skills/code-review/references/review.md`, whose Claims line makes the review test each claim against observed results. The repair then found that the cited download logs were empty → the same review line.

Delivery target: Merge
Delivery: Pending — required remote proof.
