# check --static names only what it ran

Status: Complete

## Outcome + scope

A passing `check --static` prints a static pass line, not "quick checks passed", since the static set runs no format, lint or types gate. Non-goals: a change to which gates the static set runs, and to the quick pass line.

## Sources + coverage

Sources: hard-eng issue #1008, read in full (it has no comments).
Reviewer: N/A — one source; its suggestion is the acceptance line below.
Deliverables: None

- The pass line claims checks that did not run: In scope — A passing static check says the static checks passed and does not say the quick checks passed

## Repository context

Owners: `plans.report_stage` prints the pass line for the stage; `gate_runner.check` knows whether the run was static.
Same cause: N/A — no earlier fix of this cause.
Single source: the static pass line is one constant beside `QUICK_PASS` in `plans.py`.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the owner's standing goal of 10 Dec: fix the open issues; verifiable output for agents.

## Acceptance + steps

- [x] A passing static check says the static checks passed and does not say the quick checks passed → `tests/test_quick_check.py::test_a_passing_static_check_does_not_say_the_quick_checks_passed`: failed before the fix, passes after it.

## Baseline + execution

Result: Passed
Evidence: 2026-12-11, this branch at cd1355144 (the new test, no fix): the test failed; the line said "quick checks passed".
Execution: The task owner, this session.

## Risks + recovery

N/A — one printed line changes; no gate changes. Undo: revert the commits.

## ux_reference

N/A — no visible UI; a command's pass line changes.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — a command's printed line, proved by a test of the real `check` entry.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: Pending
Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to develop.
