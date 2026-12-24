# Backlog batch 89: the hook timing tools (#1686 #1522 #1567 #1612 #1400)

Status: Complete

## Outcome + scope

The repository tools that measure and compare hook work give their signal handlers back, count the Stop, pre-push and session work also in a linked worktree, and reuse the stored counts of the base on a rerun. A signal stop test that does not end says which call waits. Non-goals: the "equal code" step and the other rulings of #1400 (later slices), any hook file, a weaker rule for file opens, process starts, imports or regex compiles.
Journeys: N/A — these are command line tools of this repository; no person uses a screen or a message channel.

## Sources + coverage

Sources: issue #1686 (`1686.md`), read in full; issue #1522 (`1522.md`), read in full; issue #1567 (`1567.md`), read in full; issue #1612 (`1612.md`), read in full; issue #1400 with its comments (`1400.md`), read in full; the batch plan section 89, read in full; the builder brief (`builder-brief.md`), read in full; the handler changes and `tests/test_signal_restore.py` of the branch `fix/project-compare-signal-restore`, read in full.
Reviewer: a second reader read the sources, but not the named branch, and this plan. It found that a rebase does not keep the record key that #1400 rules, that no wall time before and after is given, that counting base again in doubt departs from #1400, that the deadline row promised more than its test, and that the test run was not on the last code. Repaired: each is a row, a stated departure or a corrected line here.
Deliverables: None

- #1686, the three entry points restore the handlers and the run deadline that they found: In scope — each tool gives back the handlers and the deadline
- #1686, a test fixture for handlers: In scope — a test ends with the handlers it started with
- #1686, the sampler thread parts of the named branch: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1522, find where the main process is when the signal arrives: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the cause is not found, so the next failure names it
- #1522, make the test fail fast with the state of the process tree (the text holds the process tree and the Python stack): In scope — a stopped run that does not end names the waiting call
- #1567, equal trees must not read `no` for tens of calls: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); a margin would let `yes` stand where the written rule of `AGENTS.override.md` says `no`; the rule text and the margin come in one change of their own
- #1612, count pre-push, stop and session work in a linked worktree: In scope — work that only a linked worktree does is counted
- #1400 first slice, a rerun on the same base measures only the head: In scope — a rerun on the same base reuses the stored base counts
- #1400, equal code, one count run, printed times, the other rulings: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the batch plan section asks only the first slice
- #1400, ruling 3, a new base commit with an equal tree uses the stored record: In scope — a new base commit with an equal tree uses the stored record
- #1400, the wall time of a full run and of a rerun, before and after: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); no idle machine was at hand; this stays open in #1400
- #1567, option 1, find what varies and remove it from the count: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the margin is option 2, also left for that change

## Repository context

`hook_work.py`, `project_compare.py` and `release_canary.py` hold 997, 999 and 1000 lines. `hook_work_case.py` holds 470 and is the shared helper of the tools. No shipped hook file changes.
Same cause: each fault is a tool that leaves a state or a case out: handlers, a second form of checkout, run-to-run spread of calls, and base counts that did not change. `join_merge` already restores handlers in the form used here; no other tool in the repository root sets them.
Single source: the handler handling and the lookup time limit live in `hook_work_case.py`; the counted run of one form of checkout stays `counted_runs` and `blocker` in `hook_work.py`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief authorizes the build and local commits; delivery is the coordinator's.
Decisions:
- No margin for #1567 in this change: the first review showed that a margin of 1 in 20,000 makes the tool milder than its written rule. Calls of head above the noise of the base copies stay `no`.
- #1612: the plain clone stays counted and timed as before, so nothing that is refused now passes. A linked worktree of each plain clone gets one unmeasured and two counted runs on each side. Its table prints only where it says something that the plain clone does not.
- Each strict count, the Python calls and the sampler reads are judged by themselves when the two forms are compared, so a failure of the plain clone hides no other failure of the linked worktree.
- Linked calls or sampler reads that alone do not fit are counted with five runs before a `no`, because both move from run to run. A strict count that does not fit is not counted again.
- Two existing tests hold the number of runs, so their totals change: 15 hook starts become 21, and the order of the runs gains the three turns of the linked worktree.
- #1400, a departure: the issue says that a rerun starts no counted run of the base. Here the one unmeasured base run is counted, and a doubt, or a `no` with a stored record, counts the base again, so that a stored record alone never refuses.
- A stored record holds the counts of that unmeasured run, and a rerun compares its own with them, because the first run in a new clone does more work than a later one. The record is dropped when calls differ by more than the noise, when the sampler reads or scans, which follow the run time, differ by more than their noise, or when any other count differs at all.
- #1612, a departure: the issue hopes for no longer run; the linked worktree adds runs, because the plain clone stays as it was.
- #1400: records live in `hard-eng/hook-work/` under the common git folder of `--source`, at most 40. The key holds the trees and history of the base clone, the case, the entry and form, the count of runs, the Python version, tool paths and versions, the environment settings that the tool gives a hook, and the code of the tool. The standard case takes its install folders from the checkout of the tool, so its history is keyed without them, except in the install and change commits, and its source marker holds one fixed revision. A stored record is dropped, and base is measured again, when the unmeasured base run ends or counts differently, when head opens other files outside the clone, or when a verdict with the record says `no`.
- Order: one shared move commit frees room in all tools, so every red test is committed before it.

## Acceptance + steps

- [x] Regression: `project_compare.main` gives back the handlers it found (#1686) → `tests/test_signal_restore.py::test_project_compare_main_puts_the_signal_handlers_back`; fix in `project_compare.py` and `hook_work_case.py`
- [x] Regression: `hook_work.main` gives back the handlers it found (#1686) → `tests/test_signal_restore.py::test_hook_work_main_puts_the_signal_handlers_back`; fix in `hook_work.py` and `hook_work_case.py`
- [x] Regression: each tool gives back the handlers and the deadline: the lookup time limit gives back the alarm handler (#1686) → `tests/test_signal_restore.py::test_the_lookup_time_limit_puts_the_alarm_handler_back`; fix in `release_canary.py` and `hook_work_case.py`
- [x] Regression: the lookup time limit keeps the deadline of the run (#1686) → `tests/test_signal_restore.py::test_the_lookup_time_limit_keeps_the_deadline_of_the_run`; fix in `release_canary.py` and `hook_work_case.py`
- [x] Logic: a test ends with the handlers it started with (#1686) → `tests/test_signal_restore.py::test_a_test_ends_with_the_handlers_it_started_with`
- [x] Logic: a stopped run that does not end names the waiting call, and the hook body sleeps longer than the wait (#1522) → `tests/test_hook_work_stop.py::test_a_stopped_run_that_does_not_end_names_the_waiting_call`
- [x] Logic: Python calls above the noise are more work → `tests/test_hook_work_outcomes.py::test_python_calls_above_the_noise_are_more_work`
- [x] Regression: work that only a linked worktree does is counted (#1612) → `tests/test_hook_work_linked.py::test_work_that_only_a_linked_worktree_does_is_counted`; fix in `hook_work.py` and `hook_work_case.py`
- [x] Logic: work that only a plain clone does still fails (#1612) → `tests/test_hook_work_linked.py::test_work_that_only_a_plain_clone_does_still_fails`
- [x] Regression: a rerun on the same base reuses the stored base counts (#1400) → `tests/test_hook_work_store.py::test_a_rerun_on_the_same_base_counts_only_the_head`; fix in `hook_work.py` and `hook_work_case.py`
- [x] Logic: a changed case, tool, setting, count of runs or record measures base again (#1400) → `tests/test_hook_work_store.py::test_a_changed_part_of_the_key_or_a_damaged_record_counts_base_again`
- [x] Logic: a head that does more work than the stored base is refused after base is counted again (#1400) → `tests/test_hook_work_store.py::test_a_head_with_more_work_counts_base_again_and_is_refused`
- [x] Logic: a stored base that this machine no longer counts is counted again, so a base from a busy machine lets no added work pass (#1567) → `tests/test_hook_work_store.py::test_a_stored_base_that_this_machine_no_longer_counts_is_counted_again`
- [x] Logic: two commits of this tool share the stored record of the standard case (#1400) → `tests/test_hook_work_store.py::test_two_commits_of_this_tool_share_the_record_of_the_standard_case`
- [x] Logic: a setting that no hook gets keeps the stored record (#1400) → `tests/test_hook_work_store.py::test_a_setting_that_no_hook_gets_keeps_the_stored_record`
- [x] Logic: a linked worktree names the common git folder as the clone (#1612) → `tests/test_hook_work_linked.py::test_the_common_git_folder_of_a_linked_worktree_is_named_as_the_clone`
- [x] Logic: a new base commit with an equal tree uses the stored record (#1400) → `tests/test_hook_work_store.py::test_a_new_base_commit_with_an_equal_tree_uses_the_stored_record`
- [x] Logic: linked calls or sampler reads that alone do not fit are counted with more runs before a `no`, a true rise still fails, and calls that fit or a process start that does not fit make no extra run (#1567) → `tests/test_hook_work_linked.py::test_a_step_that_two_linked_runs_show_on_one_side_is_counted_again`, `tests/test_hook_work_linked.py::test_sampler_reads_that_two_linked_runs_show_are_counted_again`, `tests/test_hook_work_linked.py::test_a_true_rise_in_linked_calls_still_fails_after_more_runs`, `tests/test_hook_work_linked.py::test_linked_calls_that_fit_make_no_extra_run` and `tests/test_hook_work_linked.py::test_a_linked_process_start_that_two_runs_show_is_not_counted_again`
- [x] Logic: a `no` from the sampler reads of a linked worktree alone prints its table and names the worktree (#1612) → `tests/test_hook_work_linked.py::test_more_sampler_reads_in_a_linked_worktree_alone_are_shown_and_named`
- [x] Logic: a failure of the plain clone hides no other failure of the linked worktree: its table prints and the verdict names it (#1612; a reader's finding on this branch) → `tests/test_hook_work_linked.py::test_a_failure_of_the_plain_clone_hides_no_other_failure_of_a_linked_worktree`

## Baseline + execution

Result: Passed
Evidence: The base commit is the join of main into develop that the brief names; each red test below was run on it and failed for its fault.
Execution: one builder. Commits: this plan; the red tests; one pure move; one fix for each fault; the closing record. The rule text of this batch lands as a change of their own, so this code does not wait for it; the plan of that change names the Reader and the judged agent case.

## Risks + recovery

A stored record that is stale in a way the key does not hold could let added work pass. The key errs to measuring again, the counted unmeasured base run drops a record that this machine no longer matches, and `no` is never given from a stored record alone. With a stored record the allowed difference can reach about twice the noise. Recovery: delete `hard-eng/hook-work/` in the common git folder, or revert the commit.
The linked worktree adds runs to each of the stop, pre-push and session entries: in the test that holds the total, one entry goes from 15 to 21 starts.
Stated limit: beside a plain clone that fails, the linked worktree is not counted again, so its table and its name in the line can come from two runs that differ by chance; the line says `no` either way.
Equal trees can still read `no` for tens of calls (#1567 stays open); a second run decides.

## ux_reference

N/A — no screen changes; only printed lines of a command.

## Verification

Result: Passed
Evidence: On 24 Dec 2026, on `a3ee395e0` as the base, after the last repairs: the changed test files gave 138 passed and the 11 test files that name `hook_work` 295 passed; static and quick passed; rest failed only at `source-freshness` (HTTP 403); the red proof gave `bad: 0`; two new sessions ran probes on the last repairs, one of them 40,000 random pairs of counts with no wrong verdict. Before that: After the repairs for the fresh reader, the 11 test files that name `hook_work` gave 287 passed. The tests of the three repaired faults failed before their fix: a base stored by a busy machine read `yes`, a new commit of the tool or an unread setting counted the base again, and a linked worktree named the common git folder by side. The order check printed `order: None` and the red proof ended `bad: 0` with 7 tests red before their fix. Static and quick checks passed. The rest shard passed 21 gates and failed `source-freshness` with HTTP 403. For two later faults of the linked worktree, three new tests failed before the fix and passed after it, and the 11 test files then gave 290 passed and 1 failed, a call count that differs by 7 under load and fails the same way on develop. After two later repairs of the linked counts (each count judged by itself, and linked sampler reads counted again), the three new tests failed before the fix, the 11 test files gave 295 passed, and static and quick checks passed; the rest shard and the real run were not repeated.
Real run: the tool ran on its standard case, base `4707ee6db` against this branch, with one timed sample. All five entries read `counts head <= base: yes`. After a new commit of this branch, a second run used the stored base counts for stop, pre-push, guard and guard-sibling; session counted its base again. One of five CPU lines read `no` in the first run.
E2E: N/A — no user journey; the tests run the real tools against local repositories.
Real service: N/A — no outside service; the tools run with no network.
AI calls: N/A — no model call in the changed code.
Retro: Faults on the base branch that the tests gate should have caught: tools that kept their signal handlers → `tests/test_signal_restore.py::test_hook_work_main_puts_the_signal_handlers_back`; work of a linked worktree not counted → `tests/test_hook_work_linked.py::test_work_that_only_a_linked_worktree_does_is_counted`. No new rule text or check.

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch and lands it.
