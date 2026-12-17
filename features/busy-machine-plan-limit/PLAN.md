# Installer plan limits that a busy machine lengthens

Status: Complete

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

- [x] Regression: a busy machine lengthens the installer's plan and formatter limits → `tests/test_update_proof_limit.py::test_a_busy_machine_lengthens_the_installers_limits` fails before the fix in `.hooks/update_gates.py`.
- [x] A formatter run that uses its normal CPU time but several times its normal wall time (a test slows the clock, not the work) is not refused. → `tests/test_update_proof_limit.py::test_a_busy_machine_lengthens_the_installers_limits` fakes the load and the clock.
- [x] A formatter that really hangs is still stopped, with the same message as today. → `tests/test_update_proof_limit.py::test_a_formatter_past_the_lengthened_limit_still_stops` and `tests/test_update_proof_limit.py::test_a_slow_formatter_in_the_installers_plan_still_stops_at_45_seconds`.
- [x] Logic: with no load figure, or load at or below the core count, the limits stay 60 s and 45 s and no line prints. → `tests/test_update_proof_limit.py::test_the_installers_plan_keeps_its_sixty_second_limit` and `tests/test_update_proof_limit.py::test_a_windows_machine_with_no_load_call_keeps_the_limits`.
- [x] Logic: above factor 1 the plan prints one line with the load, the core count and both limits. → `tests/test_update_proof_limit.py::test_a_busy_machine_lengthens_the_installers_limits`.
- [x] Logic: a refusal at a lengthened formatter limit keeps today's message and adds the limit used. → `tests/test_update_proof_limit.py::test_a_formatter_past_the_lengthened_limit_still_stops`.
- [x] Regression: the refusal line starts with the failing step → `tests/test_update_proof_limit.py::test_the_refusal_line_starts_with_the_failing_step` fails before the fix in `.hooks/local_edits.py`.
- [x] A plan that prints a notice and then fails on another step gives a refusal line that starts with the failing step and does not join the notice into the reason. → `tests/test_update_proof_limit.py::test_the_refusal_line_starts_with_the_failing_step`.
- [x] The installer's time on an unloaded machine is not higher than before. → N/A — a measure, not a test: the installer tests with the load faked to 0, before and after on the same tree, listed in Verification.

## Baseline + execution

Result: Passed
Evidence: Before the edit, the installer's plan had a fixed 60 s wall limit and its formatter a fixed 45 s; the refusal line joined the last five lines of the plan's error stream.
Execution: One builder, as a hotfix branch alone. Red limit tests, the limit fix, a repair that lets the formatter update set its own deadline, the move to `plan_limits.py`, the red refusal test and the refusal line fix, then two repairs: the limit imports load only where they are used, and the stop mark prints only in plan mode.

## Risks + recovery

A hang on a busy machine now takes up to 10 times longer to stop (600 s for the plan). At low load nothing changes. Revert the fix commits to restore the fixed limits.

## ux_reference

N/A — no app screen changes.

## Verification

Result: Passed
Evidence: Red: at the test commits, the busy-machine cases and the refusal test failed for the issue's reasons; the plan-mode refusal test also fails without the refusal fix, with the notices joined in front of the failing step. Green: `tests/test_update_proof_limit.py` passes. `check --quick` and `check --static` against origin/develop passed every gate. Tests picked by entry point: 72 files on the head before the last repair gave 2636 passed and 4 failed, the four direct-setup messages in `tests/test_project_files.py`; the plan-mode mark fixed them, and on the final head `tests/test_project_files.py`, the focused files and every file that names the stop mark or `refusal_reason` pass (213 passed in 7 files). Hook work on all 5 entries against origin/develop: counts head <= base and CPU inside the control band for stop, pre-push, session, guard and guard-sibling. Hook work was measured at c690665bfc; the one later code commit changes only `setup.py` and a test, which no hook loads. No changed function runs on a hook path; loading `update.py`, `update_gates.py` and `local_edits.py` took a median of 54.4 ms on the head and 66.2 ms on the base over 10 pairs. Installer tests with the load faked to 0, same work: before 438.0 s and 401.5 s, after 339.9 s and 347.0 s, 9 of 9 passing each time. On a sealed copy of an installed project at load 315 on 16 cores, the installer printed the busy line, its timed plan step took 73.9 s (old limit 60 s) and it built the update, exit 0. Not checked: low-load wall time on a real project.
E2E: N/A — the refusal test runs the real `setup.py`; the limit tests fake only the load and the clock.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: (1) The move to `plan_limits.py` pushed `plan_install` to 51 statements → the existing complexity gate caught it in the local static check; a repair before the move lets the formatter update set its own deadline. (2) The top-level `plan_limits` import added one module load to the Stop and pre-push entries → the per-function count caught it before push; the imports now sit inside the functions that use them, and hook work shows equal counts. (3) The stop mark changed what a direct setup run prints → the existing `tests/test_project_files.py` cases caught it in the picked-test run, after two review rounds had passed it; the mark now prints only in plan mode. (4) Plan rows failed HE-SOURCE-COVERAGE four times → each plan edit now runs the plan check before its commit. No item reached push or CI.

Delivery target: Merge
Delivery: Pending — required remote proof.
