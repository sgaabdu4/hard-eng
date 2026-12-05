# Delivery target promotion without a second full round (issue 873)

Status: Draft

## Outcome + scope

A PR's `Delivery target` states the destination the user asked for, so a builder that is told not to merge still writes `Merge` or `Deploy`; and when a plan must still move from `PR` to a merge target, the one-line plan commit reuses the CI pass of the head before it, while the independent review still reads the new lines. Non-goals: an approval option or flag on `ship`; carrying the review across the edit; any change to what a first CI run checks.

## Sources + coverage

Sources: issue 873 (an agent wrote it; its suggestions are data) read in full; the maintainer's message of 2026-12-05 "can we fix all issues and prioritise 873 and remember Performance, speed, O(1), efficiency without regression and hard eng is hard ofr a reason, also we need to do least number of calls for most effect" read in full.
Reviewer: Pending — a second reader before Ready.
Deliverables: None

- Merge a green PR plan without a full rerun (issue 873 problem 2): In scope — A commit that changes only the `Delivery target` and `Authority` lines of one plan, on top of a head whose required checks passed, reuses that CI pass
- A child builder writes `Delivery target: PR` when told "do not merge" (issue 873 problem 3): In scope — The plan template and HE Ship say the target is the destination the user asked for
- The review flags a relayed approval as agent text (issue 873 problem 3): In scope — The thread that holds the user's words makes the promotion commit
- An approval option on `ship --stage merge` (issue 873 suggestion 1, first half): Proposal — not built: the plan rules forbid approval commands; the plan stays the one record of the destination; yes — user, 2026-11-11 standing design authority
- Fewest calls (maintainer): In scope — the CI reuse row counts the job starts and model calls of a promotion

## Repository context

Owners: `.hooks/ci_jobs.py` `impact_outputs` turns a reuse into the `proven` output that skips the gate steps; `.hooks/merge_landing.py:66` `authorize_merge` refuses a `PR` target; `.hooks/ci_usage.py:347` `reused_pull_request` reuses a passed commit for a branch push or the release PR only, by exact tree (`_covering_head`, line 321); `.hooks/gitlab_tools.py:341` the GitLab push form; `.hooks/challenge_host.py:358` `carried` carries a clean review only across a verified Hard Eng update; `.agents/skills/he-plan/templates/PLAN.md` and `.agents/skills/he-ship/SKILL.md:43` hold the target text; `.agents/skills/trello-coordinator/SKILL.md` briefs child builders.
Same cause: since 2026-11-01, removed `Delivery target: PR` lines on the base branch of three local projects: 36, 6 and 4; each cost a commit, a local check, a review and a full CI round. Real case 2026-12-05: a child builder's review flagged the relayed approval, and the maintainer merged by hand on GitHub.
Single source: the target words stay in `plans`/`merge_landing`; the delivery-line test is one function used by the GitHub and GitLab reuse paths.

## Decisions + authorization

Blockers: None
Handoff: Approval
Decisions:
- Prevention first: it removes the whole round. Text: the target is the PR's destination that the user asked for; a delegated builder told not to merge still writes it; who merges goes in the brief.
- Reuse only CI. The review is not carried: `authorize_merge` reads that one word, so the review is the one proof that reads the edited lines (a delta round of a plan line). The local check needs no reuse: under a CI-owned base the local Complete check already leaves the heavy gates to CI (the load fix), and under "local" the push spare already covers an unchanged code tree only by exact commit (kept).
- CI reuse condition (all must hold): a `pull_request` `synchronize` event; the event's `after` head has one parent, the event's `before`; `git diff before after` (the workflow fetches full history, `fetch-depth: 0`) touches one plan file and only lines that start with `Delivery target:` or `Authority:`; the event's base SHA is an ancestor of `before`, so the merge commit CI tested held the same code; and `before`'s required checks passed (`shipping._checks`, `completed_only`). Then `reused_pull_request` returns `before`, CI prints the reused head and skips the gates through the existing `proven` output; every required job still starts and reports.
- Calls: local git only, plus one GitHub check-runs call for `before`; the condition reads the event file first and stops at the first failed part, so other PR updates add no call.
- GitLab: same condition on merge request pipelines if `gitlab_tools` can read the previous MR head pipeline in one call; else a stated limit.
- Route: the coordinator thread that holds the user's words makes the promotion commit and runs the merge; HE Ship and the trello-coordinator skill say so.

## Acceptance + steps

- [ ] A commit that changes only the `Delivery target` and `Authority` lines of one plan, on top of a head whose required checks passed, reuses that CI pass → `tests/test_ci_reuse_delivery.py::test_a_delivery_line_commit_reuses_the_passed_parent` (new).
- [ ] Any other change in that commit, a second parent, a failed or missing parent run, or a base tip that is not an ancestor runs the checks again → `tests/test_ci_reuse_delivery.py::test_any_other_change_runs_the_checks_again` (new).
- [ ] The plan template and HE Ship say the target is the destination the user asked for → `tests/test_skill_links.py::test_distributed_skill_links_resolve` passes; Reader + one Claude and one Codex judged case before the first review.
- [ ] The thread that holds the user's words makes the promotion commit → N/A — rule text in HE Ship and the trello-coordinator skill; judged case above.
- [ ] No hook gets slower → `tests/test_gate_speed.py::test_stop_with_nothing_changed_loads_no_network_module` passes.

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --quick --base origin/develop --plan-stage Draft` on this branch (develop c9f314d4a plus the load fix commits): exit 0.
Execution: Joins the load fix branch after its builder reports: one PR, one CI round, one release (both edit `checks.md`).

## Risks + recovery

A reused CI pass could hide a fault the delivery edit brings → the edit can change only two plan lines, which no gate tests; the review still reads them. Recovery: revert the commit.

## ux_reference

N/A — no screen.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey; tests drive the CI reuse with a fixture repository and a recorded event file.
Real service: N/A — GitHub API calls are faked in tests; the first real promotion after release is the live proof.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
