# Bump job keeps the project's setup steps

Status: Complete

## Outcome + scope

An update no longer drops a setup step that a project added to the dependency bump job (#1083). The bump job gets each setup step (`uses: <owner>/setup-<name>@…`) that the project added to a Hard Eng job on the bump job's runner and that the release template does not have, right after the Bun setup. A project with no added step gets the same bump workflow as before. Non-goals: other project edits to the bump workflow; steps that read another step's output (`steps.`), because the bump job has no such step.

## Sources + coverage

Sources: N/A — #1083 is the only source; its step shape (setup-node with `node-version-file`, right after setup-bun) is the test's step, and the expected bump text is the installed project's own hand edit.

## Repository context

Owners: `dependency_bump.write_bump_workflow` and `bump_workflow` write the bump workflow; `ci_setup.adapt_ci` changes the main workflow in place, so a project step there stays.
Same cause: none found; other files an update rewrites whole (the PR text workflow) take no project steps.
Single source: the bump job now takes its added steps from the project's migrated main workflow, the file the project already edits.

## Decisions + authorization

Blockers: None.
Authority: Autonomous. The dropped step stops an installed project's main deploy, and the maintainer asked why client releases are blocked (9 Dec).

## Acceptance + steps

- [x] A setup step the project added to its Hard Eng job is in the bump job after an update, once, right after the Bun setup, and a second update changes nothing → `tests/test_dependency_bump.py::test_a_setup_step_the_project_added_to_its_hard_eng_job_stays_in_the_bump_job`
- [x] A setup step in a job on another runner is not copied → `tests/test_dependency_bump.py::test_a_setup_step_the_project_added_to_its_hard_eng_job_stays_in_the_bump_job`
- [x] A setup step that reads another step's output is not copied → `tests/test_dependency_bump.py::test_a_setup_step_the_project_added_to_its_hard_eng_job_stays_in_the_bump_job`
- [x] A project with no added step gets the same bump workflow → `tests/test_dependency_bump.py::test_ci_setup_writes_the_bump_workflow_only_beside_a_freshness_gate`

## Baseline + execution

Result: Passed
Evidence: develop f30768a5c plus the red commit 773d3e096; the new test fails there because the update leaves the bump job without the step.
Execution: One builder, this session; failing test first.

## Risks + recovery

- A project setup step that needs a secret or a cache from another job fails in the bump job. The bump job then fails with that step's own error, and the project changes its step.

## ux_reference

N/A — a workflow writer change; no screen changes.

## Verification

Result: Passed
Evidence: `tests/test_dependency_bump.py`, `tests/test_dependency_versions.py` and `tests/test_source_pins.py` pass on Python 3.15 and 3.12; the new test fails on develop, and its runner row fails on the first fix; static gates and Semgrep performance rules pass.
Review: round 1 found 2 (steps copied from every job; an unused default); both fixed; round 2 clean at 47f936aab; round 3 found an unused fallback for a missing main workflow, removed.
E2E: N/A — no user journey changes.
Real service: N/A — the change calls no outside service.
Retro: an update rewrote a file the project had edited, with no notice; the project's own contract test caught it only in its deploy job. No repeat of this cause before, so no new rule.
Delivery target: Merge
Delivery: Pending.
