# Backlog batch 58: a CI job that runs gates has more time than its gate (#1494, one part)

Status: Complete

## Outcome + scope

One function decides the time limit of a CI job that runs gates, for GitHub and for GitLab, and that limit is always at least 5 minutes above the limit of the gate. Non-goals: a change of the gate limit, the count of the regression proofs in the split, a warning before a stop, the browser download, and a new limit in a GitHub workflow that a project already has.
Journeys: N/A — no person uses a screen or a message here; CI jobs run gates.

## Sources + coverage

Sources: the coordinator's builder brief of 22 Dec 2026 with its two rulings of the same day (A2 and B1), read in full
Reviewer: N/A — one source; the brief is the request, and it keeps the batch small.
Deliverables: None

- T1, one owner for the limit on both hosts: In scope — the GitHub limit equals the GitLab limit for the same `ci_seconds`
- Ruling A2, the larger of "twice `ci_seconds`" and "`ci_seconds` plus 5 minutes", in whole minutes, rounded up: In scope — at least `ci_seconds` plus 300 seconds
- T2, the gate limit does not change: In scope — Each gate command keeps `ci_seconds` in CI
- T3, the join job keeps 5 minutes, and jobs that run no gate keep their limit: In scope — the join job keeps 5
- T3, the local stack job: In scope — The local stack job keeps its own limit
- T4 and ruling B1, the workflow of this repository is made by the budget step and the split step: In scope — the committed workflow is the generated one
- T5, no added work in a hook entry: In scope — No hook entry gets an import, a file open, a process start or a pattern compile
- Row 2, the tests that hold the old numbers: In scope — The tests with fixed numbers hold the values of the new rule
- T6, the split does not count the regression proofs, the warning before a stop, the browser download: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026, brief: "Not in this batch".
- Ruling B2, the update path replaces a limit that equals the old generated number: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: "Do not build B2."

## Repository context

Owners: `.hooks/gate_times.py` (the gate limit in `gate_budget`, and now the job limit beside it); `.hooks/ci_setup.py` `workflow_budget` (writes it for GitHub); `.hooks/gitlab_ci.py` `render_gitlab_ci` (writes it for GitLab); `.github/workflows/hard-eng.yml` (generated)
Same cause: Earlier work on #1494 changed the stored test times, and batch 56 changed the shard count. Both helped the load of a job, but the job limit stayed equal to the gate limit. Searched `.hooks` for `ci_seconds`, `timeout-minutes` and `timeout:`. The local stack job adds 10 minutes to `ci_seconds` on both hosts, so it does not have the fault. The other jobs have fixed limits and do not read `ci_seconds`.
Single source: the job limit had two formulas, in `.hooks/ci_setup.py` and in `.hooks/gitlab_ci.py`. Both go away; one function in `.hooks/gate_times.py` stays. Paths searched: `.hooks`, `.agents`, `docs`, `tests`, `.github` and the files at the root.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief of 22 Dec 2026 authorizes local commits and checks on this branch; the coordinator owns review, push and delivery.
Decision: the owner is `.hooks/gate_times.py`, because it already owns the gate limit in CI and has room. `ci_setup.py`, `shipping.py` and `ci_jobs.py` are near 1,000 lines.
Decision: `.github/hard-eng.yml` keeps its number. Setup replaces it with the project's own limit when it makes a workflow.

## Acceptance + steps

- [x] Regression: for `ci_seconds` from 60 to 2700, with and without shards, the limit of each GitHub job that runs gates is at least `ci_seconds` plus 300 seconds, and the GitHub limit equals the GitLab limit for the same `ci_seconds` (T1, ruling A2); fixed in `.hooks/gate_times.py`, `.hooks/ci_setup.py` and `.hooks/gitlab_ci.py` → `tests/test_shard_workflow.py::test_a_job_that_runs_gates_has_five_minutes_more_than_its_gate_on_both_hosts`
- [x] Logic: the committed workflow is the generated one, made by the budget step and the split step (T4, ruling B1) → `tests/test_shard_workflow.py::test_own_workflow_is_the_generated_shard_form`
- [x] Logic: The tests with fixed numbers hold the values of the new rule, and the join job keeps 5 (T3, row 2) → `tests/test_shard_workflow.py::test_shard_jobs_inherit_the_budget_timeout_and_the_gate_job_keeps_five`, `tests/test_ci_setup.py::test_generated_ci_timeout`, `tests/test_apple_jobs.py::test_swift_project_splits_the_check_by_runner` and `tests/test_gitlab_ci.py::test_gitlab_ci_generation_shards_and_custom_preservation`
- [x] Logic: The local stack job keeps its own limit (T3) → `tests/test_local_stack_setup.py::test_setup_adds_the_local_stack_job_once_and_requires_it` (exists, no change)
- [x] Each gate command keeps `ci_seconds` in CI (T2) → N/A — `gate_budget` does not change; the diff shows it
- [x] No hook entry gets an import, a file open, a process start or a pattern compile (T5) → N/A — a count in a fresh process, head against base; the result is in Verification
- [x] Static, quick and the rest shard pass, and the changed test files pass with `CI=true` → N/A — the commands are the proof; the result is in Verification

## Baseline + execution

Result: Passed
Evidence: On `e4bdb1862`, `tests/test_shard_workflow.py`, `tests/test_apple_jobs.py`, `tests/test_ci_setup.py`, `tests/test_local_stack_setup.py` and `tests/test_gitlab_ci.py` gave 239 passed, exit 0.
Execution: One builder. Order: the plan, the red tests, the fix with the generated workflow, the plan record. The coordinator ran the review.

## Risks + recovery

- An installed GitHub project keeps its old limit after an update, because setup writes the limit only when it makes the workflow → a later change (ruling B2). Until then the project can raise the number in its own workflow, and an update keeps it.
- `ship` still refuses a required check that ran longer than `ci_seconds`. A project with one `hard-eng` job can thus pass in CI and be refused at ship, with the words "required check is outside the CI budget". This repository is not affected: its required check is the short join job.
- A job that hangs outside its gate now holds a runner for up to twice `ci_seconds`. The gate itself still stops at `ci_seconds`.
- Existing tests: wanted changes of old expectations, because the rule changed. Shard jobs at 1200 s: 20 becomes 40. Apple jobs at 1200 s: 20 becomes 40. The one-job workflow: 600 s 10 becomes 20, 601 s 11 becomes 21, 60 s 1 becomes 6. The GitLab job at 180 s: `6m` becomes `8m`, because twice 180 s left only 3 minutes above the gate.
- Shared reach: `workflow_budget` has one caller, the first creation of a GitHub workflow. `render_gitlab_ci` has one caller, `configure_gitlab_ci`, which makes a managed file again at each update.
- Cost: none in a hook entry. The new function has no caller in a hook, and its import stays inside it.
- Boundary: no path outside the project folder.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On `5b4e52712`: static passed 5 gates, quick 7 and the rest shard 22, each with exit 0. The commit order check printed `order: None`. On `dffb62127`, which differs from it only in this plan: the four changed test files with `CI=true` gave 217 passed. Every test file that names `ci_seconds` or `timeout-minutes`, and seven that read the workflow or the gate limits, gave 2,103 passed in 45 files.
Trial join: this branch at `5b4e52712` moved onto `714107f70` (batch 53) with no conflict. The committed workflow is equal to the generated one there. The four changed test files, `tests/test_shard_join.py` and `tests/test_shard_join_rules.py` with `CI=true`: 395 passed.
Review: round 1, clean, reviewer `agy`, of another model family than the builder, head `5b4e52712`, base `e4bdb1862`, 0 must fix and 0 worth fixing.
Red proof: on `6a2d6c34d`, before the fix, the new test failed for all 9 budgets, with and without shards. For 600 s the line is `assert (10 * 60) >= (600 + 300)`. A replay on `5b4e52712` gave 1 `RED` and `bad: 0`.
Installed project: a project with the old limit of 10 minutes at 600 s ran through the update path, and its workflow did not change. A new project got 20.
Hook work, on `5b4e52712` against `e4bdb1862`: for stop, pre-push, session, guard and guard-sibling the tool prints "counts head <= base: yes; CPU difference inside the control band: yes". In a fresh process, `gate_times`, `ci_setup`, `gitlab_ci` and `gate_runner` have the same number of imports, file opens, process starts and pattern compiles as the base: 13, 125, 50 and 90 compiles.
Not checked: the whole test suite on one machine, and the new limit in a real CI run.
E2E: N/A — no user journey; the pull request run is the proof of the jobs.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — none.
Retro: Escaped bug: two test jobs stopped at the job limit after their gate passed. The tests gate should have caught it, but its tests held the equal numbers as right → `tests/test_shard_workflow.py::test_a_job_that_runs_gates_has_five_minutes_more_than_its_gate_on_both_hosts` holds the relation on both hosts. The commit order check refused the ticked Regression row, because it named no fixed file; static had passed → a step: run the commit order command after each plan commit.

Delivery target: Merge
Delivery: Pending — the pull request run with the `checks` and `tests` jobs at the new limit.
