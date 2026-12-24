# The hook cost tool says why it counts a stored base again (#1863)

Status: Complete

## Outcome + scope

When `hook_work.py` does not use the stored counts of a base, it prints one line with the reason: the count with both values, another ending, or another list of outside files. Non-goals: a change of what drops a stored base, and the cause of the weak test, which this line will name in its next failure.
Journeys: N/A — a tool for this repository prints one more line; no app screen or message flow changes.

## Sources + coverage

Sources: issue #1863, read in full
Reviewer: Not needed — one short issue, read in full.
Deliverables: None

- #1863, "print one line with the reason": In scope — a head with more work, and a base whose counts moved, each name the count and its values
- #1863, "Let the test compare the reason first": In scope — the tests that expect stored counts show the printed lines when they fail

## Repository context

Owners: `hook_work.py` (`count_form`, `count_lines`).
Same cause: None — no other tool keeps counts and drops them.
Single source: `blocker`, `unlike_ends` and `misfits` give the reasons that the verdict line already uses.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's handover prompt of 23 Dec 2026: "Decide design questions yourself."

## Acceptance + steps

- [x] Regression: a head with more work, and a base whose counts moved, each name the count and its values → `tests/test_hook_work_store.py::test_a_stored_base_that_this_machine_no_longer_counts_is_counted_again`; fixed file `hook_work.py`
- [x] Regression: a head that starts one more process names that count → `tests/test_hook_work_store.py::test_a_head_with_more_work_counts_base_again_and_is_refused`; fixed file `hook_work.py`
- [x] Logic: the tests that expect stored counts show the printed lines when they fail → `tests/test_hook_work_store.py::test_a_rerun_on_the_same_base_counts_only_the_head`

## Baseline + execution

Result: Passed
Evidence: `tests/test_hook_work_store.py` passes on the starting commit.
Execution: One builder: the failing tests, then the fix.

## Risks + recovery

- Limit: the weak test can still fail once under load. In 48 more runs on two machines it did not fail, so its cause is still open and #1863 stays open.
- Recovery: revert the commits of this change.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: The two Regression tests failed on the code before the fix and pass after it, with the other tests of the store.
E2E: N/A — no user journey.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Review: the change goes through `challenge` with its group.
Retro: A tool that drops a saved result without a word cannot be judged from a CI log → the two Regression tests ask for the reason.

Delivery target: Merge
Delivery: Pending — required remote proof.
