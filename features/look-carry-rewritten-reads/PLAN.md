# A carried look read survives a history rewrite and a same-tree copy

Status: Complete

## Outcome + scope

When `look` carries a picture whose clean read sits on an old head of the branch that a history rewrite (amend, fold, rebase) left out, the carry adds its own head to that picture's passes. So a squash or rebase merge with the same tree keeps the read, and a release look on the base does not send every picture again. Reads that are ancestors of the head stay as they are, so ship ready keeps its rule that a read counts only after its own branch point. Non-goals: a change to the branch point, to the review key, or to ship ready.

## Sources + coverage

Sources: a consumer project's coordinator report of 11 Dec 2026, read in full.
Reviewer: N/A — one source; its one point is the first acceptance line below.
Deliverables: None

- A release look holds back pictures that a same-tree fix head carried: In scope — A read carried across an amend carries to a squash of the amended tree
- Take the merge base with the release target as the branch point: Proposal — the point stays; the fault is in the carry; yes — user, "DO NOT OVERENGINEER" (standing goal of this thread, 2026-12-10)

## Repository context

Owners: `look_passes.with_passes` writes the passes of each entry; `look_branch.branch_heads` reads the branch reflog; `look_branch.held_by` asks git which commits the head holds.
Same cause: the review carry saves a record at the new head itself, and native-screen origins already list each carry head; no other place keeps only the old read ids.
Single source: the new check reuses `branch_heads` and `held_by`, the same answers that `counted` uses.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the owner's standing goal of 10 Dec: fix the open faults; client threads first.

Review declined: .hooks/look_passes.py:85 skip the stamp when the old read has the tree of the carry head :: the stamp then counts exactly where the old read counts, through the same tree; a skip adds a git tree lookup and changes no result.

## Acceptance + steps

- [x] A read carried across an amend carries to a squash of the amended tree → `tests/test_equal_tree_carry.py::test_a_read_carried_across_an_amend_carries_to_a_squash_of_the_amended_tree`: failed before the fix (the squash look sent both pictures), passes after it.
- [x] A carry adds no head when the head holds a later read, so an old reflog read cannot move past a later branch point → `tests/test_equal_tree_carry.py::test_a_carry_adds_no_head_when_the_head_holds_a_later_read`: failed before review round 1's fix (the carry added its head), passes after it.
- [x] An older ancestor read does not hide a newer read that an amend left out; only the newest pass decides → `tests/test_equal_tree_carry.py::test_an_older_ancestor_read_does_not_hide_a_newer_read_that_an_amend_left_out`: failed before review round 2's fix (the squash look sent both pictures), passes after it.
- [x] A fold keeps the reads of unchanged pictures, now with the folded head as a pass → `tests/test_look_full_read.py::test_a_fold_keeps_the_reads_of_unchanged_pictures_and_a_branch_reset_does_not`: passes.
- [x] Ship ready still asks for `look --all` when its point is later than the point of `look` → `tests/test_look_full_read.py::test_ship_ready_names_look_all_when_only_one_of_the_short_images_is_held_back`: unchanged, passes.

## Baseline + execution

Result: Passed
Evidence: 2026-12-11, origin/develop c69a6dfd2 with the new test and no fix: the test failed at the squash; the look sent both pictures.
Execution: The task owner, this session.

## Risks + recovery

Risk: a carry head that counts where its old read would not. The stamp is added only when the old read is a reflog head that the head does not hold, and such a read already counts at every branch point. Undo: revert the commits.

## ux_reference

N/A — no visible UI; the `look` command sends fewer pictures.

## Verification

Result: Passed
Evidence: The 72 test files that use the look modules: 1,476 passed and 1 failed; the failure was a real-browser flash test that timed out under 8 parallel workers, and its file then passed alone, 22 of 22.
E2E: N/A — a command's record, proved by tests of the real `look` entry.
Real service: N/A — no outside service is called.
AI calls: N/A — the tests use a fake reviewer.
Retro: escaped bug from a client report; the gate that should have caught it is the look carry tests, which now hold the rewrite-then-squash case.
Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to develop.
