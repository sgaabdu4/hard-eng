# Look prepare passes the plan and keeps the URL query

Status: Complete

## Outcome + scope

`look prepare` gives `look` the plan that its route groups name, so an earlier clean verdict of that plan carries and the same pictures are not read again. It also joins each page to the path of the base URL and keeps the base URL's query at the end. Non-goals: a run for each plan when the groups name more than one plan (look still runs once with no plan then, and says so), and any change to `look` itself.

## Sources + coverage

Sources: a client report of two `look prepare` faults (no `--plan` given to `look`; a base URL with a query string captured the wrong page), read in full.
Reviewer: N/A — one source; the two faults are the acceptance lines below.
Deliverables: None

- No plan given to look: In scope — `look prepare` passes the one plan that its route groups name
- A base URL with a query string: In scope — `look prepare` keeps the query of the base URL after the page

## Repository context

Owners: `look_prepare.prepare` builds each page URL and starts `look`; `ui_needs.RouteGroup.plans` names the plans of each route group, from the same plan set that the check judges.
Same cause: N/A — no earlier fix of either fault.
Single source: the plan comes from the route groups that the check already built; no second plan lookup.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the owner's standing goal of 10 Dec (deterministic, token-efficient checks in every project) and the order to unblock client threads first.

## Acceptance + steps

- [ ] `look prepare` passes the one plan that its route groups name → `tests/test_look_prepare.py::test_look_prepare_passes_the_one_plan_that_its_route_groups_name`
- [ ] `look prepare` keeps the query of the base URL after the page → `tests/test_look_prepare.py::test_look_prepare_keeps_the_query_of_the_base_url`
- [ ] With more than one plan, `look prepare` says that look runs with no plan → `tests/test_look_prepare.py::test_look_prepare_takes_every_missing_capture_and_the_look_so_the_push_check_passes`

## Baseline + execution

Result: Pending
Evidence: Pending
Execution: The task owner, this session.

## Risks + recovery

A plan with uncommitted edits makes `look --plan` refuse; the refusal names the step. Undo: revert the commits.

## ux_reference

N/A — no visible UI; a command's arguments change.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey; the tests drive `look prepare` with a fake browser and a fake reviewer.
Real service: N/A — no outside service is called.
AI calls: N/A — the tests use a fake reviewer.
Retro: Pending
Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to develop.
