# The pin job lists each command that it ran (#1833)

Status: Complete

## Outcome + scope

The daily pin job lists each command that it ran, also a repeated one. Non-goals: another order of the moves.
Journeys: N/A — no person uses a screen; a person or an agent runs a command and reads its lines.

## Sources + coverage

Sources: issue #1833 (`1833.md`), read in full
Reviewer: N/A — one short source, read by the builder; no second reader checked the coverage.
Deliverables: None

- #1833, "write `steps` as it is, and add a test that moves two due copies": In scope — two due copies list each command that ran

## Repository context

Owner: `official_skills.py` (`move_due`).
Same cause: no other command list of the pin job is made unique.
Single source: `steps.txt` stays the one record of the commands. Paths searched: the root scripts and `.hooks`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner gave full authority for this backlog on 23 Dec 2026. Scope: local commits and checks on this branch; the coordinator owns review, push and delivery.

## Acceptance + steps

- [x] Regression: two due copies listed a repeated command once → `tests/test_pins_pr.py::test_two_due_copies_list_each_command_that_ran`. The fix changes `official_skills.py`.
- [x] Logic: two due copies list each command that ran → `tests/test_pins_pr.py::test_two_due_copies_list_each_command_that_ran`

## Baseline + execution

Result: Passed
Evidence: On the base commit `e983fbaba`, `pytest` on seven test files of the changed functions of this branch: 198 passed, exit 0.
Execution: One builder: this plan, a test commit that fails on the unchanged code, then the fix. The coordinator runs the code review through `challenge`.

## Risks + recovery

- The list in the pull request text gets longer when two copies are due.
- Cost: no new import, file read or process start on a path that Stop, pre-push, session or guard runs.
- Recovery: revert the commits of this issue; no stored state stays behind.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On this branch, `pytest` on the 10 test files of the changed functions: 546 passed, exit 0.
E2E: N/A — no user journey; the named tests run the command path.
Real service: N/A — no outside service is called in the tests.
AI calls: N/A — none.
Retro: Escaped bug on the base branch: a repeated command was listed once → `tests/test_pins_pr.py::test_two_due_copies_list_each_command_that_ran`.

Delivery target: Merge
Delivery: Pending — required remote proof.
