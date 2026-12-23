# Backlog batch 89: the hook timing tools (#1686 #1522 #1567 #1612 #1400)

Status: Ready

## Outcome + scope

The repository tools that measure and compare hook work give their signal handlers back, count the Stop, pre-push and session work also in a linked worktree, allow a small share of difference in Python calls only, and reuse the stored counts of the base on a rerun. A signal stop test that does not end says which call waits. Non-goals: the "equal code" step and the other rulings of #1400 (later slices), any hook file, a weaker rule for file opens, process starts, imports or regex compiles.
Journeys: N/A — these are command line tools of this repository; no person uses a screen or a message channel.

## Sources + coverage

Sources: issue #1686 (`1686.md`), read in full; issue #1522 (`1522.md`), read in full; issue #1567 (`1567.md`), read in full; issue #1612 (`1612.md`), read in full; issue #1400 with its comments (`1400.md`), read in full; the batch plan section 89, read in full; the builder brief (`builder-brief.md`), read in full; the handler changes and `tests/test_signal_restore.py` of the branch `fix/project-compare-signal-restore`, read in full.
Reviewer: Pending — the builder brief lets the builder start no agent; the coordinator runs the second reader on the sources and this plan.
Deliverables: None

- #1686, the three entry points restore the handlers and the run deadline that they found: In scope — each tool gives back the handlers and the deadline
- #1686, a test fixture for handlers: In scope — a test ends with the handlers it started with
- #1686, the sampler thread parts of the named branch: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1522, find where the main process is when the signal arrives: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the cause is not found, so the next failure names it
- #1522, make the test fail fast with the state of the process tree: In scope — a stopped run that does not end names the waiting call
- #1567, equal trees must not read `no` for tens of calls: In scope — a small share of Python calls is not more work
- #1612, count pre-push, stop and session work in a linked worktree: In scope — work that only a linked worktree does is counted
- #1400 first slice, a rerun on the same base measures only the head: In scope — a rerun on the same base reuses the stored base counts
- #1400, equal code, one count run, printed times, the other rulings: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the brief asks only the first slice

## Repository context

`hook_work.py`, `project_compare.py` and `release_canary.py` hold 997, 999 and 1000 lines. `hook_work_case.py` holds 470 and is the shared helper of the tools. No shipped hook file changes.
Same cause: each fault is a tool that leaves a state or a case out: handlers, a second form of checkout, run-to-run spread of calls, and base counts that did not change. `join_merge` already restores handlers in the form used here; no other tool in the repository root sets them.
Single source: the handler handling and the lookup time limit live in `hook_work_case.py`; the counted run of one form of checkout stays `counted_runs` and `blocker` in `hook_work.py`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief authorizes the build and local commits; delivery is the coordinator's.
Decisions:
- Margin of #1567: Python calls of head may exceed the allowed count of base by 1 in 20,000 of the base count. The largest gap seen on equal trees is 37 in 2,072,320, so the margin is about 100 there. A small entry gets no margin.
- #1612: the plain clone stays counted and timed as before, so nothing that is refused now passes. A linked worktree gets one unmeasured and two counted runs on each side.
- #1400: records live in `hard-eng/hook-work/` under the common git folder of `--source`, at most 40. The key holds the trees and history of the base clone, the case, the entry and form, the count of runs, the Python version, tool paths and versions, the settings in the environment that a hook reads, and the code of the tool. A stored record is dropped, and base is measured again, when the unmeasured base run ends differently, when head opens other files outside the clone, or when a verdict with the record says `no`.
- Order: one shared move commit frees room in all tools, so every red test is committed before it.

## Acceptance + steps

- [ ] Regression: `project_compare.main` gives back the handlers it found (#1686) → `tests/test_signal_restore.py::test_project_compare_main_puts_the_signal_handlers_back`; fix in `project_compare.py` and `hook_work_case.py`
- [ ] Regression: `hook_work.main` gives back the handlers it found (#1686) → `tests/test_signal_restore.py::test_hook_work_main_puts_the_signal_handlers_back`; fix in `hook_work.py` and `hook_work_case.py`
- [ ] Regression: each tool gives back the handlers and the deadline: the lookup time limit gives back the alarm handler (#1686) → `tests/test_signal_restore.py::test_the_lookup_time_limit_puts_the_alarm_handler_back`; fix in `release_canary.py` and `hook_work_case.py`
- [ ] Regression: the lookup time limit keeps the deadline of the run (#1686) → `tests/test_signal_restore.py::test_the_lookup_time_limit_keeps_the_deadline_of_the_run`; fix in `release_canary.py` and `hook_work_case.py`
- [ ] Logic: a test ends with the handlers it started with (#1686) → `tests/test_signal_restore.py::test_a_test_ends_with_the_handlers_it_started_with`
- [ ] Logic: a stopped run that does not end names the waiting call, and the hook body sleeps longer than the wait (#1522) → `tests/test_hook_work_stop.py::test_a_stopped_run_that_does_not_end_names_the_waiting_call`
- [ ] Regression: a small share of Python calls is not more work, and a larger rise still fails (#1567) → `tests/test_hook_work_outcomes.py::test_python_calls_may_differ_by_a_small_share_and_a_larger_rise_still_fails`; fix in `hook_work.py`
- [ ] Regression: work that only a linked worktree does is counted (#1612) → `tests/test_hook_work_linked.py::test_work_that_only_a_linked_worktree_does_is_counted`; fix in `hook_work.py` and `hook_work_case.py`
- [ ] Logic: work that only a plain clone does still fails (#1612) → `tests/test_hook_work_linked.py::test_work_that_only_a_plain_clone_does_still_fails`
- [ ] Regression: a rerun on the same base reuses the stored base counts (#1400) → `tests/test_hook_work_store.py::test_a_rerun_on_the_same_base_counts_only_the_head`; fix in `hook_work.py` and `hook_work_case.py`
- [ ] Logic: a changed case, tool, setting, count of runs or record measures base again (#1400) → `tests/test_hook_work_store.py::test_a_changed_part_of_the_key_or_a_damaged_record_counts_base_again`
- [ ] Logic: a head that does more work than the stored base is refused after base is counted again (#1400) → `tests/test_hook_work_store.py::test_a_head_with_more_work_counts_base_again_and_is_refused`

## Baseline + execution

Result: Passed
Evidence: The base commit is the join of main into develop that the brief names; each red test below was run on it and failed for its fault.
Execution: one builder. Commits: this plan; the red tests; one pure move; one fix for each fault; the closing record.

## Risks + recovery

A stored record that is stale in a way the key does not hold could let added work pass. The key errs to measuring again, and `no` is never given from a stored record alone. Recovery: delete `hard-eng/hook-work/` in the common git folder, or revert the commit.
The linked worktree runs add 9 runs to each of the stop, pre-push and session entries.
The margin of #1567 also lets through a real added cost smaller than 1 in 20,000 Python calls. File opens, process starts, imports and regex compiles stay exact.

## ux_reference

N/A — no screen changes; only printed lines of a command.

## Verification

Result: Pending
Evidence: Pending.
E2E: N/A — no user journey; the tests run the real tools against local repositories.
Real service: N/A — no outside service; the tools run with no network.
AI calls: N/A — no model call in the changed code.
Retro: Pending

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch and lands it.
