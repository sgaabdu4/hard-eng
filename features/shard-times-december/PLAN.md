# Test shard times come from five CI runs

Status: Complete

## Outcome + scope

The 16 test jobs get equal work again, because each test file has a time from CI. Non-goals: a new limit, a new number of jobs, a change of the split, and a faster test.
Journeys: N/A — Hard Eng has no app screens; the change is a data file of CI.

## Sources + coverage

Sources: N/A — the request of this session is the only source; `AGENTS.md` and `AGENTS.override.md` are project rules.
Deliverables: None

## Repository context

Owners: `shard_times_command` in `.hooks/shards.py` writes `hard-eng.shard-times.json`, and `split` there reads it.
Same cause: N/A — no code is wrong. Three test files on `develop` had no recorded time: `tests/test_challenge_one_answer.py`, `tests/test_repair_steps.py` and `tests/test_update_release_order.py`. All three have one now.
Single source: `hard-eng.shard-times.json` stays the only place of the times.

## Decisions + authorization

Blockers: None
Authority: The maintainer asked for new times from the complete run, then for the mean, then for this pull request (the session of 23 Dec 2026).

- Decision: the times are the mean of five CI runs. The times of one file change much between runs, so one run gives a less steady split.
- Decision: the change starts from `develop` and holds only the times. A join of `main` into `develop` may hold no other change.

## Acceptance + steps

- [x] Logic: the split of the tests holds each test file one time → `tests/test_shard_split_safe.py::test_every_test_file_of_this_repository_is_in_one_shard`
- [x] The only changed file outside this plan is `hard-eng.shard-times.json`, as `shard-times` wrote it → N/A — the diff shows it

## Baseline + execution

Result: Passed
Evidence: On `834e307`, the longest test job is calculated at 393 to 441 seconds for the five runs.
Execution: One builder. Order: read the reports of the five runs, write the times, calculate the longest job.

## Risks + recovery

- Limit: a test file that is new gets a guessed time until the next `shard-times`.
- Join: `main` also changed this file on 23 Dec 2026, so the next join of `main` into `develop` can have a conflict in it. Run `shard-times` again there, or keep the times of `develop`.
- Recovery: revert the commit; the old times are then used again.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: `shard-times` wrote 634 times for 634 test files, all from the runs. The longest test job is calculated at 323 to 349 seconds for the same five runs, and the limit is 600. `tests/test_shard_counts.py`, `tests/test_shard_workflow.py` and `tests/test_shard_split_safe.py`: 130 passed.
Not checked: the real time of each job, which only CI can show.
E2E: N/A — a data file for CI; no journey reads it.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — none.
Retro: test job 15 reached its limit twice because a new test file had no time → the times are new. The first branch started from `main` and would have mixed a join with this change → `AGENTS.override.md` already holds that rule; the branch was built again on `develop`. No escaped bug.

Delivery target: PR
Delivery: Pending — the checks of the pull request.
