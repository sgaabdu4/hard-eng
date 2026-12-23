# Refuse a test file that no workflow and no gate runs

Status: Ready

## Outcome + scope

The full check refuses each test file that no CI file and no gate runs, and names the nearest suite that can take it. Non-goals: the quick Stop check, a new command, a switch, an exception list, Git hooks or other CI systems as a runner, and test files of Swift, Rust or Go.
Journeys: N/A — Hard Eng has no app screens; the change is a rule of the full check.

## Sources + coverage

Sources: issue #1799 — read in full; the request of this session — read in full
Reviewer: N/A — two short sources, both read by the builder; the rows below hold each item of the acceptance list.
Deliverables: None

- Judge by test file, from CI commands and gates to the files that they select: In scope — A file that a folder, a pattern, a script that calls a script, a CI matrix, a shell script or a GitLab job reaches passes
- A second Playwright config: In scope — A spec of a second Playwright config that nothing starts is refused with its suite
- A spec outside `testMatch`: In scope — A spec that the config leaves out is refused
- A script that no workflow names: In scope — A test file whose script no workflow names is refused
- A shell-expanded folder: In scope — A shell-expanded folder selects only its own files
- Not known: In scope — A command with a variable or a shell expression refuses nothing and is named in one line
- Old list as debt: In scope — An old list is recorded as debt, and a new file beside it is refused at once
- A person or a live service: In scope — A test file that a manual or scheduled workflow runs passes
- A plan line is no proof: In scope — A plan that cites a test file that nothing runs is refused
- Time limit: In scope — A project with 2,000 test files takes less than two seconds
- Three real projects: Later — user, the request of this session: the main session reads and merges this change, and this session can reach only this repository

## Repository context

Owners: `whole_kinds` in `.hooks/whole_project.py` holds the rules of the full check; `.hooks/debt_rules.py` records old hits; `ci_file` in `.hooks/local_stack.py`, `workflow_parts` in `.hooks/ci_cache.py` and `gitlab_pipeline` in `.hooks/gitlab_ci.py` read the CI files; `.hooks/workflow_shell.py` splits shell text; `pytest_config` in `.hooks/shard_discovery.py` reads the pytest settings.
Same cause: N/A — a new capability, not a bug fix. The older check, `_bun_suite` in `.hooks/local_stack.py`, finds a suite by its script name; it stays, because it answers another question: which command starts the local stack's suite.
Single source: which tests a runner selects gets one owner, `.hooks/suite_select.py`. Searched `.hooks/` for `testMatch`, `testDir` and `python_files`: `config_test_dirs` in `.hooks/e2e_accounts.py` collects folders for the E2E account rules and `.hooks/shard_discovery.py` lists pytest files on disk for the shards; the new code uses the pytest settings reader of the second.

## Decisions + authorization

Blockers: None
Authority: Autonomous — "Build the rule of issue #1799 in this repository" and "open a PR to `main`. Do NOT merge" (the request of this session). Scope: one pull request to `main`; no merge.

- Decision: the branch is `hotfix/tests-that-nothing-runs`, as the request says, but this is a normal plan with no `Hotfix:` line, because the change is larger than 6 files and 200 lines.
- Decision: a shell glob and a brace list are read against the listed files. A variable or `$(...)` with no value in the CI file is not known.
- Decision: when a reader is not certain, it takes more files, not fewer, so that it gives no false alarm.
- Decision: each hit is `<file>:1 is run by no workflow and no gate`. The suite stands in the header of its group, because the debt record holds the text of the hit, and a new suite name must not make an old hit new.
- Decision: a Git hook is not a runner, because the request starts at the CI files and the gate file.
- Decision: a filter by test name (`--grep`, `-k`, `-t`) makes its files not known, because the text cannot show which tests it picks.

## Acceptance + steps

- [ ] Logic: A spec of a second Playwright config that nothing starts is refused with its suite → `tests/test_unrun_tests.py::test_a_second_config_that_nothing_starts_is_refused`
- [ ] Logic: A spec that the config leaves out is refused → `tests/test_unrun_tests.py::test_a_spec_that_the_config_leaves_out_is_refused`
- [ ] Logic: A test file whose script no workflow names is refused → `tests/test_unrun_tests.py::test_a_script_that_no_workflow_names_runs_nothing`
- [ ] Logic: A shell-expanded folder selects only its own files → `tests/test_unrun_tests.py::test_a_shell_expanded_folder_selects_only_its_files`
- [ ] Logic: A file that a folder, a pattern, a script that calls a script, a CI matrix, a shell script or a GitLab job reaches passes → `tests/test_unrun_tests.py::test_a_reached_file_passes`
- [ ] Logic: A test file that a manual or scheduled workflow runs passes → `tests/test_unrun_tests.py::test_a_manual_or_scheduled_workflow_is_a_runner`
- [ ] Logic: A command with a variable or a shell expression refuses nothing and is named in one line → `tests/test_unrun_tests.py::test_an_unclear_command_is_named_and_refuses_nothing`
- [ ] Logic: Each runner selects the files that the real tool selects → `tests/test_unrun_tests.py::test_each_runner_selects_its_own_files`
- [ ] Logic: An old list is recorded as debt, and a new file beside it is refused at once → `tests/test_unrun_tests.py::test_an_old_list_is_debt_and_a_new_file_is_refused`
- [ ] Logic: A plan that cites a test file that nothing runs is refused → `tests/test_unrun_tests.py::test_a_plan_that_cites_an_unrun_test_is_refused`
- [ ] Logic: A project with 2,000 test files takes less than two seconds → `tests/performance/test_unrun_tests_speed.py::test_two_thousand_test_files_take_under_two_seconds`
- [ ] Logic: The rule HE-TEST-RUNS has one definition and one proof → `tests/test_rule_proofs.py::test_each_checked_rule_check_fails_its_fixture`

## Baseline + execution

Result: Passed
Evidence: On `0ca6c4a`, `uv run pytest tests/test_ci_blocking.py tests/test_rule_proofs.py`: 98 passed. The required checks of that commit passed in CI.
Execution: One builder. Order: this plan, the failing tests, the readers and the rule, the comparison with the real tools, the run on this repository and on its starters, the record of the results.

## Risks + recovery

- Risk: a runner form that the reader does not know hides a real run and gives a false alarm. A program that is not known and names a test runner is therefore not known, not empty.
- Recovery: revert the change commits; no data and no setting depends on the rule. A debt record keeps its lines until the next `adopt`.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: pending the build.
E2E: Required — the real check command refuses a new unrun test file in a made-up project and passes after a workflow runs it.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — none.

Delivery target: PR
Delivery: Pending — the checks of the pull request.
