# A join carries landed hotfixes without judging them again

Status: Complete

## Outcome + scope

A Hotfix plan counts as landed when the default branch's tip holds it with its `Hotfix:` line, as well as when the branch point holds it. A join of the default branch into develop then carries each landed hotfix without the hotfix size and step-file rules judging the whole join. A hotfix PR into the default branch is still judged in full, because the default branch does not hold its plan yet. Non-goals: the hotfix rules themselves, the follow-up hold rule, the join route.
Journeys: N/A — Hard Eng has no app screens.

## Sources + coverage

Sources: issue #1228, read in full
Reviewer: N/A — one small source; the independent review runs on the build.
Deliverables: None

- Issue #1228 problem, a join that carries two hotfixes fails the size and step-file rules: In scope — A join into develop that carries two hotfix plans the default branch tip holds gives no hotfix problem
- Issue #1228 suggestion, a hotfix PR into the default branch is still judged in full: In scope — A hotfix PR into the default branch over the size cap still fails while the default branch tip lacks its plan

## Repository context

Owners: `.hooks/plan_hotfix.py` (`_landed`, `hotfix_problem`); the default branch name → `forge.release_branch`.
Same cause: `plan_hotfix._landed` read only the branch point, so a join judged each landed hotfix against the whole join; the fix also reads the default branch tip. Searched `_landed` and `hotfix_problem` in `.hooks`; `change_size` calls `hotfix_problem`, and no other rule judges a hotfix plan.
Single source: the default branch name → `forge.release_branch`, as the join review check reads it.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: The coordinator named the fix, the branch and the tests (12 Dec 2026); the PR is not merged here.
Hosts: the plan check runs in every host.

## Acceptance + steps

- [x] A join into develop that carries two hotfix plans the default branch tip holds gives no hotfix problem → `tests/test_plan_hotfix.py::test_a_join_that_carries_two_landed_hotfixes_passes`, with a clone and a GitLab CI checkout, in `.hooks/plan_hotfix.py` and `.hooks/forge.py`
- [x] A hotfix PR into the default branch over the size cap still fails while the default branch tip lacks its plan → `tests/test_plan_hotfix.py::test_a_hotfix_into_the_default_branch_is_still_judged_in_full`
- [x] Regression: a join of two landed hotfixes fails "more than 200 lines or 6 files" and "which no step names" → `tests/test_plan_hotfix.py::test_a_join_that_carries_two_landed_hotfixes_passes`, fixed in `.hooks/plan_hotfix.py` and `.hooks/forge.py`

## Baseline + execution

Result: Passed
Evidence: on origin/develop 249b627c4 a join of two 120-line landed hotfixes failed "242 changed lines in 2 files, more than 200" and "which no step names" for both plans (1 failed, 14 passed); a hotfix into the default branch over the cap failed as it should; the GitLab checkout case failed the same way before the resolver change.
Execution: one builder on `fix/join-landed-hotfix` from origin/develop in its own worktree: the failing test, then the fix, then the reviews; hook work keeps counts head <= base; the PR into develop says `Closes #1228` after `pr-text` passes, and the coordinator merges it.

## Risks + recovery

- A hotfix plan that lands on the default branch and is then edited on a task branch counts as landed, so the edit is the follow-up's work, as it already is once develop holds the plan. Recovery: revert the commit.

Review declined: .hooks/branch_cache.py:44 .hooks/change_size.py:875 .hooks/process_group.py:429 the cached full-check pass does not hold the default branch tip, so a rollback that removes a landed hotfix plan from the default branch can reuse an old pass :: a rollback of a landed hotfix plan on the default branch while a join is open is rare, and the join PR's CI runs every check again on its own checkout.
Review declined: .hooks/plan_hotfix.py:148 a join with two landed hotfix plans looks up the default branch once per plan :: each lookup is one `git symbolic-ref` call, made only for a changed Hotfix plan that the branch point lacks, so only in a join's plan check; a join carries few hotfixes, and a shared cache would add stored state for a few milliseconds.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: `tests/test_plan_hotfix.py` 16 passed; the 43 test files that reach the hotfix rule, `ci_setup`, `ship_record` and `forge.release_branch` 1722 passed; Semgrep `performance.yaml` on `.hooks/plan_hotfix.py` and `.hooks/forge.py` 0 findings; hook work against origin/develop reads "counts head <= base: yes" for pre-push, session and guard; two review rounds answered above.
E2E: N/A — a plan check rule, proved by the tests above.
Real service: N/A — no service is called.
AI calls: N/A — no AI or paid-media call.
Retro: Escaped bug: the hotfix rule knew one landed place, the branch point, and its tests never joined a hotfix into another branch; the new join test with two hotfixes, and its GitLab case, fail if a landed hotfix is judged again. No lasting decision beyond this plan.

Delivery target: Merge
Delivery: Pending — required remote proof.
