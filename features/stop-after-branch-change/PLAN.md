# Stop after a move to another branch, and the words when no quick check ran (#1713, #1734)

Status: Complete

## Outcome + scope

After a move to another branch in one session, the Stop check compares with the branch point of the new branch and not with a commit of the old one, so its counts are true. When no quick check applies to a small change, Stop says that and does not say that quick checks passed. Non-goals: which files count as the session's own work, and a stored commit that Git has removed.
Journeys: N/A — no person uses a screen here; the text goes to an agent and its session log.

## Sources + coverage

Sources: issue #1713 with its two comments, read in full; issue #1734, read in full
Reviewer: a second reader read the issues, this plan and the first form of the fix, and ran about 40 Git histories. Repaired: the first form followed the branch names and the copied commits, and it stopped a merge, a squash, an amend before a new branch, and a copy after an own commit, which all pass today. The rule now reads the files. Also repaired: a crash on a commit subject that is no UTF-8, a wrong base with signed commits, three moves that still gave the false count, and limits that this plan did not name. A third reader ran 71 histories on the second form. Repaired: old files that are now untracked, an old file with a new name, a branch and a stored commit that part at two commits or at a commit that is not pushed, and four false sentences of this plan. A fourth, fresh reader compared the base before and after the fix in 196 random Git histories: 102 false counts are gone, no history that passed is stopped, and no fault is lost. It found one test that did not prove its row, repaired, and the two limits about shared boilerplate and a second Stop.
Deliverables: None

- #1713, the check compares with a commit of the old branch: In scope — after a move to a new branch the check gets the branch point of that branch, also with no commit on it yet
- #1713 comment, "only when the branch changed and the stored commit is not part of the new branch": In scope — while the branch holds work of the stored side (more commits, an amend, a squash, a merge, a copied commit), the stored commit stays the base
- #1713 comment, a commit that was replayed on the new branch: In scope — while the branch holds work of the stored side (more commits, an amend, a squash, a merge, a copied commit), the stored commit stays the base
- #1713 comment, "What the session itself wrote stays as today": In scope — after a move to a new branch the check gets the branch point of that branch, also with no commit on it yet
- #1713, "No added Git start in a run where they are equal": In scope — a Stop whose stored commit is on the first-parent line of the branch starts no more Git processes than before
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
Decision: the rule reads files and not branch names. The base becomes the newest pushed commit of the branch only when the branch and the stored commit part there, and the checkout holds nothing that the stored side made after it: no such file differs from that commit, is untracked, or came back under a new name. In each other case the stored commit stays, as before.
Decision: a reset to the pushed commit on the same branch also gets the pushed commit. A reset to an unpushed commit keeps the stored one, so a finding that comes back is still reported.

## Acceptance + steps

- [x] Regression: a session starts on a branch with unpushed work and moves to a new branch from the remote base; the Stop check runs against the remote base → `tests/test_stop_branch_change.py::test_the_check_after_a_move_to_a_new_branch_runs_against_its_branch_point`; fixed file `.hooks/agent_hooks.py`, with the new `.hooks/session_branch.py`
- [x] Logic: after a move to a new branch the check gets the branch point of that branch, also with no commit on it yet (#1713) → `tests/test_stop_branch_change.py::test_the_check_after_a_move_to_a_new_branch_runs_against_its_branch_point`
- [x] Logic: while the branch holds work of the stored side (more commits, an amend, a squash, a merge, a copied commit), the stored commit stays the base (#1713) → `tests/test_stop_branch_change.py::test_the_stored_commit_stays_the_base_while_the_branch_holds_work_of_it`
- [x] Logic: a branch that was reset, made again under the same name, or has no log gets the branch point (#1713) → `tests/test_stop_branch_change.py::test_a_branch_that_holds_nothing_of_the_stored_side_gets_the_branch_point`
- [x] Logic: a rename on the old branch does not keep the stored commit after a move away (#1713) → `tests/test_stop_branch_change.py::test_a_new_branch_after_a_rename_on_the_old_one_gets_the_branch_point`
- [x] Logic: a Stop whose stored commit is on the first-parent line of the branch starts no more Git processes than before (#1713) → `tests/test_stop_checks.py::test_the_base_search_asks_git_one_time_at_the_branch_point`
- [x] Logic: a small change that no quick gate reads gets the words "no quick check applies to this change" (#1734) → `tests/test_stop_branch_change.py::test_a_small_change_that_no_quick_gate_reads_is_not_called_passed`

## Baseline + execution

Result: Passed
Evidence: On `60ac003be`, the tests for the move to a new branch and for 0 gates fail.
Execution: One builder. Order: this plan, the red tests, the fixes, the results. A new session with no context reviews through `challenge`. The change stands on #1790, which has landed.

## Risks + recovery

- Cost: a Stop whose stored commit is on the first-parent line of the branch starts the same Git processes as before. Else it starts one to four more: `git merge-base` and up to three `git diff`. A reader measured 282 ms and not 115 ms in a clone of this repository, on a form with one `git diff` less.
- Limit: the false count stays when the new branch changes a file that the old branch also changed, or holds only a part of the old work. The stored commit is then the base, as before. A new session ends it. The same holds when the old branch moved a submodule, because `git switch` leaves its folder as it is.
- Limit: old text that is moved by hand to a file with another name, so that Git sees no rename, counts as new after a move. It did not before.
- Limit: when the remote base moved on and the new branch starts there, the base is the new remote base, as before. A copied commit counts as new work there.
- Limit: a project with no remote keeps the stored commit, as before.
- Limit: the files of the old branch still count as changed files of the session. They can start a check that would not run in a new session.
- Limit: the false count also stays when the new branch adds a file that Git finds similar to a file of the old branch, such as one with the same long header.
- Limit: a second Stop with no further edit still says "unchanged since last passing check" when the first one had no quick check.
- Limit: when only an install gate ran, Stop still says that quick checks passed.
- Existing tests: `tests/test_stop_checks.py` gives and gets the longer answer of `session_scope`; its expected bases do not change. Two of its tests run a project with no quick gate, so they expect the new words.
- Recovery: revert the fix commits. No stored file changes its form.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: Each red test failed on the tree before its fix (`red_proof.py` against `60ac003be`: `bad: 0`). The 48 test files that name the Stop code gave 2157 passed and 5 failed there. The 5 are faults of the build machine: two in `tests/test_file_watcher.py`, one in `tests/test_swift.py` (no Swift there), one in `tests/test_challenge_host.py` (it runs as root) and `tests/test_gate_speed.py::test_stop_with_nothing_changed_starts_no_more_git_commands_than_before`; each also fails without this change. A script ran the Stop function over 68 Git histories before and after the fix: 18 moves away no longer count old work as new, one move with a real new fault names only that fault, and no history that passed before is stopped now. `hook_work.py --base 60ac003be`: for all five entries the counts are not above the base and the CPU is inside the control band. On `1e9c5b137`: `check --static`, `check --quick` and the tests of both Stop files pass. `check --shard rest` fails on `source-freshness` (this machine may not read other repositories) and on `secrets-history` (a commit of another branch in the same Git folder; the commits of this branch hold no finding). Not run: the whole test suite, and an agent's reaction to the new words. The independent review through `challenge` is still owed.
E2E: N/A — no user journey; the tests run the Stop function in a real Git repository.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — the product calls no model.
Retro: two forms of the base rule gave a wrong base in histories that their tests did not hold → `tests/test_stop_branch_change.py::test_the_stored_commit_stays_the_base_while_the_branch_holds_work_of_it`, which now runs those histories. A function got too many branches → the `complexity` gate, which refused it.

Delivery target: Merge
Delivery: Pending — the CI run of the pull request.
