# A check judges its own change and its own work (#1256, #1455, #1436)

Status: Draft

## Outcome + scope

A pull request run compares with the base tip that its merge commit holds, a run with no base scans only the secret history of its own branch, and a gate on a busy machine is not stopped as slow while its own work is inside the budget. Non-goals: a new option, a lower budget, a change of CI limits, a change of what a push scans, and the timing budgets inside a project's own tests.
Journeys: N/A — Hard Eng has no app screens; only check results and printed lines change.

## Sources + coverage

Sources: issue #1256, read in full; issue #1455 with its four comments, read in full; issue #1436 with its comment, read in full
Reviewer: Pending
Deliverables: None

- Issue #1256, suggestion 1, HEAD is a merge of the pull request into its base: In scope — a pull request run whose given base is older than the base tip in its merge commit compares with that tip
- Issue #1256, "installed workflows need no change": In scope — the full check and `impact` both take that base, with the command line as it is
- Issue #1256, suggestion 2, "a merge checkout with the stale base refuses nothing on A": In scope — a merge checkout with a stale base refuses no plan that landed on the base
- Issue #1256, suggestion 2, "B's own wrong order is still refused when B is the branch": In scope — the branch's own wrong order is still refused in the same checkout
- Issue #1256, suggestion 2, "every gate reads the right range": In scope — the gate groups, the secret history range and the added lines read the same range
- Issue #1256, suggestion 3, no hook gets slower: In scope — a run that is not a pull request run asks Git nothing for this
- Issue #1455, `adopt` and `adopt --update` with no base: In scope — a plain `adopt`, with and without `--update`, scans only the commits since the branch point
- Issue #1455, a whole check and a run with no plan stage: In scope — a whole check with no `--base` scans only the commits since the branch point
- Issue #1455, a secret on the task branch itself: In scope — a secret that the branch added and then removed is still found
- Issue #1455, "Only a caller that knows its base passes it" and "Gate loading starts no Git process": In scope — the gate loader and the scan look nothing up
- Issue #1455, a first push to an empty remote scans the whole history: In scope — a push, a CI run, a first install and a clone with no remote base keep the wide scan
- Issue #1455, one line that names the range: In scope — the scan prints the range that it reads
- Issue #1436, suggestion 1, judge the gate's own work: In scope — on a busy machine a gate goes on past its limit while its own CPU time is inside the budget
- Issue #1436, suggestion 2, the wall limit is a guard with its own message: In scope — a gate that the wall guard stops says so, with its CPU time, the load and the cores
- Issue #1436, "Keep HE-SLOWNESS-BUG strict" and "No budget is lowered or removed": In scope — on a machine that is not busy, in CI and in the check of Stop, each gate stops at its limit as before
- Issue #1436, comment, a rerun of a timing test that fails under load: Open — should the tests gate run a failed timing test again and print "load failure" or "slow"?

## Repository context

Owners: `.hooks/forge.py` (`request_merge`, `request_base`; what a CI run says about its request), `.hooks/ci_setup.py` (`push_base`, the one place where the full check, `impact` and the commit secret scan resolve a base), `.hooks/debt_change.py` (`pr_head` reads the same merge), `.hooks/gitleaks_scan.py` (`own_history`), `.hooks/gate_times.py` (`owed`, `adopt_groups`, `past_limit`), `.hooks/gate_memory.py` (reads `/proc`), `.hooks/plan_limits.py` (the load of the machine), `.hooks/process_group.py` (starts each gate), `.hooks/gate_runner.py` (one changed line).
Same cause: #1331 judged late rows again for a request that is not into the shipping base, which left the wrong range. #1609 passed the base of a judged update to the history scan and left the runs with no base. The setup plan step got a limit that follows the load; the gates did not. Searched `.hooks/` for `push_base(`, `HEAD^`, `new_commits_command(`, `load_groups(` and `run_in_group(`.
Single source: the parents of a request's merge commit are read in `forge.request_merge` alone, and `pr_head` now reads them there. The load per core is read in `plan_limits.machine_load` alone. The two scan ranges stay in `.hooks/gitleaks_scan.py`.

## Decisions + authorization

Blockers: the second reader has not run; the coordinator starts one, because the builder of this branch starts no other agent. Should the tests gate run a failed timing test again and print "load failure" or "slow"?
Handoff: Clarification
Authority: Autonomous — the maintainer ordered the open issues of this repository to be fixed and left design choices to the builder. Scope: one branch for these three issues.

- Decision, #1256, the rule: the base moves only when all four facts hold. The run is a GitHub `pull_request` run or a GitLab merged-results pipeline. HEAD is the commit that the run names. HEAD has two parents. The given base is a commit and an ancestor of the first parent, and not that parent itself. In every other case the base stays as given.
- Decision, #1256: a merge commit alone proves nothing. A branch that merged its base has its own work in the first parent, so a rule without the first two facts would skip the branch's own commits.
- Decision, #1256: the base is resolved at the start and not after a finding. That gives every gate the same range, which suggestion 2 asks for. It costs two or three Git starts, only in a pull request run.
- Decision, #1256: GitLab has the same fault in each merged-results pipeline, because its base variable names the fork point. The same helper serves both.
- Decision, #1455: the caller that has no base looks the branch point up, after the gates are chosen and only when the shared history gate is one of them. The point must be on a remote-tracking shipping base and must hold Hard Eng, because the based scan trusts that older commits were scanned on entry. The local base branch never counts.
- Decision, #1455: a push, a CI run, a base that does not resolve, a clone with no remote base and a first install keep the wide scan. A package scan keeps every commit of every ref.
- Decision, #1455: this narrows a local whole check on purpose, as the issue asks. The commits of other branches are scanned by the checks of those branches and by a manual CI run with no base.
- Decision, #1436, the rule: at its limit a gate goes on only when all these facts hold. The run is not CI and not the check of Stop. This system can read the CPU time of the gate (Linux). The load is above the core count. The gate used less CPU time than all cores give in its limit. After that it stops at the first of three ends: its CPU time reaches that number, it did almost no work in the last 30 seconds, or the wall guard ends. The guard is the limit times the load per core, at most three times the limit.
- Decision, #1436: the CPU budget is the limit times the cores, not the limit alone. A tests gate with four workers uses four CPU seconds each second, so the limit alone would stop a gate that passes today.
- Decision, #1436: CI keeps its limit, because its job ends at a time that is made from `ci_seconds`. The check of Stop keeps its limit, because the hook ends that check at 3,500 seconds and then loses its findings.
- Decision, #1436: the step of the guard is 3, as `gate_limit` already uses three times the slowest pass. The plan step of setup keeps its 10, because its limit is only 60 seconds.

## Acceptance + steps

- [ ] Regression: a stale base made the check judge a plan that had landed → `tests/test_request_base.py::test_a_merge_checkout_with_a_stale_base_refuses_no_landed_plan`. The fix changes `.hooks/ci_setup.py`, `.hooks/debt_change.py` and `.hooks/forge.py`.
- [ ] Logic: a pull request run whose given base is older than the base tip in its merge commit compares with that tip, and prints both → `tests/test_request_base.py::test_the_base_moves_only_for_a_request_merge_that_holds_a_newer_tip`
- [ ] Logic: the full check and `impact` both take that base, with the command line as it is → `tests/test_request_base.py::test_the_check_and_impact_select_only_the_packages_of_the_request`
- [ ] Logic: a merge checkout with a stale base refuses no plan that landed on the base → `tests/test_request_base.py::test_a_merge_checkout_with_a_stale_base_refuses_no_landed_plan`
- [ ] Logic: the branch's own wrong order is still refused in the same checkout → `tests/test_request_base.py::test_a_merge_checkout_still_refuses_the_wrong_order_of_its_own_branch`
- [ ] Logic: the gate groups, the secret history range and the added lines read the same range → `tests/test_request_base.py::test_the_check_and_impact_select_only_the_packages_of_the_request`, `tests/test_request_base.py::test_the_history_scan_and_the_added_lines_start_at_the_base_tip`
- [ ] Logic: a run that is not a pull request run asks Git nothing for this → `tests/test_request_base.py::test_a_run_that_checks_no_request_asks_git_nothing`
- [ ] Regression: a run with no base scanned every remote branch and tag → `tests/test_own_history.py::test_a_run_with_no_base_skips_the_secret_of_another_branch`. The fix changes `.hooks/gate_runner.py`, `.hooks/gate_times.py` and `.hooks/gitleaks_scan.py`.
- [ ] Logic: a plain `adopt`, with and without `--update`, scans only the commits since the branch point → `tests/test_own_history.py::test_a_run_with_no_base_skips_the_secret_of_another_branch`
- [ ] Logic: a whole check with no `--base` scans only the commits since the branch point → `tests/test_own_history.py::test_a_run_with_no_base_skips_the_secret_of_another_branch`
- [ ] Logic: a secret that the branch added and then removed is still found → `tests/test_own_history.py::test_a_run_with_no_base_finds_a_secret_that_its_own_branch_removed`
- [ ] Logic: the gate loader and the scan look nothing up → `tests/test_own_history.py::test_a_run_without_the_shared_history_gate_asks_git_nothing`, `tests/test_secrets_history_range.py::test_a_first_push_to_an_empty_remote_scans_the_whole_history`
- [ ] Logic: a push, a CI run, a first install and a clone with no remote base keep the wide scan → `tests/test_own_history.py::test_every_other_run_keeps_the_wide_scan`
- [ ] Logic: the scan prints the range that it reads → `tests/test_own_history.py::test_a_run_with_no_base_skips_the_secret_of_another_branch`
- [ ] Regression: a busy machine failed a gate that was not slow → `tests/test_busy_machine.py::test_a_gate_that_a_busy_machine_holds_back_goes_on_and_passes`. The fix changes `.hooks/gate_memory.py`, `.hooks/gate_times.py`, `.hooks/gitleaks_scan.py`, `.hooks/plan_limits.py` and `.hooks/process_group.py`.
- [ ] Logic: on a busy machine a gate goes on past its limit while its own CPU time is inside the budget → `tests/test_busy_machine.py::test_a_gate_that_a_busy_machine_holds_back_goes_on_and_passes`, `tests/test_busy_machine.py::test_the_seconds_past_a_limit_follow_the_table`
- [ ] Logic: a gate that the wall guard stops says so, with its CPU time, the load and the cores → `tests/test_busy_machine.py::test_a_gate_that_the_wall_guard_stops_names_its_own_work`
- [ ] Logic: a gate whose own work is over the budget stops at its limit, also on a busy machine → `tests/test_busy_machine.py::test_a_gate_whose_own_work_is_over_the_budget_stops_at_its_limit`
- [ ] Logic: a gate that does no work past its limit stops at the next look → `tests/test_busy_machine.py::test_a_gate_that_stands_still_stops_at_the_next_look`
- [ ] Logic: on a machine that is not busy, in CI and in the check of Stop, each gate stops at its limit as before → `tests/test_busy_machine.py::test_a_gate_stops_at_its_limit_as_before`
- [ ] Logic: the CPU time of a gate counts the processes that it already ended → `tests/test_busy_machine.py::test_the_work_of_a_gate_counts_its_ended_children`

## Baseline + execution

Result: Passed
Evidence: `check --static` on the starting code: exit 0. The seven test files that call the changed functions, `tests/test_affected_selection.py`, `tests/test_secrets_history_range.py`, `tests/test_gate_limits.py`, `tests/test_gate_timeouts.py`, `tests/test_debt_time_limit.py`, `tests/test_process_group.py` and `tests/test_gate_memory.py`: 223 passed.
Execution: one builder, then a reviewer with no context through `challenge`. Order: this plan, then for each issue the failing tests and the fix, in the order #1256, #1455, #1436.

## Risks + recovery

- Existing tests: no expected value changes.
- Hooks: the check of Stop and the push run the changed functions. A passing run there loads no new module and starts no new process. The hook cost comparison runs before the first review.
- Limit, #1256: a run whose checkout is not the request's merge commit keeps the base as given. A GitLab merge train keeps it too, because the first parent of its commit can hold another request. `local-stack changed` still gets the base as given; the wider range can only start a stack that was not needed.
- Limit, #1436: macOS keeps the plain wall limit, because the gate's CPU time is read from `/proc`. The files secret scan and the steps that prepare a gate keep it too. A gate with one worker on a machine with many cores can go on until the guard.
- Limit, #1436: on a busy machine a hung gate is stopped up to 30 seconds later than before, and a slow one up to three times its limit.
- Recovery: revert the fix commit of the issue; no stored state changes.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey; the results are proved by runs of the check in the test files above.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
