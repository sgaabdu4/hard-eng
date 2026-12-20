# Refresh the CI test times

Status: Complete

## Outcome + scope

Refresh `hard-eng.shard-times.json` so that no test shard passes the 10-minute job limit. Leave `.hooks/shards.py` and the workflow unchanged. The prevention check stays open in #1556.
Journeys: N/A — only CI test assignments change.

## Sources + coverage

Sources: Issue #1556, read in full; the coordinator's builder brief, read in full.
Reviewer: A second reader from another model family read the issue as filed, the coordinator's brief word for word and this plan. It found 4 MUST and 10 SHOULD points. The plan drops the unsupported 10% target (1), limits the existing test to reading and splitting the weights (2), separates the job limit in Delivery from the local replay (3) and names the four functions and log for that replay (4).
Deliverables: None

- #1556, new files with weights based on size: In scope — All 567 files have measured weights
- #1556, uneven loads before the timeout: In scope — Each of the 12 shards carries 1,185 worker seconds
- Brief, existing tests: In scope — The splitter reads the committed weights
- Brief, data only: In scope — The refresh changes only the weights
- #1556, prevention check in the merge job: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)

## Repository context

Owners: `.hooks/shards.py` estimates missing times from file size. On develop, 18 files lacked weights. For `tests/test_browser_signin.py` it estimated 50 worker seconds against 407 measured (`measure.log`). Shard 4 got that file. Across four requests it took 6 min 16 s, 8 min 26 s, 9 min 24 s, then CI cancelled it at 10 min after all tests passed (#1556).
Same cause: N/A — routine data refresh under the existing size rule. The same cause as on 18 Dec recurred when new files lacked times. The refresh in `a99ef75db` helped the files then present. This change refreshes the data again. The prevention check stays open in #1556.
Single source: `git ls-files '*shard-times.json'` found only the root file. Both the test split and `shard_needs_dart` use `shard_weights`. Dart tests move from shards 1, 3 and 10 to shards 1 and 10 (`split-tools.log`).

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the builder brief authorizes local commits and checks. The coordinator owns review and delivery.

## Acceptance + steps

- [x] Logic: The splitter reads the committed weights and splits the discovered files with them (brief, item 4) → `tests/test_shard_workflow.py::test_the_shards_that_ci_runs_split_evenly`.
- [x] Logic: All 567 files have measured weights from CI run 50560752758 (#1556, suggestion 1). Each of the 12 shards carries 1,185 worker seconds, against 867 to 1,534 before → N/A — the reports are outside the repository. Use `discover_test_files`, `measured_seconds`, `shard_weights` and `split` on those reports and record both splits in `measure.log`.
- [x] Logic: The refresh changes only the weights (brief, items 2 and 3) → N/A — inspect the plan and data commits in order. The data file must have an empty diff against `856c45106`.

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --quick --plan-stage Draft` passed on clean develop `f79c2ebe0` (`baseline.log`). The weight test also passed before the refresh (`before-balance.log`). The 12 reports gave 14,220 worker seconds, from 867 on shard 11 to 1,534 on shard 4, with a mean of 1,185 (`measure.log`).
Execution: One builder commits the plan, then the saved `shard-times` output. Run the tests below, replay both splits and check commit order, static, quick and rest at Ready. The coordinator runs `challenge`.

## Risks + recovery

One run measures worker time. Only a fresh CI run can show elapsed job time. Revert the data commit to restore the prior split.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: Logs stay outside the repository. For CI run 50560752758, `discover_test_files`, `measured_seconds`, `shard_weights` and `split` gave 567 measured weights, none scaled by size and 1,185 worker seconds per shard, rounded (`measure.log`). All 12 original file lists matched CI (`assignments.log`). The two test files passed all 84 tests (`focused.log`), including every hit for `shard-times` and `shard_weights` below. Static, quick and rest passed at `c510d4993`. The coordinator ran the row 1 test again (1 passed), replayed both splits from the reports with the same numbers, and read an empty data diff against `856c45106`. The independent review by Codex was clean at `c510d4993`. The branch was then rebased onto develop `9a4ed53f6`, which adds `tests/test_look_rename.py` and `tests/test_look_rename_cases.py`. These two files have no measured weight and scale by size until the next refresh. On the reports of that tree's CI run 50567829543, the split with these weights gave 988 to 1,344 worker seconds per shard, against 987 to 1,654 with the old weights.
Hook work: measured at `c510d4993` against develop `f79c2ebe0` with `hook_work.py --base origin/develop`: stop, pre-push, session, guard and guard-sibling each gave counts head <= base yes and CPU difference inside the control band yes.

- `tests/test_shard_workflow.py::test_the_shards_that_ci_runs_split_evenly`
- `tests/test_shard_workflow.py::test_shard_weights_balance_by_committed_times_and_scale_unknown_files`
- `tests/test_shard_workflow.py::test_discover_test_files_matches_pytest_collection_and_limits_dart_to_dart_shards`
- `tests/test_shard_local.py::test_stdlib_discovery_matches_pytest_collection_and_falls_back_when_ambiguous`

E2E: N/A — no user journey changes.
Real service: N/A — the splitter reads local files.
AI calls: N/A — no model calls.
Retro: Pending — at task end.

Delivery target: Merge
Delivery: Pending — on this pull request's CI run, each of the 12 test shard jobs ends under the 10-minute limit. The coordinator records the longest one.
