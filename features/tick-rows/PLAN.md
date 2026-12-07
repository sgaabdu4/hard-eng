# A parent changed only by its required ticks stays unchanged for the plan rules

Status: Ready

## Outcome + scope

The tick rule (`plan_progress.progress_problem`) makes a Ready parent tick each row that its Complete steps prove. That tick put the parent in the changed set, so every plan rule then judged it: a client parent got the `Journeys:` line rule, 46 old rows with no E2E test, and the Craft line of the design rules. Now a parent whose only change ticks the rows that its Complete steps prove counts as unchanged for the plan rules; the tick rule itself is unchanged. Non-goals: `plans.touched_since_update` (batch 11, fix/plan-age-diff); the UI and browser files (hotfix/frame-box).

## Sources + coverage

Sources: the task owner's brief for this hotfix (tick-rows-BRIEF.md), read in full; the task owner's two follow-up messages (Craft, cases A and B; speed), read in full
Reviewer: Pending
Deliverables: None

- Brief report 1 and 2, the tick forces an edit that turns on the Journeys line and row rules for 46 old rows: In scope — A parent changed only by its required ticks gets no Journeys line, row or design rule finding, while a changed row or an extra tick still gets them
- Follow-up fact 1, the tick also turned on the design rules (Craft line): In scope — A parent changed only by its required ticks gets no Journeys line, row or design rule finding, while a changed row or an extra tick still gets them
- Follow-up case A, a Ready parent whose only change is the required ticks: In scope — A parent changed only by its required ticks gets no Journeys line, row or design rule finding, while a changed row or an extra tick still gets them
- Brief, the tick rule itself is unchanged: In scope — The tick rule still fires on a stack parent that is not ticked
- Brief report 3 and follow-up case B, ticks plus an added `Journeys: N/A — <reason>` line: In scope — A parent that ticks and adds a reasoned N/A Journeys line gets every rule, and passes when its form is current
- Follow-up, the client's GitLab CI `hard-eng` job fails on the Craft line for a parent changed only by its ticks: In scope — The CI check of a committed branch passes a parent whose only change is its required ticks, with no design rule finding, and one more edit brings the finding back
- Second reader point 1, the Real service skip rule compares only HEAD and the branch point: In scope — On a base-branch pipeline, the Real service skip rule judges a committed parent with the ticks and one more edit against the run's base
- Second reader point 3 and the client case update (a root `PLAN.md`, and `features/groundwork/PLAN.md` below it): In scope — The client's tree: a root `PLAN.md` changed only by its required ticks gets no plan-change finding, and a parent below it with the ticks, a reworded Single source line, a reasoned N/A Journeys line and a plain N/A ux_reference gets every rule and passes
- Brief, every reader of "this plan changed": In scope — The full check's Real service skip rule skips a parent changed only by its required ticks
- Brief, hooks no slower: In scope — Logic: a change with no changed plan below another changed plan's folder reads no plan text and runs no git command for this
- Brief, real-project check: In scope — The plan rules of installed projects with step plans give the same result on develop and on this branch, or each difference is judged

## Repository context

Owners: `.hooks/plan_progress.py` (`required_ticks_only`, next to the tick rule and its proven-row test); `.hooks/plan_parent.py` (`changed_parents`, the cheap test of the hooks path); `.hooks/change_size.py` (`judged_plans`, the changed set of every plan rule); `.hooks/plan_runs.py` (`staging_skip_check`).
Same cause: every reader of the changed plans, listed in the task notes. `judged_plans` feeds `validate_plans`, `plan_stage` (the `edited` flag, `validate_plan(changed)`, `active_plan_errors`, `_journey_errors`, `journey_line_problem`), `unchanged_plan_test_problem` and the UI proof plan list. `staging_skip_check` reads its own changed set. Kept: `progress_check` (it must see the ticked parent), `build_in_progress` (work in hand, not plan form), `plan_order` (a tick adds no row), `plan_hotfix` (Hotfix plans only), `ci_usage`, `push_text` and `ship_scope` (Complete or named plans only).
Single source: the proven-row test lives once in `plan_progress`; the tick rule and the tick-only test both read it.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Acceptance + steps

- [ ] A parent changed only by its required ticks gets no Journeys line, row or design rule finding, while a changed row or an extra tick still gets them → `tests/test_plan_parent.py::test_a_parent_changed_only_by_its_required_ticks_counts_as_unchanged`
- [ ] The tick rule still fires on a stack parent that is not ticked → `tests/test_plan_parent.py::test_the_tick_rule_still_fires_on_a_stack_parent_that_is_not_ticked`
- [ ] A parent that ticks and adds a reasoned N/A Journeys line gets every rule, and passes when its form is current → `tests/test_plan_parent.py::test_a_parent_that_ticks_and_adds_a_reasoned_n_a_journeys_line_gets_every_rule`
- [ ] The full check's Real service skip rule skips a parent changed only by its required ticks → `tests/test_plan_parent.py::test_the_real_service_skip_rule_skips_a_parent_changed_only_by_its_required_ticks`
- [ ] The CI check of a committed branch passes a parent whose only change is its required ticks, with no design rule finding, and one more edit brings the finding back → `tests/test_plan_parent.py::test_the_ci_check_passes_a_parent_committed_with_only_its_required_ticks`
- [ ] On a base-branch pipeline, the Real service skip rule judges a committed parent with the ticks and one more edit against the run's base → `tests/test_plan_parent.py::test_the_real_service_skip_rule_judges_a_committed_parent_against_the_runs_base`
- [ ] The client's tree: a root `PLAN.md` changed only by its required ticks gets no plan-change finding, and a parent below it with the ticks, a reworded Single source line, a reasoned N/A Journeys line and a plain N/A ux_reference gets every rule and passes → `tests/test_plan_parent.py::test_the_clients_root_plan_with_only_its_ticks_and_a_reworded_parent_below_it_pass_the_ci_check`
- [ ] Logic: a change with no changed plan below another changed plan's folder reads no plan text and runs no git command for this → N/A — timed, not a test: the gate is a name and folder test; 1 to 3 changed plans cost 6 to 41 µs and 18 plans with 500 other files under 0.6 ms on a loaded Mac; `judged_plans` runs 14 git commands on develop and on this branch
- [ ] The plan rules of installed projects with step plans give the same result on develop and on this branch, or each difference is judged → N/A — real project runs, not a test; the table is under Verification

## Baseline + execution

Result: Passed
Evidence: Base develop `c71d3dc52`. The failing tests came first (`e5d2c2a02`): 4 failed on develop (the Journeys line, the rows with no E2E test, the Craft line and the Real service skip), 3 passed (the tick rule still fires; case B passes with the current design form and gives only the Craft line with the old one). The CI path test (`010c83d90`) failed on develop's hook files with "no line: Craft".
Execution: one builder; failing tests, then the fix.

## Risks + recovery

A parent whose change only unticks a proven row also counts as unchanged; the tick rule still names that row. A parent ticked on a branch that changes no step counts as changed, since the tick rule did not ask for that edit. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — check rule with no user journey; the tests run the real full and quick plan checks on fixture repositories.
Real service: N/A — the change calls no outside service.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
