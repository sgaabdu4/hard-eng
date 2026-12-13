# Hotfix stacks, shared checkouts and inflated PR bases

Status: Ready

## Outcome + scope

Three items of issue #1135. Item 7: a Hotfix plan's size cap and step-file rule count only the hotfix's own commits; a feature stacked on top of an unmerged hotfix no longer counts against it, and a hotfix over the cap still fails under a stacked feature. Non-goals: the other items of #1135, the hotfix rules themselves.
Journeys: N/A — Hard Eng has no app screens.

## Sources + coverage

Sources: issue #1135 items 7, 20 and 21, read in full
Reviewer: N/A — one source; the independent review runs on the build.
Deliverables: None

- Issue #1135 item 7, a Hotfix plan's size cap measures the whole stack: In scope — A feature stacked on top of an unmerged hotfix does not count against the hotfix's size cap or step files

## Repository context

Owners: `.hooks/plan_hotfix.py` (`own_problems`, `hotfix_problem`, the hotfix's span).
Same cause: `plan_hotfix.own_problems` measured every change from the branch point, so commits stacked after the hotfix counted as the hotfix's; the fix ends the hotfix's span before the first later commit that adds another plan, since stacked work starts with its own plan; a later commit with no plan of its own stays the hotfix's. Searched `own_problems` and `_size` in `.hooks` and `tests`; only `hotfix_problem` calls them.
Single source: the hotfix's files → the plan's step lines (`named_files`).

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: The coordinator assigned items 7, 20 and 21 of #1135 with the triage's smallest fixes (13 Dec 2026); the PR is not merged here.
Hosts: the plan check runs in every host.

## Acceptance + steps

- [ ] A feature stacked on top of an unmerged hotfix does not count against the hotfix's size cap or step files → `tests/test_plan_hotfix.py::test_a_feature_stacked_on_a_hotfix_does_not_count_against_it`, in `.hooks/plan_hotfix.py`
- [ ] A hotfix over the cap still fails under a stacked feature → `tests/test_plan_hotfix.py::test_a_hotfix_over_the_cap_still_fails_under_a_stacked_feature`
- [ ] Regression: a 50-line hotfix with a 200-line feature stacked on it fails the cap and the step-file rule → `tests/test_plan_hotfix.py::test_a_feature_stacked_on_a_hotfix_does_not_count_against_it`, fixed in `.hooks/plan_hotfix.py`

## Baseline + execution

Result: Passed
Evidence: on origin/develop aa59b5505 a 50-line hotfix with a stacked 200-line feature failed "touches src/b.py, which no step names" and "249 changed lines in 2 files, more than 200" (1 failed, 17 passed).
Execution: one builder on `fix/batch-1135-guards` from origin/develop in the reused checkout: a failing test, then the fix, for each item; then the reviews; hook work keeps counts head <= base; the PR into develop says `Refs #1135` after `pr-text` passes, and the coordinator merges it.

## Risks + recovery

- Hotfix work committed after a stacked plan falls outside the hotfix's span and counts as the stacked work. Recovery: revert the commits.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — plan and hook rules, proved by the tests above.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI or paid-media call.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
