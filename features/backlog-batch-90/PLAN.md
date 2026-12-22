# Backlog batch 90: a browser spec that no gate runs needs a run at the head (#1482)

Status: Ready

## Outcome + scope

The full check refuses a browser spec that no change-time gate runs when the change touches its page and no passing run of it is recorded for the head. The refusal names the specs and one command that records the run. Non-goals: a run of a spec by the check itself, a new CI job, a setup report (HE-TEST-RUNS already refuses a spec that nothing runs), a transitive import graph, and Dart or Flutter tests.
Journeys: N/A — no person uses a screen here; an agent reads a printed refusal and runs a command.

## Sources + coverage

Sources: N/A — the builder's task is the only source; it states the open part of issue #1482 and names the part that HE-TEST-RUNS already holds.

## Repository context

Owners: `.hooks/unrun_tests.py` (`follow`, which already says which command runs each test file), `.hooks/real_service.py` (the record of a passing run), `.hooks/change_size.py` (`deferred_stage`, which reads the run records in a full check), `.hooks/deliver.py` (the commands that run no gates).
Same cause: `features/tests-that-nothing-runs/PLAN.md` added HE-TEST-RUNS and counts a manual or scheduled workflow as a runner. That stays; it left specs that run only there, or are old debt, with no run at a change of their page. Searched `record_problems(` and `_records(` in `.hooks`: the real-service record is the one run record of a command; browser captures record pictures, not a run.
Single source: the run record has one writer in `.hooks/real_service.py`, and both commands use it. "Which command runs a test file" stays in `follow`.

## Decisions + authorization

Blockers: None
Authority: Autonomous — the builder's task authorizes local commits and checks on this branch; the coordinator owns review, push and delivery.

### The table of states

A browser spec is a JavaScript, TypeScript or Python test file that imports Playwright, calls `page.goto(` or calls `cy.visit(`. A change-time gate is a gate of `hard-eng.gates.json`, a GitHub workflow with a trigger other than `schedule`, `workflow_dispatch` and `repository_dispatch`, a local workflow that such a workflow calls, or a GitLab job. A link is a route or an import, as below. A record is present when a passing run of the spec is recorded at a commit that differs from the working tree only in plan files.

| Row | Who runs the spec | Link to the change | Record | Full check |
| --- | --- | --- | --- | --- |
| 1 | a gate, or a change-time workflow or job | any | any | no finding |
| 2 | a command whose text does not show whether it runs the spec | any | any | no finding |
| 3 | nothing (old debt); a scheduled workflow only; a manual workflow only | none | any | no finding |
| 4 | the same three | route or import | present | no finding |
| 5 | the same three | route or import | absent | refused |
| 6 | the same three | route or import | stale | refused |
| 7 | the same three; only plans or documents changed | none | any | no finding |
| 8 | the same three; no plan in the change | route cannot be read; import still counts | - | as rows 3 to 6 |

The quick and static checks do not ask. A CI job keeps no record, so CI does not ask, as for HE-REAL-SERVICE-RUN.

### The links, exact match only

- Route: a route of the `Surface:` line of a changed plan equals the path of a literal `page.goto("/…")` or `cy.visit("/…")` of the spec, after the query, the fragment and a closing slash are removed. It counts only when a changed file can change a screen (`screen_neutral`). A full URL, a template with `${`, a variable and a route parameter such as `/users/[id]` do not match.
- Import: a relative `import`, `export … from`, `require` or `import()` of the spec resolves to a changed file, as written, with a source suffix added, or as the `index` file of a folder. Path aliases, package names, Python imports and imports of imports are not read.

### The record and the command

The record has the form of the real-service record (commit, branch, plan, target, command, digest, time), in its own file beside it, so that a spec run never satisfies `Real service:`. `target` is the spec file and `plan` is empty. `python3 .hooks/hard-eng.py spec-run <spec>...` runs each spec from its package folder with the runner that its text names, with the `--config` of the command that runs it today, and records each run that exits 0. `-- <command>` names another command. The command refuses a tree with uncommitted changes outside plan files, so a record never stands for code that was not committed. A new command, because `real-service` demands a test project and a plan.

## Acceptance + steps

- [ ] Regression: a changed page refuses a spec that only a scheduled workflow runs → `tests/test_spec_runs.py::test_a_changed_page_refuses_a_spec_that_only_a_schedule_runs`; fix in `.hooks/unrun_tests.py`, `.hooks/real_service.py`, `.hooks/change_size.py` and `.hooks/deliver.py`
- [ ] Logic: each row of the table of states has its stated result → `tests/test_spec_runs.py::test_the_state_table`
- [ ] Logic: a route and an import match only as stated → `tests/test_spec_runs.py::test_a_link_counts_only_as_written`
- [ ] Logic: the command that the refusal names, run word for word, records the run, and the check then passes → `tests/test_spec_runs.py::test_the_named_command_records_the_run_and_the_check_passes`
- [ ] Logic: a failed run and a run on uncommitted code record nothing → `tests/test_spec_runs.py::test_a_failed_or_dirty_run_records_nothing`
- [ ] Logic: HE-TEST-RUNS keeps its findings → `tests/test_unrun_tests.py::test_a_spec_that_the_config_leaves_out_is_refused` and `tests/test_unrun_tests.py::test_a_manual_or_scheduled_workflow_is_a_runner`

## Baseline + execution

Result: Passed
Evidence: On the unchanged code of `39e9b3cc5`, `tests/test_unrun_tests.py` passed: 51 tests.
Execution: one builder. Commits: this plan; the failing tests; the fix with the rule text.

## Risks + recovery

Newly refused: a change that touches a page of a spec that only old debt, a schedule or a person runs, with no run at the head. A wrong finding costs one spec run. Recovery: revert the fix commit.
Stated limit: the record proves only that the command exited 0; a `-- <command>` that runs no spec, or a runner set to pass with no tests, records too, as for `real-service`.
Stated limit: a workflow with a push or pull request trigger counts as a gate even when a job condition or a branch or tag filter keeps the spec out. A GitLab job counts as a gate also with a schedule rule or `when: manual`.
Stated limit: `ship ready` and CI do not ask for the record.

## ux_reference

N/A — no screen changes; only printed lines of a command and of the check.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey; the tests run the real check functions and the real command in a temporary repository.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no model call in the changed code.
Retro: Pending

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the pull request and lands it.
