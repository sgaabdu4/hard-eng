# Judge the shard split that CI runs, not the weight file's names

Status: Complete

## Outcome + scope

A new test file with no row in `hard-eng.shard-times.json` no longer fails CI. The shard test now judges the split that CI really runs: committed times for known files, and size scaled into time for new files (`shards.shard_weights`). An uneven split still fails. Non-goals: new shard logic, and any change to `shards.py`.

## Sources + coverage

Sources: the CI failure of PR 1143 (shard 1, the weight-name assertion), read in full.
Reviewer: N/A — one test changes; the cases are the acceptance lines below.
Deliverables: None

- A new test file with no weight row does not fail the shard test: In scope — A new test file with no weight row passes the shard test
- An uneven shard split still fails: In scope — The shards that CI runs split within 10% of the mean

## Repository context

Owners: `shards.shard_weights` and `shards.scaled_weights` already give a new file a weight scaled from its size; CI uses them. The test lives in `tests/test_shard_workflow.py`.
Same cause: N/A — no earlier fix of this cause; the same failure stopped the suite runs recorded in `features/look-L/PLAN.md` and `features/legacy-debt-followup/PLAN.md`, and each was repaired by adding rows, not by fixing the test.
Single source: N/A — the test reads the same `shard_weights` call that CI uses; no value gains a second copy.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the owner's standing goal of 10 Dec: remove low-value tests and make CI fast.

Removed test: tests/test_shard_workflow.py :: test_the_committed_weights_name_every_test_file_and_split_the_shards_evenly :: it failed CI whenever a new test file had no weight row, though CI already scales a weight for that file; `test_the_shards_that_ci_runs_split_evenly` keeps the balance check on the weights CI really uses.

## Acceptance + steps

- [x] A new test file with no weight row passes the shard test → `tests/test_shard_workflow.py::test_the_shards_that_ci_runs_split_evenly`: passed with a new probe test file and no weight row (the probe was removed after the run).
- [x] The shards that CI runs split within 10% of the mean → `tests/test_shard_workflow.py::test_the_shards_that_ci_runs_split_evenly`
- [x] New files get a weight scaled from their size → `tests/test_shard_workflow.py::test_shard_times_writes_the_mean_of_the_runs_and_scales_a_file_no_run_has`

## Baseline + execution

Result: Passed
Evidence: 2026-12-10, develop 0388f0338: the five shard test files pass, 459 passed, exit 0.
Execution: The task owner, this session.

## Risks + recovery

If many new files are added with no rows, the scaled weights may drift from real times; the balance check then fails and names the `shard-times` command. Undo: revert the commit.

## ux_reference

N/A — no visible UI; one test changes.

## Verification

Result: Passed
Evidence: the five shard test files pass, 459 passed, exit 0; with a new probe test file and no weight row, the new test passes. Review round 1 (Codex) had 2 findings, both fixed: the test now leaves out the performance files as CI does (`perf_split.performance_paths`), and the old plans keep the removed test's name in their history lines, and an acceptance row cites no test where the new test does not prove the old claim.
E2E: N/A — no user journey; a test of the CI shard split.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: escaped fault → the exact-name assertion failed CI on PR 1143 and in two earlier branches for a file the split code already handled; prevention is this change, since the test now judges what CI runs.
Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to develop.
