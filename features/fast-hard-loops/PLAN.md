# Fewer slow loops in ship, challenge and look

Status: Complete

## Outcome + scope

Five loops that cost installed projects hours end, with no check loosened:
- ship refuses for a newer Hard Eng only when that revision was published before the PR opened, and prints one notice when every newer revision came after it;
- one `Decision:` line answers both challenge and look (shipped first in the owner-decision-placement plan, which holds its tests);
- one Decision edit rereads only the images of the screen it names;
- a plain `challenge` after a clean round reviews only the new commits, and the clean base survives a rebase that leaves the branch change as it was;
- a branch switch, merge or rebase that moves a submodule pointer syncs a clean submodule checkout, and the size text names the fix command instead of asking for a plan.

Non-goals: any weaker rule, a new mode or flag, the measured-facts change.

## Sources + coverage

Sources: N/A — the request is the only source: the maintainer's brief for this work and its later changes (the slice A owner rule and slice E), read in full, with measured findings checked in the code.

## Repository context

Owners:
- `.hooks/update.py` (`freshness_notice`, `newer_revisions`) and `.hooks/update_notices.py` (`stale_error`, `newer_notice`) own the freshness check; `.hooks/update_gates.py` holds the gates check that moved out of `update.py` for file length; `.hooks/ship_actions.py` (`run`) calls it with the PR open time that `.hooks/shipping.py` and `.hooks/gitlab_ship.py` read.
- `.hooks/decision_lines.py` owns the `Decision:` line form that `.hooks/look_ends.py` and `.hooks/challenge.py` read.
- `.hooks/look_records.py` (`image_keys`) owns the image key.
- `.hooks/challenge_host.py` (`clean_start`) owns where a plain review starts; `.hooks/challenge.py` (`covered_point`) calls it.
- `.hooks/hook_chain.py` (`WORKTREE_LAUNCHER`) owns the launcher of the three worktree hooks; `.hooks/submodules.py` (`sync_moved`) owns the sync; `.hooks/change_size.py` (`drifted_submodules`) owns the size text.
Same cause: each loop is a check that refuses without a new fact: a newer release that does not change the shipped work, a second answer form, a key that holds more than the image reads, a start that ignores a clean review, and a checkout that Git leaves behind. Searched `.hooks` for each caller before the change.
Single source: one parser for the `Decision:` line, in `decision_lines.py`, used by challenge and look; the old launcher text stays in `hook_chain.py` only so an update replaces it.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: The maintainer's brief approves slices A to D; the owner changed slice A (a release published before the PR opened still blocks) and added slice E. The brief tells the builder not to push, open a PR, merge, or run challenge or look.

## Acceptance + steps

- [x] `ship` at ready and merge prints one notice for a newer verified revision published after the PR opened and continues → `tests/test_ship_freshness.py::test_shipping_with_a_release_after_the_pr_opened_prints_one_notice_and_goes_on`
- [x] `ship` refuses, and names the update step, for a newer verified revision published before the PR opened → `tests/test_ship_freshness.py::test_shipping_with_a_release_before_the_pr_opened_names_the_update_pr_step`
- [x] `ship` at ready and merge dates a newer revision by the main merge that brought it in: a release merged after the PR opened, over develop commits made before it, prints one notice and continues; one merged before it still refuses → `tests/test_ship_freshness.py::test_a_release_merged_after_the_pr_opened_over_older_develop_commits_prints_one_notice` + `tests/test_ship_freshness.py::test_a_release_merged_before_the_pr_opened_still_refuses`
- [x] `ship` refuses an installed revision with no passing Hard Eng check → `tests/test_ship_freshness.py::test_shipping_refuses_an_installed_revision_that_is_not_verified`
- [x] The walk of upstream commits calls the check only for the commits it needs → `tests/test_update_freshness.py::test_the_walk_checks_only_the_commits_it_needs`
- [x] A Decision edit for one screen reads the images of that screen again and keeps the clean read of the others → `tests/test_look_decision_keys.py::test_a_decision_edit_for_one_screen_rereads_only_that_screen`
- [x] A plain `challenge` after a clean review reviews only the new commits → `tests/test_challenge_delta.py::test_a_plain_run_after_a_clean_review_reviews_only_the_new_commits`
- [x] The clean base survives a rebase that leaves the branch change as it was → `tests/test_challenge_delta.py::test_the_clean_base_survives_a_rebase_that_leaves_the_branch_change_as_it_was`
- [x] A rebase that changes a blob of the branch change reviews the whole branch → `tests/test_challenge_delta.py::test_a_rebase_that_changes_a_blob_of_the_branch_change_reviews_the_whole_branch`
- [x] A switch, a fast-forward merge, a rebase and a rebase with nothing to replay that move a pointer sync a clean submodule with no notice → `tests/test_submodule_sync.py::test_a_moved_pointer_syncs_a_clean_submodule`
- [x] A rebase of a branch that moved the pointer keeps the branch's recorded commit, in a checkout and in a linked worktree, with no notice → `tests/test_submodule_sync.py::test_a_rebase_of_a_branch_that_moved_the_pointer_keeps_its_recorded_commit`
- [x] A submodule with a local edit or a local commit is left alone with one line naming it → `tests/test_submodule_sync.py::test_a_submodule_with_a_local_edit_is_left_alone_with_one_line`
- [x] No pointer change starts no Python → `tests/test_submodule_sync.py::test_no_pointer_change_starts_no_submodule_work`
- [x] A submodule checkout that differs from the record, with nothing changed inside it, asks for no plan and names the fix command → `tests/test_change_size.py::test_a_submodule_checkout_that_differs_from_the_record_asks_for_no_plan`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` the focused ship, update and join test files passed (185 tests) before any edit. The new tests of each slice failed before its fix and passed after it.
Execution: One builder in this worktree, slices A to E in order.
Removed tests: the four-row ship test `test_shipping_a_stale_install_names_the_update_pr_step` protected that the refusal names the update step for each PR state; it is kept under `test_shipping_with_a_release_before_the_pr_opened_names_the_update_pr_step`, which asserts the same four rows. The old test of a running update (`test_stop_waits_for_running_update_instead_of_rerunning_setup`) is kept in two tests in `tests/test_update_freshness.py`, one for the refusal and one for the notice.

## Risks + recovery

A key that holds fewer Decision lines could skip a reread that a decision needed; a line that names no screen stays in every key, and so does an image with no known screen. A clean base kept across a rebase could hide a real change; it is kept only when the branch change is identical blob for blob. A launcher that runs in every checkout of a project adds work to each switch: with no `.gitmodules` it starts no Git or Python process, and with one it runs one Git call. Recovery: revert the commits.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Slice B at its own commit: 249 focused tests passed, all 16 static gates passed, hot-paths 0 findings. Slices A to E: the full suite ran once on the finished tree with 10354 passed and 2 failed; both were real and are fixed (a first review started 52 git commands against a limit of 45, now fewer; the background update read a commit date it does not need). Focused reruns after the fixes: 180 passed (challenge, reviewer, update and freshness tests), 48 passed (hooks folder and hook chain tests), 242 passed (ship, update, join and adoption tests). All 16 static gates and hot-paths passed after the last edit. The Ready-stage check passed. CI runs the full suite on push. Review round 1 fixes, each test failed first and passed after: the release merge rows (2 failed with the "before this PR was opened" refusal, 39 freshness tests passed after); the rebase rows (4 failed, 12 submodule tests passed after; 115 passed in the hook chain, hooks folder, husky, install and shell gate tests). Rule text and plan row: 106 passed in the skill link, routing, capture, browser and requirement tests; the plan check passed. All 16 static gates passed after a types repair in the new test; hot-paths 0 findings on the two touched hooks. Post-checkout launcher, old 147951b98 against new, 30 interleaved runs each, median: 5.89 against 5.84 ms with no `.gitmodules`, 16.76 against 16.96 ms with one and no pointer move, 211 against 212 ms when a pointer moves; the commands are the same in the first two cases, and the third swaps one Git call for another plus one file test. A second run gave 4.93 against 4.89 ms, 14.09 against 14.02 ms and 212.6 against 215.8 ms. The new walk, replayed over the last 400 commits of the real main, dates each develop commit by its release merge. The first Complete check refused `.hooks/update.py` at 1011 lines; the walk of main's commits moved to `.hooks/release_history.py`, the owner of a release's place in upstream history, and `update.py` is now 977 lines (245 tests passed in the files that read the moved code). After that: all 16 static gates passed, hot-paths 0 findings on the three touched hooks, and the Complete-stage check passed; its tests, security and performance gates are left to CI under `"ci"`.
E2E: N/A — the changes are check rules proved by the tests above.
Real service: N/A — no outside service is called.
Retro: (1) Escaped bug: none found on the base branch. (2) None — each loop is closed by a check rule and its tests.

Delivery target: PR
Delivery: Pending — required remote proof.
