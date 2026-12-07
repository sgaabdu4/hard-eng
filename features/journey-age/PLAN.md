# Old Complete plans need no Journeys line

Status: Complete
Hotfix: "fix all issues and prioritise 873" — the person, 2026-12-07 session, standing request covering #941
Follow-up: None — #941 part 1 for the Journeys line rule is fixed at its one owner, the age predicate of the rows rule; #941 part 2 (a renamed test changes its plan line) stays open in #941.

## Outcome + scope

The `Journeys:` line rule asked every Ready or Complete plan that a branch changed for the line. The row rule judges a Complete plan only when it was edited after the last update. On a long branch new to main, every plan the branch added counts as changed, so old Complete plans were refused, and adding the line was the edit that made the row rule judge their rows. Now both rules use the same age predicate. Non-goals: #941 part 2, renamed tests and their plan lines.
Journeys: N/A — no product user journey; this is a plan check rule.

## Sources + coverage

Sources: hard-eng issue #941, read in full; the task owner's brief for the Journeys line age fix, read in full
Reviewer: A second reader, a separate agent, on 2026-12-07, read issue #941 and the brief, then this plan and its diff. It found a proof that did not prove acceptance row 2 (now a test through the real plan_runs path, failing with the age check removed), rows that claimed all of #941 fix 1 (now scoped to the Journeys line rule, with the rest in the Later row), no Complete check result (now in Verification), and git-date cases that make an edited plan count as old (a Risks line and issue #973). It confirmed the code change and the out-of-scope part 2.
Deliverables: None

- #941 problem, new plan rules fire on old Complete plans that a branch did not touch (this hotfix covers the Journeys line rule only; the brief chose "last edited before the last update" as the condition): In scope — A Complete plan last edited before the last update needs no Journeys line; a Ready plan, and a Complete plan edited after the update, still do
- #941 fix 1, a Complete plan the branch did not change is judged by the rules of its release (the Journeys line rule only, with the brief's condition "last edited before the last update"): In scope — A Complete plan last edited before the last update needs no Journeys line; a Ready plan, and a Complete plan edited after the update, still do
- #941 fix 2, a renamed or deleted test changes its plan line in the same commit; the problem's `ux_reference` blocks and repointed test names; the acceptance near miss of a test rename with its plan line updated: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); issue #941 stays open for it
- #941 acceptance, a failing test first and near misses where a changed old plan meets the new rules: In scope — A Complete plan last edited before the last update needs no Journeys line; a Ready plan, and a Complete plan edited after the update, still do
- Task owner's brief, one owner for "this Complete plan is older than the rule", no second age rule: In scope — The Journeys line rule and the row rule read one age predicate
- Task owner's brief, a Complete plan edited after the update has its rows judged: In scope — A Complete plan last edited before the last update needs no Journeys line; a Ready plan, and a Complete plan edited after the update, still do

## Repository context

Owners: `.hooks/plan_e2e.py` (`journey_line_problem`, the Journeys line rule, and `journey_row_errors`, the row rule); `.hooks/plans.py` (`touched_since_update`, the age predicate); `.hooks/plan_runs.py` (`_journey_errors` passes the age predicate to the row rule for Complete plans).
Same cause: the plan rules that take the age predicate are in `.hooks/plan_runs.py` (readiness, newer fields, answers, journey rows); `journey_line_problem` was the one stack plan rule outside that path, called from `.hooks/plan_parent.py` `scope_problem`.
Single source: `plans.touched_since_update` is the one age predicate; `journey_line_problem` calls it, and adds no second rule.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Acceptance + steps

- [x] A Complete plan last edited before the last update needs no Journeys line; a Ready plan, and a Complete plan edited after the update, still do → `tests/test_plan_e2e.py::test_a_complete_plan_last_edited_before_the_update_needs_no_journeys_line`: `[complete-before-update]` was refused before the fix ("plan needs a `Journeys:` line") and passes after; `[ready]` and `[complete-after-update]` are refused, and with the line added their rows are judged ("names no E2E test"). The change is in `.hooks/plan_e2e.py`, and the test is in `tests/test_plan_e2e.py`.
- [x] The Journeys line rule and the row rule read one age predicate → `tests/test_plan_e2e.py::test_a_complete_plan_last_edited_before_the_update_needs_no_journeys_line` replaces `plans.touched_since_update`, and both rules follow it: `[complete-before-update]` with the line added passes `plans.validate_plan` through `plan_runs`, and with `None` passed to the row rule in `.hooks/plan_runs.py` `_journey_errors` it fails ("names no E2E test"; tried, then reverted). The line rule calls `plans.touched_since_update` directly, not the cached age function in `plan_runs.active_plan_errors`: to reach `journey_line_problem`, that function needs a new parameter through `validate_plan`, `plan_stage` and `scope_problem`. From the code: the predicate is asked only when a Complete plan would be refused, so a plan that passes today costs no added git call.

## Baseline + execution

Result: Passed
Evidence: Base develop `aa342a6e1`. The failing test came first in its own commit and failed on it for the reason above (the `[complete-before-update]` case).
Execution: one builder; failing test, then the fix.

## Risks + recovery

A Complete plan with a missing Journeys line passes while no one edits it; the first edit after the update brings the rule back, as for the rows. The age check reads git dates, so an amended edit, a rebased branch that carries its own update commit, or a shallow clone can make an edited Complete plan count as old; the row rule already had this; issue #973. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Tests: `tests/test_plan_e2e.py` and `tests/test_plan_runs.py` (each test file that names `plan_e2e`, `plan_parent` or `plan_runs`), 93 passed. `ruff format` and `ruff check` passed; the check's types gate first refused the test's untyped stand-in, now a typed function; Semgrep `performance.yaml` and `python.yaml` on `.hooks/plan_e2e.py` passed. Complete check (`check --base origin/develop --plan-stage Complete`): exit 1 on the second-reader rule only; a working copy with a filled `Reviewer:` line, not committed, passed ("build checks passed").
E2E: N/A — plan check rule with no user journey; the test drives the real rule on plan files.
Real service: N/A — the rule calls no outside service.
AI calls: N/A — the change adds no AI call.
Retro: The Journeys line rule had no age test, so a long branch new to main had its old Complete plans refused. This escaped bug is now caught by `tests/test_plan_e2e.py::test_a_complete_plan_last_edited_before_the_update_needs_no_journeys_line`. A new plan rule that reads a Complete plan takes the age predicate.

Delivery target: Merge
Delivery: Pending — required remote proof.
