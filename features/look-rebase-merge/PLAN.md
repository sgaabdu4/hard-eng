# Keep look reads across a rebase merge

Status: Complete

## Outcome + scope

A look read stays counted when a rebase merge gives its commit a new ID. Look now counts a read on a commit whose tree matches a commit of the branch: one after the branch point, or any commit of a head that has no branch point. So a release head on the shipping base holds back the pictures that its feature PRs read clean. Non-goals: the hook path (`equal_tree` in `look_records._newest_earlier` keeps its rule), untouched pictures measured from the release branch, and how a newer Fail decides a picture.

## Sources + coverage

Sources: a client report of a release PR from the shipping base: look sent 45 of 45 pictures and held back 0, though the feature PR with the same tree held back all 45. Read in full; the record files, the ancestry and the trees were checked.
Reviewer: N/A — one source; the cases are the acceptance lines below.
Deliverables: None

- A read on a copy that a rebase merge made counts on the base: In scope — A look read counts at a later head on the base after a rebase merge gives its commit a new ID
- A copy with other code does not count: In scope — A replayed copy that changes one byte reads the pictures again
- A match at the branch point does not count: In scope — A new branch whose only match is at its branch point reads the pictures again

## Repository context

Owners: `look_branch.branch_commits` decides which commits a look run counts as held by its branch; `tree_twins` joins it there. `look_passes.branch_point` bounds the history that it reads.
Same cause: `equal_tree` already carried a read across a squash with an equal head tree. It compared only with the tree of the head, so one more commit on the base lost the carry.
Single source: the tree lookup stays in one function, `commit_trees`, which `equal_tree` and `tree_twins` both use.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the owner's standing goal of 10 Dec (deterministic, token-efficient checks in every project) and the order to unblock client threads first.

## Acceptance + steps

- [x] A look read counts at a later head on the base after a rebase merge gives its commit a new ID → `tests/test_equal_tree_carry.py::test_a_look_read_carries_to_its_rebase_merged_copy_on_the_base`: the release row failed before the fix (the pictures were sent again) and passes after it.
- [x] A replayed copy that changes one byte reads the pictures again → `tests/test_equal_tree_carry.py::test_a_look_read_carries_to_its_rebase_merged_copy_on_the_base`, the edited row.
- [x] A new branch whose only match is at its branch point reads the pictures again → `tests/test_equal_tree_carry.py::test_a_look_read_carries_to_its_rebase_merged_copy_on_the_base`, the new branch row.
- [x] A squash with an equal tree still carries a clean look → `tests/test_equal_tree_carry.py::test_a_clean_look_carries_to_a_squash_with_an_equal_tree`

## Baseline + execution

Result: Passed
Evidence: 2026-12-11, this branch at 34bf9130f (the new test, no fix): the release row failed and the other two rows passed; the other tests of the file passed on develop 784c0b189 in its CI run.
Execution: The task owner, this session.

## Risks + recovery

A head with no branch point reads the trees of its whole history with one `git log`, one time for each look run. Look is a command, not a hook. Undo: revert the commit.

## ux_reference

N/A — no visible UI; look's count of earlier reads changes.

## Verification

Result: Passed
Evidence: `tests/test_equal_tree_carry.py` 21 passed. The 65 test files that read the look modules: 1382 passed; 2 browser timing tests failed under full parallel load and passed alone (4 passed).
E2E: N/A — no user journey; look's count of earlier reads, proved with a fake reviewer.
Real service: N/A — no outside service is called.
AI calls: N/A — the tests use a fake reviewer.
Retro: escaped fault → a client release PR sent every picture to the reviewer again after a rebase merge; prevention is this change and its test.
Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to develop.
