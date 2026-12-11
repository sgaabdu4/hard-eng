# A gate stopped at its limit names its recent passes and its command

Status: Complete

## Outcome + scope

When a gate stops at its time limit, `check` prints one more line under the FAIL line: the gate's recent passing times, when it has any, and the exact command that runs the gate alone in its package folder. So an agent sees at once whether the gate is slow under load or hung, and how to rerun it. Non-goals: the optional automatic rerun of the issue, any load reading, and a change to the limit.

## Sources + coverage

Sources: hard-eng issue #1049, read in full (it has no comments).
Reviewer: N/A — one source; its first suggestion point is the acceptance line below, and the optional rerun is left out.
Deliverables: None

- The time-limit message gives the last passing time and the command to rerun the gate alone: In scope — A gate that stops at its limit names its recent passing times and the command that runs it alone
- Optionally rerun the gate once: Proposal — no automatic rerun; a rerun adds a second run path for one message; yes — user, "DO NOT OVERENGINEER" (standing goal of this thread, 2026-12-10)

## Repository context

Owners: `gate_times` keeps each gate's passing times and its limit; `gate_runner.run_limited_gate` prints the FAIL line.
Same cause: N/A — no earlier fix of this cause.
Single source: the note reads the same times file that sets the limit.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the owner's standing goal of 10 Dec: fix the open issues; deterministic facts for agents in place of guesswork.

Review declined: .hooks/gate_times.py:124 remove the words for a gate with no recorded pass :: they tell a gate that never passed from a slow one, which is what #1049 asks the note to show.
Review declined: .hooks/gate_times.py:116 .hooks/gate_times.py:131 pass in the times that the limit already read :: the note runs only after a gate stopped at its limit; one small file read after seconds of waiting costs nothing that counts.

## Acceptance + steps

- [x] A gate that stops at its limit names its recent passing times and the command that runs it alone → `tests/test_gate_timeouts.py::test_a_gate_that_stops_at_its_limit_names_its_recent_passes_and_its_command`: failed before the fix, passes after it.
- [x] The Stop's failure summary keeps the note → `tests/test_gate_timeouts.py::test_a_gate_that_stops_at_its_limit_names_its_recent_passes_and_its_command`: failed before review round 1's fix (the summary held only the heading), passes after it.
- [x] The note names the command that timed out, not the configured one → `tests/test_gate_timeouts.py::test_a_time_out_note_names_the_command_that_timed_out`: failed before review round 1's fix (the note took no command), passes after it.

## Baseline + execution

Result: Passed
Evidence: 2026-12-11, this branch at a27a3c56a (the new test, no fix): the test failed; the FAIL line had no second line.
Execution: The task owner, this session.

## Risks + recovery

N/A — one printed line is added on a time-out; no gate result changes. Undo: revert the commits.

## ux_reference

N/A — no visible UI; a command's output gains a line.

## Verification

Result: Passed
Evidence: `tests/test_gate_timeouts.py` passes. The 166 test files that read a changed module of this branch: 7,173 passed, exit 0. Semgrep with the performance rules and `p/python` on the 6 changed `.hooks` files: no finding.
E2E: N/A — a command's printed line, proved by a test of the real `check` entry.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: no repeat failure; review round 1 found that the Stop summary dropped the note, and the note test now reads that summary.
Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to develop.
