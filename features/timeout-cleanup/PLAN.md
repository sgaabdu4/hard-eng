# A cleanup fault after a time-out does not hide the time-out

Status: Complete

## Outcome + scope

When a gate stops at its time limit and its temporary folder then fails to go, `check` reports the time-out first: the FAIL line names the time-out, the time-out note follows, and the gate times file records the time-out. The cleanup fault, or any second error after the time-out, shows at the end of the note, so the Stop summary keeps it. Non-goals: a new wait for every process of the gate's group, and a change to the limit.

## Sources + coverage

Sources: hard-eng issue #1068, read in full (it has no comments).
Reviewer: N/A — one source; its four suggestion points map to the lines below.
Deliverables: None

- On a time limit, stop the whole process group, wait for it to end, then remove the folder: Proposal — no new wait for each process of the group; the runner already kills the whole group and waits for its first process, and no test can force the remaining race; yes — user, "DO NOT OVERENGINEER" (standing goal of this thread, 2026-12-10)
- Report the time-out first; a cleanup fault after a time-out is a second line: In scope — A cleanup fault after a time-out shows after the time-out line, at the end of its note
- Record the time-out in the gate times file: In scope — The time-out is recorded in the gate times file though the cleanup failed
- Test: the forced case gives the time-out line and no `Directory not empty` line in its place: In scope — A cleanup fault after a time-out shows after the time-out line, at the end of its note

## Repository context

Owners: `gate_runner.run_limited_gate` catches the gate's error and prints the FAIL line; `gate_times.run_not_finished` marks a time-out for the record.
Same cause: N/A — no earlier fix of this cause.
Single source: the one failure branch decides which error the FAIL line names.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the owner's standing goal of 10 Dec: fix the open issues; deterministic facts for agents in place of guesswork.

## Acceptance + steps

- [x] A cleanup fault after a time-out shows after the time-out line, at the end of its note → `tests/test_gate_timeouts.py::test_a_cleanup_fault_after_a_time_out_does_not_hide_the_time_out`: failed before the fix, passes after it. Review round 1 found that any error chained to a time-out was called a folder fault; the note now says "a second error followed it", and the test failed on the old words.
- [x] The time-out is recorded in the gate times file though the cleanup failed → `tests/test_gate_timeouts.py::test_a_cleanup_fault_after_a_time_out_does_not_hide_the_time_out`: the record of `./suite` says `timed_out`.

## Baseline + execution

Result: Passed
Evidence: 2026-12-11, this branch at 58238c500 (the new test, no fix): the test failed; the FAIL line named only `[Errno 66] Directory not empty`, with no time-out and no time-out note.
Execution: The task owner, this session.

## Risks + recovery

N/A — only the failure branch of a gate changes which error it names; no gate result changes. Undo: revert the commits.

## ux_reference

N/A — no visible UI; a command's output changes.

## Verification

Result: Passed
Evidence: `tests/test_gate_timeouts.py` passes. The 166 test files that read a changed module of this branch: 7,173 passed, exit 0. Semgrep with the performance rules and `p/python` on the 6 changed `.hooks` files: no finding.
E2E: N/A — a command's printed lines, proved by a test of the real `check` entry.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: escaped fault → a time-out on a busy Mac was reported as a folder fault; prevention is this change and its test.
Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to develop.
