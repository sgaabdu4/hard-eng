# Five small plan and check faults: coverage text, delivery target, env debt, not-applicable rules, Surface routes

Status: Draft

## Outcome + scope

Five open issues, each checked on develop `d19b6aa21` before any change.
1. #1063: a `Later` row with no decider gets a message that offers only `client` and `user`. The message and the form list now also name the two forms for a choice by the task owner or coordinator: a `Proposal` row whose `yes — user|client` cites the standing authority, and `Later — coordinator — Authority: "<quote>" (<place>)` when a standing record holds the quote. What the check accepts does not change.
2. #1174: `check --plan-stage Complete` passes an edited plan whose Verification has no `Delivery target:` line, and `ship` then refuses it. An edited Complete plan now needs the line, through the reader that ship uses. An unedited old plan keeps today's result.
3. #1215: the quick check (Stop and pre-push) refuses HE-ENV-CONFIG findings that `hard-eng.debt.json` records, while the full check passes them. The quick check now sends its findings through the full check's debt filter. A new finding still fails.
4. #1013: a Usability rule line passes as not applicable with any reason text, also for a rule that every screen change shows. Those rules now refuse a not-applicable line in a visual plan, and the message points to Pass or Fail, or Draft with a Blocker.
5. #946: the `Surface:` line reader drops a route after a description and every route in backticks, and `look prepare` captures `/` when a visual plan's Surface line names no route. The reader now takes the route from each item, with or without backticks or a description. `look prepare` stops on a Surface line with no route, quotes it and names the route form.
Journeys: N/A — no product user journey; these are agent tool checks and commands.

## Sources + coverage

Sources: issue #1063 with its 8 Dec comment, read in full; issue #1174, read in full; issue #1215, read in full; issue #1013, read in full; issue #946 with its 12 Dec comment, read in full; the coordinator's batch message, read in full; the common builder rules file that the batch binds, read in full; the triage notes for these issues (two files), read in full
Reviewer: Pending
Deliverables: None

- Issue #1063, the Later message names the Proposal form with standing authority: In scope — A Later row with no decider names the Proposal and coordinator forms
- Issue #1063, the Later message names the coordinator form: In scope — A Later row with no decider names the Proposal and coordinator forms
- Issue #1063, what the check accepts does not change: In scope — A Later row with no decider names the Proposal and coordinator forms
- Issue #1174, an edited Complete plan with no Delivery target fails the plan check: In scope — An edited Complete plan with no Delivery target fails the plan check
- Issue #1174, the plan check uses ship's reader: In scope — An edited Complete plan with no Delivery target fails the plan check
- Issue #1215, the quick check passes recorded HE-ENV-CONFIG findings: In scope — The quick check passes recorded env config findings and refuses new ones
- Issue #1215, reuse the full check's debt filter, no second filter: In scope — The quick check passes recorded env config findings and refuses new ones
- Issue #1013, refuse not applicable for the Usability rules that apply to every screen change: In scope — A rule that every screen change shows refuses a not-applicable line
- Issue #1013, point to Draft with a Blocker: In scope — A rule that every screen change shows refuses a not-applicable line
- Issue #1013, which rules apply to every screen change: Proposal — Hierarchy, Alignment, Spacing, Design system, Craft, Accessibility and Widths, the rules that any picture of a screen shows; No clutter, Mistake-proof, Least effort, Observe, Undo, Messages, States, Time, Audit and Performance may stay not applicable, because a change can add no element and have no such journey, state or load; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Issue #946, a route after a description: In scope — A Surface line gives every route after a description and inside backticks
- Issue #946, routes in backticks: In scope — A Surface line gives every route after a description and inside backticks
- Issue #946, near misses, a single plain route and words with no route: In scope — A Surface line gives every route after a description and inside backticks
- Issue #946 comment, look prepare stops on a Surface line with no route and never captures `/`: In scope — Look prepare stops on a Surface line that names no route
- Coordinator batch, a failing test first for each, one commit per issue, Closes lines, no added hook work: In scope — Logic: each fix is one commit after the red tests, and hook work counts do not grow
- Coordinator batch, keep plans.py edits small and rebase after #1209: In scope — Logic: each fix is one commit after the red tests, and hook work counts do not grow

## Repository context

Owners: `.hooks/plan_coverage.py` (`FORMS`, `row_error`); `.hooks/plans.py` (`_validate_shipping`, `plan_stage`, `ux_rules`) with its callers `.hooks/change_size.py` (`fails_todays_rules`) and `.hooks/plan_parent.py` (`waits_on_design_only`), and `.hooks/ship_scope.py` (`plan_target_problem`); `.hooks/env_config.py` (`env_config_quick_check`), its caller `.hooks/comments.py` (`validate_suppressions`) and the debt filter `.hooks/debt_rules.py` (`recorded_rules`); `.hooks/ui_proof.py` (`surface_routes`) and `.hooks/look_prepare.py` (`prepare`).
Same cause: five separate escaped faults on develop: the Later message text; `_validate_shipping` skips a plan with no Delivery target line; the quick env check raises its findings without the debt filter; `ux_rules` judges only Pass and Fail; the Surface reader stops at the first space and needs `/` right after the dash.
Single source: `ship_scope.plan_target_problem` is the one delivery target reader for the plan check and ship; `debt_rules.recorded_rules` is the one debt filter for the full and quick checks; `ui_proof.surface_routes` is the one Surface route reader.

## Decisions + authorization

Blockers: The second reader has not run; the coordinator starts it on this plan commit, and its result goes on the Reviewer line.
Handoff: Clarification
Authority: Autonomous — the coordinator's batch message: "Plan first (features/small-plan-faults/PLAN.md, Proposal yes form per docs/adr/0003), then build."

## Acceptance + steps

- [ ] A Later row with no decider names the Proposal and coordinator forms → `tests/test_plan_coverage.py::test_a_later_row_with_no_decider_names_the_proposal_and_coordinator_forms`
- [ ] An edited Complete plan with no Delivery target fails the plan check → `tests/test_shipping_plan.py::test_an_edited_complete_plan_with_no_delivery_target_fails_the_plan_check`
- [ ] The quick check passes recorded env config findings and refuses new ones → `tests/test_env_config.py::test_the_quick_check_passes_recorded_env_config_findings_and_refuses_new_ones`
- [ ] A rule that every screen change shows refuses a not-applicable line → `tests/test_planning_handoffs.py::test_a_rule_that_every_screen_change_shows_refuses_na`
- [ ] A Surface line gives every route after a description and inside backticks → `tests/test_ui_capture_match.py::test_a_surface_line_gives_every_route_after_a_description_and_inside_backticks`
- [ ] Look prepare stops on a Surface line that names no route → `tests/test_look_prepare.py::test_look_prepare_stops_on_a_surface_line_that_names_no_route`
- [ ] Logic: each fix is one commit after the red tests, and hook work counts do not grow → N/A — no test proves commit order or hook cost; the commit list and `hook_work.py` against develop prove it
- [ ] Regression: the Later message hides the coordinator forms; `tests/test_plan_coverage.py::test_a_later_row_with_no_decider_names_the_proposal_and_coordinator_forms` fails before the fix in `.hooks/plan_coverage.py` and passes after it
- [ ] Regression: a plan with no Delivery target passes Complete; `tests/test_shipping_plan.py::test_an_edited_complete_plan_with_no_delivery_target_fails_the_plan_check` fails before the fix in `.hooks/plans.py` and passes after it
- [ ] Regression: the quick check refuses recorded env findings; `tests/test_env_config.py::test_the_quick_check_passes_recorded_env_config_findings_and_refuses_new_ones` fails before the fix in `.hooks/env_config.py` and passes after it
- [ ] Regression: a rule that every screen shows passes as not applicable; `tests/test_planning_handoffs.py::test_a_rule_that_every_screen_change_shows_refuses_na` fails before the fix in `.hooks/plans.py` and passes after it
- [ ] Regression: the Surface reader drops routes; `tests/test_ui_capture_match.py::test_a_surface_line_gives_every_route_after_a_description_and_inside_backticks` fails before the fix in `.hooks/ui_proof.py` and passes after it
- [ ] Regression: look prepare captures `/` for a Surface line with no route; `tests/test_look_prepare.py::test_look_prepare_stops_on_a_surface_line_that_names_no_route` fails before the fix in `.hooks/look_prepare.py` and passes after it

Estimated commits: 8 (the plan, the red tests, five fixes, the plan evidence).

## Baseline + execution

Result: Pending
Evidence: Pending — each new test fails on develop's code for the stated reason before its fix.
Execution: the task owner builds it alone; a red test commit, then one commit per fix; focused tests per fix, then static checks, `hook_work.py`, `challenge --local` and the Complete check once at the end.

## Risks + recovery

An edited Complete plan with no Delivery target now fails Complete, and a visual plan that marks a rule that every screen shows as not applicable now fails. Recovery: revert the matching fix commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — Hard Eng checks and commands with no user journey; the tests run the real plan, quick check and look prepare code on fixture repositories.
Real service: N/A — the change calls no outside service.
AI calls: N/A — the change adds no AI call.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
