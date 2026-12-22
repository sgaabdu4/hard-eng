# Backlog batch 59: the stored test times are true again (#1711, the balance part)

Status: Complete

## Outcome + scope

The stored test times come from the mean of seven recent CI runs, so that the split no longer puts two test files with stored times that are too low into shard 16. Non-goals: a change of `split`, of the weight rule for a file with no time, of the shard count, of the join job or of a job limit, and a rule that `shard-times` needs a number of runs.
Journeys: N/A — no person uses a screen or a message here; CI jobs run tests.

## Sources + coverage

Sources: issue #1711 with its two notes of 22 Dec 2026 (`issue-1711.md`), read in full; the coordinator's cause note of 22 Dec 2026 (`note-1711-cause.md`), read in full; the investigation report (`investigation-report.md`), read in full; the coordinator's builder brief of 22 Dec 2026 (`builder-brief.md`), read in full
Reviewer: a second reader read only the sources and this plan. It found no pass limit for the balance, no row for eight points of the brief and the note, two rows whose promise was narrower than their quote, one row with the wrong status, two test limits that no source states and the word "slowest" with no support. Each is repaired below.
Deliverables: None

- #1711 suggestion 1, "Balance the shards by the measured times of the last runs, so that the slowest is within 15% of the mean.": In scope — the count of the seven runs where the slowest shard is within 15% of the mean is stated; the real runs decide
- #1711 suggestion 2, "Check what the join job reads. If it needs neither the full history nor the submodules, give it a shallow checkout.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026, brief: "this is a data change with its proof."
- #1711 suggestion 3, "Prove with one run before and one after that the verdict and the test count are equal.": In scope — the verdict and the test count of the first runs after the landing are equal to those of a run before it
- #1711 first note, point 1, the job limit and the command limit: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026, brief: "this is a data change with its proof."
- #1711 first note, point 2, "more shards or newer stored times are needed": In scope — `hard-eng.shard-times.json` holds the mean time of each test file over the seven runs
- #1711 second note, wanted 1 and 2, a measured time or a named file before the push for a new test file: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026, brief: "this is a data change with its proof." and R2: "Not in this batch: any change of `split`, of the weight rule for a file with no time, of the shard count, or a rule that the command needs a number of runs."
- #1711 second note, wanted 3, more shards (batch 56 landed the count; no change here): In scope — the committed workflow is the generated one with 16 shards
- Brief, title, "no shard is 40% slower than the mean": In scope — The slowest shard stays under 1.40 of the mean with the new times in each of the seven runs
- Brief, change 1, "Write `hard-eng.shard-times.json` again with the project's own command, from the mean of the recent runs with 16 shards", with no edit by hand: In scope — `hard-eng.shard-times.json` holds the mean time of each test file over the seven runs
- Brief, change 2, "Use all seven unless a folder is damaged; say which you used.": In scope — Verification names the runs used
- Brief, change 3, "No code change is expected. If the command cannot do step 1 as written, stop and report": In scope — No file under `.hooks/` or `tests/` changes
- Brief, proof owed 1, the planned load and the measured seconds of each shard, old and new, each run judged with the other six: In scope — The planned load and the measured seconds of each of the 16 shards, old and new, are in the proof output
- Brief, proof owed 2, the counts as the command prints them: In scope — Verification holds the counts that the command prints
- Brief, proof owed 3, "State plainly what the proof cannot show: the real job times after the landing.": In scope — the job times of the first runs after the landing
- Brief, rows, "every other file that a grep of `tests/` for `shard-times`, `shard_times` and `SHARD_TIMES_FILE` finds": In scope — every test file that the search of `tests/` finds passes with `CI=true`
- Brief, rows, "If a test fixes a number of the old file, say so before you change it.": In scope — Risks states whether a test fixes a number of the old file
- Brief, rows, "the workflow equals the generated text; the shard count stays 16": In scope — the committed workflow is the generated one with 16 shards
- Brief, R1, "The times come from the mean of at least three runs.": In scope — `hard-eng.shard-times.json` holds the mean time of each test file over the seven runs
- Brief, R1, "Say in the plan that a one-run refresh caused this fault.": In scope — Risks states that a one-run refresh caused this fault
- Brief, R2, "A project with few runs must still be able to write its first times.": In scope — No file under `.hooks/` or `tests/` changes
- Brief, R3, "the time of one file differs up to two times between jobs": In scope — Risks states that a mean is an estimate
- Brief, order, "write the times file again if `develop` added or removed a test file": In scope — The times file has a time for each test file of the present `develop`
- Brief, limits, at most 4 commits, no project, client or person name and no machine path in a tracked file: In scope — The branch has at most 4 commits and no machine path
- Brief, end checks: In scope — Static, quick and the rest shard pass
- Report, the cause, two files that rank 16th and 17th by stored weight: In scope — the two files are in two different shards
- Report and brief, `tests/test_printed_steps.py` "is also too low": In scope — The old and the new time of the three files are in Verification
- Report, "Reports live 1 day, so use recent runs.": In scope — Verification names the runs used
- Cause note, "a slowest shard near 1.15 of the mean (now 1.25 to 1.73)": In scope — the slowest shard divided by the mean is lower with the new times in each of the seven runs
- Cause note, "Not checked: why the time of one file differs up to two times between jobs.": In scope — Risks states that a mean is an estimate, and that the cause of the difference is not known

## Repository context

Owners: `hard-eng.shard-times.json` (the stored times; the only file that changes, with this plan); `.hooks/shards.py` (`shard_times_command` writes it, `shard_weights` and `split` read it; no change)
Same cause: N/A — no code fault is repaired; the change writes measured data again. The history of this file: one-run refreshes `277acfe70`, `492103811` and `baa5f22ff`; means of three runs `2ed34c4fe` and `3cec1778d`. The mean gave `tests/test_scaffold_replay.py` 424 s; the one-run refresh after it gave 268 s and hurt.
Single source: the stored times have one owner, `hard-eng.shard-times.json`, and one writer, `shard_times_command`. Paths searched for other copies: `tests`, `.hooks`, `.agents`, `docs`, `.github` and the files at the root; none found.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief of 22 Dec 2026 authorizes local commits and checks on this branch; the coordinator owns review, push and delivery.
Decision: a data change has no red test. The result of the proof script stands in its place: the old times fail the measure and the new times improve it, on runs that did not give the weights.

## Acceptance + steps

- [x] `hard-eng.shard-times.json` holds the mean time of each test file over the seven runs, written by `shard-times` with no edit by hand → N/A — data; a second calculation outside the repository gives the same file
- [x] For each run, judged with weights of the other six, the slowest shard divided by the mean is lower with the new times in each of the seven runs → N/A — measured data of CI runs that the repository does not keep; the table is in Verification
- [x] The slowest shard stays under 1.40 of the mean with the new times in each of the seven runs → N/A — the same table
- [x] The planned load and the measured seconds of each of the 16 shards, old and new, are in the proof output → N/A — the proof script and its output stay outside the repository; the ratios are in Verification
- [x] Stated: the count of the seven runs where the slowest shard is within 15% of the mean is stated; the real runs decide → N/A — the same table
- [x] The old and the new time of the three files are in Verification → N/A — a stated fact
- [x] With the new times, the two files are in two different shards → N/A — a result of the data; Verification names the shards
- [x] Verification names the runs used → N/A — a stated fact
- [x] Verification holds the counts that the command prints → N/A — a stated fact
- [x] Logic: the largest predicted load stays under 1.1 of the mean and the smallest over 0.9 (limits of the test that exists) → `tests/test_shard_workflow.py::test_the_shards_that_ci_runs_split_evenly` (exists, no change)
- [x] Logic: each test file is in exactly one shard (rule of the test that exists) → `tests/test_shard_split_safe.py::test_every_test_file_of_this_repository_is_in_one_shard` (exists, no change)
- [x] Logic: the committed workflow is the generated one with 16 shards → `tests/test_shard_workflow.py::test_own_workflow_is_the_generated_shard_form` and `tests/test_shard_counts.py::test_the_job_list_the_gates_file_and_the_join_agree` (both exist, no change)
- [x] No file under `.hooks/` or `tests/` changes → N/A — the diff to the base shows it
- [x] Risks states that a one-run refresh caused this fault → N/A — a stated cause
- [x] Risks states that a mean is an estimate, and that the cause of the difference is not known → N/A — a stated limit
- [x] Risks states whether a test fixes a number of the old file → N/A — a stated fact
- [x] The times file has a time for each test file of the present `develop` → N/A — the command names each file with no time
- [x] The branch has at most 4 commits and no machine path → N/A — the log and the diff show it
- [x] Static, quick and the rest shard pass, and every test file that the search of `tests/` finds passes with `CI=true` → N/A — the commands are the proof; the result is in Verification
- [x] Stated, not yet measured: the job times of the first runs after the landing, and the verdict and the test count of the first runs after the landing are equal to those of a run before it → N/A — only a CI run can prove it; the Delivery line holds it and the coordinator reads it

## Baseline + execution

Result: Passed
Evidence: On the branch point `02c04eb4a`, with `CI=true`: `tests/test_shard_split_safe.py` 34 passed, `tests/test_shard_counts.py` 11 passed and `tests/test_shard_workflow.py` 85 passed, each with exit 0.
Execution: One builder. Order: this plan, the times file, the record of the results. The coordinator runs the review.

## Risks + recovery

- Cause: a one-run refresh caused this fault. Commit `baa5f22ff` wrote the times from one run of 12 shards and replaced a mean of three runs. A later refresh from one run can bring the fault back; this batch adds no rule against it.
- Limit: a mean is an estimate. The time of one file of 30 s or more differs up to about three times between jobs (`tests/test_project_compare.py`: 60 to 172 s in the seven runs, with the same 20 test cases; `tests/test_scaffold_replay.py`: 326 to 584 s in the seven runs and 268 s in the older run of 12 shards), so the slowest shard of a real run stays above the mean. The cause of the difference is not known.
- Limit: five new test files have a time from fewer than three runs: `tests/test_design_change.py`, `tests/test_design_plan_reads.py` and `tests/test_design_yes.py` from two, `tests/test_look_old_drift.py` and `tests/test_look_saved_drift.py` from one. The largest is 53 s, so an error there is small. The next refresh gives them more runs.
- Limit: the test case names of 10 files differ between the seven runs, and the command takes the mean of all runs that it gets. Against the runs with the newest cases, the stored time is 32 s low for `tests/test_update_base.py`, 12 s low for `tests/test_update_proof.py`, 8 s low for `tests/test_update_pr_hygiene.py` and 14 s high for `tests/test_update_pr.py`. In run `51047846802`, `tests/test_update_base.py` had 6 test cases and took 7 s (31 cases and 153 to 310 s in the other six), and `tests/test_update_proof.py` had 58 cases and took 42 s (64 cases and 109 to 171 s in the other six).
- Limit: the proof adds the test seconds of the workers. It is not the time of a job, and it does not count a changed test file two times, which CI does.
- Existing tests: no function changes, no expected value changes and no test fixes a number of the old file. One test reads the real file and judges its spread: `test_the_shards_that_ci_runs_split_evenly`.
- Shared reach: any open branch that adds a test file can also change `hard-eng.shard-times.json`. The later branch writes the file again with the command.
- Cost: Hook work: no file under `.hooks/` changed, so no hook does other work.
- Boundary: the command reads the report folders of the runs outside the project and writes only `hard-eng.shard-times.json`.
- Recovery: revert the data commit; the split then uses the old times.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On `15a84d90f`, which differs from `dbda1b39f` only in this plan: static passed 5 gates, quick 7 and the rest shard 22, each with exit 0. With `CI=true`: `tests/test_shard_split_safe.py` 34 passed, `tests/test_shard_counts.py` 11 passed and `tests/test_shard_workflow.py` 85 passed, each with exit 0. The first static and quick runs passed their gates and refused one coverage row of this plan; the row is repaired. On `dbda1b39f`: quick passed 7 gates, exit 0, and the commit order check printed `order: None`. `tests/test_shards.py` and `tests/test_ci_speed.py` gave 118 passed, and `tests/test_shard_join.py` and `tests/test_shard_local.py` gave 109 passed.
Review: one round through `challenge` on `dbda1b39f`, clean, by a new Claude Sonnet session, the same model family as the builder, because the other model families had no usage left. 0 must fix. The reader corrected two statements of this plan, the spread of one file and a rounded time. A closed check on `4923b3efc` by the same session then found 3 must fix, all in two limit sentences of this plan and none in the data: the spread holds for files of 30 s or more, and the test case names of 10 files differ between the runs, not of two. This commit repairs them, and one more closed check by the same session reads it.
Repeat: the coordinator ran the command again in a separate clone of `dbda1b39f`; the file is equal to the committed one.
Runs used: all seven, `51047846802`, `51056057922`, `51071558285`, `51075232997`, `51077881690`, `51084698281` and `51089001297`. Each has the reports of 16 shards, and each shard passed. The runs had trees of different ages: 620 files are in all seven runs, five in six runs (`tests/test_nothing_to_publish.py` and `tests/test_printed_steps.py` are two of them), one in five, three in two and two in one.
Counts: the command printed "Wrote 631 weights to hard-eng.shard-times.json: 631 from the runs, 0 kept, 0 removed." and named no file with no time. The old file had 620 times, so 11 test files had none. A second calculation outside the repository gives the same file.
Proof: the slowest shard divided by the mean, in measured test seconds. The new times of each row come from the other six runs. The planned ratio is 1.00 with both files, so the plan of the split alone does not show the fault.

| Run | Old times | New times |
| --- | --- | --- |
| 51047846802 | 1.31 | 1.13 |
| 51056057922 | 1.20 | 1.13 |
| 51071558285 | 1.45 | 1.13 |
| 51075232997 | 1.44 | 1.11 |
| 51077881690 | 1.28 | 1.17 |
| 51084698281 | 1.43 | 1.12 |
| 51089001297 | 1.31 | 1.15 |

Balance: the new times are lower in seven of seven runs, under 1.40 in seven and within 15% of the mean in six. The old times are within 15% in none.
Real split: for two of the runs, the old times with each changed test file counted two times give the exact 16 shards that CI ran.
Three files, old and new time: `tests/test_scaffold_replay.py` 268 s and 516 s, shard 16 and shard 2; `tests/test_nothing_to_publish.py` 265 s and 509 s, shard 16 and shard 3; `tests/test_printed_steps.py` 271 s and 409 s, shard 15 and shard 12.
Not checked: the job times, the test count and the verdict with the new times, and the whole test suite.
E2E: N/A — no user journey; the first CI runs are the proof of the job times.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — none.
Retro: A one-run refresh of the stored times made shard 16 slow → no new rule, by ruling R2 of the brief; `tests/test_shard_workflow.py::test_the_shards_that_ci_runs_split_evenly` judges the planned spread only, so it cannot find a stored time that is wrong. The first static run refused a coverage row with words added to its copied text → HE-SOURCE-COVERAGE; the row is repaired. The review found two inexact statements in this plan → None — each is corrected here from the reports. One static run on the closing text ran out of time in the security scan, on a file that this branch does not change → a step: run the same check again when the machine is less busy, as the message says.

Delivery target: Merge
Delivery: Pending — the job times, the test count and the verdict of the first runs after the landing.
