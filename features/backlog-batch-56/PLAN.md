# Backlog batch 56: 16 test shards for this repository (#1711, the count part alone)

Status: Complete

## Outcome + scope

CI runs the tests of this repository in 16 jobs in place of 12, so that a large pull request stays under the 10-minute limit of a job, with the same tests and the same verdict. Non-goals: a change to the join job, a hook change, a change of the job limit, a change to which tests exist or what they assert.
Journeys: N/A — no person uses a screen or a message here; CI jobs run tests and join reports.

## Sources + coverage

Sources: issue #1711 with its two notes of 22 Dec 2026 (`issue-1711.md`), read in full
Reviewer: N/A — one source; the coordinator's builder brief of 22 Dec 2026 is the request, and it says: "The second reader step of the flow below is NOT needed here (one source, three picked commits that a review already read)."
Deliverables: None

- #1711 suggestion 1, "Balance the shards by the measured times of the last runs, so that the slowest is within 15% of the mean.": In scope — the percent of the slowest shard over the mean
- #1711 suggestion 2, "Check what the join job reads. If it needs neither the full history nor the submodules, give it a shallow checkout.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026, brief: "The count change lands alone, now." Later, batch 53.
- #1711 suggestion 3, "Prove with one run before and one after that the verdict and the test count are equal.": In scope — The test count and the verdict are equal on both sides
- #1711 first note, point 1, "The job limit must be longer than the command limit plus the fixed steps, or the command limit must be shorter.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026, brief: "The count change lands alone, now."
- #1711 first note, point 2, "more shards or newer stored times are needed": In scope — the committed workflow is the generated one
- #1711 second note, wanted 1 and 2, a measured time or a named file before the push for a new test file: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026, brief: "The count change lands alone, now."
- #1711 second note, wanted 3, "More shards (the open change) make the limit harder to reach, but they do not remove this cause.": In scope — Risks states what 16 shards change about the 10-minute limit
- E1, "With 12, 14 and 16 as the count, every discovered test file lands in exactly one part, and the join reads the reports of every part.": In scope — work for 12, 14 and 16
- E2, "The workflow matrix, the gates file and the join's list of parts agree, by a test that reads all three.": In scope — the job list of the committed workflow, the count of the gates file and the parts that the join reads are equal
- E3, "No change in `.hooks/`.": In scope — No file under `.hooks/` changes
- E4, "No hook becomes slower": In scope — No file under `.hooks/` changes
- E5, the end checks: In scope — Static, quick and the rest shard pass
- Brief point 4, the test repair: In scope — fails when the join drops the coverage reports of parts 11 to 16
- Brief point 5, the keep rule: In scope — 16 stays when the first run and one rerun of all jobs both end with every test job at 467 s or sooner
- Brief point 6, test files with no stored time: In scope — The report lists each test file that has no stored time
- Brief point 7, the count 12 as a fixed fact: In scope — No test or doc holds the count 12 as a fixed fact for this repository
- Batch 53, the join leaves the rules out only with a proof of the same commit and base: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026, brief: "The count change lands alone, now." Later, batch 53.
- Batch 53, the `checks` job sends the proof where the join reads it, and an older split workflow stays as it is: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026, brief: "The count change lands alone, now." Later, batch 53.
- Batch 53, the guard for `--shard rest` with no `changed_file_rules`: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026, brief: "The count change lands alone, now." Later, batch 53.

## Repository context

Owners: `hard-eng.gates.json` (the shard count, one value); `.github/workflows/hard-eng.yml` (generated from it); `hard-eng.shard-times.json` (stored weights); `.hooks/shards.py` (split, weights, join; no change)
Same cause: N/A — no code fault is repaired; the change sets a count, stored times and tests. Earlier work on the same limit: #1494 stored the mean of three runs, which helped the predicted loads.
Single source: the count has one owner, `hard-eng.gates.json`. The generator derives the job list and the join counts from the same value. Two tests held copies of the number (`tests/test_ci_speed.py`, `tests/test_shard_workflow.py`); this change makes them read the owner. Paths searched: `tests`, `.hooks`, `.agents`, `docs`, `.github` and the files at the root.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief of 22 Dec 2026 authorizes local commits and checks on this branch; the coordinator owns review, push and delivery.
Decision: this branch takes three commits of batch 53 with no edit, then one test repair and one test for E2. The join change of batch 53 stays there.
Decision: the shard count comes after the stored times. A change to 14 or 12 touches only the count in `hard-eng.gates.json` and the generated line.

## Acceptance + steps

- [x] Logic: each test runs in exactly one shard, and no test file is lost or doubled, for the real test list of the repository (E1) → `tests/test_shard_split_safe.py::test_every_test_file_of_this_repository_is_in_one_shard`
- [x] Logic: a new test file with no stored time lands in a shard by a stated rule and never fails the split → `tests/test_shard_split_safe.py::test_a_file_with_no_recorded_time_weighs_the_90th_percentile` (exists, no change)
- [x] Logic: the count has one owner, `hard-eng.gates.json`, the committed workflow is the generated one → `tests/test_shard_workflow.py::test_own_workflow_is_the_generated_shard_form` and `tests/test_ci_speed.py::test_hard_eng_ci_uses_the_worksteal_shards_of_its_gates_file`
- [x] Logic: the job list of the committed workflow, the count of the gates file and the parts that the join reads are equal (E2) → `tests/test_shard_counts.py::test_the_job_list_the_gates_file_and_the_join_agree`
- [x] Logic: the split, the stored times, `impact`, the generated job list, the join of the tests and the join of the coverage work for 12, 14 and 16 (each number gets its files, and the join takes all reports and stops when the last one is missing) (E1) → `tests/test_shard_counts.py::test_each_count_works_at_every_reader` and `tests/test_shard_counts.py::test_the_join_needs_the_report_of_each_shard` and `tests/test_shard_counts.py::test_the_stored_times_read_the_report_of_each_shard`
- [x] Logic: the join test fails when the join drops the coverage reports of parts 11 to 16 (brief, point 4) → `tests/test_shard_counts.py::test_the_join_needs_the_report_of_each_shard`
- [x] Logic: the largest predicted load stays under 1.1 of the mean → `tests/test_shard_workflow.py::test_the_shards_that_ci_runs_split_evenly` (exists, no change)
- [x] Logic: the join job has the same name and the same result for each shard outcome: pass, fail, cancelled, missing report → `tests/test_shard_workflow.py::test_the_gate_job_runs_after_a_failed_job_and_merges_only_after_two_successes` and `tests/test_shards.py::test_the_gate_job_refuses_missing_shard_reports` (both exist, no change)
- [x] Logic: the shard count and the job list of an installed project do not change, and it needs no new file → `tests/test_shard_workflow.py::test_a_project_without_shards_gets_the_one_job_workflow`, `tests/test_shard_workflow.py::test_a_changed_shard_count_rewrites_the_shard_list` and `tests/test_shard_counts.py::test_no_installed_file_sets_a_shard_count`
- [x] No test or doc holds the count 12 as a fixed fact for this repository (brief, point 7) → N/A — a search of the tree; the result is in Verification
- [x] No file under `.hooks/` changes (E3, E4) → N/A — the diff to the base shows it
- [x] The stored times are the mean of the three newest pull request runs that ran all tests, written by `shard-times` → N/A — data; `test_the_shards_that_ci_runs_split_evenly` judges the result
- [x] The report lists each test file that has no stored time (brief, point 6) → N/A — a comparison of the test list with the stored times; the result is in Risks
- [x] Static, quick and the rest shard pass, and the changed test files pass with `CI=true` (E5) → N/A — the commands are the proof; the result is in Verification
- [x] Stated, not yet measured: the pull request shows the shard times, the wait of each job and the percent of the slowest shard over the mean → N/A — only a CI run can prove it; the Delivery line holds it
- [x] Stated, not yet measured: The test count and the verdict are equal on both sides → N/A — only a CI run can prove it; the Delivery line holds it
- [x] Stated, not yet measured: 16 stays when the first run and one rerun of all jobs both end with every test job at 467 s or sooner, and no job waits more than 30 s for a runner; else 14 by the same measure; else 12 (brief, point 5) → N/A — only a CI run can prove it; the Delivery line holds it and the coordinator measures it
- [x] Risks states what 16 shards change about the 10-minute limit → N/A — a stated limit

## Baseline + execution

Result: Passed
Evidence: On the branch point `7b77ba14a`, `tests/test_shard_workflow.py`, `tests/test_shards.py`, `tests/test_shard_local.py`, `tests/test_shard_split_safe.py` and `tests/test_ci_speed.py` gave 236 passed, exit 0.
Execution: One builder. Order: the plan, the tests of the count, the stored times, the shard count, the test repair, the test for E2, one plan line. The coordinator ran the review.

## Risks + recovery

- The gain of 16 shards is smaller than the batch 53 model says → the keep rule: 14, then 12, by one number in `hard-eng.gates.json` and the generated workflow.
- 16 shards make the 10-minute limit harder to reach. They do not remove the cause that the second note names: a new or much changed slow test file still gets its weight from a rule or an old time. The repair for such a pull request is a refresh of the stored times from its own run.
- Test files with no stored time: the picked times come from runs before the last landing, so four files of the base have none: `tests/test_fold_checkout.py`, `tests/test_fold_heads.py`, `tests/test_fold_refusal.py` and `tests/test_fold_signals.py`. The new `tests/test_shard_counts.py` has none too. Each gets the 90th percentile of the stored times. No time is guessed.
- Jobs can wait for a runner when several test runs go at one time. Batch 53 saw this with 12 shards and four runs in five minutes. More shards make it start sooner. It is a stated limit, not a gate.
- Existing tests: no function changes. One expected value changes: 12 becomes the count of the owner, in `tests/test_ci_speed.py` and `tests/test_shard_workflow.py`.
- Shared reach: `hard-eng.shard-times.json` and `tests/test_shard_counts.py` also change on the batch 53 branch; the times file can also change in another open pull request. The later branch takes the times of the newest complete run.
- Cost: Hook work: no file under `.hooks/` changed, so no hook does other work.
- Boundary: no path outside the project folder.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On `aa02a6d9a`: the rest shard passed 22 gates, exit 0, and the commit order check printed `order: None`. On `4d4e1accc`, which differs from it only in this plan: static passed its 5 gates and quick its 7, each with exit 0; the static run also passed the dependency install of a new checkout. The four changed test files and `tests/test_shards.py` with `CI=true`: 230 passed. The four changed test files gave 126 passed after each picked commit. The first rest run, on `4d4e1accc`, passed 22 gates and failed on the Same cause line of this plan; `aa02a6d9a` repairs it.
Test repair: with the coverage reports after part 10 dropped, `tests/test_shard_counts.py` gave 10 passed before the repair. After it, the join test fails for 12, 14 and 16.
Review: round 1, clean, reviewer `agy`, head `aa02a6d9a`, base `7b77ba14a`, 0 must fix. The reviewer also saw the test for E2 fail for a job list of 15, a job list of 17 and a count of 14.
Count 12: the search of `tests`, `.hooks`, `.agents`, `docs`, `.github` and the root files found no fixed count of this repository. Two test rows use 12 as a sample value of the `--shard` flag.
Stored times: taken from batch 53 with no edit; this batch did not compute them again.
Hook work: no file under `.hooks/` changed.
Not checked: the whole test suite, the job times, the waits for a runner and the total test count; the pull request run gives them.
E2E: N/A — no user journey; the pull request run is the proof of the jobs.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — none.
Retro: The rest shard refused the Same cause line → a step: run the commit order command right after the plan commit, not only at the end. The plan check refused two sources with no second reader → HE-SOURCE-COVERAGE; the plan names the one source. The review of batch 53 found the gap in the join test → `tests/test_shard_counts.py::test_the_join_needs_the_report_of_each_shard`.

Delivery target: Merge
Delivery: Pending — the pull request run and one rerun with the job times, the waits, the test count and the verdict.
