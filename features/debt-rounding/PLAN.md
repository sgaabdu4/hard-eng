# A small debt schedule gets its ten PRs

Status: Complete

## Outcome + scope

`Record.allowed()` rounds each schedule's allowed lines up, so a schedule of one line stays allowed for PRs 1 to 9 and is empty at PR 10. Non-goals: the number of PRs, which PR starts a schedule, and what a record may hold.

## Sources + coverage

Sources: [Issue #1415](https://github.com/sgaabdu4/hard-eng/issues/1415) read in full. The coordinator's message only orders the work and names the authority.
Reviewer: N/A — one formula with stated cases that must keep failing.
Deliverables: None.

- Round the allowed count up: In scope — a one-line schedule allows 1 line for PRs 1 to 9 and 0 at PR 10
- Four lines step down: In scope — four lines step down 4, 4, 3, 3, 2, 2, 2, 1, 1, 0
- Ten and 7,000 lines keep today's totals within one line: In scope — ten lines keep today's counts, and a large schedule differs from today's by at most one line
- Two schedules sum their own rounded counts: In scope — two schedules sum their own rounded counts
- Update the message text: In scope — the shrink message says the count is rounded up
- No installed record rises above its total or goes down: In scope — no allowed count rises above the recorded total or falls below today's count
- Keep every other part of the schedule: In scope — every older test of the schedule holds with the rounded counts

## Repository context

Owners: `.hooks/debt.py` owns the schedule, `Record.allowed()` and the shrink message. `.hooks/debt_change.py` and `.hooks/debt.py` (`written`, `require_shrink`) only read `allowed()`.
Same cause: `allowed()` is the one place that turns a schedule into a count; a search of `.hooks` finds no second copy of the formula.
Single source: The message text "a tenth fewer" lives in one place, `require_shrink`; no test, plan reference or skill text repeats it.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: The coordinator's message authorizes the plan, the red tests and the fix as separate commits on the rolling branch (part 4), with `Refs #1415`.

## Acceptance + steps

- [x] Regression: a one-line schedule allows 1 line for PRs 1 to 9 and 0 at PR 10 → `tests/test_debt_rounding.py::test_a_one_line_schedule_is_allowed_for_nine_prs_and_empty_at_the_tenth`, in `.hooks/debt.py`
- [x] Regression: four lines step down 4, 4, 3, 3, 2, 2, 2, 1, 1, 0 → `tests/test_debt_rounding.py::test_four_lines_step_down_by_rounded_up_counts`, in `.hooks/debt.py`
- [x] Logic: ten lines keep today's counts, and a large schedule differs from today's by at most one line → `tests/test_debt_rounding.py::test_ten_and_large_schedules_keep_todays_counts_within_one_line`
- [x] Logic: two schedules sum their own rounded counts → `tests/test_debt_rounding.py::test_two_schedules_sum_their_own_rounded_counts`
- [x] Logic: no allowed count rises above the recorded total or falls below today's count, for every total up to 60 and every PR → `tests/test_debt_rounding.py::test_the_rounded_count_stays_between_todays_count_and_the_total`
- [x] Logic: the shrink message says the count is rounded up → `tests/test_debt_rounding.py::test_the_shrink_message_says_the_count_is_rounded_up`
- [x] Logic: every older test of the schedule holds with the rounded counts → N/A — a run of every test file that reads the schedule proves it; the run is in Verification.
- [x] Regression: the existing quota test for schedules under ten lines now expects rounding up → `tests/test_debt_rounding.py::test_a_schedule_under_ten_lines_rounds_each_quota_up`, moved from `tests/test_debt_schedule.py`, which the scaled older tests brought over the file length limit, in `.hooks/debt.py`

## Baseline + execution

Result: Passed
Evidence: The new tests failed by assertion on the test commit with the old formula (4 of 7 cases in `tests/test_debt_rounding.py`, plus the renamed quota test).
Execution: One builder. The red tests are committed before the fix.

## Risks + recovery

Risk: an installed record that sits at its old floor count gets one more allowed line at most, never fewer. Recovery: revert this part; no stored data changes.

## ux_reference

N/A — no screen change; the change is a count in a gate message.

## Verification

Result: Passed
Evidence: After the fix, the 55 test files that name `debt` or a module that calls it ran: 13 older cases expected floored counts and failed. Each now expects the rounded count (a larger schedule where a case needs a line to cut). A rerun of the seven files that held those cases had 4 more failures, from two tests that needed their lines committed and one expectation; after that fix `tests/test_debt_schedule.py` and `tests/test_join_debt.py` passed (83 cases), and the other five files had passed in the same rerun. Hook work on all 5 entries: equal imports, file opens, process starts and regex compiles on every entry.
E2E: N/A — no user journey; the count is a pure function and its readers are tested.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: Thirteen older tests held floored counts, which only a run of every reader of the schedule showed → None — the readers were found by a search for the formula and its callers, and the run caught the rest.

Delivery target: Merge
Delivery: Pending — the rolling branch's pull request with `Refs #1415`, merged by the coordinator.
