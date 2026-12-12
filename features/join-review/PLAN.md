# A clean join of the default branch needs no second review

Status: Complete

## Outcome + scope

A join of the default branch into the base needs no new independent review when it holds no hand-made change: every non-merge commit it adds is on the default branch, and each merge commit it adds that is not on the default branch holds git's own merge of its two parents (`git merge-tree --write-tree`). The test reuses the join route's own checks in `ship_record`, and it runs only where a review would be asked for, so a branch whose review record already passes the review check starts no added process; a clean join whose record holds open findings, as the #1206 join did, runs the test and passes. The push guard, `ship --stage ready` and `ship --stage merge` read the same rule. A join with a hand-resolved conflict, an edited merge or an own commit keeps the review. Non-goals: the size rule, the review of any other branch, the join merge route itself.
Journeys: N/A — Hard Eng has no app screens.

## Sources + coverage

Sources: issue #1206, read in full; the coordinator's message of 12 Dec that names the rule and the places that ask for a review, read in full
Reviewer: Codex second reader, 12 Dec — 5 points; fixed: a hand-resolved conflict case, the refusal before the fix, each refused case named, the ship rows, a Later row for the 9 findings, the merge wording, the delivery steps; not changed: a merge that is already on the default branch is not checked again, as the code reads only merges outside it
Deliverables: None

- Issue #1206 problem, a join of main into develop cannot be pushed when its fresh review gives findings: In scope — A clean join of a big main change into develop, with a merge commit or as a fast-forward, and with a review record that holds open findings, passes the push guard with no review; before the fix the guard refuses it with "has no independent review", or with "found problems that nothing answers" when its record holds open findings
- Issue #1206 suggestion, no new review when every non-merge commit is on main and the merge tree equals git's own merge: In scope — A join with an edited merge commit, an own commit or a hand-resolved conflict is still refused with no review
- Coordinator's message, every place that asks for a review of a join agrees: In scope — `ship --stage ready` and `ship --stage merge` need no review for a clean join and still need one for each refused case, as the push guard does
- Coordinator's message, the 9 review findings on the hotfix code that blocked the join: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); the coordinator's message of 12 Dec sends them to the follow-up plan `features/sentry-hosted-sources/PLAN.md`, after this fix lets the join merge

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

- [x] A clean join of a big main change into develop, with a merge commit or as a fast-forward, and with a review record that holds open findings, passes the push guard with no review; before the fix the guard refuses it with "has no independent review", or with "found problems that nothing answers" when its record holds open findings → `tests/test_ship_routes.py::test_a_clean_join_of_the_default_branch_needs_no_review`, in `.hooks/ship_record.py` and `.hooks/challenge.py`
- [x] A join with an edited merge commit, an own commit or a hand-resolved conflict is still refused with no review → `tests/test_ship_routes.py::test_a_clean_join_of_the_default_branch_needs_no_review`
- [x] `ship --stage ready` and `ship --stage merge` need no review for a clean join and still need one for each refused case, as the push guard does → `tests/test_ship_routes.py::test_a_clean_join_of_the_default_branch_needs_no_review`, through `challenge.shipping_note` and `ship_status.reviewed`
- [x] Regression: a clean join of a big main change is refused by the push guard with "has no independent review" → `tests/test_ship_routes.py::test_a_clean_join_of_the_default_branch_needs_no_review`, fixed in `.hooks/ship_record.py`, `.hooks/challenge.py` and `AGENTS.override.md`

## Baseline + execution

Result: Passed
Evidence: on origin/develop 9ee369adf the clean-join case failed with "has no independent review", and the edited-merge and own-commit cases were refused as they should be (1 failed, 2 passed); the coordinator's real join of the #1200 hotfix was refused the same way.
Execution: one builder on `fix/join-review` from origin/develop in its own worktree: the failing test, then the fix, then the reviews; no new mode or option; hook work keeps counts head <= base; the PR into develop says `Closes #1206` after `pr-text` passes, and the coordinator merges it.

## Risks + recovery

- A join that git merges on its own but whose combination breaks a test is not reviewed again. The join PR's CI runs the whole suite on it. Recovery: revert the commit.

Review declined: .hooks/challenge.py:955 a hotfix PR into main whose branch merges develop can pass with no review :: such a branch passes only with no commit of its own, so it holds only develop commits, each reviewed in its own PR; a hotfix holds its own fix commit, which the test refuses.
Review declined: .hooks/ship_record.py:106 a checkout made with `git init` and fetches has no `origin/HEAD`, so a real join still asks for a review :: the check then asks for a review as it does today, never a false pass; `git clone` writes `origin/HEAD` and a CI checkout names the default branch in its event file.
Review declined: .hooks/ship_record.py:121 a merge driver set only in the checking clone can rebuild a hand-resolved tree :: a clone-local `ours` driver that matches a hand resolution exactly is rare, and the join PR's CI still runs every gate on the merged tree.
Review declined: .hooks/ship_record.py:106 a big push with no review starts three Git processes for the join test before its refusal :: the test runs only on a path that already refuses the push or the ship stage, where a join must be told from other work, and that needs Git; every path that passes starts no added process.
Review declined: .hooks/ship_record.py:124 .hooks/challenge.py:955 the refusal factory builds a closure on every big check, even when the stored review passes :: a closure is one function object and starts no process; hook work shows pre-push counts equal to base, and a direct helper at each of the three refusal sites would push `challenge.py` past its 1000-line limit.
Review declined: .hooks/ship_record.py:121 Git older than 2.38 has no `merge-tree --write-tree` :: the command then fails and the check asks for a review as it does today, never a false pass.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: at 65c21f0f8, rebased on origin/develop 6e3f195a8: `tests/test_ship_routes.py` 18 passed; the 23 test files that reach `checked_review`, `shipping_note`, `ship_record` and the push guard 1133 passed (before the rebase); the 9 test files that read `AGENTS.override.md` with `tests/test_skill_links.py` 836 passed; Semgrep `performance.yaml` on the two hook files 0 findings; hook work against origin/develop reads "counts head <= base: yes" for pre-push, session and guard, with the pre-push counts equal to base; second reader and two review rounds answered above.
E2E: N/A — a push and ship rule, proved by the tests above.
Real service: N/A — no service is called.
AI calls: N/A — no AI or paid-media call.
Retro: Escaped bug: the join route (`ship_record.route`) learned joins, but the review check that the push guard and ship share did not, and no test pushed a big join; the new route test covers a clean join, a fast-forward join and three refused joins, so a review check that forgets joins fails it. No lasting decision beyond the rule text in `AGENTS.override.md`.

Delivery target: Merge
Delivery: Pending — required remote proof.
