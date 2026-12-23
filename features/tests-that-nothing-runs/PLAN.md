# Refuse a test file that no workflow and no gate runs

Status: Complete

## Outcome + scope

The full check refuses each test file that no CI file and no gate runs, and names the nearest suite that can take it. A second small change stands in the same pull request: the types gate of this repository reads the dot folders that it names. Non-goals: the quick Stop check, a new command, a switch, an exception list, Git hooks or other CI systems as a runner, and test files of Swift, Rust or Go.
Journeys: N/A — Hard Eng has no app screens; the change is a rule of the full check.

## Sources + coverage

Sources: issue #1799 — read in full; the request of this session — read in full; the later message of the user in this session, `Do this task here: “Make the types gate read the .hooks folder”` — read in full
Reviewer: One second reader read only the two sources and this plan. It found no row for the kinds of file, for the read-only rule and for the message text; rows that promised less than their source for the debt, for "not known" and for `testIgnore` and projects; and a "Later" row for the three real projects that no source decides. Each is repaired. It also named the work order of the request (failing tests first, rebase, title of the pull request); that is not a behavior and stands in Execution and Verification.
Deliverables: None

- Judge by test file, from CI commands and gates to the files that they select: In scope — A file that a folder, a pattern, a script that calls a script, a CI matrix, a shell script or a GitLab job reaches passes
- A second Playwright config: In scope — A spec of a second Playwright config that nothing starts is refused with its suite
- A spec outside `testMatch`: In scope — A spec that the config leaves out is refused
- A script that no workflow names: In scope — A test file whose script no workflow names is refused
- A shell-expanded folder: In scope — A shell-expanded folder selects only its own files
- Not known: In scope — A command with a variable or a shell expression is not known for the files that it may reach, refuses none of them and is named in one line
- Old list as debt: In scope — An old list is recorded as debt that may only shrink, and a new file beside it is refused at once
- A person or a live service: In scope — A test file that a manual or scheduled workflow runs passes
- A plan line is no proof: In scope — A plan that cites a test file that nothing runs is refused
- Time limit: In scope — A project with 2,000 test files takes less than two seconds
- Three real projects, each hit judged: In scope — The rule runs on real projects, and every hit is judged
- Four kinds of test file: In scope — A test file is known by its name and by a test inside it, for JavaScript, TypeScript, Python and Dart
- `testDir`, `testMatch`, `testIgnore` and projects: In scope — Each runner selects the files that the real tool selects
- The message names the suite, or says to delete the file: In scope — A spec of a second Playwright config that nothing starts is refused with its suite
- Reads text only and starts nothing: In scope — The rule reads text only and starts nothing
- The types gate reads `.hooks`: In scope — The types gate finds a type fault in each folder that it names, those with a leading dot included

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
- Decision: a tool that the reader does not know counts as a possible test run only when its name, a task word, a test folder or the name of its script speaks of tests. Without that limit, one build command would hide each unrun file.
- Decision: a gate with the role `tests` that selects nothing in the text is not known, because its role says that it runs tests.
- Decision: the types gate keeps its command. One documented Pyrefly setting in `pyproject.toml` ends the default excludes, which dropped each dot folder. The change stands in this pull request in its own commits, because the user asked for it here.
- Decision: a filter by test name (`--grep`, `-k`, `-t`) makes its files not known, because the text cannot show which tests it picks.

## Acceptance + steps

- [x] Logic: A spec of a second Playwright config that nothing starts is refused with its suite → `tests/test_unrun_tests.py::test_a_second_config_that_nothing_starts_is_refused`
- [x] Logic: A spec that the config leaves out is refused → `tests/test_unrun_tests.py::test_a_spec_that_the_config_leaves_out_is_refused`
- [x] Logic: A test file whose script no workflow names is refused → `tests/test_unrun_tests.py::test_a_script_that_no_workflow_names_runs_nothing`
- [x] Logic: A shell-expanded folder selects only its own files → `tests/test_unrun_tests.py::test_a_shell_expanded_folder_selects_only_its_files`
- [x] Logic: A file that a folder, a pattern, a script that calls a script, a CI matrix, a shell script or a GitLab job reaches passes → `tests/test_unrun_tests.py::test_a_reached_file_passes`
- [x] Logic: A test file that a manual or scheduled workflow runs passes → `tests/test_unrun_tests.py::test_a_manual_or_scheduled_workflow_is_a_runner`
- [x] Logic: A command with a variable or a shell expression is not known for the files that it may reach, refuses none of them and is named in one line → `tests/test_unrun_tests.py::test_an_unclear_command_is_named_and_refuses_nothing`
- [x] Logic: Each runner selects the files that the real tool selects → `tests/test_unrun_tests.py::test_each_runner_selects_its_own_files`
- [x] Logic: An old list is recorded as debt that may only shrink, and a new file beside it is refused at once → `tests/test_unrun_tests.py::test_an_old_list_is_debt_and_a_new_file_is_refused`
- [x] Logic: A plan that cites a test file that nothing runs is refused → `tests/test_unrun_tests.py::test_a_plan_that_cites_an_unrun_test_is_refused`
- [x] Logic: A project with 2,000 test files takes less than two seconds → `tests/performance/test_unrun_tests_speed.py::test_two_thousand_test_files_take_under_two_seconds`
- [x] Logic: A real form of a CI file, a package tool or a task file gives no false alarm → `tests/test_unrun_ways.py::test_a_real_way_to_a_test_gives_no_false_alarm`
- [x] Logic: An ordinary build or setup command does not hide a file that nothing runs → `tests/test_unrun_ways.py::test_an_ordinary_command_hides_no_unrun_file`
- [x] Logic: A test file is known by its name and by a test inside it, for JavaScript, TypeScript, Python and Dart → `tests/test_unrun_ways.py::test_names_of_other_runners_are_test_files_too`
- [x] Stated: The rule runs on real projects, and every hit is judged → N/A — a run by hand on 40 public packages; the numbers stand in Verification
- [x] Stated: The rule reads text only and starts nothing → N/A — the new modules import no process and no network module; the diff shows it
- [x] Logic: The types gate finds a type fault in each folder that it names, those with a leading dot included → `tests/test_types_gate.py::test_the_types_gate_finds_a_fault_in_each_folder_that_it_names`
- [x] Logic: The rule HE-TEST-RUNS has one definition and one proof → `tests/test_rule_proofs.py::test_each_checked_rule_check_fails_its_fixture`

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

Result: Passed
Evidence: on `f5808428a`, which holds only the plan and the tests, the cases of the issue failed. The later cases of `tests/test_unrun_ways.py` failed on the code of their time: 60 of 68 after round one of the review, 17 after round two. `tests/test_unrun_tests.py` and `tests/test_unrun_ways.py`: 148 passed. The 33 test files that use the changed parts, with the plan and requirement tests: 1,959 passed. All lint, type, dead-code, duplicate and Semgrep checks of the changed files: no finding. The full suite is left to CI.
Types gate: the new test failed first for `.hooks` and three folders of `.agents`. The gate then found 4 faults in the scripts of two skills; each is fixed. It finds nothing now, in 3.5 seconds. A planted file showed that the dead-code, duplicate, annotation and dependency gates did read `.hooks`.
Real tools: the files that the reader selects were compared with the files that the real tool lists or runs. Playwright 32 of 32, Vitest 24 of 25, Jest 20 of 20, Bun 13 of 13, Node 5 of 5, Deno 9 of 9, pytest 17 of 17, unittest 6 of 6. In the one difference the reader takes more files, which gives no false alarm. Shell forms against real `bash`: 83 of 85 agree, no false alarm.
Real projects: 40 public packages with CI files and tests, about 1,590 test files: 247 reached, 1,342 not known, 2 refused; both hits are true. Most are not known because the tests start through `tox`, `nox`, `hatch` or a workflow of another repository.
This repository: 639 test files, all reached, no finding and no doubt, in 0.2 seconds.
Time: 2,000 test files, measured by hand on a quiet machine; the test measures the rule alone, because a busy CI machine doubles each time: the rule takes 0.08 to 0.12 seconds and the whole pass 0.35 to 0.43 seconds, on top of the shared file scan of #1801.
Hook work: `hook_work.py --base origin/main` runs on the final code; its result stands in the text of the pull request.
Review: a fresh reviewer, who did not see the work, tried to break it in two rounds. Round one gave twelve classes of fault, round two eight: false alarms, hidden files, crashes and slow forms. Each is repaired with a test or stands in the limits below. `challenge` could not run here, because `source-freshness` reads other GitHub repositories and this session may not.
Reader: one reader checked the changed rule text; each unclear point is reworded.
Limits: `!(...)` globs, and Swift, Rust and Go test files.
Known gap: a project that installs Hard Eng runs `pyrefly check` with no folder, so Pyrefly drops its dot folders there too. That is a change for each project and is not part of this work.
Not checked: the private projects of the maintainer; the real Flutter and Dart tools; the Claude and the Codex judge case for the rule text, because Codex is not installed here.
E2E: Passed — `hard-eng.py check` in a made-up Python project refused `e2e/pay.spec.ts` with exit 1 and no other failure. With a scheduled GitLab job that runs it, the same command ended with exit 0.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — none.
Retro: 38 made-up projects of the E2E tests held test files that nothing ran → HE-TEST-RUNS found them; each now has a gate that runs them. The rewrite after round one brought two new false alarms → `tests/test_unrun_ways.py` holds both forms. The first CI run found 10 patterns and caches that the security gate refuses, because my own scan command left out the rules of this repository → step: run `check --gate ./security` before the push. It also found four more made-up projects with test files that nothing ran; each is repaired or counted as debt. Escaped bug: the types gate read no dot folder → `tests/test_types_gate.py`.

Delivery target: PR
Delivery: Pending — the checks of the pull request.
