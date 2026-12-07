# A parent changed only by its required ticks stays unchanged for the plan rules

Status: Complete

## Outcome + scope

The tick rule (`plan_progress.progress_problem`) makes a Ready parent tick each row that its Complete steps prove. That tick put the parent in the changed set, so every plan rule then judged it: a client parent got the `Journeys:` line rule, 46 old rows with no E2E test, and the Craft line of the design rules. Now a parent whose only change ticks the rows that its Complete steps prove counts as unchanged for the plan rules; the tick rule itself is unchanged. A parent with any edit besides the required ticks gets every rule as today, the Craft line included. The full check's Real service skip rule reads the same test. When the base and the branch point both hold a parent's current text, neither is the run's real base, so the parent counts as changed. Non-goals: `plans.touched_since_update` (batch 11, fix/plan-age-diff); the UI and browser files (hotfix/frame-box).

## Sources + coverage

Sources: the task owner's brief for this hotfix (tick-rows-BRIEF.md), read in full; the task owner's follow-up messages (Craft, cases A and B, speed, the CI path, the client case update), read in full; the second reader's findings on `7f33fd8e6`, read in full
Reviewer: a second reader (a separate agent) read the sources and this plan on `7f33fd8e6`, 2026-12-07. Findings: 1 fault (the Real service skip rule compared only HEAD and the branch point, so a committed parent with the ticks and one more edit skipped the rule on a base-branch pipeline) and 4 gaps (no committed near miss on the CI path, no root `PLAN.md` case, no hook process count on the fix's own path, Verification not filled). Fixed: all 5. Point 1 is fixed in the one owner, not by a new runner argument: `gate_runner.py` is at its 1000-line and 50-statement limits (the Complete check failed on 52 statements).
Deliverables: None

- Brief report 1 and 2, the tick forces an edit that turns on the Journeys line and row rules for 46 old rows: In scope — A parent changed only by its required ticks gets no Journeys line, row or design rule finding, while a changed row or an extra tick still gets them
- Follow-up fact 1, the tick also turned on the design rules (Craft line): In scope — A parent changed only by its required ticks gets no Journeys line, row or design rule finding, while a changed row or an extra tick still gets them
- Follow-up case A, a Ready parent whose only change is the required ticks: In scope — A parent changed only by its required ticks gets no Journeys line, row or design rule finding, while a changed row or an extra tick still gets them
- Brief, the tick rule itself is unchanged: In scope — The tick rule still fires on a stack parent that is not ticked
- Brief report 3 and follow-up case B, ticks plus an added `Journeys: N/A — <reason>` line: In scope — A parent that ticks and adds a Journeys line that skips with a reason gets every rule, and passes when its form is current
- Follow-up, the client's GitLab CI `hard-eng` job fails on the Craft line for a parent changed only by its ticks: In scope — The CI check of a committed branch passes a parent whose only change is its required ticks, with no design rule finding, and one more edit brings the finding back
- Second reader point 1, the Real service skip rule compares only HEAD and the branch point: In scope — On a base-branch pipeline, the Real service skip rule still judges a committed parent with the ticks and one more edit
- Second reader point 3 and the client case update (a root `PLAN.md`, and a parent plan below it): In scope — The client's tree: a root `PLAN.md` changed only by its required ticks gets no plan-change finding, and a parent below it with the ticks, a reworded Single source line, a Journeys line that skips with a reason and a ux_reference that says only that no screen changes gets every rule and passes
- Brief, every reader of "this plan changed": In scope — The full check's Real service skip rule skips a parent changed only by its required ticks
- Brief, hooks no slower: In scope — Logic: a change with no changed plan below another changed plan's folder reads no plan text and starts no process for this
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

- [x] A parent changed only by its required ticks gets no Journeys line, row or design rule finding, while a changed row or an extra tick still gets them → `tests/test_plan_parent.py::test_a_parent_changed_only_by_its_required_ticks_counts_as_unchanged`
- [x] The tick rule still fires on a stack parent that is not ticked → `tests/test_plan_parent.py::test_the_tick_rule_still_fires_on_a_stack_parent_that_is_not_ticked`
- [x] A parent that ticks and adds a Journeys line that skips with a reason gets every rule, and passes when its form is current → `tests/test_plan_parent.py::test_a_parent_that_ticks_and_adds_a_reasoned_n_a_journeys_line_gets_every_rule`
- [x] The full check's Real service skip rule skips a parent changed only by its required ticks → `tests/test_plan_parent.py::test_the_real_service_skip_rule_skips_a_parent_changed_only_by_its_required_ticks`
- [x] The CI check of a committed branch passes a parent whose only change is its required ticks, with no design rule finding, and one more edit brings the finding back → `tests/test_plan_parent.py::test_the_ci_check_passes_a_parent_committed_with_only_its_required_ticks`
- [x] On a base-branch pipeline, the Real service skip rule still judges a committed parent with the ticks and one more edit → `tests/test_plan_parent.py::test_the_real_service_skip_rule_judges_a_committed_parent_with_one_more_edit_on_a_base_branch_pipeline`
- [x] The client's tree: a root `PLAN.md` changed only by its required ticks gets no plan-change finding, and a parent below it with the ticks, a reworded Single source line, a Journeys line that skips with a reason and a ux_reference that says only that no screen changes gets every rule and passes → `tests/test_plan_parent.py::test_the_clients_root_plan_with_only_its_ticks_and_a_reworded_parent_below_it_pass_the_ci_check`
- [x] Logic: a change with no changed plan below another changed plan's folder reads no plan text and starts no process for this → N/A — counted, not a test: processes that `judged_plans` starts, develop then head, on real copies (Verification): 5 and 5 with no changed parent (p2), 5 and 5 with a parent that edits a row (p1), 5 and 7 with two parents changed only by ticks (p6), 5 and 6 with one (p7)
- [x] The plan rules of installed projects with step plans give the same result on develop and on this branch, or each difference is judged → N/A — real project runs, not a test; the table is under Verification

## Baseline + execution

Result: Passed
Evidence: Base develop `c71d3dc52`. The failing tests came first (`e5d2c2a02`): 4 failed on develop (the Journeys line, the rows with no E2E test, the Craft line and the Real service skip), 3 passed (the tick rule still fires; case B passes with the current design form and gives only the Craft line with the old one). The CI path test (`010c83d90`) failed on develop's hook files with "no line: Craft".
Execution: one builder; failing tests, then the fix.

## Risks + recovery

A parent whose change only unticks a proven row while another proven row stays ticked also counts as unchanged; the tick rule still names the unticked row. A parent whose ticks are in the diff while no changed step is (a base at the previous push and no branch point, such as a clone with no base branch ref) counts as changed, as on develop. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Tests: the 24 test files that name a changed hook file (searched through every folder of `tests/`), 986 passed on `7f33fd8e6`; on the final code `tests/test_plan_parent.py` 52 passed, and the performance gate's command (`tests/performance`) 4 passed. Red: on develop's hook files the CI path test and the client's tree test fail with "PLAN.md: ux_reference: ... no line: Craft", the client's CI message; the base-branch test did not raise on `29c696afa`. `ruff format` and `ruff check` passed; Semgrep `performance.yaml` and `python.yaml` passed on the 4 changed hook files; `gate_runner.py` is unchanged from develop. Hooks: the new test starts no process unless a changed plan sits below another changed plan's folder. On that path it reads the step plans (4 ms on p1 after the modules load, by profile) and starts one `git show` per parent with a ticked proven row and per reference; the sealed copies have no origin, so they show one reference, and a checkout with a branch point adds one more per parent. Each caller of `judged_plans` on pre-push (the push text check and `check --quick`) pays it once. Real projects: sealed copies (no remote, stub `gh`, `codex`, `claude`, `agy` and `glab`), plan rules with develop `c71d3dc52` and the final head hooks, base at each branch point, per plan:

| Tag | Case | Plans judged, develop / head | One-sided result | Judgment |
|---|---|---|---|---|
| p1 | a branch that edits a parent's row and completes steps | 18 / 18 | none | the parent edits text, so it gets every rule on both sides |
| p2 | a branch with no changed parent | 2 / 2 | none | no difference |
| p3 | a branch whose changed parent is Complete | 8 / 8 | none | the tick rule never asks a Complete parent |
| p4 | a branch with no changed parent | 14 / 14 | none | no difference |
| p5 | p1 with its parent back at base text and its 14 required rows ticked | 18 / 17 | develop judges the parent (pass); head skips it | true: tick-only |
| p6 | p5 with the root `PLAN.md`'s 10 required rows ticked | 19 / 17 | develop: "PLAN.md: ux_reference: Controls ... no `look` record; ... no line: Craft"; head skips it | true: the client's CI failure, now gone |
| p7 | p2 with the root `PLAN.md`'s 10 required rows ticked | 3 / 2 | the same `PLAN.md` finding on develop only | true |
| p7, base at the previous push | only the tick commit in the diff; an `origin/main` ref at the branch point | 3 / 2 | the same `PLAN.md` finding on develop only | true: the steps changed since the branch point keep the parent's ticks required |
| p7, base at the previous push, no `origin/main` ref | only the tick commit in the diff and no branch point | 1 / 1 | none: both sides judge `PLAN.md` and give the finding | not fixed here: with no changed step in reach, the tick is not one the rule asked for in this diff |

The tick rule and the Real service skip rule give the same result on both sides of every copy.
E2E: N/A — check rule with no user journey; the tests run the real full and quick plan checks on fixture repositories.
Real service: N/A — the change calls no outside service.
Retro: The tick rule shipped with no test of a parent that changes only by its ticks under the other plan rules, so the edit it asks for turned on rules for old rows. This escaped bug is now caught by `tests/test_plan_parent.py::test_a_parent_changed_only_by_its_required_ticks_counts_as_unchanged` and `tests/test_plan_parent.py::test_the_clients_root_plan_with_only_its_ticks_and_a_reworded_parent_below_it_pass_the_ci_check`. A rule that asks for an edit needs a test that the edit passes every other rule.

Delivery target: Merge
Delivery: Pending — required remote proof.
