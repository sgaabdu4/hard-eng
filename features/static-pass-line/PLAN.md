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

Review declined: .hooks/plans.py:149 tests/test_quick_check.py:517 the static pass line prints only at Complete :: at Ready a static pass prints the true planning line, and at Draft no check kind prints a stage line; the false claim of #1008 is only the Complete line.
Review declined: .hooks/plan_runs.py:342 move `newer_fields` back to `plans.py` :: `plans.py` was at 999 lines on develop and the static line needs lines under HE-FILE-LENGTH; `plan_runs` is its only user and already calls `plans._collect`.
Review declined: .hooks/plans.py:24 remove the quick and full check words from the static pass line :: those words name what a static pass did not run, the gap that voided a review round in #1008; the quick pass line uses the same form.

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

Result: Passed
Evidence: `tests/test_quick_check.py` passes. The 166 test files that read a changed module of this branch: 7,173 passed, exit 0. Semgrep with the performance rules and `p/python` on the 6 changed `.hooks` files: no finding.
E2E: N/A — a command's printed line, proved by a test of the real `check` entry.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: no repeat failure; moving `newer_fields` to its only user kept `plans.py` under the line limit.
Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to develop.
