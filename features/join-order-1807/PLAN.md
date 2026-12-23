# A join of main judges only the commits that main lacks

Status: Complete

## Outcome + scope

A branch that merges the default branch passes the commit order checks for each plan that it brings unchanged from there, with or without a `Hotfix:` line. Not covered, and filed as #1810: a landed `Pin:` row whose file moved, a landed Regression row whose test was renamed, a landed Autonomous mock whose plan the branch ticks, and a branch that starts from the default branch and merges the other way. Non-goals: the order rules, the size limits of a hotfix, the review of a join, and any rule for a branch without a merge.
Journeys: N/A — Hard Eng has no app screens; the change is inside one check.

## Sources + coverage

Sources: issue #1807, read in full
Reviewer: N/A — one short source.
Deliverables: None

- A landed plan that the join brings unchanged is judged only on commits that the default branch lacks: In scope — A join passes for an ordinary landed plan
- The branch's own commits are judged as before: In scope — The branch's own late work still fails
- A branch with no merge and no `Hotfix:` plan does no extra default-branch lookups: In scope — An ordinary branch asks Git nothing about the default branch

## Repository context

Owners: `.hooks/plan_order.py` (`_landed`, the hook run), `.hooks/plan_order_full.py` (the full check, which calls the same `_landed`), `.hooks/plan_hotfix.py` (`carried`, which says that a plan came in unchanged).
Same cause: the exemption was made for `Hotfix:` plans only, in the work on joins of #1200 and #1359; it helped those joins and left ordinary plans out. Searched `.hooks/` for `_landed(`, `carried(`, `unlanded_commits(` and `is_hotfix_text(`: both order checks read the one `_landed`. The size check of a hotfix has its own rule for a landed hotfix and is right for its use.
Single source: "this plan came in unchanged from the default branch" has one owner, `carried` in `.hooks/plan_hotfix.py`. Searched `.hooks/` for `held_text(`: no copy.

## Decisions + authorization

Blockers: None
Authority: Autonomous — "Every fix: plan commit first, then a failing test, then the fix" and "Find the cause before any repair" (the owner's handover, 23 December 2026). The merge has its own yes.

- Decision: the commits on the default branch each passed a pull request of their own, so their order is not judged again. This is the reason that the `Hotfix:` exemption already has.
- Decision: a plan counts as landed when its text is the text in the merged default-branch commit and no own commit touches it. What the branch point holds does not matter, because an earlier join can have brought an older version.
- Decision: every order check reads a join in the same way: only tests, screen changes and new screens of commits that the default branch lacks are judged, as if the landed commits were at the branch point. Plan rows and mocks count from the whole range, so landed rows and a landed mock still cover own work.
- Decision: a branch without a merge commit and without a `Hotfix:` plan keeps its verdict and starts no more Git process: the one history read also lists a merge that brought a judged commit.

## Acceptance + steps

- [x] Regression: a join failed "regression first" for a plan with no `Hotfix:` line → `tests/test_plan_order_join.py::test_a_join_does_not_judge_the_history_of_an_ordinary_plan_the_default_branch_holds`. The fix changes `.hooks/plan_order.py`, `.hooks/plan_order_full.py`, `.hooks/plan_hotfix.py`.
- [x] Logic: A join passes for an ordinary landed plan in the hook run and in the full check, when two landed changes touch one file, and for a plan row whose test came before the plan → `tests/test_plan_order_join.py::test_a_join_does_not_judge_the_history_of_an_ordinary_plan_the_default_branch_holds`
- [x] Logic: The branch's own late work still fails after a join, for a new plan and for a changed landed plan → `tests/test_plan_order_join.py::test_own_late_work_after_a_join_of_an_ordinary_plan_is_still_judged`
- [x] Logic: A join passes for a landed plan that the branch point holds in an older version: a draft whose rows landed later, and an old fix plan with no Regression row, in the hook run and in the full check → `tests/test_plan_order_join.py::test_a_join_does_not_judge_a_landed_plan_that_the_branch_point_holds_in_an_older_version`
- [x] Logic: The branch's own late work beside such a plan still fails, and the landed plan is not named → `tests/test_plan_order_join.py::test_own_late_work_beside_a_landed_plan_of_an_older_version_is_still_judged`
- [x] Logic: A join passes for a small screen edit and for a new screen that the default branch landed with no plan, in the hook run and in the full check → `tests/test_plan_order_join.py::test_a_join_does_not_judge_a_landed_screen_change_that_had_no_plan`
- [x] Logic: The branch's own screen change after such a join still fails, and the landed screen is not named → `tests/test_plan_order_join.py::test_own_screen_change_after_a_join_is_still_judged`
- [x] Logic: An own test that a landed plan already names passes, also after its row is ticked, and an own plan after its test still fails → `tests/test_plan_order_join.py::test_own_test_after_a_landed_plan_that_names_it_is_judged_against_the_landed_rows`
- [x] Logic: An ordinary branch asks Git nothing about the default branch → `tests/test_plan_order_join.py::test_an_ordinary_late_test_branch_skips_hotfix_git_lookups`

## Baseline + execution

Result: Passed
Evidence: `uv run --no-sync pytest tests/test_plan_order_join.py` on `adc93c13c` passed before the change.
Execution: One builder. Order: this plan, the failing tests, the fix. The code review runs through `challenge`.

Review declined: .hooks/plan_order_full.py:434 .hooks/plan_order_full.py:425 the second look of the full check still judges the Pin and Regression rows of a landed plan, so a join fails after a file moved or a test was renamed :: The base gives the same fault with no part of this change. Both joins ran on `develop` `adc93c13c` and on this change, each with an ordinary plan and with a `Hotfix:` plan: all are refused on both sides, and with a `Hotfix:` plan the messages are equal. #1810 holds the repair.

## Risks + recovery

- Risk: work reaches `develop` unjudged through a merge. Only commits that the remote default branch holds are left out, and that branch takes pull requests only.
- The branch opens with the `types-pyyaml` update of `main`, because the freshness gate fails on `develop` without it.
- Limit: the four cases of #1810 can still refuse a join. The first two ran on `develop` and fail there too; the other two were read in the code and not run.
- Limit: a pull request straight from a default branch that has no merge commit at all is judged as before.
- Recovery: revert the fix commit; no state is stored.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On the commit with only the tests, eight new cases failed: four joins of an ordinary landed plan, and four cases of own late work that also named the landed test. The code review then found that a plan which the branch point holds in an older version was still judged; on the commit with only its tests, all eight new cases failed, and they pass after the second fix. The second review found that a landed screen edit with no plan was still judged, and that an own test was not matched with landed rows; the same search found a landed new screen judged the same way. On the commit with only their tests, twelve new cases failed, and they pass after the third fix. After all fixes, the 38 test files that use the plan order code pass. The real join of `main` `4b1f0b52d` into `develop` `adc93c13c` failed "regression first" with the code of `develop` and passes with this change. The hook cost comparison against `develop` gives no more calls, imports, file opens, process starts or regex compiles for each of the five entries, and the CPU times are inside the control band. In `check --shard rest`, 22 gates passed; `source-freshness` could not read two other repositories from this machine and runs in CI.
E2E: N/A — a check with no user journey.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: The exemption was made for one plan form and not for the state it depends on, that the default branch holds the commits → `tests/test_plan_order_join.py::test_a_join_does_not_judge_the_history_of_an_ordinary_plan_the_default_branch_holds`. The freshness gate asked for a newer `types-pyyaml`, which `main` already held → None — the existing gate caught it; the commit of `main` is the first commit here.

Delivery target: Merge
Delivery: Pending — required remote proof.
