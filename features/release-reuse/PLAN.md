# A release PR reuses the push checks of its head commit

Status: Ready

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

- [ ] Regression: A release PR rerun reuses the passed push checks of its head commit, even when its own earlier `pull_request` run of that commit failed → `tests/test_ci_usage.py::test_a_release_pr_rerun_reuses_the_push_checks_beside_its_own_failed_run` fails before the fix in `.hooks/ci_usage.py` and passes after
- [ ] A release PR whose newest completed push check failed, whose push check has no completed run, or whose tree differs, still runs the checks again → `tests/test_ci_usage.py::test_a_release_pr_runs_the_checks_when_no_pass_covers_it` passes
- [ ] Logic: The CI minutes saved per release run → N/A — measured from the #1330 run records and recorded under Verification

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --base origin/develop --plan-stage Draft` on develop 467d95a, 15 Dec 2026: exit 0; no package reads the change, and both secret scans passed.
Execution: one builder (this session) on `fix/release-reuse` from develop 467d95a, rebased onto develop 21f140706 before Complete: plan commit, red tests, fix, then `challenge` and Complete. Push and PR wait for the coordinator.

## Risks + recovery

The wait for a racing push run (fault 2) is dropped. Each `Hard Eng` job asks for reuse two times: in `impact` (`.hooks/gate_runner.py:831`) and again in `check` (`.hooks/gate_runner.py:696`). When a wait ends without reuse, the full check runs next in the same job. Release run 49442336079 shows shard 11 took 565 s (attempt 1) and 575 s (attempt 2) of its 600 s limit (`.github/workflows/hard-eng.yml:158`), so about 25 s is free; the generated `impact` job of Swift projects has a 5-minute limit (`.hooks/ci_jobs.py:453`). The #1330 race needed about 34 s, so no useful wait fits these limits, and a wait that ends without reuse fails the job. The coordinator ruled on 15 Dec 2026 that the job limits stay: a raise to fit a wait loosens a budget that shard 11 already nearly fills. The release flow covers the race instead: the release PR stays closed until the develop push runs end. Limit: a release PR can still be judged by a PR-suite run of its head in two cases: (a) the push run has no check of that name yet, and `shipping._from_push` falls back to the PR run; (b) a newer push rerun of a check is still pending, and `completed_only` lets the older completed result decide. Both judge the same tree that `_covering_head` requires, so a pass is valid proof and a failure runs the full checks. Recovery: revert the fix commit; reuse then reads the PR's own checks again, as before.

## ux_reference

N/A — no screen changes; CI output only.

## Verification

Result: Pending
Evidence: Pending
CI minutes, measured from release PR #1330 `Hard Eng` run 49442336079 (read only, the GitHub jobs API): attempt 1 used 81.2 runner minutes and 9.7 wall minutes in 14 jobs; attempt 2 used 78.8 and 9.8. Fault 1 saves about 79 runner minutes and 10 wall minutes per release rerun. Fault 2, three cases: (a) wait, then reuse: about 34 s in each of 13 jobs, about 7.4 runner minutes, against about 80 for a full run; (b) wait, then a full run: the wait comes on top of the full run; (c) job limit minus the slowest full run: 600 − 575 = 25 s for shard 11, below the 34 s that #1330 needed. Case (c) drops fault 2.
E2E: N/A — no user journey; the reuse decision is proved by the unit tests above with the GitHub fake.
Real service: Required — GitHub API, read only: `reused_pull_request` in a copy of 467d95a with the event of a release PR from `develop` into `main`: the check-runs call and the push-runs call.
AI calls: N/A — no AI call.
Retro: Pending
Delivery target: PR
Delivery: Pending — required remote proof.
