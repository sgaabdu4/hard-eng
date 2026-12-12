# A hotfix meets develop's plan rules before it merges

Status: Ready

## Outcome + scope

On the hotfix route (a PR into the default branch while the shipping base is a develop branch), `ship --stage ready` makes a trial join in a scratch copy: develop merged with the default branch, then the head merged on top. The trial's own Hard Eng code, which is develop's, judges the plans with `change_size.judged_stage` against the first merge, so only the hotfix's own changes are judged. A plan failure refuses the ship and names the plan; any other failure of that run also refuses. A file that the head conflicts with develop in is named in a printed notice, because only the join can port it; the judged tree keeps develop's side of a conflicting part, so conflict markers never count as changed lines. Non-goals: the plan rules themselves, the join route, other routes, and GitLab's ship, whose tests hold no route harness for a hotfix.
Journeys: N/A — Hard Eng has no app screens.

## Sources + coverage

Sources: issue #1221, read in full
Reviewer: N/A — one small source; the independent review runs on the build.
Deliverables: None

- Issue #1221 suggestion 1, name each conflicted file before the merge: In scope — A hotfix whose file conflicts with develop passes ship ready and prints the conflicted file
- Issue #1221 suggestion 2, judge the hotfix's plans with develop's plan rules on a scratch merge: In scope — A hotfix whose plan fails develop's plan rules is refused at ship ready with the plan's problem

## Repository context

Owners: `.hooks/ship_scope.py` (ready-stage scope: `hotfix_join`, `_joined`, `_tree`); the call in `ship_scope.verify_stage_files_and_checks` after the cheaper checks; the scratch copy → `ship_actions.snapshot`; the plan judgement → `change_size.judged_stage`.
Same cause: `ship --stage ready` judged a hotfix only with the default branch's own code, so a plan rule that only develop holds failed after the merge, in the join, where the hotfix could no longer change; the fix judges the hotfix with develop's code on a trial join before the merge. Searched `route(` callers in `.hooks`; GitHub's ready runs `ship_scope.verify_stage_files_and_checks`, and no other step judges a hotfix with the base branch's code.
Single source: the plan rules → the trial tree's own `change_size.judged_stage`; the route → `ship_record.route`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: The coordinator named the fix, the branch, the reuse of `change_size.judged_stage` and the `rerere.enabled=false` merge (12 Dec 2026); the PR is not merged here.
Hosts: ship runs in every host.

## Acceptance + steps

- [ ] A hotfix whose plan fails develop's plan rules is refused at ship ready with the plan's problem → `tests/test_hotfix_join.py::test_a_hotfix_that_fails_the_base_branch_plan_rules_is_refused`, in `.hooks/ship_scope.py`
- [ ] A hotfix whose file conflicts with develop passes ship ready and prints the conflicted file → `tests/test_hotfix_join.py::test_a_hotfix_that_meets_the_base_branch_plan_rules_passes_and_names_a_conflict`
- [ ] Regression: a hotfix plan with no Regression row passes ship ready and fails only in the join → `tests/test_hotfix_join.py::test_a_hotfix_that_fails_the_base_branch_plan_rules_is_refused`, fixed in `.hooks/ship_scope.py`

## Baseline + execution

Result: Pending
Evidence: Pending
Execution: one builder on `fix/hotfix-develop-rules` beside #1237, in its own worktree: the failing test, then the fix, then the reviews; hook work keeps counts head <= base; the PR into develop says `Closes #1221` after `pr-text` passes, and the coordinator merges it.

## Risks + recovery

- A hotfix ship now fetches develop and the default branch and judges a scratch copy, which adds seconds to `ship ready` on the hotfix route only. Recovery: revert the commits.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — a ship step, proved by the ship tests above.
Real service: N/A — the tests fake the GitHub calls; the fetch is the only git network call.
AI calls: N/A — no AI or paid-media call.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
