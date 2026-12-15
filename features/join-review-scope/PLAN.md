# Review a join's own edits

Status: Ready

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
Same cause: #1206 waived review for clean joins only. #1228 preserved the review for hand edits and addressed a separate plan check. Searched the pre-push guard, ship status, ship ready and both challenge entry points. They use the shared review check or prompt.
Single source: Keep the existing join route in `ship_record` and small-change rule in `change_size.size_verdict`. Review enforcement and bundle preparation share the automatic merge scope.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: The coordinator requested the fix, the test commits and local checks. The coordinator owns the push.

## Acceptance + steps

- [ ] Regression: A join that only amends the debt file needs no review → `tests/test_ship_routes.py::test_a_join_that_only_amends_debt_needs_no_review` for `.hooks/challenge.py`, `.hooks/change_size.py`, `.hooks/push_text.py` and `.hooks/ship_record.py`
- [ ] Regression: A large hand edit gets a bundle containing only the edited file → `tests/test_ship_routes.py::test_a_join_review_covers_only_the_hand_edit` for `.hooks/challenge_bundle.py` and `.hooks/challenge_host.py`
- [ ] Logic: A branch with independent commits keeps a whole-branch bundle → `tests/test_ship_routes.py::test_a_non_join_review_covers_the_whole_branch`
- [ ] Logic: A clean join still needs no review → `tests/test_ship_routes.py::test_a_clean_join_of_the_default_branch_needs_no_review`
- [ ] Regression: A review keeps its original scope if the default branch advances while the review runs → `tests/test_ship_routes.py::test_a_join_review_still_covers_only_its_edits_if_the_default_tip_moves` for `.hooks/challenge_tree.py`

## Baseline + execution

Result: Passed
Evidence: `check --full --base origin/develop` passed both secret scans and selected no package gates. On the same starting code, 172 tests passed in `test_ship_routes.py`, `test_join_debt.py`, `test_challenge_rules.py` and `test_challenge_carry.py`.
Execution: One builder. Commit the failing reproductions and the passing non-join control separately. Implement the shared scope, then run the focused tests, static gates, all hook measurements and Complete. Run the independent review through `challenge`.

## Risks + recovery

Use the same comparison for sizing and review. If the shipping base advances and the join merges it again, compare the automatic merge of the two branch tips to keep the earlier hand edits in scope. If Git cannot provide an automatic merge tree, use the ordinary review. Revert the fix to restore the prior comparison.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Pending implementation.
E2E: N/A — local Git and review logic proved with disposable Git repositories.
Real service: N/A — the comparison uses local Git.
AI calls: N/A — the existing reviewer receives a narrower diff. Reviewer calls and output stay the same.
Retro: Pending

Delivery target: PR
Delivery: Pending — required remote proof.
