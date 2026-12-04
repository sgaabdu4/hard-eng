# Release 4 step 2: share threads inside one check

Status: Ready
Parent: features/speed-release-4/PLAN.md

## Outcome + scope

One check gives each heavy gate a share of the Mac's threads instead of letting every tool assume all cores; a gate alone still gets the whole budget. Non-goals: any queue, lock or load check across processes; a changed gate result.

## Sources + coverage

Sources: N/A — this step covers the parent plan's step 2 row; the parent lists the sources.

## Repository context

Owners: see the parent plan (`gate_schedule.run_checks`, `hot_paths.scaled_semgrep_jobs`, `gitleaks_scan.run_gate_command`).
Same cause: see the parent plan.
Single source: the check's own worker count is the one budget.

## Decisions + authorization

Blockers: None
Handoff: None
Decisions: the parent plan's Decisions apply in full. Builder notes:
- A thread share bounds concurrency only; no rule set, target list, threshold or timeout changes.
- An explicit job count in a gate command is kept and counted against the budget.
- Before merge, each capped tool is proven to honour its cap on the real binary (Semgrep `--jobs`, a Rayon tool, a Go tool), per AGENTS.override.md.
- If the lone-check timing fails, this step does not merge; step 1 is not held.
Authority: see the parent plan.

## Acceptance + steps

- [ ] One check never grants its heavy gates more threads than the Mac has → `tests/test_memory_budget.py::test_one_check_never_grants_its_heavy_gates_more_threads_than_the_mac_has`.
- [ ] A heavy gate alone gets the whole thread budget → `tests/test_memory_budget.py::test_a_heavy_gate_alone_gets_the_whole_thread_budget`.
- [ ] A thread cap never raises a lower cap the user set → `tests/test_memory_budget.py::test_a_thread_cap_never_raises_a_lower_cap_the_user_set`.
- [ ] A custom scanner job count is kept and counted → `tests/test_memory_budget.py::test_a_custom_scanner_job_count_is_kept_and_counted`.
- [ ] A lone check is not slower → N/A — a timing on a quiet Mac, recorded in the parent plan's Verification.

## Baseline + execution

Result: Passed
Evidence: see the parent plan.
Execution: one builder after step 1 merges; timing on a quiet Mac.

## Risks + recovery

See the parent plan.

## ux_reference

N/A — no visible change in Hard Eng.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user-facing journey.
Real service: N/A — no outside service.

Delivery target: Merge
Delivery: Pending — required remote proof.
