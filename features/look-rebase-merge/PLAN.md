# Keep look reads across a rebase merge

Status: Complete

## Outcome + scope

A look read stays counted when a rebase merge gives its commit a new ID. Look now counts a read on a commit whose tree matches a commit of the branch: one after the branch point, or any commit of a head that has no branch point. So a release head on the shipping base holds back the pictures that its feature PRs read clean. Non-goals: the hook path (`equal_tree` in `look_records._newest_earlier` keeps its rule), untouched pictures measured from the release branch, and how a newer Fail decides a picture.

## Sources + coverage

Sources: a client report that look on its release PR sent all 45 pictures again while the feature PR with the same tree held back all 45 (with its record files and commit trees), read in full.
Reviewer: N/A — one source; the cases are the acceptance lines below.
Deliverables: None

- A read on a copy that a rebase merge made counts on the base: In scope — A look read counts at a later head on the base after a rebase merge gives its commit a new ID
- A copy with other code does not count: In scope — A replayed copy that changes one byte reads the pictures again
- A match at the branch point does not count: In scope — A new branch whose only match is at its branch point reads the pictures again
- A match at the caller's branch point does not count: In scope — A read whose copy is at the branch point that the caller gives does not count

## Repository context

Owners: `look_branch.branch_commits` decides which commits a look run counts as held by its branch; `tree_twins` joins it there. `look_passes.branch_point` bounds the history that it reads.
Same cause: `equal_tree` already carried a read across a squash with an equal head tree. It compared only with the tree of the head, so one more commit on the base lost the carry.
Single source: the tree lookup stays in one function, `commit_trees`, which `equal_tree` and `tree_twins` both use.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the owner's standing goal of 10 Dec (deterministic, token-efficient checks in every project) and the order to unblock client threads first.

Review declined: .hooks/look_branch.py:133 .hooks/look_ends.py:109 .hooks/look_ends.py:85 a read that a rebase merge copied makes a later read of the same picture a closing read, so a new judgement item can be left out :: a copied read now counts as an ancestor read counts after a merge commit; the closing-read rule for reads of the branch is unchanged, a head on the base already treats every ancestor read this way, and on a feature branch a copy at or before the branch point does not count.

## Acceptance + steps

- [x] A look read counts at a later head on the base after a rebase merge gives its commit a new ID → `tests/test_equal_tree_carry.py::test_a_look_read_carries_to_its_rebase_merged_copy_on_the_base`: the release row failed before the fix (the pictures were sent again) and passes after it.
- [x] A replayed copy that changes one byte reads the pictures again → `tests/test_equal_tree_carry.py::test_a_look_read_carries_to_its_rebase_merged_copy_on_the_base`, the edited row.
- [x] A new branch whose only match is at its branch point reads the pictures again → `tests/test_equal_tree_carry.py::test_a_look_read_carries_to_its_rebase_merged_copy_on_the_base`, the new branch row.
- [x] A squash with an equal tree still carries a clean look → `tests/test_equal_tree_carry.py::test_a_clean_look_carries_to_a_squash_with_an_equal_tree`
- [x] A read whose copy is at the branch point that the caller gives does not count → `tests/test_equal_tree_carry.py::test_a_read_whose_copy_is_at_the_given_branch_point_does_not_count`: failed before the fix of review round 1, passes after it.
- [x] A release head reads the trees of its history one time for each look run → `tests/test_equal_tree_carry.py::test_a_release_head_reads_its_history_trees_once`: two reads before the fix, one after it.

## Baseline + execution

Result: Passed
Evidence: 2026-12-11, this branch at 210542c1f (the new test, no fix): the release row failed and the other two rows passed; the other tests of the file passed on develop 784c0b189 in its CI run.
Execution: The task owner, this session.

## Risks + recovery

A head with no branch point reads the trees of its whole history with one `git log`, one time for each look run. Look is a command, not a hook. Undo: revert the commit.

## ux_reference

N/A — no visible UI; look's count of earlier reads changes.

## Verification

Result: Passed
Evidence: `tests/test_equal_tree_carry.py` 22 passed. The 93 test files that read the changed modules, with the Stop and problem tests: 2629 passed, exit 0. Review round 1 (Codex) had 4 findings: 3 fixed (the pass count bounds the tree match by the caller's branch point; ship ready keeps the run answers of git across its image checks; the Stop check hands on the name list with no join and no split) and 1 declined above. The full-branch Codex round at `96d93b814` found two history reads for one release head; fixed after a failing test (`tests/test_equal_tree_carry.py::test_a_release_head_reads_its_history_trees_once`). The 144 test files that read a changed module of the branch: 4733 passed. Hook work count on an installed project at `ef10b5ef6`: Stop 1,219,610 calls against 1,219,716 on develop; pre-push, session and guard equal to develop; no added imports, file opens, process starts or regex compiles.
E2E: N/A — no user journey; look's count of earlier reads, proved with a fake reviewer.
Real service: N/A — no outside service is called.
AI calls: N/A — the tests use a fake reviewer.
Retro: escaped fault → a client release PR sent every picture to the reviewer again after a rebase merge; prevention is this change and its test.
Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to develop.
