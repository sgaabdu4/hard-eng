# A check judges its own change and its own work (#1256, #1455, #1436)

Status: Complete

## Outcome + scope

A pull request run compares with the base tip that its merge commit holds. A local check or `adopt` with no base scans only the secret history of its own branch, once Hard Eng is on the remote base. On a busy Linux machine, a gate that used less CPU time than its CPU allowance (its limit times the cores) may go on past its limit; CI and the check of Stop keep the plain limit. Non-goals: a new option, a lower budget, a change of CI limits, a change of what a push scans, and the time limits that a project writes inside its own tests (a `Later` row below).
Journeys: N/A — Hard Eng has no app screens; only check results and printed lines change.

## Sources + coverage

Sources: issue #1256, read in full; issue #1455 with its four comments, read in full; issue #1436 with its comment, read in full
Reviewer: a second reader read only the three issues and this plan. Lacking: the `.gitleaksignore` line, the run with no plan stage, the JSON test of session start, the two sightings of #1436 and half of its comment. Wrong: the skip after a finding that #1256 names, the wide scan that comment 3 of #1455 asks for, three results shown as new that were already fixed, "as CI does", the budget against the limit times the cores, and HE-SLOWNESS-BUG as a reason to leave out CI and Stop. No source: both commits in the line, three of the wide cases, the stop of an idle gate, CI and Stop, and no Git process. Unclear: nine places, such as two senses of "budget" and "almost no work" with no number. Each point is repaired below.
Deliverables: None

- Issue #1256, suggestion 1, HEAD is a merge of the pull request into its base: In scope — a pull request run whose given base is older than the base tip in its merge commit compares with that tip
- Issue #1256, "installed workflows need no change": In scope — the full check and `impact` both take that base, with the command line as it is
- Issue #1256, suggestion 2, "a merge checkout with the stale base refuses nothing on A": In scope — a merge checkout with a stale base refuses no plan that landed on the base
- Issue #1256, suggestion 2, "B's own wrong order is still refused when B is the branch": In scope — the branch's own wrong order is still refused in the same checkout
- Issue #1256, suggestion 2, "every gate reads the right range": In scope — the gate groups, the secret history range and the added lines read the same range
- Issue #1256, suggestion 3, "No hook gets slower": In scope — a run that is not a pull request run starts no Git process for this
- Issue #1256, suggestion 3, "the skip runs only after a rule reports a problem": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); not chosen: a skip after a finding corrects only the rule that found it, and suggestion 2 asks for the right range in every gate.
- Issue #1455, `adopt` and `adopt --update` with no base: In scope — a plain `adopt`, with and without `--update`, scans only the commits since the branch point
- Issue #1455, comments 1 and 4, a whole check: In scope — a whole check with no `--base` scans only the commits since the branch point
- Issue #1455, comments 1 and 4, a run with no plan stage: In scope — a run with no plan stage and no `--base` scans only the commits since the branch point
- Issue #1455, suggestion 3, "It never turns every run red", for the runs above: In scope — scans only the commits since the branch point
- Issue #1455, suggestion 3, "An old hit in the base history goes to its `.gitleaksignore` line": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); no code changes for it. Hard Eng already accepts such a line for a hit in the past, and the project writes it. A run that keeps the wide scan still needs it.
- Issue #1455, comment 3, "With no base from the caller, the scan is the wide one of today": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); not chosen: the body asks for the scan from the branch point, and the later comment 4 lists it as not built. The wide scan stays only for the runs named below.
- Issue #1455, comment 3, "the session start output with a shared history gate parses as JSON": In scope — the session start output with a shared history gate still parses as JSON
- Issue #1455, a secret on the task branch itself: In scope — a secret that the branch added and then removed is still found
- Issue #1455, comment 3, "No lookup of a branch point inside the scan or the gate loader", already so in comment 4: In scope — the gate loader and the scan still look no branch point up
- Issue #1455, comments 3 and 4, a first push to an empty remote scans the whole history, already so in comment 4: In scope — a push with no base, a CI run with no base, a first install and a clone with no remote base keep the wide scan
- Issue #1455, comments 2 and 4, one line that names the range, already so in comment 4: In scope — the scan still prints the range that it reads
- Issue #1436, suggestion 1, judge the gate's own work, and its comment, a gate limit that is hit under load: In scope — on a busy machine a gate goes on past its limit while its CPU time is under its CPU allowance
- Issue #1436, suggestion 1, the same in CI, in the check of Stop and on macOS: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); a CI job and the hook of Stop end at a fixed time of their own, and this code reads CPU time only from `/proc`. These runs keep the plain wall limit.
- Issue #1436, suggestion 2, the wall limit is a guard with its own message: In scope — a gate that the wall guard stops says so, with its CPU time, the load and the cores
- Issue #1436, "Keep HE-SLOWNESS-BUG strict": In scope — a gate that used its whole CPU allowance stops at its limit, also on a busy machine
- Issue #1436, "No budget is lowered or removed": In scope — each gate stops at its limit as before
- Issue #1436, sighting, "a Semgrep scan runs out of time on unchanged files": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Semgrep has its own clock for a file, which is not the limit of the gate. Hard Eng already scans such files again, up to three scans.
- Issue #1436, sighting, "a hook work run passes a 40 minute outer limit": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); `hook_work.py` is no gate and has no such limit in its code. The caller of the run set it.
- Issue #1436, comment, "the tests gate reruns a failed timing test once and records the load. It prints "load failure" or "slow"": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); it is about the tests of a project and not about the limit of a gate. No part of it is built, and it stays open in the issue.

## Repository context

Owners: `.hooks/forge.py` (`request_merge`, `request_base`; what a CI run says about its request), `.hooks/ci_setup.py` (`push_base`, the one place where the full check, `impact` and the commit secret scan resolve a base), `.hooks/debt_change.py` (`pr_head` reads the same merge), `.hooks/gitleaks_scan.py` (`own_history`), `.hooks/gate_times.py` (`owed`, `adopt_groups`, `past_limit`), `.hooks/gate_memory.py` (reads `/proc`), `.hooks/plan_limits.py` (the load of the machine), `.hooks/process_group.py` (starts each gate), `.hooks/gate_runner.py` (one changed line).
Same cause: #1331 judged late rows again for a request that is not into the shipping base, which left the wrong range. #1609 passed the base of a judged update to the history scan and left the runs with no base. The setup plan step got a limit that follows the load; the gates did not. Searched `.hooks/` for `push_base(`, `HEAD^`, `new_commits_command(`, `load_groups(` and `run_in_group(`.
Single source: the parents of a request's merge commit are read in `forge.request_merge` alone, and `pr_head` now reads them there. The load per core is read in `plan_limits.machine_load` alone. The two scan ranges stay in `.hooks/gitleaks_scan.py`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the maintainer ordered the open issues of this repository to be fixed and left design choices to the builder. Scope: one branch for these three issues.

- Decision, #1256, the rule: the base moves only when all four facts hold. The run is a GitHub `pull_request` run or a GitLab merged-results pipeline. HEAD is the commit that the run names. HEAD has two parents. The given base is a commit and an ancestor of the first parent, and not that parent itself. In every other case the base stays as given.
- Decision, #1256: a merge commit alone proves nothing. A branch that merged its base has its own work in the first parent, so a rule without the first two facts would skip the branch's own commits.
- Decision, #1256: the base is resolved at the start and not after a finding. That gives every gate the same range, which suggestion 2 asks for, and it is why the skip after a finding of suggestion 3 is not chosen. It costs two or three Git starts, only in a pull request run. Each other run starts no Git process for it. That measure, and the line that names both commits, are decisions of the builder.
- Decision, #1256, how the issue is read: step 3 of its reproduction gives the new base, but its Problem section and the CI run that it names show a stale base. This plan repairs the stale base. A run that gives the new base already has the right range, and nothing moves.
- Decision, #1256: GitLab has the same fault in each merged-results pipeline, because its base variable names the fork point. The same helper serves both.
- Decision, #1455: the caller that has no base looks the branch point up, after the gates are chosen and only when the shared history gate is one of them. The point must be on a remote-tracking shipping base and must hold Hard Eng, because the based scan trusts that older commits were scanned on entry. The local base branch never counts. Comment 3 forbids the lookup in the scan and in the gate loader, and neither of them does it.
- Decision, #1455: a push with no base and a base that does not resolve keep the wide scan, as comments 3 and 4 say. The builder adds three cases that no source states: a CI run with no base, a clone with no remote base and a first install. A package scan keeps every commit of every ref.
- Decision, #1455, "as CI does" in the body: a CI run of a push or a pull request must give a base, so it scans only the commits since that base. A CI run with no base is a manual full run. It keeps the wide scan, because it is the run that looks at everything.
- Decision, #1455, `adopt`: on a first install the remote base does not hold Hard Eng yet, so nobody scanned its older commits. That `adopt` keeps the wide scan. A later plain `adopt` starts at the branch point.
- Decision, #1455: this narrows a local whole check on purpose, as the issue asks. The commits of other branches are scanned by the checks of those branches and by a manual CI run with no base.
- Words, #1436: the limit is the wall time that a gate may take. The budget is the number of the policy (`pre_push_seconds` or `ci_seconds`) that the limit comes from. The CPU allowance is the limit times the cores.
- Decision, #1436, the rule: at its limit a gate goes on only when all these facts hold. The run is not CI and not the check of Stop. This system can read the CPU time of the gate (Linux). The load is above the core count. The gate used less CPU time than its CPU allowance. After that it stops at the first of three ends: its CPU time reaches the allowance, it did almost no work since the last look, or the wall guard ends. A look comes every 30 seconds. Almost no work is less than 1% of one core, so less than 0.3 CPU seconds in 30 seconds. The guard is the limit times the load per core, at most three times the limit.
- Decision, #1436: the issue asks to judge the CPU time against the budget. The builder takes the limit times the cores in its place. A tests gate with four workers uses four CPU seconds each second, so the budget alone would stop a gate that passes today.
- Decision, #1436: the stop of a gate that does almost no work is a rule of the builder. It serves suggestion 2, a guard against a hung gate.
- Decision, #1436: that CI and the check of Stop keep their limit is a rule of the builder; neither the issue nor HE-SLOWNESS-BUG leaves them out. A CI job ends at a time that is made from `ci_seconds`. The hook ends the check of Stop at 3,500 seconds and then loses its findings.
- Decision, #1436: the step of the guard is 3, as `gate_limit` already uses three times the slowest pass. The plan step of setup keeps its 10, because its limit is only 60 seconds.

## Acceptance + steps

- [x] Regression: a stale base made the check judge a plan that had landed → `tests/test_request_base.py::test_a_merge_checkout_with_a_stale_base_refuses_no_landed_plan`. The fix changes `.hooks/ci_setup.py`, `.hooks/debt_change.py` and `.hooks/forge.py`.
- [x] Logic: a pull request run whose given base is older than the base tip in its merge commit compares with that tip, and prints both commits (the line is a decision of the builder, #1256) → `tests/test_request_base.py::test_the_base_moves_only_for_a_request_merge_that_holds_a_newer_tip`
- [x] Logic: the full check and `impact` both take that base, with the command line as it is → `tests/test_request_base.py::test_the_check_and_impact_select_only_the_packages_of_the_request`
- [x] Logic: a merge checkout with a stale base refuses no plan that landed on the base → `tests/test_request_base.py::test_a_merge_checkout_with_a_stale_base_refuses_no_landed_plan`
- [x] Logic: the branch's own wrong order is still refused in the same checkout → `tests/test_request_base.py::test_a_merge_checkout_still_refuses_the_wrong_order_of_its_own_branch`
- [x] Logic: the gate groups, the secret history range and the added lines read the same range → `tests/test_request_base.py::test_the_check_and_impact_select_only_the_packages_of_the_request`, `tests/test_request_base.py::test_the_history_scan_and_the_added_lines_start_at_the_base_tip`
- [x] Logic: a run that is not a pull request run starts no Git process for this (the measure of the builder for suggestion 3 of #1256) → `tests/test_request_base.py::test_a_run_that_checks_no_request_asks_git_nothing`
- [x] Regression: a run with no base scanned every remote branch and tag → `tests/test_own_history.py::test_a_run_with_no_base_skips_the_secret_of_another_branch`. The fix changes `.hooks/gate_runner.py`, `.hooks/gate_times.py` and `.hooks/gitleaks_scan.py`.
- [x] Logic: a plain `adopt`, with and without `--update`, scans only the commits since the branch point, once Hard Eng is on the remote base → `tests/test_own_history.py::test_a_run_with_no_base_skips_the_secret_of_another_branch`
- [x] Logic: a run with no plan stage and no `--base` scans only the commits since the branch point → the `check` case of `tests/test_own_history.py::test_a_run_with_no_base_skips_the_secret_of_another_branch`
- [x] Logic: a whole check with no `--base` scans only the commits since the branch point; it reaches the scan on the path of the row above, because `plan_base` gives both no base → `tests/test_own_history.py::test_a_run_with_no_base_skips_the_secret_of_another_branch`
- [x] Logic: a secret that the branch added and then removed is still found → `tests/test_own_history.py::test_a_run_with_no_base_finds_a_secret_that_its_own_branch_removed`
- [x] Logic: the gate loader and the scan still look no branch point up (#1455, comment 3) → `tests/test_own_history.py::test_a_run_without_the_shared_history_gate_asks_git_nothing`, `tests/test_secrets_history_range.py::test_a_first_push_to_an_empty_remote_scans_the_whole_history`
- [x] Logic: a push with no base, a CI run with no base, a first install and a clone with no remote base keep the wide scan (the push: #1455, comment 3; the other three: a decision of the builder) → `tests/test_own_history.py::test_every_other_run_keeps_the_wide_scan`, `tests/test_secrets_history_range.py::test_a_first_push_to_an_empty_remote_scans_the_whole_history`
- [x] Logic: the session start output with a shared history gate still parses as JSON (#1455, comment 3) → `tests/test_secrets_history_range.py::test_the_session_start_output_with_a_shared_history_gate_is_json`
- [x] Logic: the scan still prints the range that it reads → `tests/test_own_history.py::test_a_run_with_no_base_skips_the_secret_of_another_branch`
- [x] Regression: a busy machine failed a gate that was not slow → `tests/test_busy_machine.py::test_a_gate_that_a_busy_machine_holds_back_goes_on_and_passes`. The fix changes `.hooks/gate_memory.py`, `.hooks/gate_times.py`, `.hooks/gitleaks_scan.py`, `.hooks/plan_limits.py` and `.hooks/process_group.py`. In `.hooks/gitleaks_scan.py`, `run_gate_command` starts each gate and now says that it is one, so only a gate can go on past its limit.
- [x] Logic: on a busy machine a gate goes on past its limit while its CPU time is under its CPU allowance → `tests/test_busy_machine.py::test_a_gate_that_a_busy_machine_holds_back_goes_on_and_passes`, `tests/test_busy_machine.py::test_the_seconds_past_a_limit_follow_the_table`
- [x] Logic: a gate that the wall guard stops says so, with its CPU time, the load and the cores → `tests/test_busy_machine.py::test_a_gate_that_the_wall_guard_stops_names_its_own_work`
- [x] Logic: a gate that used its whole CPU allowance stops at its limit, also on a busy machine → `tests/test_busy_machine.py::test_a_gate_whose_own_work_is_over_the_budget_stops_at_its_limit`
- [x] Logic: a gate that does almost no work past its limit stops at the next look (a decision of the builder, #1436) → `tests/test_busy_machine.py::test_a_gate_that_stands_still_stops_at_the_next_look`
- [x] Logic: on a machine that is not busy, each gate stops at its limit as before; the same holds in CI, in the check of Stop and on a system that shows no CPU time (these three: a decision of the builder, #1436) → `tests/test_busy_machine.py::test_a_gate_stops_at_its_limit_as_before`
- [x] Logic: the CPU time of a gate counts the processes that it already ended → `tests/test_busy_machine.py::test_the_work_of_a_gate_counts_its_ended_children`

## Baseline + execution

Result: Passed
Evidence: `check --static` on the starting code: exit 0. The seven test files that call the changed functions, `tests/test_affected_selection.py`, `tests/test_secrets_history_range.py`, `tests/test_gate_limits.py`, `tests/test_gate_timeouts.py`, `tests/test_debt_time_limit.py`, `tests/test_process_group.py` and `tests/test_gate_memory.py`: 223 passed.
Execution: one builder, then a reviewer with no context through `challenge`. Order: this plan, then for each issue the failing tests and the fix, in the order #1256, #1455, #1436.

## Risks + recovery

- Existing tests: no expected value changes.
- Hooks: the check of Stop and the push run the changed functions. A passing run there loads no new module and starts no new process. The hook cost comparison runs before the first review.
- Limit, #1256: a run whose checkout is not the request's merge commit keeps the base as given. A GitLab merge train keeps it too, because the first parent of its commit can hold another request. `local-stack changed` still gets the base as given; the wider range can only start a stack that was not needed.
- Limit, #1436: macOS keeps the plain wall limit, because the gate's CPU time is read from `/proc`. The files secret scan and the steps that prepare a gate keep it too. A gate with one worker on a machine with many cores can go on until the guard.
- Limit, #1436: on a busy machine a hung gate that uses no CPU time is stopped up to 30 seconds later than before. A hung gate that keeps a core busy, and a slow gate, go on until the guard, so up to three times the limit.
- Limit, #1436: work that a gate hands to a process in another session, such as a build daemon, does not count as its own. Such a gate can look idle, and then it stops soon after its limit.
- Recovery: revert the fix commit of the issue; no stored state changes.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: Final place, 24 Dec 2026: this work stands with 13 other issues in one pull request on the newest develop. Static passes. The rest shard passes except `source-freshness`, which this machine refuses with HTTP 403 and CI runs. Each `Regression:` row of the group failed on the code before its fix and the order check found nothing. The changed test files of the group gave 1,348 passed on that place: 1,328 in one run, and the other 20 after the repair of one import that a group before it had moved. A second reader proved three faults in the group of these issues; each has a test that failed before its repair.
E2E: N/A — no user journey; the results are proved by runs of the check in the test files above.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: three faults on the base branch, each with a failing test now: a stale base in a pull request run (#1256) → `tests/test_request_base.py`; a scan of foreign branches (#1455) → `tests/test_own_history.py`; a time limit that a busy machine used up (#1436) → `tests/test_busy_machine.py`. No new rule is needed.

Delivery target: Merge
Delivery: Pending — required remote proof.
