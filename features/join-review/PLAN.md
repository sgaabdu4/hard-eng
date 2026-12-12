# A clean join of the default branch needs no second review

Status: Ready

## Outcome + scope

A join of the default branch into the base needs no new independent review when it holds no hand-made change: every non-merge commit it adds is on the default branch, and each merge commit it adds holds git's own merge of its two parents. The push guard, `ship --stage ready` and `ship --stage merge` read the same rule. A join with a hand-resolved conflict, an edited merge or an own commit keeps the review. Non-goals: the size rule, the review of any other branch, the join merge route itself.
Journeys: N/A — Hard Eng has no app screens.

## Sources + coverage

Sources: issue #1206, read in full; the coordinator's message of 12 Dec that names the rule and the places that ask for a review, read in full
Reviewer: N/A — a small fix with the rule named by the issue and the coordinator; the independent review runs on the build.
Deliverables: None

- Issue #1206 problem, a join of main into develop cannot be pushed when its fresh review gives findings: In scope — A clean join of a big main change into develop passes the push guard with no review
- Issue #1206 suggestion, no new review when every non-merge commit is on main and the merge tree equals git's own merge: In scope — A join whose merge commit holds a hand-made change, or that adds its own commit, is still refused with no review
- Coordinator's message, every place that asks for a review of a join agrees: In scope — `ship --stage ready` and `ship --stage merge` print no review line and need no review for a clean join, as the push guard does

## Repository context

Owners: `.hooks/ship_record.py` (`is_join`, `_carries_own_work`, the join test); `.hooks/challenge.py` (`checked_review`, which the push guard, `shipping_note` and `ship_status.reviewed` call).
Same cause: `push_text.enforce_push_challenge`, `ship_actions.pass_review` (ready and merge) and `ship_status.reviewed` all reach `challenge.checked_review`; searched `checked_review` and `shipping_note` in `.hooks`, and no other place asks for a review.
Single source: the join test → `ship_record`, shared with the ship route `is_join`; the default branch → `forge.release_branch`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: The coordinator named the rule, the branch and the places that must agree (12 Dec 2026); the PR is not merged here.
Hosts: the push guard and `ship` run in every host.

## Acceptance + steps

- [ ] A clean join of a big main change into develop passes the push guard with no review → `tests/test_ship_routes.py::test_a_clean_join_of_the_default_branch_needs_no_review`, in `.hooks/ship_record.py` and `.hooks/challenge.py`
- [ ] A join whose merge commit holds a hand-made change, or that adds its own commit, is still refused with no review → `tests/test_ship_routes.py::test_a_clean_join_of_the_default_branch_needs_no_review`
- [ ] `ship --stage ready` and `ship --stage merge` print no review line and need no review for a clean join, as the push guard does → `tests/test_ship_routes.py::test_a_clean_join_of_the_default_branch_needs_no_review`

## Baseline + execution

Result: Pending
Evidence: Pending — the build records it
Execution: one builder in this worktree: the failing test, then the fix, then the closing review.

## Risks + recovery

- A join that git merges on its own but whose combination breaks a test is not reviewed again. The join PR's CI runs the whole suite on it. Recovery: revert the commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending — the build records it
E2E: N/A — a push and ship rule, proved by the tests above.
Real service: N/A — no service is called.
AI calls: N/A — no AI or paid-media call.
Retro: Pending — the build runs it

Delivery target: Merge
Delivery: Pending — required remote proof.
