# Installer plan limits that a busy machine lengthens

Status: Ready

## Outcome + scope

On a busy machine, the installer's plan step and its formatter get longer wall-clock limits, so a verified update is not refused only because the machine is loaded. At low load, the limits stay 60 s and 45 s. A refusal line names the failing step first and does not join an earlier notice into the reason.
Journeys: N/A — the change affects the installer's limits and one printed line; no user screen.

## Sources + coverage

Sources: [Issue #1429](https://github.com/sgaabdu4/hard-eng/issues/1429), read in full.
Reviewer: N/A — one short issue.
Deliverables: None

- Busy clock: In scope — A formatter run that uses its normal CPU time but several times its normal wall time (a test slows the clock, not the work) is not refused.
- Real hang: In scope — A formatter that really hangs is still stopped, with the same message as today.
- Refusal line: In scope — A plan that prints a notice and then fails on another step gives a refusal line that starts with the failing step and does not join the notice into the reason.
- Unloaded time: In scope — The installer's time on an unloaded machine is not higher than before.
- Session-start lock: Proposal — later work in its own plan: the 20 minute hold came from the whole background update, not its plan step, which already has a limit; giving up the lock or reporting the wait needs a normal time for the whole run, which is more than a small change; yes — user, coordinator ruling on #1429 in the rolling branch C thread, 2026-12-17: "if it needs more than a small change, give it a Later row and tell me"

## Repository context

Owners: [plan_limits.py](../../.hooks/plan_limits.py), moved out of [update_gates.py](../../.hooks/update_gates.py) after the fix so the plan limits have one owner and `update_gates.py` stays under 1000 lines beside other open work, owns `PLAN_SECONDS`, `PLAN_FACTOR`, `plan_limit`, `formatter_deadline` and `formatter_budget`; [update.py](../../.hooks/update.py) `update_plan` runs the plan step under its wall limit; [local_edits.py](../../.hooks/local_edits.py) `refusal_reason` builds the refusal text; [setup.py](../../setup.py) prints the plan step's error.
Same cause: N/A — no earlier fix of this cause in the code. The #1414 fix gave the proof rebuild the gate's limit and kept the installer's 60 s and 45 s; this change keeps those numbers at low load. Plan rows written with this fix failed HE-SOURCE-COVERAGE four times for one cause: a scope row in my own words, not the form the check reads; each plan edit now runs `check --quick --plan-stage Ready` before its commit.
Single source: The load factor is read one time, in the parent, when the plan starts; the formatter limit comes from the same factor through the plan environment. The stop mark that `setup.py` prints is one constant in `local_edits.py`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous. Coordinator ruling on #1429: option 1. Factor = 1-minute load divided by the core count, at least 1 and at most 10, read one time when the plan starts; no load figure gives factor 1. The factor only lengthens the installer plan's 60 s and its formatter's 45 s; it gates, waits for and refuses nothing. Above factor 1 the plan prints one line with the load, cores and limits. A refusal at a scaled limit keeps today's message and adds the limit.

## Acceptance + steps

- [ ] Regression: a busy machine lengthens the installer's plan and formatter limits → `tests/test_update_proof_limit.py::test_a_busy_machine_lengthens_the_installers_limits` fails before the fix in `.hooks/update_gates.py`.
- [ ] A formatter run that uses its normal CPU time but several times its normal wall time (a test slows the clock, not the work) is not refused. → `tests/test_update_proof_limit.py::test_a_busy_machine_lengthens_the_installers_limits` fakes the load and the clock.
- [ ] A formatter that really hangs is still stopped, with the same message as today. → `tests/test_update_proof_limit.py::test_a_formatter_past_the_lengthened_limit_still_stops` and `tests/test_update_proof_limit.py::test_a_slow_formatter_in_the_installers_plan_still_stops_at_45_seconds`.
- [ ] Logic: with no load figure, or load at or below the core count, the limits stay 60 s and 45 s and no line prints. → `tests/test_update_proof_limit.py::test_the_installers_plan_keeps_its_sixty_second_limit` and `tests/test_update_proof_limit.py::test_a_windows_machine_with_no_load_call_keeps_the_limits`.
- [ ] Logic: above factor 1 the plan prints one line with the load, the core count and both limits. → `tests/test_update_proof_limit.py::test_a_busy_machine_lengthens_the_installers_limits`.
- [ ] Logic: a refusal at a lengthened formatter limit keeps today's message and adds the limit used. → `tests/test_update_proof_limit.py::test_a_formatter_past_the_lengthened_limit_still_stops`.
- [ ] Regression: the refusal line starts with the failing step → `tests/test_update_proof_limit.py::test_the_refusal_line_starts_with_the_failing_step` fails before the fix in `.hooks/local_edits.py`.
- [ ] A plan that prints a notice and then fails on another step gives a refusal line that starts with the failing step and does not join the notice into the reason. → `tests/test_update_proof_limit.py::test_the_refusal_line_starts_with_the_failing_step`.
- [ ] The installer's time on an unloaded machine is not higher than before. → N/A — a measure, not a test: the installer's wall time at low load before and after on the same tree, taken when the coordinator sends the quiet notice.

## Baseline + execution

Result: Passed
Evidence: Before the edit, the installer's plan had a fixed 60 s wall limit and its formatter a fixed 45 s; the refusal line joined the last five lines of the plan's error stream.
Execution: One builder, as a hotfix branch alone. Red limit tests, the limit fix, the move to `plan_limits.py`, then the red refusal test and the refusal line fix.

## Risks + recovery

A hang on a busy machine now takes up to 10 times longer to stop (600 s for the plan). At low load nothing changes. Revert the fix commits to restore the fixed limits.

## ux_reference

N/A — no app screen changes.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — the refusal test runs the real `setup.py`; the limit tests fake only the load and the clock.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
