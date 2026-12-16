# Review a join's own edits

Status: Complete

## Outcome + scope

Size a join and prepare its independent review from the changes it makes to Git's automatic merge. Use the existing small-change rule. Keep whole-branch reviews for other branches.
Journeys: N/A — this changes review scope for a Git command.

## Sources + coverage

Sources: [Issue #1350](https://github.com/sgaabdu4/hard-eng/issues/1350), read in full
Reviewer: N/A — one short issue.
Deliverables: None

- A join can amend the debt record: In scope — A join that only amends the debt file needs no review
- A reviewer sees the join's hand edits: In scope — A large hand edit gets a bundle containing only the edited file

## Repository context

Owners: `.hooks/ship_record.py` owns join detection and the automatic merge. `.hooks/change_size.py` owns sizing. `.hooks/challenge.py` enforces reviews. `.hooks/challenge_bundle.py` builds the bundle. `.hooks/challenge_tree.py` stores the comparison scope.
Same cause: #1206 waived review for clean joins only. #1228 preserved the review for hand edits and addressed a separate plan check. Searched the pre-push guard, ship status, ship ready and both challenge entry points. They use the shared review check or prompt. The tests gate missed binary replacements, mode-only fixes, text conversion and forced color in ordinary closing reviews. The new cases failed on develop. Ordinary excerpts classify the current blob in the batched read. Join excerpts use Git's scoped binary check.
Single source: Keep the existing join route in `ship_record` and small-change rule in `change_size.size_verdict`. Review enforcement and bundle preparation share the automatic merge scope.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: The coordinator requested the fix, the test commits and local checks. The coordinator owns the push.

## Acceptance + steps

- [x] Regression: A join that only amends the debt file needs no review → `tests/test_ship_routes.py::test_a_join_that_only_amends_debt_needs_no_review` for `.hooks/challenge.py`, `.hooks/change_size.py`, `.hooks/push_text.py` and `.hooks/ship_record.py`
- [x] Regression: A large hand edit gets a bundle containing only the edited file → `tests/test_ship_routes.py::test_a_join_review_covers_only_the_hand_edit` for `.hooks/challenge_bundle.py` and `.hooks/challenge_host.py`
- [x] Logic: A branch with independent commits keeps a whole-branch bundle → `tests/test_ship_routes.py::test_a_non_join_review_covers_the_whole_branch`
- [x] Logic: A clean join still needs no review → `tests/test_ship_routes.py::test_a_clean_join_of_the_default_branch_needs_no_review`
- [x] Regression: A review keeps its original scope if the default branch advances while the review runs → `tests/test_ship_routes.py::test_a_join_review_still_covers_only_its_edits_if_the_default_tip_moves` for `.hooks/challenge_tree.py`
- [x] Logic: All hook entries stay within the base counts and timing range → N/A — the hook-work benchmark measures the real hook commands directly.
- [x] Logic: Keeping the modified file in a modify/delete conflict still requires review → `tests/test_ship_routes.py::test_a_modify_delete_resolution_keeps_its_review`
- [x] Logic: Refreshing a debt-only join judges its actual merges → `tests/test_ship_routes.py::test_a_refreshed_debt_only_join_keeps_its_review_waiver`
- [x] Logic: Pre-push rejects a whole-branch review when the join scope differs → `tests/test_ship_routes.py::test_pre_push_refuses_a_whole_branch_record_for_an_edited_join`
- [x] Logic: A small push beside a Complete plan starts no extra Git processes → `tests/test_ship_routes.py::test_small_complete_push_uses_no_extra_git_starts`
- [x] Logic: A plan-only amend keeps a clean review of the same join scope → `tests/test_ship_routes.py::test_a_plan_only_join_amend_keeps_the_clean_review`
- [x] Logic: An explicit reviewed base focuses the review on the next join edit → `tests/test_ship_routes.py::test_a_join_review_uses_an_explicit_reviewed_base`
- [x] Logic: An open round focuses on commits since the previous join review when it is an ancestor → `tests/test_ship_routes.py::test_an_open_join_review_keeps_the_previous_round_focus`
- [x] Logic: The prompt includes the join's own merge messages → `tests/test_ship_routes.py::test_a_join_review_includes_its_own_merge_message`
- [x] Logic: The second findings round on a join asks whether the work is needed → `tests/test_ship_routes.py::test_a_second_join_review_with_findings_prints_the_round_guidance`
- [x] Logic: A conflicted join shows its resolutions without carried edits → `tests/test_ship_routes.py::test_a_modify_delete_resolution_keeps_its_review`
- [x] Logic: Pre-push detects a Complete plan restored by the join → `tests/test_ship_routes.py::test_pre_push_reviews_a_join_that_restores_a_complete_plan`
- [x] Logic: A refresh keeps prior review focus and round guidance → `tests/test_ship_routes.py::test_an_open_join_review_keeps_the_previous_round_focus`
- [x] Logic: A focused join review omits reviewed merge messages → `tests/test_ship_routes.py::test_an_open_join_review_keeps_the_previous_round_focus`
- [x] Logic: A cached ordinary review keeps the existing Git-start budget → `tests/test_ship_routes.py::test_small_complete_push_uses_no_extra_git_starts`
- [x] Logic: An equal-tree rewrite carries a clean review within the same join scope → `tests/test_ship_routes.py::test_an_equal_tree_join_rewrite_keeps_the_clean_review`
- [x] Logic: The shipping gate decides whether a join needs review → `tests/test_ship_routes.py::test_a_clean_join_of_the_default_branch_needs_no_review` and `tests/test_ship_routes.py::test_a_modify_delete_resolution_keeps_its_review`
- [x] Logic: A cached review on a refreshed feature keeps its Git-start budget → `tests/test_join_review_workflow.py::test_a_refreshed_feature_accepts_its_cached_review_with_one_git_start`
- [x] Logic: Pre-push checks a Complete plan kept through a conflict → `tests/test_join_review_workflow.py::test_pre_push_reviews_a_join_that_keeps_a_conflicted_complete_plan`
- [x] Logic: A required conflict review stays reusable and keeps the round count → `tests/test_join_review_workflow.py::test_a_required_conflict_review_is_reusable`
- [x] Logic: An explicit base can focus a refreshed join → `tests/test_join_review_workflow.py::test_explicit_base_follows_a_refreshed_join`
- [x] Logic: Closing a join review excludes changes carried in a refresh → `tests/test_join_review_workflow.py::test_a_closing_join_round_omits_carried_changes`
- [x] Logic: A closing review includes the revised merge message → `tests/test_join_review_workflow.py::test_a_closing_join_round_includes_the_revised_merge_message`
- [x] Logic: The local reviewer receives a binary resolution without raw file bytes → `tests/test_join_review_workflow.py::test_a_local_review_can_read_a_binary_conflict`
- [x] Logic: Cut conflict excerpts require the existing acknowledgment → `tests/test_join_review_workflow.py::test_a_cut_conflict_resolution_requires_acknowledgment`
- [x] Logic: A new conflict resolution opens a refreshed join review → `tests/test_join_review_workflow.py::test_a_new_conflict_opens_a_refreshed_join_review`
- [x] Logic: A clean refresh keeps review when a real merge edited a path Git still disputes → `tests/test_ship_routes.py::test_a_clean_refresh_with_a_disputed_edit_keeps_its_review`
- [x] Logic: A refresh keeps the review when Git recognizes a rename on the incoming side → `tests/test_join_review_workflow.py::test_a_rename_after_a_join_keeps_review_for_its_disputed_edit`
- [x] Logic: A long plan shows a bounded summary and a cut notice naming the plan → `tests/test_join_review_workflow.py::test_open_join_bundle_uses_summaries_for_changed_plans`
- [x] Logic: A focused amendment shows edits with Git text conversion disabled and NULs escaped → `tests/test_join_review_workflow.py::test_explicit_base_focuses_a_new_hunk_in_a_reviewed_join_file`
- [x] Logic: A closing local review can cite a binary resolution → `tests/test_join_review_workflow.py::test_a_local_review_can_read_a_binary_conflict`
- [x] Logic: An ordinary closing review names a changed binary without reading its bytes into the prompt or starting a binary probe → `tests/test_challenge_closing_scope.py::test_ordinary_closing_review_shows_a_changed_image_as_binary`
- [x] Logic: A conflict bundle leaves out the carried hunk in the same file → `tests/test_join_review_workflow.py::test_a_conflict_bundle_omits_a_carried_hunk_in_the_same_file`
- [x] Logic: The saved verdict requires acknowledgment when a cut round closes clean → `tests/test_join_review_workflow.py::test_cut_conflict_findings_cannot_become_clean_without_acknowledgment`

## Baseline + execution

Result: Passed
Evidence: `check --full --base origin/develop` passed both secret scans and selected no package gates. On the same starting code, 172 tests passed in `test_ship_routes.py`, `test_join_debt.py`, `test_challenge_rules.py` and `test_challenge_carry.py`.
Execution: One builder. Commit the failing reproductions and the passing non-join control separately. Implement the shared scope, then run the focused tests, static gates, all hook measurements and Complete. Run the independent review through `challenge`.

## Risks + recovery

Use Git's remerge diff to show each real merge resolution. For sizing, compare the final tree with Git's automatic merge of the inherited tips. A tip-only conflict stays out when no real merge edited the path. If a real merge edited the disputed path, keep the review and show those hunks. A refresh that absorbed the whole edit can require an extra review in this rare case. This also catches a refresh that absorbed one hunk and dropped another. Real merge conflicts require review. Join review needs Git 2.38 or later. Revert the fix to restore the prior behavior.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: The rebased branch passed 4,741 tests across 128 caller and scan test files. Git's own output confirmed the conflict region, the binary-file marker and the carried hunks excluded by the bundle. In both tip-only conflict cases, the real refresh was clean. A remaining hand edit still required review. All five default hook entries passed their work counts and timing checks against develop. Pre-push added 34 calls within a control variation of 2,816. Both sides used 63 Git starts and 78 process starts. The independent review of the rebased code was clean.
E2E: N/A — local Git and review logic proved with disposable Git repositories.
Real service: N/A — the comparison uses local Git.
AI calls: N/A — the existing reviewer receives the join comparison and its own merge messages.
Retro: The listed tests catch the review scope faults at the tests gate. The plan-order check caught the late plan commit. The rebuilt history puts the plan first. The file-length check caught the test file that grew on develop. The counted regression now sits with the shipping tests. The full-suite retry's relative Python import path affected the update fixture. Focused and develop runs used the normal test environment. Session startup was outside the first CPU control range. A trace showed no calls to changed files, and a rerun with the same sample counts passed. The deleted symbol test checked that the old review helpers had been removed. Shipping-gate tests replace it by asserting that clean joins pass and edited or conflicted joins require a review.

Delivery target: Merge
Delivery: Pending — required remote proof.
