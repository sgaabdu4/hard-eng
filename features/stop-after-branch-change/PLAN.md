# Stop after a move to another branch, and the words when no quick check ran (#1713, #1734)

Status: Ready

## Outcome + scope

After a move to another branch in one session, the Stop check compares with the branch point of the new branch and not with a commit of the old one, so its counts are true. When no quick check applies to a small change, Stop says that and does not say that quick checks passed. Non-goals: which files count as the session's own work, and a stored commit that Git has removed.
Journeys: N/A — no person uses a screen here; the text goes to an agent and its session log.

## Sources + coverage

Sources: issue #1713 with its two comments, read in full; issue #1734, read in full
Reviewer: [TODO]
Deliverables: None

- #1713, the check compares with a commit of the old branch: In scope — after a move to a new branch the check gets the branch point of that branch, also with no commit on it yet
- #1713 comment, "only when the branch changed and the stored commit is not part of the new branch": In scope — an amend, a reset, more commits, or a visit to another branch and back keep the stored commit as the base
- #1713 comment, a commit that was replayed on the new branch: In scope — a commit of before the session that was replayed on the new branch does not count as new
- #1713 comment, "What the session itself wrote stays as today": In scope — after a move to a new branch the check gets the branch point of that branch, also with no commit on it yet
- #1713, "No added Git start in a run where they are equal": In scope — a Stop whose stored commit is on the branch starts no more Git processes than before
- #1713 suggestion, "say so in one line": Proposal — on "say so in one line", the changed base is not announced: the count is right and nobody has to act; yes — user, handover of 23 Dec 2026, section 2: "Decide design questions yourself."
- #1713 comment, the third case, a stored commit that Git removed: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1734, the sentence with 0 gates: In scope — a small change that no quick gate reads gets the words "no quick check applies to this change"

## Repository context

Owners: `.hooks/agent_hooks.py` (`session_scope`: the base of a session; `checked_changes`: the words after a pass); `.hooks/session_branch.py` (new: the base after a move to another branch); `.hooks/plans.py` (the sentences)
Same cause: #1713 had two earlier tries, which its comments name; both also changed which files count as the session's work and made a Stop block that passes today. This change leaves those files as they are.
Single source: the base that a check gets has one owner, `session_scope`. The words of a pass have one owner, `plans.py`. Paths searched for other copies: `.hooks`, `.agents`, `tests`, `README.md`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's handover of 23 Dec 2026 orders the open issues, their review and their merge into `develop`, and says "Decide design questions yourself".
Decision: only the base of the check changes. The list of files that the session changed is still read against the stored commit.
Decision: the move is read from the log of `HEAD` that Git keeps: the branch at the stored commit and the branch now have different names. With no log, or with the same name, the stored commit stays.
Decision: from the point where the two branches part, each first commit that is a copy of a commit of the old branch moves the base up. So a finding that such a copy brings is not new.

## Acceptance + steps

- [ ] Regression: a session starts on a branch with unpushed work and moves to a new branch from the remote base; the Stop check runs against the remote base → `tests/test_stop_branch_change.py::test_the_check_after_a_move_to_a_new_branch_runs_against_its_branch_point`; fixed files `.hooks/agent_hooks.py` and `.hooks/session_branch.py`
- [ ] Logic: after a move to a new branch the check gets the branch point of that branch, also with no commit on it yet (#1713) → `tests/test_stop_branch_change.py::test_the_check_after_a_move_to_a_new_branch_runs_against_its_branch_point`
- [ ] Logic: an amend, a reset, more commits, or a visit to another branch and back keep the stored commit as the base (#1713) → `tests/test_stop_branch_change.py::test_the_stored_commit_stays_the_base_when_the_branch_did_not_change`
- [ ] Logic: a commit of before the session that was replayed on the new branch does not count as new (#1713) → `tests/test_stop_branch_change.py::test_a_replayed_commit_is_part_of_the_base`
- [ ] Logic: a Stop whose stored commit is on the branch starts no more Git processes than before (#1713) → `tests/test_stop_checks.py::test_the_base_search_asks_git_one_time_at_the_branch_point`
- [ ] Logic: a small change that no quick gate reads gets the words "no quick check applies to this change" (#1734) → `tests/test_stop_branch_change.py::test_a_small_change_that_no_quick_gate_reads_is_not_called_passed`

## Baseline + execution

Result: Pending
Evidence: Pending
Execution: One builder. Order: this plan, the red tests, the fixes, the results. A new session with no context reviews through `challenge`. The change stands on the group that holds #999, #1788 and #1790.

## Risks + recovery

- Cost: a Stop whose stored commit is on the branch starts the same Git processes as before. After a move to another branch it starts two more, `git reflog` and `git log`.
- Limit: a new branch that starts at the stored commit and then amends that commit counts as a move. The check then judges the whole amended commit.
- Limit: a project with no remote keeps the stored commit, as before.
- Limit: the files of the old branch still count as changed files of the session. They can start a check, but its result is right.
- Existing tests: `tests/test_stop_checks.py` reads a third value from `session_scope`; its expected bases do not change.
- Recovery: revert the fix commits. No stored file changes its form.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Pending — the build has not run.
E2E: N/A — no user journey; the tests run the Stop function in a real Git repository.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — the product calls no model.

Delivery target: Merge
Delivery: Pending — the CI run of the pull request.
