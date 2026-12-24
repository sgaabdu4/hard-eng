# The shard join reads the stored test times of its own package (#1853)

Status: Complete

## Outcome + scope

The shard join reads the stored test times from the folder that pytest reports from, as the split does. Non-goals: another weight or limit.
Journeys: N/A — no person uses a screen; a person or an agent runs a command and reads its lines.

## Sources + coverage

Sources: issue #1853 (`1853.md`), read in full
Reviewer: N/A — one short source, read by the builder; no second reader checked the coverage.
Deliverables: None

- #1853, "give the join the same base folder as the split, and add a test with a nested sharded package beside a root package that has stored times": In scope — the join of a nested package does not read the stored times of the root package

## Repository context

Owners: `.hooks/shards.py` (`merge_reports`, `collected`) and `.hooks/shard_discovery.py`.
Same cause: `shard_times_command` already uses the folder of pytest.
Single source: one function gives the folder that pytest reports from. Paths searched: `.hooks`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner gave full authority for this backlog on 23 Dec 2026. Scope: local commits and checks on this branch; the coordinator owns review, push and delivery.

## Acceptance + steps

- [x] Regression: the join of a nested package read the stored times of the root package → `tests/test_shard_times_base.py::test_the_join_reads_the_stored_times_of_the_folder_that_pytest_reports_from`. The fix changes `.hooks/shards.py`, `.hooks/shard_discovery.py`.
- [x] Logic: the join of a nested package does not read the stored times of the root package → `tests/test_shard_times_base.py::test_the_join_reads_the_stored_times_of_the_folder_that_pytest_reports_from`
- [x] Logic: a package that pytest reports from the root keeps the stored times of the root → `tests/test_shard_times_base.py::test_the_join_reads_the_stored_times_of_the_folder_that_pytest_reports_from`

## Baseline + execution

Result: Passed
Evidence: On the base commit `e983fbaba`, `pytest` on seven test files of the changed functions of this branch: 198 passed, exit 0.
Execution: One builder: this plan, a test commit that fails on the unchanged code, then the fix. The coordinator runs the code review through `challenge`.

## Risks + recovery

- The join takes the folder from the file names of the shard lists. A name that is a file in both folders takes the package folder first, as `collected` does.
- Cost: no new import, file read or process start on a path that Stop, pre-push, session or guard runs.
- Recovery: revert the commits of this issue; no stored state stays behind.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On this branch, `pytest` on the 10 test files of the changed functions: 546 passed, exit 0.
E2E: N/A — no user journey; the named tests run the command path.
Real service: N/A — no outside service is called in the tests.
AI calls: N/A — none.
Retro: Escaped bug on the base branch: the join read the times of another package → `tests/test_shard_times_base.py::test_the_join_reads_the_stored_times_of_the_folder_that_pytest_reports_from`.

Delivery target: Merge
Delivery: Pending — required remote proof.
