# Backlog batch 90: a browser spec that no gate runs needs a run at the head (#1482)

Status: Complete

## Outcome + scope

The full check refuses a browser spec that no change-time gate runs when the change touches its page and no passing run of it is recorded for the head. The refusal names the specs and one command that records the run. Non-goals: a run of a spec by the check itself, a new CI job, a setup report (HE-TEST-RUNS already refuses a spec that nothing runs), a transitive import graph, and Dart or Flutter tests.
Journeys: N/A — no person uses a screen here; an agent reads a printed refusal and runs a command.

## Sources + coverage

Sources: N/A — the builder's task is the only source; it states the open part of issue #1482 and names the part that HE-TEST-RUNS already holds.

## Repository context

Owners: `.hooks/unrun_tests.py` (`follow`, which already says which command runs each test file), `.hooks/suite_reach.py` (the reader of each command), `.hooks/real_service.py` (the record of a passing run), `.hooks/change_size.py` (`deferred_stage`, which reads the run records in a full check), `.hooks/deliver.py` (the commands that run no gates).
Same cause: `features/tests-that-nothing-runs/PLAN.md` added HE-TEST-RUNS and counts a manual or scheduled workflow as a runner. That stays; it left specs that run only there, or are old debt, with no run at a change of their page. Searched `record_problems(` and `_records(` in `.hooks`: the real-service record is the one run record of a command; browser captures record pictures, not a run.
Single source: the run record has one writer in `.hooks/real_service.py`, and both commands use it. "Which command runs a test file" stays in `follow`.

## Decisions + authorization

Blockers: None
Authority: Autonomous — the builder's task authorizes local commits and checks on this branch; the coordinator owns review, push and delivery.

### The table of states

A browser spec is a JavaScript, TypeScript or Python test file that imports Playwright, calls `page.goto(` or calls `cy.visit(`. A change-time gate is a gate of `hard-eng.gates.json`, a GitHub workflow with a trigger other than `schedule`, `workflow_dispatch` and `repository_dispatch`, a local workflow that such a workflow calls, or a GitLab job. A link is a route or an import, as below. A record is present when a passing run of the spec is recorded at a commit whose tracked files differ from the working tree only in plan files.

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

The record has the form of the real-service record (commit, branch, plan, target, command, digest, time), in its own file beside it, so that a spec run never satisfies `Real service:`. `target` is the spec file and `plan` is empty. `python3 .hooks/hard-eng.py spec-run <spec>...` runs each spec with the runner that its text names and records each run that exits 0. A Playwright spec that a command runs today runs as that command does: from its folder, with the spec and the `--config` written from that folder. A command that surely runs the spec counts before one that only may run it, for example through `--grep`, `--only-changed` or a value that the text does not show; of the commands that surely run it, one with a config counts first. When no command surely runs the spec, and those that may run it use different configs or a config that the text does not show, no command is derived: the refusal and `spec-run` ask for `-- <command>` and never print the unread value. A spec that no command runs, a Cypress spec and a Python spec run from their package folder. `-- <command>` names another command. The command refuses a tree with uncommitted changes, or with untracked files that Git does not ignore, outside plan files, so a record never stands for code that no commit holds. It also refuses a name that is no browser spec of this repository. A new command, because `real-service` demands a test project and a plan.

## Acceptance + steps

- [x] Regression: a changed page refuses a spec that only a scheduled workflow runs → `tests/test_spec_runs.py::test_a_changed_page_refuses_a_spec_that_only_a_schedule_runs`; fix in `.hooks/unrun_tests.py`, `.hooks/change_size.py` and `.hooks/deliver.py`
- [x] Logic: each row of the table of states has its stated result → `tests/test_spec_runs.py::test_the_state_table`
- [x] Logic: a route and an import match only as stated → `tests/test_spec_runs.py::test_a_link_counts_only_as_written`
- [x] Logic: the command that the refusal names, run word for word, records the run, and the check then passes → `tests/test_spec_runs.py::test_the_named_command_records_the_run_and_the_check_passes`
- [x] Logic: a failed run and a run on uncommitted code record nothing → `tests/test_spec_runs.py::test_a_failed_or_dirty_run_records_nothing`
- [x] Logic: a changed plan with a byte that is no text still reaches the gates (a fault of this branch) → `tests/test_design_plan_reads.py::test_a_changed_plan_with_no_text_reaches_the_gates`; fix in `.hooks/unrun_tests.py`
- [x] Logic: an untracked file that Git does not ignore and that is no plan refuses a spec run (a reader's finding on this branch) → `tests/test_spec_runs.py::test_an_untracked_file_that_git_does_not_ignore_records_nothing`
- [x] Logic: a spec that Git ignores or does not track, and a name that is no browser spec, are refused in words (a reader's finding on this branch) → `tests/test_spec_runs.py::test_a_name_that_is_no_known_spec_is_refused_in_words`
- [x] Logic: the command of a spec run keeps the config of the job that runs the spec, also outside the package folder of the spec (a reader's finding on this branch) → `tests/test_spec_runs.py::test_the_command_keeps_the_config_of_the_job_that_runs_the_spec`
- [x] Logic: a command that only may run the spec keeps its config, and a command that surely runs it counts first (a reader's finding on this branch) → `tests/test_spec_runs.py::test_the_command_keeps_the_config_of_the_job_that_runs_the_spec`
- [x] Logic: a config that cannot be chosen is asked for as `-- <command>`, and the printed command names only the other specs (a reader's finding on this branch) → `tests/test_spec_runs.py::test_a_config_that_cannot_be_chosen_asks_for_the_command` and `tests/test_spec_runs.py::test_the_command_names_only_the_specs_whose_config_is_clear`
- [x] Logic: the run starts in the folder of the job, so pnpm finds its runner beside a package folder that is no workspace member (a reader's finding on this branch) → `tests/test_spec_runs.py::test_the_command_runs_where_the_job_finds_the_runner`
- [x] Logic: a Cypress spec takes no config of a Playwright command → `tests/test_spec_runs.py::test_a_cypress_spec_takes_no_config_of_playwright`
- [x] Logic: a plan in a folder with a non-ASCII name is read as a plan (a reader's finding on this branch) → `tests/test_spec_runs.py::test_a_plan_in_a_folder_with_a_non_ascii_name_is_a_plan`
- [x] Logic: a spec with a pattern mark such as `$` in its name is selected and recorded (a reader's finding on this branch) → `tests/test_spec_runs.py::test_a_spec_with_a_pattern_mark_in_its_name_is_selected`
- [x] Logic: HE-TEST-RUNS keeps its findings → `tests/test_unrun_tests.py::test_a_spec_that_the_config_leaves_out_is_refused` and `tests/test_unrun_tests.py::test_a_manual_or_scheduled_workflow_is_a_runner`
- [x] Logic: a spec whose path matches the full path of another spec runs alone, so the run of the other one is no proof of it (readers of this branch) → `tests/test_spec_runs.py::test_a_spec_whose_path_holds_for_another_one_runs_alone`
- [x] Logic: a job in a folder that only CI makes runs from the package folder with the config of the job (a reader's finding on this branch) → `tests/test_spec_runs.py::test_a_job_in_a_folder_that_only_ci_makes_runs_from_the_package`

## Baseline + execution

Result: Passed
Evidence: On the unchanged code, `tests/test_unrun_tests.py` passed: 51 tests.
Execution: one builder. Commits: this plan; the failing tests; the fix. The rule texts of this batch land as a change of their own, so this code does not wait for them; the plan of that change names the Reader and the judged agent case.

## Risks + recovery

Newly refused: a change that touches a page of a spec that only old debt, a schedule or a person runs, with no run at the head. A wrong finding costs one spec run. Recovery: revert the fix commit.
Stated limit: a config whose test folder the reader cannot read, such as `testDir: process.env.DIR` or a spread of an imported config, is read as keeping its tests below its own folder. A spec outside that folder gets no config from such a command, and a run with a default config records it.
Stated limit: the record proves only that the command exited 0; a `-- <command>` that runs no spec, or a runner set to pass with no tests, records too, as for `real-service`.
Stated limit: a workflow with a push or pull request trigger counts as a gate even when a job condition or a branch or tag filter keeps the spec out. A GitLab job counts as a gate also with a schedule rule or `when: manual`.
Stated limit: `ship ready` and CI do not ask for the record.
Stated limit: the part of #1482 on a page that is read while it loads (a flaky spec) is not in this change; the issue stays open for it.
Newly refused over the 50 plans in `features/`: 0. This repository has 18 test files with a browser mark, and a gate or a change-time workflow runs each.

## ux_reference

N/A — no screen changes; only printed lines of a command and of the check.

## Verification

Result: Passed
Evidence: On 24 Dec 2026, on `a3ee395e0` as the base with batch 91 below it: `test_spec_runs.py` and `test_unrun_tests.py` gave 137 passed; static and quick passed; rest failed only at `source-freshness` (HTTP 403); the red proof gave `bad: 0`; three new sessions ran probes on the last repairs, with real Playwright. The writer of the record in `real_service.py` is shared with batch 91, so the order of the fix is judged on the other three files. Before that: After the repair of the two later findings on the command of a spec run (a job that only may run a spec, and the folder of the run), `test_spec_runs.py`, `test_unrun_tests.py` and `test_unrun_ways.py` gave 228 passed, `test_design_plan_reads.py` gave 120 passed, static and quick passed, and with real Playwright the derived command recorded the spec for `--grep` and `--project=$BROWSER` jobs, for a job in a folder beside the spec and, with npm, pnpm and yarn, for a config above a package folder. Before that: on 24 Dec 2026, on `60ac003be` as the base, with batch 91 below it: static and quick passed; rest failed only at `source-freshness` (HTTP 403); the commit order check printed `None` and the red proof `bad: 0`; `hook_work.py`, run with batch 87 on top, gave counts at or under the base and CPU inside the band for five entries. Before the move to that base, on `4707ee6db`: static and quick passed; rest passed 21 gates, and `source-freshness` cannot reach its hosts here. The commit order check printed `None`, and the regression test failed on the tree before its fix. The changed rule text had one read by a new session, whose points are repaired, and one agent case, whose answers follow the rules. Before that rebase: On 23 Dec 2026: 9 test files that reach the changed functions passed, 347 tests. The other 46 test files that name a changed module gave 2,164 passed and 6 failed; the same test names fail on the unchanged base on this machine, which runs as root and prints a `uv` warning. Static passed. With real Playwright, the command of `spec_runner` ran the spec in 9 of 11 inputs; the other 2 are specs that no config selects, and it says so or they are not spec file names. A real run of `spec-run` on a scheduled spec cleared the refusal. After the repair of five faults that a reader found, `test_spec_runs.py`, `test_unrun_tests.py`, `test_design_plan_reads.py` and `test_real_service.py` gave 256 passed, and with real Playwright `spec-run` recorded 7 specs with a pattern mark in the name and a config outside the spec folder.
E2E: N/A — no user journey; the tests run the real check functions and the real command in a temporary repository.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no model call in the changed code.
Retro: No escaped bug was found in this work; the open part of #1482 is a new rule, and its table is in `tests/test_spec_runs.py`.

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the pull request and lands it.
