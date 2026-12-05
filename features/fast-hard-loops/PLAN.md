# Fewer slow loops in ship, challenge and look

Status: Ready

## Outcome + scope

Five loops that cost installed projects hours end, with no check loosened:
- ship refuses for a newer Hard Eng only when that revision was published before the PR opened, and prints one notice when every newer revision came after it;
- one `Decision:` line answers both challenge and look;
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

- [ ] `ship` at ready and merge prints one notice for a newer verified revision published after the PR opened and continues → `tests/test_ship_freshness.py::test_shipping_with_a_release_after_the_pr_opened_prints_one_notice_and_goes_on`
- [ ] `ship` refuses, and names the update step, for a newer verified revision published before the PR opened → `tests/test_ship_freshness.py::test_shipping_with_a_release_before_the_pr_opened_names_the_update_pr_step`
- [ ] `ship` refuses an installed revision with no passing Hard Eng check → `tests/test_ship_freshness.py::test_shipping_refuses_an_installed_revision_that_is_not_verified`
- [ ] The walk of upstream commits calls the check only for the commits it needs → `tests/test_update_freshness.py::test_the_walk_checks_only_the_commits_it_needs`
- [ ] One valid `Decision:` line answers a challenge finding that cites its place or names a place in its choice → `tests/test_ship_review_findings.py::test_a_decision_line_that_names_the_element_answers_the_finding`
- [ ] A Decision line with no owner words, or outside the ux_reference section, or with a near-miss line number, answers nothing → `tests/test_ship_review_findings.py::test_a_decision_line_without_the_owners_words_answers_nothing`
- [ ] A Decision edit for one screen reads the images of that screen again and keeps the clean read of the others → `tests/test_look_decision_keys.py::test_a_decision_edit_for_one_screen_rereads_only_that_screen`
- [ ] A plain `challenge` after a clean review reviews only the new commits → `tests/test_challenge_delta.py::test_a_plain_run_after_a_clean_review_reviews_only_the_new_commits`
- [ ] The clean base survives a rebase that leaves the branch change as it was → `tests/test_challenge_delta.py::test_the_clean_base_survives_a_rebase_that_leaves_the_branch_change_as_it_was`
- [ ] A rebase that changes a blob of the branch change reviews the whole branch → `tests/test_challenge_delta.py::test_a_rebase_that_changes_a_blob_of_the_branch_change_reviews_the_whole_branch`
- [ ] A switch, a fast-forward merge and a rebase that move a pointer sync a clean submodule → `tests/test_submodule_sync.py::test_a_moved_pointer_syncs_a_clean_submodule`
- [ ] A submodule with a local edit or a local commit is left alone with one line naming it → `tests/test_submodule_sync.py::test_a_submodule_with_a_local_edit_is_left_alone_with_one_line`
- [ ] No pointer change starts no Python → `tests/test_submodule_sync.py::test_no_pointer_change_starts_no_submodule_work`
- [ ] A submodule checkout that differs from the record, with nothing changed inside it, asks for no plan and names the fix command → `tests/test_change_size.py::test_a_submodule_checkout_that_differs_from_the_record_asks_for_no_plan`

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
Evidence: Slice B at its own commit: 249 focused tests passed, all 16 static gates passed, hot-paths 0 findings. Slices A to E: the full suite ran once on the finished tree with 10354 passed and 2 failed; both were real and are fixed (a first review started 52 git commands against a limit of 45, now fewer; the background update read a commit date it does not need). Focused reruns after the fixes: 180 passed (challenge, reviewer, update and freshness tests), 48 passed (hooks folder and hook chain tests), 242 passed (ship, update, join and adoption tests). All 16 static gates and hot-paths passed after the last edit. The Ready-stage check passed. CI runs the full suite on push.
E2E: N/A — the changes are check rules proved by the tests above.
Real service: N/A — no outside service is called.
Retro: Pending.

Delivery target: PR
Delivery: Pending — required remote proof.
