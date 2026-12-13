# A hotfix meets develop's plan rules before it merges

Status: Complete

## Outcome + scope

On the hotfix route (a PR into the default branch while the shipping base is a develop branch), `ship --stage ready` fetches develop and the default branch and runs develop's own `change_size.judged_stage`, from a snapshot of develop, on the hotfix's checkout, from the hotfix's branch point on the default branch, with no stored pass. So develop's rules judge only the hotfix's own changes and history. A plan failure refuses the ship and names the plan; a develop with no Hard Eng plan check, or a run that fails another way, also refuses. A trial merge of develop and the head, which is the join's own merge, only names each file of the hotfix's own changes that conflicts, because only the join can port it; a conflicted tree is never judged, since every way to resolve it mixes develop's drift into the hotfix's diff. Develop's check runs with Python's isolated mode, so a module in the hotfix checkout cannot stand in for one it imports, and it reads develop's own reference files, as the join will. Non-goals: the plan rules themselves, the join route, other routes, and GitLab's ship, whose tests hold no route harness for a hotfix.
Journeys: N/A — Hard Eng has no app screens.

## Sources + coverage

Sources: issue #1221, read in full
Reviewer: N/A — one small source; the independent review runs on the build.
Deliverables: None

- Issue #1221 suggestion 1, name each conflicted file before the merge: In scope — A hotfix whose file conflicts with develop passes ship ready and prints the conflicted file
- Issue #1221 suggestion 2, judge the hotfix's plans with develop's plan rules on a scratch merge: In scope — A hotfix whose plan fails develop's plan rules is refused at ship ready with the plan's problem

## Repository context

Owners: `.hooks/ship_scope.py` (ready-stage scope: `hotfix_join`, `_merged`); the call in `ship_scope.verify_stage_files_and_checks` after the cheaper checks, only for a PR into the default branch; the fetch → `shipping._fetch_remote_base`; develop's code → `ship_actions.snapshot`; the plan judgement → develop's `change_size.judged_stage`.
Same cause: `ship --stage ready` judged a hotfix only with the default branch's own code, so a plan rule that only develop holds failed after the merge, in the join, where the hotfix could no longer change; the fix judges the hotfix with develop's code before the merge. Searched `route(` callers in `.hooks`; GitHub's ready runs `ship_scope.verify_stage_files_and_checks`, and no other step judges a hotfix with the base branch's code.
Single source: the plan rules → develop's own `change_size.judged_stage`; the route → `ship_record.route`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: The coordinator named the fix, the branch, the reuse of `change_size.judged_stage` and the `rerere.enabled=false` merge (12 Dec 2026); the PR is not merged here.
Hosts: ship runs in every host.

## Acceptance + steps

- [x] A hotfix whose plan fails develop's plan rules is refused at ship ready with the plan's problem → `tests/test_hotfix_join.py::test_a_hotfix_that_fails_the_base_branch_plan_rules_is_refused`, in `.hooks/ship_scope.py`
- [x] A hotfix whose file conflicts with develop passes ship ready and prints the conflicted file → `tests/test_hotfix_join.py::test_a_hotfix_that_meets_the_base_branch_plan_rules_passes_and_names_a_conflict`, for a code file and for a test file that both branches add to
- [x] A develop branch with no Hard Eng plan check refuses the hotfix → `tests/test_hotfix_join.py::test_a_base_branch_with_no_plan_check_refuses_the_hotfix`
- [x] An earlier hotfix plan that waits for its join does not refuse this hotfix → `tests/test_hotfix_join.py::test_an_earlier_hotfix_that_waits_for_its_join_does_not_refuse_this_one`
- [x] Regression: a hotfix plan with no Regression row passes ship ready and fails only in the join → `tests/test_hotfix_join.py::test_a_hotfix_that_fails_the_base_branch_plan_rules_is_refused`, fixed in `.hooks/ship_scope.py`

## Baseline + execution

Result: Passed
Evidence: on origin/develop c6239c58c `ship ready` passed a hotfix whose plan named a fix with no Regression row, and printed no conflict (2 failed); the trial-tree design then refused a hotfix whose test conflicted in a shared test file ("acceptance names tests that do not exist"), and an earlier hotfix plan that waits for its join refused the next hotfix ("plan is Ready; this check requires Complete"). Replays of landed hotfixes with develop's code of their time: #1200 refused for its missing Regression row, #1220 and #1236 pass; on a judged trial merge #1220 counted 307, 336 or 298 lines by conflict side, so the trial only names conflicts.
Execution: one builder on `fix/hotfix-develop-rules` beside #1237, in its own worktree: the failing test, then the fix, then the reviews; hook work keeps counts head <= base; the PR into develop says `Closes #1221` after `pr-text` passes, and the coordinator merges it.

## Risks + recovery

- A hotfix ship now fetches develop and the default branch, checks out develop's code and runs its plan check, which adds seconds to `ship ready` on the hotfix route only. Recovery: revert the commits.
- Develop's code reads develop's own reference files, such as the UX rule labels, so a hotfix whose rows use labels develop renamed is refused before the merge, as the join would refuse it after.

Review fixed: round 1 of the trial-tree design, .hooks/ship_scope.py:449 the trial loaded the hotfix's own validator, .hooks/ship_scope.py:450 a missing validator passed, .hooks/ship_scope.py:400 an earlier hotfix's plan came into scope, .hooks/ship_scope.py:428 `-X ours` left modify/delete conflicts and needs Git 2.43, .hooks/ship_scope.py:448 the trial lacked submodules, .hooks/ship_scope.py:385 the route lookup ran for every PR; develop's code now judges the prepared hotfix checkout from its branch point, a missing plan check refuses, and the lookup runs only for a PR into the default branch.

Review fixed: round 2, .hooks/ship_scope.py:400 `released_plans` took its point from develop, so an earlier hotfix plan that waits for its join came into scope; develop's check now runs with the default branch as the release point.

Review fixed: round on the rebase onto aa59b5505, .hooks/ship_scope.py:452 the judge had the checkout on its import path, so a hotfix `json.py` could pass it: it now runs with `-I`, as `update_gates.py` does; .hooks/ship_scope.py:437 the trial merged against conflict markers from develop and the default branch, so an earlier hotfix's conflict was named: the notice now uses the join's own merge of develop and the head, limited to the hotfix's own files; .hooks/ship_scope.py:406 the local default branch was an extra release reference; .hooks/ship_scope.py:435 two fetches became one; tests/test_ship_routes.py:55 a stand-in validator on develop now proves develop's code decides.

Review declined: .hooks/ship_scope.py:445 .hooks/plans.py:246 features/hotfix-develop-rules/PLAN.md:7 develop's UX reference labels judge a hotfix whose rows use the default branch's labels :: the join is judged with develop's labels too, so a hotfix that fails them fails the join; judging with develop's reference is the prediction this check makes, and the plan text now says so.

Review declined: .hooks/ship_scope.py:459 .hooks/ship_actions.py:874 .hooks/merge_guard.py:103 a refused `ship ready` leaves an earlier passed record for the same head, which the merge guard still accepts :: every ready refusal keeps the earlier record today, such as a new review thread or a failed check, and the record proves only that this same head passed ship ready once; a change to that rule belongs to the ship record, not to the hotfix check.

Review fixed: round on the CI Semgrep fix, .hooks/ship_scope.py:453 the develop snapshot took the raw process environment, which CI's Semgrep reads as tainted subprocess input: it now takes `snapshot_environment`, as the other snapshot callers do; .hooks/ship_scope.py:434 the join's fetch copied `shipping._fetch_remote_base`: that helper now fetches more branches in its one call, and the join uses it.

Review declined: .hooks/ship_scope.py:440 features/hotfix-develop-rules/PLAN.md:35 develop renames a file and edits the line the hotfix changes, so the conflict shows at the new path and the notice skips it :: the notice is advice only and refuses nothing; the join's own merge stops at that conflict and names the path, and matching renames would add rename detection to a rare case.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: at ccf29ca1b the 11 test files that reach the hotfix route or ship passed (735); ruff, ruff format and the gate's pyrefly clean on the changed files; Semgrep `performance.yaml` on `.hooks/ship_scope.py` gave 0 findings; hook work against origin/develop read "counts head <= base: yes" for pre-push, session and guard; review rounds answered above, the closing round clean.
E2E: N/A — a ship step, proved by the ship tests above.
Real service: N/A — the change calls no new service: it reuses the ship code's existing git fetch of the base branch, and its other steps run on the local checkout.
AI calls: N/A — no AI or paid-media call.
Retro: Escaped bug: `ship ready` judged a hotfix only with the default branch's code, and no test judged a hotfix with develop's rules; the new tests fail if a develop-only plan failure passes, if a conflict refuses or goes unnamed, or if an earlier hotfix that waits for its join refuses the next one. Lasting lesson, kept in this plan: a judged trial merge mixes develop's drift into a conflicted file, so a hotfix is judged on its own checkout.

Delivery target: Merge
Delivery: Pending — required remote proof.
