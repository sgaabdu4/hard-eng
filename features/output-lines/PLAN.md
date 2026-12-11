# Check output keeps one status per line, and an update finds the default branch in a clone with no origin/HEAD

Status: Draft

## Outcome + scope

Two fixes. (1) Gates that run at the same time never join their `CHECK`, `PASS`, `FAIL`, `COVERED` or `BLOCKED` lines on one line, so an agent or a log compare that reads one status per line sees every gate (#1161). (2) An update in a clone with no `origin/HEAD` reads the remote's default branch once in its own fetch step, so the debt mark of a project that ships into another branch than the default names that branch (#1162). Non-goals: the text of any status line; other output that a gate's own command writes; the plan step, which stays free of network calls.
Journeys: N/A — no product user journey; these are agent tool commands.

## Sources + coverage

Sources: issues #1161 and #1162, read in full
Reviewer: N/A — two issues, read in full
Deliverables: None

- #1161, every status print of a gate thread takes the same lock: In scope — Gates that run at the same time print each status on its own line
- #1161, the lock holds only the write, not the work that builds the line: In scope — Gates that run at the same time print each status on its own line
- #1162, a clone with no `origin/HEAD` reads it once in the update's fetch step: In scope — An update in a clone with no origin/HEAD writes the debt mark for the default branch's committed base
- #1162, the plan step makes no network call: In scope — An update in a clone with no origin/HEAD writes the debt mark for the default branch's committed base

## Repository context

Owners: `.hooks/gate_schedule.py` (`run_checks`, the parallel run, and its output lock); `.hooks/gate_runner.py` (`run_gate`, `run_settled`, `run_gates`); `.hooks/compiler_twin.py` (`reusing`); `.hooks/update_runner.py` (the update's fetch step); `.hooks/debt_change.py` (`marked_branch`).
Same cause: `print` writes the text and its newline in two writes, and the status prints of gate threads take no lock, so another thread's write lands between them. The `OUTPUT` block already takes a lock, but a status print without it still splits that block's header from its newline.
Single source: one lock for the check's output, owned by `gate_schedule`, which runs the gates in threads; one function prints a whole line under it.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's standing goal makes Hard Eng's output deterministic for agents and says "fix all the issues" (owner, 2026-12-11)

## Acceptance + steps

- [ ] Gates that run at the same time print each status on its own line → `tests/test_check_output_lines.py::test_gates_that_run_at_once_print_each_status_on_its_own_line`
- [ ] An update in a clone with no origin/HEAD writes the debt mark for the default branch's committed base → `tests/test_update_base.py::test_an_update_in_a_clone_with_no_origin_head_marks_the_committed_base`

## Baseline + execution

Result: Pending
Evidence: Pending
Execution: the task owner builds it; each fix is a red test commit and then a fix commit; `hook_work.py` and `challenge --local` run at the end.

## Risks + recovery

A print under the lock waits while another thread writes a gate's `OUTPUT` block, so a status line can appear a little later; the order inside each gate stays. Recovery: revert the fix commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — Hard Eng commands with no user journey; the tests run the real commands on fixture repositories.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI call.

Delivery target: Merge
Delivery: Pending — required remote proof.
