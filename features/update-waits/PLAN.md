# Work and a Hard Eng update do not wait for each other (#1224, #1441)

Status: Ready

## Outcome + scope

`ship` lets a task pull request go on with the installed release when an open, proven update pull request already brings the newer release and no check of it failed. A repair for the shipping base also ships first when the update comes as a failing join of the default branch. An update branch whose own pull request is merged is finished work, whatever branch took it and whatever changed later. Non-goals: a change of what proves an update, a change of `update-pr`, a new option, and each part that the coverage list puts off.
Journeys: N/A — Hard Eng has no app screens; an agent reads printed lines of a command.

## Sources + coverage

Sources: issue #1224 with its comments, read in full; issue #1441 with its comments, read in full
Reviewer: Not run — the task order of this branch allows no second reader; the coordinator reviews the branch.
Deliverables: None

- #1224, "`ship` accepts the installed release when the only newer release is still in an open update PR": In scope — a task PR or MR ships with the installed release while a proven update PR or MR with the newer release is open and no check of it failed
- #1224, "or else take the update as part of the same run": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the issue names it as the other choice, and the first one is built.
- #1224, "each finding line names where its fix goes": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); it changes the lines of the debt judge and no wait between two pull requests.
- #1224, "A project test that pins the content of a file that Hard Eng owns": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); it changes the text of a refused push and no wait between two pull requests.
- #1441, "the repair-first rule also accepts a failing join pull request into the shipping base as the failing update": In scope — a repair PR or MR ships ahead of a failing join that brings the newer release into the shipping base
- #1441, "When the update branch's own PR is merged, never call it unfinished work": In scope — an update branch whose PR or MR is merged counts as landed, also after a later change of a merged file
- #1441, "against each long-lived remote branch the project ships to": In scope — an update branch whose PR or MR is merged into a third branch counts as landed
- #1441, "on a join or update PR, judge freshness at the merge-base date": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the freshness gate already uses that date for a join. The merge base of a join is the tip of the shipping base that it merged, so an earlier date would make the check weaker.
- #1441, "On a mismatch they print a fault with both values": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); each run with no fault would start one more Git process. Issue #1484 holds this part.

## Repository context

Owners: `.hooks/update.py` (`freshness_notice`, the one place where `ship` refuses for an older release), `.hooks/update_notices.py` (the proof of an update pull request and the repair-first rule), `.hooks/gitlab_tools.py` (the same reads on GitLab), `.hooks/ship_record.py` (what a join is), `.hooks/update_runner.py`, `.hooks/update_checkout.py` and `.hooks/update_pr.py` (the three refusals for an update branch that has not landed).
New module: `.hooks/update_carriers.py` answers one question: which open or merged pull request already carries the update. `update_notices.py` (984 lines), `update_checkout.py` (989), `update_runner.py` (990) and `update_pr.py` (982) have no room for it.
Same cause: the repair-first rule came with #1298 and looked only for a failing `hard-eng/update` pull request; #1747 added the default branch to the question "did the update land" and left the merged pull request itself out. Searched `.hooks/` for `stale_error(` and `landed_on_default(`: one refusal of `ship`, and four calls before a refusal of the updater.
Single source: the proof of an update stays `_verified_update_tree`; what a join is stays in `ship_record.py`; the steps after the merge have one text, `after_merge_steps`.

## Decisions + authorization

Blockers: None
Authority: Autonomous — the maintainer ordered the open issues of this repository to be fixed and left design choices to the builder. Scope: local commits on one branch; no push.

- Decision, an open update, a closed table. The update pull request must pass the whole proof of the repair-first rule: same repository, only files that the update wrote, built on the present tip of the shipping base, and a task pull request into the same base. (1) Its release is the one that `ship` misses, or the newest one, and its checks run or passed → `ship` goes on and prints a note. (2) A check failed, was cancelled, or a required one was skipped → only the old repair-first rule decides. (3) Any other release → refused. (4) No such pull request, no proof, or no answer of the forge → refused. (5) An update runs in the background → refused, as before.
- Decision: an update pull request that is behind the shipping base is no proof. So after each merge the next task pull request needs one run of `update-pr`, which also merges a passing update. An update can then not wait for ever behind other work.
- Decision, a join, a closed table. (1) An open pull request of this repository into the shipping base holds the tip of the default branch and the tip of the shipping base, adds no commit of its own, holds the `.hooks` folder of the default branch unchanged, that folder has the release that `ship` misses or the newest one, each required check has a result, and one check failed → the repair ships first. (2) Its checks run or passed → refused: a passing join is the update, so it merges first. (3) Any other join → refused.
- Decision: a pull request whose head is the default branch itself never holds the tip of the shipping base, so it opens no way out. A side branch that joins both does.
- Decision: "the pull request is merged" is asked of the forge only right before a refusal. Proof is a merged pull request of this repository from `hard-eng/update` whose head is the tip of the branch or holds it. A commit made after the merge is on no such head, so it still stops the updater.
- Decision: an update on its way asks the forge nothing. Such a branch holds a release that the shipping base lacks and only commits of the update and of its debt record; `update-pr` publishes it, so the old text is true. `tests/test_update_run_cost.py` counts each process of that run.

- Each stop that must still stop, with its proof, is the second list below.

## Acceptance + steps

- [ ] Regression: `ship` refused a task pull request while a proven update pull request was open and healthy → `tests/test_update_carriers.py::test_a_task_ships_while_a_proven_update_is_open_and_no_check_failed`. The fix changes `.hooks/update.py`, `.hooks/update_carriers.py` and `.hooks/update_notices.py`.
- [ ] Regression: a repair waited for the join that waited for the repair → `tests/test_update_join_carrier.py::test_a_repair_ships_ahead_of_a_failing_join_that_brings_the_release`. The fix changes `.hooks/gitlab_tools.py`, `.hooks/update_carriers.py` and `.hooks/update_notices.py`.
- [ ] Regression: a merged update was called unfinished work → `tests/test_update_merged_request.py::test_a_merged_update_lets_the_next_update_build_and_publish`. The fix changes `.hooks/gitlab_tools.py`, `.hooks/update_carriers.py`, `.hooks/update_checkout.py`, `.hooks/update_pr.py` and `.hooks/update_runner.py`.
- [ ] Logic: a task PR or MR ships with the installed release while a proven update PR or MR with the newer release is open and no check of it failed → `tests/test_update_carriers.py::test_a_task_ships_while_a_proven_update_is_open_and_no_check_failed`
- [ ] Logic: the printed step after the merge brings the update onto the new base → `tests/test_update_base.py::test_update_pr_after_a_fix_on_the_base_builds_the_update_on_that_fix`
- [ ] Logic: a repair PR or MR ships ahead of a failing join that brings the newer release into the shipping base → `tests/test_update_join_carrier.py::test_a_repair_ships_ahead_of_a_failing_join_that_brings_the_release`
- [ ] Logic: after the repair merges, the printed step leaves the join a join on the new base → `tests/test_update_join_carrier.py::test_the_printed_step_keeps_the_join_a_join_that_holds_the_repair`
- [ ] Logic: an update branch whose PR or MR is merged counts as landed, also after a later change of a merged file → `tests/test_update_merged_request.py::test_a_merged_update_lets_the_next_update_build_and_publish`
- [ ] Logic: an update branch whose PR or MR is merged into a third branch counts as landed → `tests/test_update_merged_request.py::test_a_merged_update_lets_the_next_update_build_and_publish`

Stops that must still stop:

- [ ] Logic: no open update → `tests/test_ship_freshness.py::test_shipping_with_a_release_before_the_pr_opened_names_the_update_pr_step`
- [ ] Logic: an open update that lacks the proof, that holds another release, that is behind the base, or whose required check was cancelled or skipped → `tests/test_update_carriers.py::test_an_open_update_that_is_not_proven_or_not_healthy_still_refuses`
- [ ] Logic: an update that fails where the base passes → `tests/test_ship_freshness.py::test_shipping_still_refuses_when_the_update_pr_fails_a_check_the_base_passes`
- [ ] Logic: a task from a fork, from the update branch or into another base → `tests/test_update_carriers.py::test_a_task_that_is_not_own_work_into_the_base_still_refuses`
- [ ] Logic: an update that runs in the background, and a forge that gives no answer → `tests/test_update_carriers.py::test_a_running_update_or_a_silent_forge_still_refuses`
- [ ] Logic: a join that is healthy, that has work of its own, an edited `.hooks` folder or another release, that is behind a branch, that comes from a fork, or that lacks a check result → `tests/test_update_join_carrier.py::test_a_join_that_is_no_failing_carrier_still_refuses`
- [ ] Logic: the review and each gate of the task still run after the note → `tests/test_update_carriers.py::test_the_review_still_runs_after_the_note`
- [ ] Logic: an update branch with a commit after the merge, a closed pull request, a merged one of a fork, and a forge that gives no answer → `tests/test_update_merged_request.py::test_an_update_that_no_merged_request_holds_is_still_unfinished`
- [ ] Logic: an open update that closed or got another head after it was listed → `tests/test_update_carriers.py::test_an_update_that_closed_or_moved_since_the_list_still_refuses`
- [ ] Logic: an MR that is closed or comes from another project → `tests/test_update_merged_request.py::test_a_merged_request_of_this_gitlab_project_counts`
- [ ] Logic: an update on its way starts no added process and no request → `tests/test_update_merged_request.py::test_an_update_on_its_way_asks_the_forge_nothing_about_a_merge`, `tests/test_update_run_cost.py::test_a_run_that_refuses_nothing_costs_what_it_cost_before`
- [ ] Logic: an edit in the worktree of a merged update stays → `tests/test_update_merged_request.py::test_an_edit_in_the_worktree_of_a_merged_update_is_kept`

## Baseline + execution

Result: Passed
Evidence: on the starting code `check --static` ends with exit 0, and `tests/test_base_blocked.py`, `tests/test_base_blocked_guards.py`, `tests/test_ship_freshness.py`, `tests/test_update_base.py` and `tests/test_update_freshness.py` pass (171 tests).
Execution: one builder. Order: this plan, then the three failing tests, then the three fixes, because the fixes share one new module, then the rule text.

## Risks + recovery

- Existing tests: no expected value changes. `tests/test_base_blocked.py` and `tests/test_base_blocked_guards.py` hold the repair-first rule, which stays as it is.
- Cost: every new read runs only after `ship` or the updater would have refused. No Stop, pre-push, session or guard entry runs one of them.
- Limit: when the open update holds a release between the missed one and the newest one, `ship` still refuses; one run of `update-pr` renews it.
- Limit: an update that a third branch took by squash, with no commit of a person on it, keeps the old text; its step, `update-pr`, opens it into the shipping base.
- Limit: a join gets no way out while its checks run again.
- Recovery: revert the fix commit; no stored state changes.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey; the printed lines are proved by runs of `ship` and of the updater in the test files above.
Real service: N/A — the tests use the GitHub and GitLab doubles of this repository; no new kind of request is sent.
AI calls: N/A — none.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
