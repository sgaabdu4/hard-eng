# Refresh the test shard times

Status: Complete

## Outcome + scope

Refresh only `hard-eng.shard-times.json` from green run 50888378763 alone. Keep all 12 jobs clear of the 600 s limit. Non-goals: the prevention check, any change to `.hooks/shards.py`, any workflow change and a longer job limit.
Journeys: N/A — only CI test assignments change.

## Sources + coverage

Sources: Issue #1494 and its comments, read in full; builder brief for batch 33 with the three coordinator notes that name the new base `4975f45be`, run 50888378763 and the ruling on the Same cause line, read in full.
Reviewer: A second reader read only both sources and the draft plan. It found 12 points: 4 missing items, 4 rows with a wrong status and 4 claims with no source support. Repaired: rows for the report duty, both stop rules, the proof rules and the open 475 s question; each outcome cites its own brief item; the non-goals use the standing-words form; each own number names its log file; the rerun and worker claims cite the code or log line; the link of commit 277acfe70 to 475 s is dropped because `git log` shows no such link.
Deliverables: None

- #1494, missing and stale weights: In scope — All 597 files get measured weights
- Brief, item 8, heaviest shard: In scope — The heaviest shard carries at most 1.1 times the mean
- Brief, item 8, slowest job: In scope — The slowest job projects to at most 480 s
- Brief, item 4, job time that the split does not see: In scope — The report names the job seconds that the split does not see and changes no code
- Brief, item 1, stop rule: In scope — Stop and report when the run artifacts are gone or a shard is missing
- Brief, item 8, stop rule: In scope — When the split cannot reach the numbers, report them and the file that prevents it, and change no code
- Brief, item 7, proof of the acceptance rows: In scope — Each test that reads the weights runs with its own `--basetemp`
- Brief, item 7, no padding and the Regression stop rule: In scope — Add no test only to fill a row, and stop and report the exact message when the plan check demands a failing test
- Brief, items 5 and 6, commits: In scope — The data commit changes only the timing file, every other commit changes only the plan, and each commit message has `Refs #1494`
- Brief, items 9 and 10, gates and PR text: In scope — The static, quick and rest checks exit 0, the commit-order check prints `order: None` and the PR text prints PASS
- #1494, prevention check, non-goal of this batch and the next batch: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1494, why one group takes 475 s when its test load equals the other groups, open and not checked here: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1494, counting a changed test file twice and naming a file with no recorded time, both edits to `.hooks/shards.py` and non-goals by brief item 5: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1494, a weight from the kind of test file and a report of a shard over the time budget, workflow changes and non-goals by brief item 5: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- Coordinator ruling, 21 Dec 2026: a data refresh fixes no code fault; the prevention check stays open in #1494: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- Brief, item 5, longer job limit, non-goal: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)

## Repository context

Owners: `.hooks/shards.py` `shard_weights` scales a file with no committed weight by its size. `before2.log` lists 30 files with no weight and 49 files whose measured time is over twice or under half their weight. One file with no weight is `tests/test_independent_failures.py`, which pull request 1674 added. On shard 2, `tests/test_ui_frames_browser.py` took 357.482 worker seconds against 171.852 recorded (`before2.log`). After a passing tests gate, `.hooks/gate_runner.py` line 347 calls `rerun_behind_utc` in `.hooks/zone_rerun.py`, which runs the changed test files again and prints `ZONE-RERUN ... elapsed` (line 429). That second run writes its report into a temporary folder (`.hooks/zone_rerun.py` lines 396 and 397), and `after_run` keeps the shard reports first (`.hooks/gate_runner.py` line 341) and starts the rerun after (line 347). So the weights read the first run only: for all 12 shards the kept `junit.xml` holds as many test cases as the job log's `N items` (`junit-items.log`), and the 8 changed test files of the run add no second time to any weight. The rerun seconds come from the job logs and are taken out of each job's overhead (`before2.log`). Each of the 12 job logs in `ci-times2.json` holds the line `4 workers [N items]`.
Same cause: N/A — this change is a data refresh from one measured CI run and changes no code. The cause that repeats (no check that the weights are fresh when test files are added or grow) stays open in #1494 and is the next batch.
History: Earlier refresh `277acfe70` set times for 567 files. The issue ties the job times of 272 s to 475 s to #1559, and `git log` shows no link of that commit to #1559, so this plan states no effect for it. New and changed tests upset the split again.
Single source: `git ls-files '*shard-times.json'` found only the root file. The split and tool selection both use `shard_weights`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the brief authorizes local checks, one plan commit and one data commit; the coordinator's notes add plan-only commits. The coordinator owns review and delivery.

## Acceptance + steps

- [x] Logic: The splitter reads the weights and balances the totals it assigns (brief, item 7) → `tests/test_shard_workflow.py::test_the_shards_that_ci_runs_split_evenly` and `tests/test_shard_workflow.py::test_discover_test_files_matches_pytest_collection_and_limits_dart_to_dart_shards`. Each test that reads the weights runs with its own `--basetemp`.
- [x] Logic: Add no test only to fill a row, and stop and report the exact message when the plan check demands a failing test (brief, item 7) → N/A — a data refresh has no honest failing test, so the two tests above and the measure rows below are the proof.
- [x] Logic: Stop and report when the run artifacts are gone or a shard is missing (brief, item 1) → N/A — all 12 shard folders are in the downloaded run folder (`download2.log` exit 0; `before2.log` replays all 12), so no stop was needed.
- [x] Logic: All 597 files get measured weights from run 50888378763 (#1494 and brief, items 2 and 3). The heaviest shard carries at most 1.1 times the mean (brief, item 8) → N/A — replay the external reports with `discover_test_files`, `measured_seconds`, `shard_weights` and `split`. Compare all 12 loads, missing weights and outliers in `before2.log` and `after2.log`.
- [x] Logic: The slowest job projects to at most 480 s (brief, item 8). When the split cannot reach the numbers, report them and the file that prevents it, and change no code → N/A — compare each hosted job time in `jobs2.json` with its load divided by four, take the largest remainder after the logged reruns and add it to the new peak divided by four (`after2.log`).
- [x] Logic: The report names the job seconds that the split does not see and changes no code (brief, item 4) → N/A — take the job seconds in `jobs2.json` minus the original worker seconds divided by four, and the `ZONE-RERUN` seconds in `ci-times2.json` (`before2.log`).
- [x] Logic: The data commit changes only the timing file, every other commit changes only the plan, and each commit message has `Refs #1494` (brief, items 5 and 6) → N/A — inspect each commit and run the commit-order check.
- [x] Logic: The static, quick and rest checks exit 0, the commit-order check prints `order: None` and the PR text prints PASS (brief, items 9 and 10) → N/A — run each command with its log in the batch folder and read the exit code.

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --quick --plan-stage Draft` exited 0 on clean `5506f8924` (`baseline.log`). Base `4975f45be` has the same tree as the tested head `12ee3ad55` of run 50888378763, which passed. All 12 file lists matched CI (`before2.log`). Worker seconds ranged from 920.034 on shard 9 to 1,597.250 on shard 8. The mean was 1,247.245 and the heaviest shard was 1.280622 times the mean. Jobs took 972.264 s beyond ideal four-worker time, including 29.079 s for reruns on shards 1, 2, 3, 6, 7 and 11 (`before2.log`).
Execution: One builder commits this plan, runs `shard-times`, replays the split and runs each test that uses the weights. Commit the data alone, then run the gates. The coordinator runs the review.

## Risks + recovery

One run cannot predict runner variation. The 480 s projection leaves out the rerun of changed test files. A branch that changes tests pays that rerun in its own shard: the largest rerun on this run was 15.098 s on shard 2, which gives 311.813 + 117.824 + 15.098 = 444.735 s (`after2.log`). The run before it held a browser test file in the rerun that took 130.634 s on shard 10 (`before-own.log`), which gives 311.813 + 117.824 + 130.634 = 560.271 s. Both stay under the 600 s limit and only the first stays under 480 s. This branch changes no tests, so it triggers no reruns. Revert the data commit to restore the old split.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: The coordinator's runs on the data commit: `shard-times` on the 12 reports of run 50888378763 writes the committed file again with no difference; the two test files that read the weights, 84 passed; static 5, quick 7 and the rest shard 22 gates passed; the commit order check printed `order: None`. Review by another model family: one round with two findings on plan words, then a closed check by the same reviewer; the record is clean. The reviewer's own measure gave the same shard loads and 597 collected files with no missing weight. The replay with the generated file gives 1,247.238 to 1,247.252 worker seconds per shard, at most 1.000005 times the mean, and no file without a weight (`after2.log`). Shard 6 has the largest load. Its load divided by four plus the largest overhead of 117.824 s gives 429.637 s (`after2.log`). The split does not see 972.264 job seconds on this run, of which 29.079 s are reruns of changed test files (`before2.log`). The local checks run after the data commit.
E2E: N/A — no user journey changes.
Real service: N/A — the split reads local files.
AI calls: N/A — no model calls.
Retro: None — no escaped bug in code: the change is a data refresh. The same fault came three times in four days, so the refresh alone is not the prevention; the cause stays open in #1494 and the next batch changes the split for new and changed test files. The plan held two false statements that the review found, on the commits of the branch and on one code line → state each commit and each code line from the repository, not from memory.

Delivery target: Merge
Delivery: Pending — required remote proof.
