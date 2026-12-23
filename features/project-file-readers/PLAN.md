# Three readers of project files miss a form (#1358, #1744, #1057)

Status: Draft

## Outcome + scope

The GitLab guard reads the variables of `parallel:matrix`, the debt rule reads a version move in a Python requirements file and in a Deno manifest, and an update keeps the text of each part of `hard-eng.gates.json` that it does not change. Non-goals: a change of the plan rule for these files, a reader for `deno.lock`, a merge driver, and a new option.
Journeys: N/A — Hard Eng has no app screens; only check results and one written file change.

## Sources + coverage

Sources: issue #1358 with its comment, read in full; issue #1744, read in full; issue #1057, read in full
Reviewer: Pending
Deliverables: None

- Issue #1358, form 2, a variable set through `parallel:matrix`: In scope — a refused name in any entry of `parallel:matrix` of the check job is a finding
- Issue #1358, forms 1 and 3, `export A=1 FORBIDDEN=x` and an assignment split with a backslash: In scope — forms 1 and 3 stay refused
- Issue #1358, "must not newly refuse a line that only reads the variable", which its comment replaces for script text: In scope — a matrix that sets no refused name gives no finding
- Issue #1358, "Compare the guard with GitLab's own parsing": In scope — the matrix rows are compared with the variables that `gitlab-ci-local` gives to each job
- Issue #1744, requirements text files: In scope — a version move in a requirements or constraints text file, with its plan, owes no debt fix
- Issue #1744, Deno manifests and their lock file: In scope — a version move in `deno.json` or `deno.jsonc`, with its lock and its plan, owes no debt fix
- Issue #1744, "only the version or pin value may change", one row for each kind: In scope — any other change of such a file still owes the debt fix
- Issue #1744, "If a kind cannot be read with a closed rule, say so": In scope — both kinds are read with a closed rule, so no printed limit is added
- Issue #1057, suggestion 1, keep the layout of lists that the update does not change: In scope — an update keeps the text of each value that it does not change, at any depth
- Issue #1057, suggestion 2, a merge driver: In scope — an update keeps the text of each value that it does not change, at any depth
- Issue #1057, proof: In scope — a branch that adds a list item rebases cleanly over an update of a file in a hand layout

## Repository context

Owners: `.hooks/gitlab_ci.py` (`_job_variable_hits`, 972 lines), `.hooks/dependency_versions.py` (`changed_only_versions`, `versions_only`, `update_versions_only`, 220 lines), `setup.py` (`plan_install`, 996 lines), `.hooks/ci_setup.py` (`without_workflow_gates`, 994 lines), `.hooks/local_stack_setup.py` (`write_command`). Two new modules, because the owners of the tables and of the JSON writer, `.hooks/project_files.py` and `.hooks/gate_config.py`, have 998 and 994 lines: `.hooks/dependency_text.py` for the two manifest readers and `.hooks/gates_layout.py` for the gates file text.
Same cause: #1552 closed forms 1 and 3 of #1358 in script text and left the matrix. #1320 gave the debt exemption to the manifests of the version table alone. An earlier plan of the update command put #1057 off after it reproduced the conflict for a hand layout. Searched `.hooks/` and `setup.py` for `json_file(` with the gates file: the three writers above are all of them. Searched `.hooks/gitlab_ci.py` for `_job_variable_hits(`: the pipeline, the job and its rules are read, the matrix is not.
Single source: the refused names stay in `_forbidden`; the version pattern stays in `dependency_versions.VERSION`; the written layout stays in `gate_config.json_layout` and `project_files.json_text`.

## Decisions + authorization

Blockers: the second reader has not run; the coordinator starts one, because the builder of this branch starts no other agent
Handoff: Clarification
Authority: Autonomous — the maintainer ordered the open issues of this repository to be fixed and left design choices to the builder. Scope: one branch for these three issues.

- Decision, #1358: each entry of the matrix goes through the test of the job variables, so `BASE_SHA` with one allowed value stays allowed and every other value of it is a finding. A list as the value of `BASE_SHA` is a finding. A `!reference` in `parallel` that does not resolve is a finding, as in each other key of the job; GitLab refuses such a file too.
- Decision, #1744: the new readers answer the debt rule alone. The plan rule keeps its result for these files: a change of one of them always needs a plan. So no existing expected value changes and no change passes with less proof than before.
- Decision, #1744, requirements text: lines are joined and comments are dropped as pip does it. A line that starts with a package name and holds a version specifier may change that specifier. Its hashes may change only when the specifier of the same line changed, and the hash algorithms stay the same. Everything else must be equal: names, extras, markers, options, URLs, paths, the order and the count of lines. A package that gains or loses its specifier is not a version move.
- Decision, #1744, Deno: in `imports`, the version of an `npm:` or `jsr:` specifier may change. The name, the path after the version and each other key must be equal. Comments in the file are dropped, as in the TOML and YAML manifests.
- Decision, #1057: a value keeps its old text when it did not change. A value in the written layout stays in the written layout, also when it changes. A changed object or list in a hand layout is edited in place: its unchanged members keep their text. A file in the written layout gets the same bytes as before, and a file on one line gets the written layout. No merge driver, because Git needs a setting for it in every clone.

## Acceptance + steps

- [ ] Regression: the guard did not read the variables of a matrix → `tests/test_gitlab_ci_run_facts.py::test_a_refused_name_in_a_job_matrix_is_a_finding`. The fix changes `.hooks/gitlab_ci.py`.
- [ ] Logic: a refused name in any entry of `parallel:matrix` of the check job is a finding, also when the matrix comes from `extends`, an anchor or a `!reference` → `tests/test_gitlab_ci_run_facts.py::test_a_refused_name_in_a_job_matrix_is_a_finding`
- [ ] Logic: a matrix that sets no refused name gives no finding, and a job that does not run the check is not read → `tests/test_gitlab_ci_run_facts.py::test_a_job_matrix_with_no_refused_name_gives_no_finding`
- [ ] Logic: forms 1 and 3 stay refused → `tests/test_gitlab_ci_run_facts.py::test_every_assignment_on_a_job_script_line_is_read`, `tests/test_gitlab_ci_run_facts.py::test_a_refused_name_set_anywhere_in_check_job_text_is_a_finding`
- [ ] Logic: the matrix rows are compared with the variables that `gitlab-ci-local` gives to each job → N/A — the tool is not a dependency of the tests; Verification gives the count
- [ ] Regression: the debt rule read no requirements text file and no Deno manifest → `tests/test_dependency_text.py::test_a_version_move_with_its_plan_owes_no_debt_fix`. The fix changes `.hooks/dependency_versions.py` and `.hooks/dependency_text.py`.
- [ ] Logic: a version move in a requirements or constraints text file, with its plan, owes no debt fix → `tests/test_dependency_text.py::test_a_version_move_with_its_plan_owes_no_debt_fix`, `tests/test_dependency_text.py::test_the_debt_schedule_skips_a_planned_version_move`
- [ ] Logic: a version move in `deno.json` or `deno.jsonc`, with its lock and its plan, owes no debt fix → `tests/test_dependency_text.py::test_a_version_move_with_its_plan_owes_no_debt_fix`, `tests/test_dependency_text.py::test_the_debt_schedule_skips_a_planned_version_move`
- [ ] Logic: any other change of such a file still owes the debt fix → `tests/test_dependency_text.py::test_any_other_change_still_owes_the_debt_fix`
- [ ] Logic: a change of such a file still needs a plan, for the plan check, the size and `ship` → `tests/test_dependency_text.py::test_a_version_move_still_needs_a_plan`
- [ ] Logic: both kinds are read with a closed rule, so no printed limit is added → `tests/test_dependency_text.py::test_any_other_change_still_owes_the_debt_fix`
- [ ] Regression: an update wrote the whole gates file again → `tests/test_gates_layout.py::test_a_branch_that_adds_a_list_item_rebases_over_an_update`. The fix changes `setup.py`, `.hooks/ci_setup.py`, `.hooks/local_stack_setup.py` and `.hooks/gates_layout.py`.
- [ ] Logic: a branch that adds a list item rebases cleanly over an update of a file in a hand layout → `tests/test_gates_layout.py::test_a_branch_that_adds_a_list_item_rebases_over_an_update`
- [ ] Logic: an update keeps the text of each value that it does not change, at any depth → `tests/test_gates_layout.py::test_only_the_changed_part_of_a_hand_layout_changes`, `tests/test_gates_layout.py::test_the_update_without_workflow_gates_keeps_the_hand_layout`, `tests/test_gates_layout.py::test_the_local_stack_command_keeps_the_hand_layout`
- [ ] Logic: the written text always holds exactly the new values → `tests/test_gates_layout.py::test_each_edit_of_each_layout_holds_the_new_values`
- [ ] Logic: a file in the written layout gets the bytes that it got before, and a file on one line gets the written layout → `tests/test_gates_layout.py::test_a_file_in_the_written_layout_stays_in_it`

## Baseline + execution

Result: Passed
Evidence: the whole `check --static` on the starting code: no failed gate. Its one refusal is the stage of a plan of another branch in the starting tree. `tests/test_gitlab_ci_run_facts.py` and `tests/test_planned_update.py` pass on it, 338 tests.
Execution: one builder, then a reviewer with no context through `challenge`. Order: this plan, then for each issue in the order #1358, #1744, #1057 the failing test and the fix.

## Risks + recovery

- Existing tests: no expected value changes. `tests/test_change_size.py` and `tests/test_planned_update.py` hold that these files always need a plan and that `deno.json` prints no exemption step; both stay.
- Cost: the matrix test runs only for a check job with a `parallel` mapping. `dependency_text.py` loads only when a file of the two kinds moved in a change of dependency files alone. `gates_layout.py` loads only in setup, update and `local-stack write`. No hook entry loads a new module in another case.
- Boundary: no path outside the project folder is read or written.
- Limit, #1744: `scopes`, import map files, `https:` imports and `deno.lock` alone are not read; such a change owes the debt fix, as before. The check does not print the exemption step for these files, because an existing test holds that text for `deno.json`.
- Limit, #1744, the comparison with pip 24.0: 50 of 55 lines give the same reading. In the other five the reader does not mask the version, so the change owes the debt fix: a specifier in brackets, a version from an environment variable, and two forms that hold more than a version. The `jsr:` form was not compared with Deno.
- Limit, #1057: a new member of an object or list that stands on one line goes on that line. A list that the branch and the update both change can still conflict.
- Recovery: revert the fix commit of the issue; no stored state changes.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Red then green for each issue. #1358: 31 pipelines were run with `gitlab-ci-local` 4.76.1; 27 give the names of the guard, and in 4 the tool refuses the file or starts no job. #1744: 55 requirement texts against pip 24.0, 50 agree; 17 `npm:` imports against Deno, 13 give the same name and version, and Deno refuses 4. #1057: every single edit of five layouts gives the new values. The checks and the review are pending.
E2E: N/A — no user journey; the results are proved by runs of the guard, the debt rule and setup in the test files above.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
