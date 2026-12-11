# A killed tidy leaves at most one scratch folder, and the next tidy removes it

Status: Complete

## Outcome + scope

The background tidy keeps its scratch Git repository at one fixed place in the repository's Git folder, `hard-eng-tidy-scratch`, and makes it again at each start under `hard-eng-tidy.lock`; every tidy that holds the lock removes it at its end, also one that stops before it opens. A tidy that a signal stops leaves that folder; the next tidy of the same repository removes it before it makes a new one, so a repository holds at most one. Before this, each tidy made a new `hard-eng-tidy-*` folder in the system temp folder, 58 to 100 MB each, and a killed tidy left it there until the 24-hour temp sweep (`stale_updates.sweep_temporary`): one project left 95 in one day, about 7 GB. Non-goals: what kills the tidy (not known); the scratch of the worktree step and of ship cleanup, which are made only when a merge test needs them and showed no leak; and the `tidy` name in the 24-hour sweep, which stays because projects on older revisions still leave such folders in the shared temp folder.

## Sources + coverage

Sources: the owner's message of 11 Dec 2026 "So fix it pls from taking so much storage then", read in full
Reviewer: N/A — one source.
Deliverables: None

- Hard Eng stops leaving scratch folders that fill the disk: In scope — A tidy that a signal stops leaves one scratch folder, which the next tidy removes

## Repository context

Owners: `tidy_guards.make_scratch` makes the scratch repository; `stale_updates.Tidy.open` calls it under `hard-eng-tidy.lock`, its only caller; `stale_updates.tidy` removes the scratch in its `finally`.
Same cause: a signal that ends a process skips its cleanup. Searched `.hooks` for temp folders: `gitleaks_scan.py` and `change_size.py` use `TemporaryDirectory` in foreground checks, whose TERM and HUP handlers (`process_group.exit_when_stopped`) exit through the cleanup; `live_change.py` keeps its folder on purpose as the dry-run record; `worktree_cleanup.Scratch` is made only when a worktree needs the merge test. Only the background tidy runs with the default TERM action (`update_runner.run_update`), and only its folder leaked.
Single source: `make_scratch` stays the one maker of the scratch repository; the background tidy passes it the fixed place, and the worktree step and ship cleanup keep a temporary one.
Escaped bug: the tidy of #1132 passed every gate. The gate that should have caught it is the tidy safety test, which proved only a tidy that ends by itself; the new case below fails on the revision with the bug.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the owner's message of 11 Dec 2026 "So fix it pls from taking so much storage then".

## Acceptance + steps

- [x] A tidy that a signal stops leaves one scratch folder, which the next tidy removes → `tests/test_tidy_safety.py::test_a_killed_tidy_leaves_one_scratch_folder_that_the_next_tidy_removes`: failed before the fix (two killed tidies left two folders in temp), passes after it; a marker shows the second killed run made a new scratch, and the last tidy removes the scratch even when it cannot reach the remote (it failed while only an opened tidy removed it).
- [x] A tidy that ends by itself still leaves no scratch folder and writes no object into the repository → `tests/test_tidy_safety.py::test_tidy_writes_no_objects_into_the_repository_and_leaves_no_scratch_folder`: passes before and after.
- [x] Hook work stays equal → N/A — a measurement, not a test: `hook_work.py --base origin/develop` on an installed project, head dcb4384f9 (run 15): pre-push, session and guard count no more work than base, and CPU stays inside the control band; the tidy runs after the update, outside the measured hooks.

## Baseline + execution

Result: Passed
Evidence: 2026-12-11, origin/develop fce86eb42: release PR 1155 passed all its CI checks, and the Complete check passed on its branch.
Execution: The task owner, this session.

## Risks + recovery

The scratch now sits in the Git folder of the repository, not in temp; it holds only objects of merge tests, and its alternates file points back to the repository's objects, so the repository gains no object. Undo: revert the commit.

## ux_reference

N/A — no visible UI; a background tidy.

## Verification

Result: Passed
Evidence: 2026-12-11, head dcb4384f9: the 16 test files that use `stale_updates`, `tidy_guards` or `worktree_cleanup`: 309 passed.
E2E: N/A — a background tidy, proved by tests that run it on real Git repositories.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: escaped bug from #1132: the tidy safety test proved only a tidy that ends by itself; the new case kills a tidy and fails on the revision with the bug.
Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to develop.
