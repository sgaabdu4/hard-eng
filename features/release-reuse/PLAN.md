# A release PR reuses the push checks of its head commit

Status: Complete

## Outcome + scope

A release PR (from the base branch into another branch) reuses the passed checks of its head commit only from that commit's push runs. The PR's own `pull_request` runs of the same commit never decide reuse, so a rerun after a failed release run still reuses the passed push checks. A release PR that races the push runs of its head commit still runs the full checks; the wait for those runs is dropped, see Risks. Non-goals: the branch-push reuse of a merged PR's checks, the plan-line promotion reuse, GitLab reuse and the failures inside the release run itself.
Journeys: N/A — Hard Eng has no app UI; only the CI reuse decision and its printed line change.

## Sources + coverage

Sources: the coordinator's brief of 15 Dec 2026, read in full.
Reviewer: N/A — one short source.
Deliverables: None

- Reuse ignores the release PR's own checks: In scope — A release PR rerun reuses the passed push checks of its head commit
- Reuse waits for a running push check, with a time limit: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator's brief of 15 Dec 2026 says "If the wait is not cheaper, say so and drop fault 2."; the measurement under Verification shows a wait that ends without reuse makes the slowest test shard pass its 10-minute job limit
- Measure the full run against the wait first: In scope — The CI minutes saved per release run
- Each fault has a named red test: In scope — fails before the fix in `.hooks/ci_usage.py`

## Repository context

Owners: `.hooks/ci_usage.py` `reused_pull_request` and `_covering_head` decide reuse; `.hooks/shipping.py` `_checks` reads the required checks of one commit, and its `push_only` mode keeps only the check suites of the commit's push runs on the base branch. Evidence: release PR #1330 on 467d95a, `Hard Eng` run 49442336079. Attempt 1 printed "required check missing: canary" at 01:55:16 in every one of its 13 jobs (job 152194660172 line 226); the push Canary run 49441878241 had started at 01:51:49 and ended at 01:55:50. Its `canary` job waits on the other jobs, so GitHub created it only at 01:55:45; at the decision the check did not exist yet. Attempt 2 printed "required check is not successful: hard-eng" (job 152210586512), because the newest `hard-eng` run of 467d95a was attempt 1's own failed run, while the push `Hard Eng` run 49441878450 had passed.
Same cause: the branch-push path reads the merged PR head's `pull_request` checks on purpose, and the plan-line promotion reads the earlier PR head's own checks on purpose; neither reads a release PR's runs. The delivered-checks wait in `ship_scope.py` already reads with `push_only`. GitLab reuse (`gitlab_tools.gitlab_reused_pull_request`) reads merge request pipelines, not this path. No other caller judges a release head.
Single source: `shipping._checks` stays the one reader of required checks; the release path turns on its existing `push_only` mode.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator's brief of 15 Dec 2026 under the owner's standing goal: fix the open faults. Push and PR wait for the coordinator, after release #1330 and hotfix #1331.

## Acceptance + steps

- [x] Regression: A release PR rerun reuses the passed push checks of its head commit, even when its own earlier `pull_request` run of that commit failed → `tests/test_ci_usage.py::test_a_release_pr_rerun_reuses_the_push_checks_beside_its_own_failed_run` fails before the fix in `.hooks/ci_usage.py` and passes after
- [x] A release PR whose newest completed push check failed, whose push check has no completed run, or whose tree differs, still runs the checks again → `tests/test_ci_usage.py::test_a_release_pr_runs_the_checks_when_no_pass_covers_it` passes
- [x] Logic: The CI minutes saved per release run → N/A — measured from the #1330 run records and recorded under Verification

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --base origin/develop --plan-stage Draft` on develop 467d95a, 15 Dec 2026: exit 0; no package reads the change, and both secret scans passed.
Execution: one builder (this session) on `fix/release-reuse` from develop 467d95a, rebased onto develop 21f140706 before Complete: plan commit, red tests, fix, then `challenge` and Complete. Push and PR wait for the coordinator.

## Risks + recovery

The wait for a racing push run (fault 2) is dropped. Each `Hard Eng` job asks for reuse two times: in `impact` (`.hooks/gate_runner.py:831`) and again in `check` (`.hooks/gate_runner.py:696`). When a wait ends without reuse, the full check runs next in the same job. Release run 49442336079 shows shard 11 took 565 s (attempt 1) and 575 s (attempt 2) of its 600 s limit (`.github/workflows/hard-eng.yml:158`), so about 25 s is free; the generated `impact` job of Swift projects has a 5-minute limit (`.hooks/ci_jobs.py:453`). The #1330 race needed about 34 s, so no useful wait fits these limits, and a wait that ends without reuse fails the job. The coordinator ruled on 15 Dec 2026 that the job limits stay: a raise to fit a wait loosens a budget that shard 11 already nearly fills. The release flow covers the race instead: the release PR stays closed until the develop push runs end. Limit: a release PR can still be judged by a PR-suite run of its head in two cases: (a) the push run has no check of that name yet, and `shipping._from_push` falls back to the PR run; (b) a newer push rerun of a check is still pending, and `completed_only` lets the older completed result decide. Both judge the same tree that `_covering_head` requires, so a pass is valid proof and a failure runs the full checks. Recovery: revert the fix commit; reuse then reads the PR's own checks again, as before.

## ux_reference

N/A — no screen changes; CI output only.

## Verification

Result: Passed
Evidence: In a copy of the final branch with develop's `.hooks/ci_usage.py`, `test_a_release_pr_rerun_reuses_the_push_checks_beside_its_own_failed_run` failed by assertion (reuse gave None), and the kept `test_a_release_pr_reuses_the_passed_checks_of_the_base_commit` passed. With the fix, `uv run --frozen pytest tests/test_ci_usage.py tests/test_ci_reuse_delivery.py tests/test_shipping.py`: 134 passed. `hot-paths .hooks/ci_usage.py`: 0 findings; Semgrep `performance.yaml` on it: 0 findings. `check --base origin/develop --plan-stage Complete` after the rebase onto develop 21f140706: 20 gates passed; tests, security and performance run in CI. `hook_work.py --base origin/develop`: "counts head <= base: yes" for pre-push, session and guard; stop printed "no verdict, the hook found nothing to check". Session counts: calls 249,633 base, 249,577 head, 249,613 control; imports, file opens, process starts, git starts and regex compiles equal. Guard counts: all equal (calls 4,709). CPU ms, base/head/control: pre-push 1576.4/1622.8/1654.1 and 1598.7/1537.1/1036.4; session 274.1/293.6/269.3 and 281.9/254.3/285.1; guard 27.2/26.7/26.7 and 27.0/28.5/26.8. That run put session (+19.4 ms) and guard (+1.5 ms) outside the CPU band of their base copies, with equal counts. A rerun of `--entry session --entry guard` on develop e5ee75758: "counts head <= base: yes" and "CPU difference inside the control band: yes" for both; session calls 249,446 base, 249,458 head, 249,448 control (noise 186), other counts equal; guard counts all equal; CPU ms, base/head/control: session 319.0/287.1/294.9 and 309.6/289.3/299.5; guard 28.4/27.0/28.5 and 28.3/29.2/27.3.
CI minutes, measured from release PR #1330 `Hard Eng` run 49442336079 (read only, the GitHub jobs API): attempt 1 used 81.2 runner minutes and 9.7 wall minutes in 14 jobs; attempt 2 used 78.8 and 9.8. Fault 1 saves about 79 runner minutes and 10 wall minutes per release rerun. Fault 2, three cases: (a) wait, then reuse: about 34 s in each of 13 jobs, about 7.4 runner minutes, against about 80 for a full run; (b) wait, then a full run: the wait comes on top of the full run; (c) job limit minus the slowest full run: 600 − 575 = 25 s for shard 11, below the 34 s that #1330 needed. Case (c) drops fault 2.
E2E: N/A — no user journey; the reuse decision is proved by the unit tests above with the GitHub fake.
Real service: Passed — GitHub API, read only: `reused_pull_request` ran in a copy of 467d95a with the event of a release PR from `develop` into `main`. The old code made one check-runs call and printed "Running the checks again; the earlier checks do not cover this PR: required check is not successful: hard-eng". The new code made the check-runs call and the push-runs call and returned 467d95a. The real replies held 63 check runs and 2 push runs (`Hard Eng` and `Canary`, both `develop`, completed, success). Field by field against the test reply: each check run had `check_suite.id` as a number, and 29 sat in the two push suites; `hard-eng` had two failed PR-suite runs and one passed push-suite run; each push run had `head_branch`, `status`, `conclusion` and `check_suite_id` as a number, as in the test reply.
AI calls: N/A — no AI call.
Retro: (1) Escaped bug on develop: a release PR rerun read its own failed `pull_request` check and ran the full checks again. The unit test gate should have caught it, as the fake gave every check run without a check suite → `tests/test_ci_usage.py::test_a_release_pr_rerun_reuses_the_push_checks_beside_its_own_failed_run`; the fake now gives push and PR suites. (2) The first wait rule waited only on a check run that existed; the push Canary job record showed `canary` was created after the decision. (3) The review found that the wait runs in both `impact` and `check` of one job, and the slowest shard has 25 s left under its limit → fault 2 dropped; the coordinator ruled that the job limits stay. (4) The duplicate gate flagged the new rerun test beside the old reuse test; a merge of the two renamed a test that an older plan names → the old test stays word for word, and the new test asks only the reuse answer.
Review declined: .hooks/ci_usage.py:373 .hooks/shipping.py:617 tests/test_ci_usage.py:683 a release PR still uses its own PR check when the push run has no check of that name yet :: `_covering_head` reuses only when the head tree equals the tree this PR run tests, so a passed PR check of that name proves the same tree, and a failed one runs the full checks, the old and safe result; `shipping._from_push` keeps that fallback for the delivered-checks wait, where it serves checks from apps outside Actions, and the fallback is old behaviour, not a change of this branch.
Review declined: .hooks/ci_usage.py:360 .hooks/shipping.py:646 .hooks/shipping.py:617 tests/test_ci_usage.py:706 features/release-reuse/PLAN.md:36 a pending rerun of a push check is dropped, so an older completed result decides :: `completed_only` for a release PR is the behaviour on develop before this branch, which keeps it on purpose; the older completed push run, or the PR run of the same tree, tested the exact tree that `_covering_head` requires, so its pass is valid proof and its failure runs the full checks; the plan row now says "no completed run", which is what the code does.
Review declined: .hooks/ci_usage.py:361 features/release-reuse/PLAN.md:56 AGENTS.override.md:17 hook_work.py:707 the first hook_work run put session and guard CPU outside the band :: the guard hook (`.hooks/polling.py`) never loads `ci_usage` (checked: importing `polling` leaves `ci_usage` out of `sys.modules`), so its base and head run the same code; the session hook never calls `_covering_head`, the only changed function, and its change is one keyword argument; every count was equal in both runs, and the rerun of both entries on develop e5ee75758 is inside the band, so the first run's gaps are load noise on a shared Mac.
Delivery target: PR
Delivery: Pending — required remote proof.
