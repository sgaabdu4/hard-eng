# Work and a Hard Eng update do not wait for each other (#1224, #1441)

Status: Complete

## Outcome + scope

`ship` lets a task pull request go on with the installed release when an open, proven update pull request already brings the newer release and no check of it failed. A repair for the shipping base also ships first when the update comes as a failing join of the default branch. An update branch whose own pull request is merged is finished work, also when a third branch took it and when a merged file changed later; the coverage list names the one case that stays open. One wait stays too: a merge into the shipping base leaves the open update behind, so the next task pull request needs one run of `update-pr` first. Non-goals: a change of what proves an update, a new step of `update-pr` (it only stops to refuse a merged update branch), a new option, and each part that the coverage list puts off.
Journeys: N/A — Hard Eng has no app screens; an agent reads printed lines of a command.

## Sources + coverage

Sources: issue #1224 with its comments, read in full; issue #1441 with its comments, read in full
Reviewer: A second reader read only the two issues and this plan. It found four parts of #1441 with no row; wrong or too broad words on the freshness date, on "counts as landed", on the step `update-pr`, on a join from the default branch, on the fallback of #1224 and on the origin of the repair-first rule; rules with no source (the GitLab half, one printed step and most of the stops); and nine places that had to be read twice. Each point is repaired: a row, a corrected sentence or the label "decision of the builder".
Deliverables: None

- #1224, "`ship` accepts the installed release when the only newer release is still in an open update PR": In scope — a task PR or MR ships with the installed release while a proven update PR or MR with the newer release is open and no check of it failed
- #1224, "or else take the update as part of the same run": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the issue words it as the fallback for a `ship` that does not accept the installed release. `ship` now accepts it, so the fallback is not built.
- #1224, "each finding line names where its fix goes": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); it changes the lines of the debt judge and no wait between two pull requests.
- #1224, "A project test that pins the content of a file that Hard Eng owns": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); it changes the text of a refused push and no wait between two pull requests.
- #1441, "the repair-first rule also accepts a failing join pull request into the shipping base as the failing update", a join from a side branch: In scope — a repair PR or MR ships ahead of a failing join that brings the newer release into the shipping base
- #1441, the same sentence, a join whose head is the default branch itself: In scope — a failing pull request from the default branch itself is no join that the repair can ship ahead of
- #1441, "When the update branch's own PR is merged, never call it unfinished work", a branch with a commit of a person: In scope — an update branch with a commit of a person whose PR or MR is merged counts as landed, also after a later change of a merged file
- #1441, the same sentence, a branch with no commit of a person but with its debt record in a commit of its own, merged where neither the shipping base nor the default branch shows its files now: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the updater does not ask the forge in this state, because an update that still waits for its merge looks the same and each run would start more processes. It still says "unfinished work".
- #1441, "When a refusal is still right, the message names the true state and an advice that can work in that state": In scope — a refusal of the update branch names the true state and only a step that works in that state
- #1441, "against each long-lived remote branch the project ships to": In scope — an update branch with a commit of a person whose PR or MR is merged into a third branch counts as landed
- #1441, "on a join or update PR, judge freshness at the merge-base date", a join: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the issue lists it as open, and no test here runs the gate on a join. In the code (`.hooks/freshness.py`) the gate judges each branch on the UTC day of its merge base, a join too; Bun and Poetry use the present time. For a join that holds the tip of the shipping base, that day is the day of the tip. A day before it would judge fewer releases, so the check would be weaker.
- #1441, the same sentence, an update PR: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); an update PR that adds no change of a manifest or a lock file skips the freshness gate (`.hooks/update_gates.py`), so no date decides there. Each other one is judged as a join is.
- #1441, "Or record the stale packages as old findings": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the issue names it as the other choice beside the date. It changes the debt record and no wait between two pull requests.
- #1441, "On a mismatch they print a fault with both values": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); each run with no fault would start one more Git process. No issue holds this part yet.
- #1441, second fault, "an update started from a worktree whose branch still holds skill folders that the base has removed fails": In scope — a worktree behind its base that still holds a removed skill folder gets the update, built from the state of the base
- #1441, last comment, "an update branch with an older release (#1703)": In scope — an update branch with an older release than the base is not published, and the printed steps keep its commits and let the update build again

## Repository context

Owners: `.hooks/update.py` (`freshness_notice`, the one place where `ship` refuses for an older release), `.hooks/update_notices.py` (the proof of an update pull request and the repair-first rule), `.hooks/gitlab_tools.py` (the same reads on GitLab), `.hooks/ship_record.py` (what a join is), `.hooks/update_runner.py`, `.hooks/update_checkout.py` and `.hooks/update_pr.py` (the three refusals for an update branch that has not landed).
New module: `.hooks/update_carriers.py` answers one question: which open or merged pull request already carries the update. `update_notices.py` (984 lines), `update_checkout.py` (989), `update_runner.py` (990) and `update_pr.py` (982) have no room for it.
Same cause: the repair-first rule came with #1260, #1265 and #1307, as #1224 says, and commits for #1298 widened it to GitLab; it looked only for a failing `hard-eng/update` pull request; #1747 added the default branch to the question "did the update land" and left the merged pull request itself out. Searched `.hooks/` for `stale_error(` and `landed_on_default(`: one refusal of `ship`, and four calls before a refusal of the updater.
Single source: the proof of an update stays `_verified_update_tree`; what a join is stays in `ship_record.py`; the steps after the merge have one text, `after_merge_steps`.

## Decisions + authorization

Blockers: None
Authority: Autonomous — the maintainer ordered the open issues of this repository to be fixed and left design choices to the builder. Scope: the builder makes local commits on one branch and does not push; the coordinator does the push and the merge that the delivery target names.

- Decision, an open update, a closed table. The update pull request must pass the whole proof of the repair-first rule: it is of the same repository, holds only files that the update wrote and is built on the present tip of the shipping base. The task pull request must come from another branch of the same repository and go into the same base. (1) Its release is the one that `ship` misses, or the newest one, and its checks run or passed → `ship` goes on and prints a note. (2) A check failed, was cancelled, or a required one was skipped → only the old repair-first rule decides. (3) Any other release → refused. (4) No such pull request, no proof, or no answer of the forge → refused. (5) An update runs in the background → refused, as before.
- Decision: an update pull request that is behind the shipping base is no proof. So after each merge the next task pull request waits for one run of `update-pr`, which builds the update on the new base. It does not wait for the merge of the update. A run that finds passing checks also merges the update, so an update cannot wait for ever behind other work.
- Decision, a join, a closed table. (1) An open pull request of this repository into the shipping base holds the tip of the default branch and the tip of the shipping base, adds no commit of its own, changes in its merge commits only files that had a conflict, has no merge of more than two commits, holds the `.hooks` folder of the default branch unchanged, that folder has the release that `ship` misses or the newest one, each required check has a result, and one check failed → the repair ships first. (2) Its checks run or passed → refused: a passing join is the update, so it merges first. (3) Any other join → refused.
- Decision: a join counts only while its head holds the tip of the shipping base. The default branch itself, as the head, never counts, because the step after the repair would be a merge into it. A side branch that joins both counts.
- Decision: the updater asks the forge "is the pull request merged" only right before a refusal, and not for an update on its way (next decision). Proof is a merged pull request of this repository from `hard-eng/update` whose head is the tip of the branch or holds it. A commit made after the merge is on no such head, so it still stops the updater.
- Decision: an update on its way is a branch that holds a release that the shipping base lacks and only commits of the update and of its debt record. For it the forge gets no question, and the old text stays. The text is true while the update waits for its merge: `update-pr` publishes it. It is not true after a merge into another branch; the coverage list has this case as open. `tests/test_update_run_cost.py` counts each process of that run.

- Decision of the builder, no source states it: each result holds for GitHub and for GitLab, because the repair-first rule that it widens holds for both.

## Acceptance + steps

- [x] Regression: `ship` refused a task pull request while a proven update pull request was open and healthy → `tests/test_update_carriers.py::test_a_task_ships_while_a_proven_update_is_open_and_no_check_failed`. The fix changes `.hooks/update.py`, `.hooks/update_carriers.py` and `.hooks/update_notices.py`.
- [x] Regression: a repair waited for the join that waited for the repair → `tests/test_update_join_carrier.py::test_a_repair_ships_ahead_of_a_failing_join_that_brings_the_release`. The fix changes `.hooks/gitlab_tools.py`, `.hooks/update_carriers.py` and `.hooks/update_notices.py`.
- [x] Regression: a merged update was called unfinished work → `tests/test_update_merged_request.py::test_a_merged_update_lets_the_next_update_build_and_publish`. The fix changes `.hooks/gitlab_tools.py`, `.hooks/update_carriers.py`, `.hooks/update_checkout.py`, `.hooks/update_pr.py` and `.hooks/update_runner.py`.
- [x] Logic: a task PR or MR ships with the installed release while a proven update PR or MR with the newer release is open and no check of it failed (#1224, comment of 16 December; the GitLab half is a decision of the builder) → `tests/test_update_carriers.py::test_a_task_ships_while_a_proven_update_is_open_and_no_check_failed`
- [x] Logic: the printed step after the merge brings the update onto the new base → `tests/test_update_base.py::test_update_pr_after_a_fix_on_the_base_builds_the_update_on_that_fix`
- [x] Logic: a repair PR or MR ships ahead of a failing join that brings the newer release into the shipping base (#1441, first comment; the GitLab half is a decision of the builder) → `tests/test_update_join_carrier.py::test_a_repair_ships_ahead_of_a_failing_join_that_brings_the_release`
- [x] Logic: after the repair merges, the printed step leaves the join a join on the new base (decision of the builder: the step after a repair keeps the join) → `tests/test_update_join_carrier.py::test_the_printed_step_keeps_the_join_a_join_that_holds_the_repair`
- [x] Logic: an update branch with a commit of a person whose PR or MR is merged counts as landed, also after a later change of a merged file (#1441, Suggestion; the GitLab half is a decision of the builder) → `tests/test_update_merged_request.py::test_a_merged_update_lets_the_next_update_build_and_publish`, `tests/test_update_merged_request.py::test_a_merged_request_of_this_gitlab_project_counts`
- [x] Logic: an update branch with a commit of a person whose PR or MR is merged into a third branch counts as landed (#1441, Suggestion; the GitLab half is a decision of the builder) → `tests/test_update_merged_request.py::test_a_merged_update_lets_the_next_update_build_and_publish`, `tests/test_update_merged_request.py::test_a_merged_request_of_this_gitlab_project_counts`

Repaired before this branch; this branch must keep them:

- [x] Logic: a refusal of the update branch names the true state and only a step that works in that state → `tests/test_update_base.py::test_a_refusal_for_a_release_that_the_base_holds_names_only_the_step_that_works`
- [x] Logic: a worktree behind its base that still holds a removed skill folder gets the update, built from the state of the base → `tests/test_update_worktree.py::test_a_worktree_behind_its_base_gets_the_update_built_from_the_base`
- [x] Logic: an update branch with an older release than the base is not published, and the printed steps keep its commits and let the update build again → `tests/test_update_release_order.py::test_an_older_update_with_a_commit_of_a_person_is_not_published`, `tests/test_update_release_order.py::test_the_printed_steps_for_an_older_release_keep_the_commits_and_build_again`

Stops that must still stop. The issues state two of them: the join must fail, and it must hold no commit of its own (#1441, first comment). Each other row is a decision of the builder: it keeps closed what no issue asks to open.

- [x] Logic: no open update → `tests/test_ship_freshness.py::test_shipping_with_a_release_before_the_pr_opened_names_the_update_pr_step`
- [x] Logic: an open update that lacks the proof, that holds another release, that is behind the base, or whose required check was cancelled or skipped → `tests/test_update_carriers.py::test_an_open_update_that_is_not_proven_or_not_healthy_still_refuses`
- [x] Logic: an update that fails where the base passes → `tests/test_ship_freshness.py::test_shipping_still_refuses_when_the_update_pr_fails_a_check_the_base_passes`
- [x] Logic: a task from a fork, from the update branch or into another base → `tests/test_update_carriers.py::test_a_task_that_is_not_own_work_into_the_base_still_refuses`
- [x] Logic: an update that runs in the background, and a forge that gives no answer → `tests/test_update_carriers.py::test_a_running_update_or_a_silent_forge_still_refuses`
- [x] Logic: a join that is healthy, that has work of its own (a commit, or an edit inside a merge commit of a file that had no conflict), an edited `.hooks` folder or another release, that is behind a branch, that comes from a fork, or that lacks a check result → `tests/test_update_join_carrier.py::test_a_join_that_is_no_failing_carrier_still_refuses`
- [x] Logic: a join with a resolved conflict is still a join that the repair can ship ahead of → `tests/test_update_join_carrier.py::test_a_repair_ships_ahead_of_a_failing_join_that_brings_the_release`
- [x] Logic: the review and each gate of the task still run after the note → `tests/test_update_carriers.py::test_the_review_still_runs_after_the_note`
- [x] Logic: an update branch with a commit after the merge, a closed pull request, a merged one of a fork, and a forge that gives no answer → `tests/test_update_merged_request.py::test_an_update_that_no_merged_request_holds_is_still_unfinished`
- [x] Logic: an open update that closed or got another head after it was listed → `tests/test_update_carriers.py::test_an_update_that_closed_or_moved_since_the_list_still_refuses`
- [x] Logic: an MR that is closed or comes from another project is no proof of a merge → `tests/test_update_merged_request.py::test_a_merged_request_of_this_gitlab_project_counts`
- [x] Logic: a failing pull request from the default branch itself is no join that the repair can ship ahead of, also when that branch holds the tip of the shipping base: the step after the repair would be a merge into the default branch and a push to it. A side branch for the join is the way (decision of the builder) → `tests/test_update_join_carrier.py::test_a_join_that_is_no_failing_carrier_still_refuses`
- [x] Logic: an update on its way starts no added process and no request → `tests/test_update_merged_request.py::test_an_update_on_its_way_asks_the_forge_nothing_about_a_merge`, `tests/test_update_run_cost.py::test_a_run_that_refuses_nothing_costs_what_it_cost_before`
- [x] Logic: an edit in the worktree of a merged update stays → `tests/test_update_merged_request.py::test_an_edit_in_the_worktree_of_a_merged_update_is_kept`

## Baseline + execution

Result: Passed
Evidence: on the starting code `check --static` ends with exit 0, and `tests/test_base_blocked.py`, `tests/test_base_blocked_guards.py`, `tests/test_ship_freshness.py`, `tests/test_update_base.py` and `tests/test_update_freshness.py` pass (171 tests).
Execution: one builder. Order: this plan, then the three failing tests, then the three fixes, because the fixes share one new module, then the rule text.

## Risks + recovery

- Existing tests: no expected value changes. `tests/test_base_blocked.py` and `tests/test_base_blocked_guards.py` hold the repair-first rule, which stays as it is.
- Cost: every new read runs only after `ship` or the updater would have refused. No Stop, pre-push, session or guard entry runs one of them.
- Limit: when the open update holds a release between the missed one and the newest one, `ship` still refuses; one run of `update-pr` renews it.
- Limit: a merged update with no commit of a person and with its debt record in a commit of its own keeps the text "unfinished work", when neither the shipping base nor the default branch shows its files. Its step `update-pr` opens a new pull request from the same branch into the shipping base. #1441 says that `update-pr` cannot help after the merge; the new pull request is read from the code, and no test follows it.
- Limit: a join gets no way out while its checks run again.
- Limit: an edit inside a merge commit of a file that had a conflict cannot be told from the resolution, so such a join still counts. A merge that only takes one side of a conflict counts too. No test covers a merge of more than two commits.
- Recovery: revert the fix commit; no stored state changes.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: Final place, 24 Dec 2026: this work stands with 13 other issues in one pull request on the newest develop. Static passes. The rest shard passes except `source-freshness`, which this machine refuses with HTTP 403 and CI runs. Each `Regression:` row of the group failed on the code before its fix and the order check found nothing. The changed test files of the group gave 1,348 passed on that place: 1,328 in one run, and the other 20 after the repair of one import that a group before it had moved. The read-only requests to the real GitHub and GitLab ran on 24 Dec 2026; the line `Real service:` says what they gave.
E2E: N/A — no user journey; the printed lines are proved by runs of `ship` and of the updater in the test files above.
Real service: Passed — GitHub and GitLab: on 24 Dec 2026 the read-only requests that this branch adds ran against the real services. GitHub: an open pull request into develop was named as this task into develop and not into main, its state was pending at its own head and empty at another head, and the merged heads of a branch came back. The list of other open pull requests was empty, and no passed or failed state was seen. GitLab, on a public project: 57 open merge requests into the default branch, one named as the own task and the other 56 as joining, and the merged heads of a merged branch came back.
AI calls: N/A — none.
Retro: three faults on the base branch, each with a failing test now: a task that waited for an open update (#1224) → `tests/test_update_carriers.py`; a repair that waited for the join that needs it, and a merged update that was called unfinished (#1441) → `tests/test_update_join_carrier.py`, `tests/test_update_merged_request.py`. No new rule is needed.

Delivery target: Merge
Delivery: Pending — required remote proof.
