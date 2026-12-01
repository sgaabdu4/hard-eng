# Check a reused branch only for what it adds to the base

Status: Complete

## Outcome + scope

The pre-push check of a branch whose name was used before, and whose earlier tip already landed on the base branch by a merge commit, now checks only what the push adds to the base. Before, it compared the push with the old remote tip of the branch. After a merge commit that tip stays in the history of the base, so the range held every task that was merged since. A Hard Eng update that changed no screen was then asked for screen captures and a design review at its own commit, because other tasks in the range had changed screens. `update-pr` hits this on every update of a project that merges with merge commits and keeps the merged branch on the remote, since the updater always pushes the branch `hard-eng/update`. Non-goals: what a push must prove, the screen evidence check, and the update flow itself. No rule is looser: every commit that the push adds to the base is still checked.

## Sources + coverage

Sources: a report from an installed project, read in full: `update-pr` refused to push twice, first for a missing measured capture and then for a missing look record, on an update commit that changes only Hard Eng's own files. The code of `push_base`, read in full, and a reproduction of both refusals in a throwaway repository.
Reviewer: N/A — one source
Deliverables: None

- A branch that landed by a merge commit is checked from the base: In scope — Push base ignores an update branch that landed by a merge commit
- A branch pushed again before it lands keeps its narrow range: In scope — Push base of a branch pushed again before it lands is its remote tip

## Repository context

Owners:
- `.hooks/ship_actions.py` (`push_base`) picks the diff base of one pushed ref for the pre-push check. Every later check takes that base: the plan checks, the changed-line rules, the secret scan and the local screen evidence check.

Same cause: `push_base` took the remote tip of the pushed branch as the base whenever that tip was an ancestor of the pushed commit. That is right for a task branch that is pushed again before it lands. It is wrong once the tip has landed on the base branch and the branch name is used again from the new base. For a rebase or squash merge the old tip is no ancestor, and the code already fell through to the merge base with the base branch; `test_push_base_ignores_a_merged_update_branch_left_on_the_remote` covers that. For a merge commit the old tip stays an ancestor, and no test covered it. Searched for other places that take the remote tip of the pushed branch as a base: `replaceable_remote` in `.hooks/update_pr.py` uses it as the lease of the forced push, which is right and stays.

Decision: `push_base` keeps the remote tip as the base only while that tip is not in the base branch (`landed_base`, new). Once it is, the base is the point where the pushed commit leaves the base branch, as this checkout last fetched it. That range holds every commit that the push adds to the base, so nothing goes unchecked. The first form of the fix asked the remote for the tip of the base branch; an existing test, which guards that a repeat push makes no network call, failed on it. So the decision uses the remote-tracking ref of the base branch. A view of the base branch that is behind gives a wider range, never a narrower one, and a base branch that is not known here keeps the old range.
Single source: one function, `landed_base`, next to `push_base`.

Escaped bug: the fault is on `main`. The gate that should have caught it is the unit test of `push_base` for a merged update branch, which had the rebase case and not the merge commit case. The new case failed first on that code.

## Decisions + authorization

Blockers: None
Handoff: None
Authority: Autonomous: the maintainer asked in session for the faults that reports from this installed project show to be fixed.

## Acceptance + steps

- [x] Push base ignores an update branch that landed by a merge commit → `tests/test_ship_actions.py::test_push_base_ignores_an_update_branch_that_landed_by_a_merge_commit`
- [x] Push base of a branch pushed again before it lands is its remote tip → `tests/test_ship_actions.py::test_push_base_of_a_branch_pushed_again_before_it_lands_is_its_remote_tip`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`2df30f835`), the `Hard Eng` and `Canary` workflows passed.
Execution: One session, test first.

## Risks + recovery

- The pre-push hook runs the code of the checkout that pushes. The update that brings this fix is therefore still pushed by the old code and can be refused once more in the same way. Deleting the merged `hard-eng/update` branch on the remote before that update avoids it: the push is then a first push of the branch, which already takes the right base.
- The decision reads the base branch as the checkout last fetched it. When that view is behind the remote, the range can hold commits of the base branch that the checkout has not seen as landed; they are checked again, which is the safe side.
- A push whose old remote tip has landed is now checked from the merge base with the base branch. That range is the old one without the commits that are already in the base branch.

Recovery: revert the commit on `develop`.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Red first: the new merge commit case failed on the old code, which returned the old remote tip (log `pushbase-red.log` of the session); the guard for a branch pushed again passed before and after. A reproduction in a throwaway repository, with the hooks of the release, gave both refusals of the report word for word from the old base, and no refusal from the merge base: an update commit that changes one Hard Eng file, on a base branch that had merged the earlier update by a merge commit and then a task with a screen file. After the change the ship test file passes, 48 of 48, and the twelve test files of push, pre-push and update pass, 303 of 303. On the first form of the fix one of those tests failed, `test_a_policy_without_the_key_runs_the_same_commands_as_before`, because that form added a network call to a repeat push; the final form adds none. A second form failed a test that stands in for Git with a fixed answer, since it took that answer for a commit; the final form takes only a commit id as a base. The independent review gave one finding, taken: the guard test for a branch pushed twice had no remote-tracking ref of the base branch, so it never reached the ancestry check. It now pushes the base branch first, and with the two sides of that check swapped on purpose it fails, as does the merge commit case. The three cases share their setup, since the duplicate check found the first form of the new case to be a copy of the older one.
E2E: N/A — no interactive journey; the tests run real Git repositories with a real remote.
Real service: N/A — no outside service; the check reads Git objects and one remote ref of a local remote.
Retro: A base that is right for one way of merging was tested for that way alone. A test of a Git range should cover each way a branch can land: merge commit, rebase and squash.

Delivery target: Merge
Delivery: Pending — quick, static and Complete checks, local `challenge`, PR to `develop`, CI, then a release to `main`.
