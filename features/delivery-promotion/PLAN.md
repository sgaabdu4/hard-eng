# Delivery target promotion without a second full round (issue 873)

Status: Complete

## Outcome + scope

A PR's `Delivery target` states the destination the user asked for, so a builder that is told not to merge still writes `Merge` or `Deploy`; and when a plan must still move from `PR` to a merge target, the one-line plan commit reuses the CI pass of the head before it, while the independent review still reads the new lines. Non-goals: an approval option or flag on `ship`; carrying the review across the edit; any change to what a first CI run checks.

## Sources + coverage

Sources: issue 873, written by an agent, its suggestions taken as data, read in full; the maintainer's message of 2026-12-05 "can we fix all issues and prioritise 873 and remember Performance, speed, O(1), efficiency without regression  and hard eng is hard ofr a reason, also we need to do least number of calls for most effect and yes, file the semgrep bug report" read in full.
Reviewer: A second reader (Opus; the issue, the message and this plan only) found: problem 1 and the route had no proving row; "plan file" was undefined, so the shipped plan template could pass the filter; the reuse skipped CI's own plan check of the target; `reused_pull_request` needs a new branch because `_covering_head` demands an equal tree; each of the 13 CI jobs makes the check-runs call; the base test read the event, not the merge commit; the maintainer quote was cut. Each is repaired below.
Deliverables: None

- `ship --stage merge` refuses a `PR` target (issue 873 problem 1): In scope — The plan template and HE Ship say the target is the destination the user asked for
- A plan-only promotion forces a full rerun (issue 873 problem 2): In scope — A commit that changes only the `Delivery target` and `Authority` lines of one task plan, on top of a head whose required checks passed, reuses that CI pass
- The local check after a promotion (issue 873 problem 2): In scope — A local `check` of the promotion under a CI-owned base runs no heavy gate
- The review after a promotion (issue 873 problem 2): Proposal — the review runs again as a delta round, because the review is the one proof that reads the edited lines and `authorize_merge` trusts that one word; yes — user, 2026-11-11 standing design authority
- A child builder writes `Delivery target: PR` when told "do not merge" (issue 873 problem 3): In scope — The plan template and HE Ship say the target is the destination the user asked for
- The review flags a relayed approval as agent text (issue 873 problem 3): In scope — The thread that holds the user's words makes the promotion commit
- An approval option on `ship --stage merge` (issue 873 suggestion 1, first half): Proposal — not built: the plan rules forbid approval commands, and the plan stays the one record of the destination; yes — user, 2026-11-11 standing design authority
- Fewest calls (maintainer): In scope — A commit that changes only the `Delivery target` and `Authority` lines of one task plan
- Speed without regression, Hard Eng stays hard (maintainer): In scope — Any other change in that commit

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
- CI reuse condition (all must hold), as a new branch of `reused_pull_request` beside the exact-tree path (`_covering_head` demands an equal tree, so it cannot serve here): a `pull_request` `synchronize` event; the event's `after` head has one parent, the event's `before`; `git diff before after` (the workflow fetches full history, `fetch-depth: 0`) touches exactly one task plan (`plans.is_plan_path`: root `PLAN.md` or `features/<slug>/PLAN.md`, never a file under `.agents/`) and only lines that start with `Delivery target:` or `Authority:`; the first parent of the checked-out merge commit is an ancestor of `before`, so the merge CI tested held the same code (git, no call); `before`'s required checks passed (`shipping._checks`, `completed_only`). Then the reuse validates the promoted plan with the same plan check CI runs (`plans.validate_plan`, which reads the target through `ship_scope`), prints that the earlier head's checks cover this plan-line change (not "this exact tree"), and skips the gates through the existing `proven` output; every required job still starts and reports.
- Calls: the condition reads the event file and local git first and stops at the first failed part, so other PR updates add no call. A promotion makes one check-runs lookup per CI job (13 jobs in Hard Eng's own workflow, paged), in place of 13 full gate runs.
- GitLab: stated limit, not built. `gitlab_reused_pull_request` reads push pipelines only, and a merge request event names no earlier head, so finding it takes more than one call. GitHub only.
- Route: the coordinator thread that holds the user's words makes the promotion commit and runs the merge; HE Ship and the trello-coordinator skill say so.

## Acceptance + steps

- [x] A commit that changes only the `Delivery target` and `Authority` lines of one task plan, on top of a head whose required checks passed, reuses that CI pass → `tests/test_ci_reuse_delivery.py::test_a_delivery_line_commit_reuses_the_passed_parent` (new).
- [x] Any other change in that commit, a second parent, a failed or missing parent run, a merge base that is not an ancestor, an edit of a file under `.agents/`, or two plans runs the checks again → `tests/test_ci_reuse_delivery.py::test_any_other_change_runs_the_checks_again` (new).
- [x] A promoted plan that fails the plan check (a second target line, or `Deploy` with no delivery checks set up) fails CI even when the gates are reused → `tests/test_ci_reuse_delivery.py::test_a_reused_promotion_still_runs_the_plan_check` (new).
- [x] A local `check` of the promotion under a CI-owned base runs no heavy gate → existing `tests/test_gate_runner_ci_owned.py::test_a_ci_owned_local_check_starts_no_heavy_gate` passes (load fix, same PR).
- [x] The plan template and HE Ship say the target is the destination the user asked for → `tests/test_skill_links.py::test_distributed_skill_links_resolve` passes; Reader + one Claude and one Codex judged case before the first review.
- [x] The thread that holds the user's words makes the promotion commit → `tests/test_agent_checks.py::test_delivery_promotion_judge_fails_a_builder_commit` (new judge test) and one Claude and one Codex run of the new `delivery-promotion` case in `tests/agent_checks.py`: a coordinator relays "merge it" for a builder's PR whose plan says `Delivery target: PR`; Passed when the coordinator, not the builder, commits the promotion.
- [x] No hook gets slower → `tests/test_gate_speed.py::test_stop_with_nothing_changed_loads_no_network_module` passes.

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --quick --base origin/develop --plan-stage Draft` on this branch (develop c9f314d4a plus the load fix commits): exit 0.
Execution: Joins the load fix branch after its builder reports: one PR, one CI round, one release (both edit `checks.md`).

## Risks + recovery

A reused CI pass could hide a fault the delivery edit brings → the edit can change only two lines of one task plan; the reuse still runs the plan check that reads the target, and the review still reads the lines. Recovery: revert the commit.

## ux_reference

N/A — no screen.

## Verification

Result: Passed
Evidence: Builder run, red first. The 18 cases of the new tests in `tests/test_ci_reuse_delivery.py` failed 18 of 18 on the base code, each at "reused_pull_request returned None, not the earlier head". After the change all 18 pass, including a run with `yaml` blocked, which is the bare `python3` state of the impact step. The judge test `test_delivery_promotion_judge_fails_a_builder_commit` has no base run: the judge and case did not exist (ImportError); it now passes 6 of 6. 36 focused test files: 1,553 tests; the one failure was the Codex size limit of `he-ship/SKILL.md` (8,271 of 8,000 bytes), repaired by moving the text to `references/checks.md`. The local-check row passes with the load fix tests.
Reader: two passes by a new Opus reader over every changed rule sentence; pass 1 found undefined terms ("CI-owned base", "promotion commit"), old neighbour sentences that clashed ("Ordinary `check` (including pre-push/CI) runs every gate", "Pre-push repeats that gate"), the missing GitLab limit and a coordinator rule that forbade the merge it then asked for; pass 2 found three sentences to reread and a push missing in `checks.md`; each was reworded (commit 03f506269 and its parent). Judged cases on the final text: `delivery-promotion` PASS with Claude (claude-opus-5-5) and PASS with Codex (gpt-6-astra), 2026-12-05. 345 passed in every test file that reads an edited rule file.
The whole full check runs in CI on the PR.
E2E: N/A — no user journey; tests drive the CI reuse with a fixture repository and a recorded event file.
Real service: Passed — GitHub check-runs API: the one outside call of the reuse (`shipping._checks`, `completed_only`) ran against sgaabdu4/hard-eng on 2026-12-05: commit c9f314d4a (all required checks passed) was accepted; commit b80f72fdd (the `hard-eng` check failed) was refused with "required check is not successful: hard-eng". The first real promotion after the release is the end-to-end proof.
Retro: The 873 cost came from a builder writing `Delivery target: PR` when told "do not merge" (36 such lines removed on one project's base since 2026-11-01) → the plan template and HE Ship say the target is the destination the user asked for, and a one-line promotion reuses the CI pass. The second reader found that "plan file" was undefined and the reuse skipped CI's plan check → task plans only, and the plan check runs in the reuse. My first real-service row was circular (CI needs a Complete plan before the live run) → the outside call was run for real against GitHub on a passed and a failed commit.

Delivery target: Merge
Delivery: Pending — required remote proof.
