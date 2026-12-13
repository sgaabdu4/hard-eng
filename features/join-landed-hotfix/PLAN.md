# A join carries landed hotfixes without judging them again

Status: Complete

## Outcome + scope

A changed Hotfix plan that the branch point lacks but the default branch's tip holds with its `Hotfix:` line is carried: its own PR into the default branch judged it. A join of the default branch into develop then carries each such hotfix past its size and step-file rules and its follow-up hold, instead of judging it against the whole join; a hand edit in the join keeps the join's independent review, under the join rule of #1206. A plan the branch point holds keeps the follow-up hold as before. A hotfix PR into the default branch is still judged in full, because the default branch does not hold its plan yet. Non-goals: the hotfix rules themselves, the follow-up hold rule, the join route.
Journeys: N/A — Hard Eng has no app screens.

## Sources + coverage

Sources: issue #1228, read in full
Reviewer: N/A — one small source; the independent review runs on the build.
Deliverables: None

- Issue #1228 problem, a join that carries two hotfixes fails the size and step-file rules: In scope — A join into develop that carries two hotfix plans the default branch tip holds gives no hotfix problem
- Issue #1228 suggestion, a hotfix PR into the default branch is still judged in full: In scope — A hotfix PR into the default branch over the size cap still fails while the default branch tip lacks its plan

## Repository context

Owners: `.hooks/plan_hotfix.py` (`_holds`, `_carried`, `hotfix_problem`); the default branch name → `forge.release_branch`, unchanged.
Same cause: `plan_hotfix._landed` read only the branch point, so a join judged each landed hotfix against the whole join; the fix also reads the default branch tip and carries such a hotfix past its limits and its follow-up hold. Searched `_landed` and `hotfix_problem` in `.hooks`; `change_size` calls `hotfix_problem`, and no other rule judges a hotfix plan.
Single source: the default branch name → `forge.release_branch`, as the join review check reads it.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: The coordinator named the fix, the branch and the tests (12 Dec 2026); the PR is not merged here.
Hosts: the plan check runs in every host.

## Acceptance + steps

- [x] A join into develop that carries two hotfix plans the default branch tip holds gives no hotfix problem → `tests/test_plan_hotfix.py::test_a_join_that_carries_two_landed_hotfixes_passes`, with no follow-up and with an open follow-up plan both branches hold, in `.hooks/plan_hotfix.py`
- [x] A hotfix PR into the default branch over the size cap still fails while the default branch tip lacks its plan → `tests/test_plan_hotfix.py::test_a_hotfix_into_the_default_branch_is_still_judged_in_full`
- [x] Regression: a join of two landed hotfixes fails "more than 200 lines or 6 files" and "which no step names" → `tests/test_plan_hotfix.py::test_a_join_that_carries_two_landed_hotfixes_passes`, fixed in `.hooks/plan_hotfix.py`

## Baseline + execution

Result: Passed
Evidence: on origin/develop 249b627c4 a join of two 120-line landed hotfixes failed "242 changed lines in 2 files, more than 200" and "which no step names" for both plans (1 failed, 14 passed); a hotfix into the default branch over the cap failed as it should; after the first fix, the join with an open follow-up plan both branches hold failed the follow-up hold for both hotfix files before the carry fix.
Execution: one builder on `fix/join-landed-hotfix` from origin/develop in its own worktree: the failing test, then the fix, then the reviews; hook work keeps counts head <= base; the PR into develop says `Closes #1228` after `pr-text` passes, and the coordinator merges it.

## Risks + recovery

- A hotfix plan that lands on the default branch and is then edited on a task branch counts as landed, so the edit is the follow-up's work, as it already is once develop holds the plan. Recovery: revert the commit.

Review declined: .hooks/branch_cache.py:44 .hooks/change_size.py:875 .hooks/process_group.py:429 the cached full-check pass does not hold the default branch tip, so a rollback that removes a landed hotfix plan from the default branch can reuse an old pass :: a rollback of a landed hotfix plan on the default branch while a join is open is rare, and the join PR's CI runs every check again on its own checkout.
Review declined: .hooks/plan_hotfix.py:153 .hooks/gitlab_ci.py:968 .hooks/forge.py:492 .hooks/gitlab_ci.py:59 .hooks/ci_setup.py:194 .hooks/ci_setup.py:852 the GitLab default branch fallback needs the default branch ref, trusts a variable a pipeline can set, and reaches GitHub workflow generation :: the fallback is removed; a GitLab checkout with no `origin/HEAD` judges a join in full as before, never a false pass, and the #1228 join runs where `origin/HEAD` is present.
Review declined: .hooks/plan_hotfix.py:181 AGENTS.override.md:13 tests/test_plan_hotfix.py:196 a carried hotfix skips its follow-up hold, so a hand edit to a hotfix file while resolving a join conflict is not held :: the join rule of #1206 keeps the independent review for any join with an edited merge or a hand-resolved conflict, so that edit is reviewed; a hold on join edits needs git's own merge to tell carried lines from hand lines, which drew four further faults and was removed.
Review declined: .hooks/plan_hotfix.py:160 .hooks/plan_hotfix.py:166 .hooks/plan_hotfix.py:193 .hooks/gate_config.py:412 tests/test_plan_hotfix.py:184 the comparison of join edits against the default branch tip misses a dropped fix, blocks a clean join that merges different lines of one file, drops untracked and quoted names, and runs with no open follow-up :: the comparison is removed; a carried hotfix skips its follow-up hold, and a hand-made join change keeps the join's review under #1206.
Review declined: .hooks/plan_hotfix.py:148 a join with two landed hotfix plans looks up the default branch once per plan :: each lookup is one `git symbolic-ref` call, made only for a changed Hotfix plan that the branch point lacks, so only in a join's plan check; a join carries few hotfixes, and a shared cache would add stored state for a few milliseconds.
Review declined: .hooks/plan_hotfix.py:182 .hooks/push_text.py:270 .hooks/challenge.py:951 features/join-landed-hotfix/PLAN.md:7 a small join whose hand-resolved conflict edits a carried hotfix file passes with no follow-up hold and no independent review :: a change under the size limit skips the independent review everywhere by design, and a small hand edit in a join is such a change; the hotfix itself was reviewed in its own PR into the default branch, and the join PR's CI runs every check; telling a join apart on each small push would add git calls to the pre-push hook, which must not get slower.
Review declined: .hooks/plan_hotfix.py:156 .hooks/plans.py:751 a second hotfix from the default branch skips the first hotfix's follow-up hold in a local check without `--base`, since the local point comes from develop :: the second hotfix's PR into the default branch is judged against the default branch, where the first plan is held, so the hold runs there; the develop point on a hotfix branch is how the local check picks its base today, not part of this change.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: `tests/test_plan_hotfix.py` 16 passed on the head; the hook and test code equals de8b69188 except one docstring, and on de8b69188 the 7 test files that reach the hotfix rule 240 passed, Semgrep `performance.yaml` on `.hooks/plan_hotfix.py` gave 0 findings, and hook work against origin/develop read "counts head <= base: yes" for pre-push, session and guard; review rounds answered above.
E2E: N/A — a plan check rule, proved by the tests above.
Real service: N/A — no service is called.
AI calls: N/A — no AI or paid-media call.
Retro: Escaped bug: the hotfix rule knew one landed place, the branch point, and its tests never joined a hotfix into another branch; the new join test with two hotfixes, and its open follow-up case, fail if a carried hotfix is judged or held again. No lasting decision beyond this plan.

Delivery target: Merge
Delivery: Pending — required remote proof.
