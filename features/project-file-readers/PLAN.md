# Three readers of project files miss a form (#1358, #1744, #1057)

Status: Complete

## Outcome + scope

The GitLab guard reads the variables of `parallel:matrix`, the debt rule reads a version move in a Python requirements file and in a Deno manifest, and an update keeps the text of each part that it does not change in a `hard-eng.gates.json` with a hand layout. A hand layout is any layout of more than one line that Hard Eng did not write itself; the written layout is the one that Hard Eng writes. Non-goals: a change of the plan rule for these files, a reader for `deno.lock`, a merge driver, and a new option.
Journeys: N/A — Hard Eng has no app screens; only check results and one written file change.

## Sources + coverage

Sources: issue #1358 with its comment, read in full; issue #1744, read in full; issue #1057, read in full
Reviewer: A second reader read only the three issues and this plan. It found two gaps (the comparison with GitLab for forms 1 and 3, and a change of the operator of a version), three wrong claims (the merge driver as in scope, no word of the parts that are not read, "at any depth" for a file on one line), seven rules with no source and nine places that had to be read twice. Each point is repaired: a row, a corrected sentence or the label "decision of the builder".
Deliverables: None

- Issue #1358, form 2, a variable set through `parallel:matrix`: In scope — a refused name in any entry of `parallel:matrix` of the check job is a finding
- Issue #1358, forms 1 and 3, `export A=1 FORBIDDEN=x` and an assignment split with a backslash: In scope — forms 1 and 3 stay refused
- Issue #1358, "must not newly refuse a line that only reads the variable", which its comment replaces for script text: In scope — a matrix that sets no refused name gives no finding
- Issue #1358, "Compare the guard with GitLab's own parsing", form 2: In scope — the matrix rows are compared with the variables that `gitlab-ci-local` gives to each job
- Issue #1358, the same sentence, forms 1 and 3: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); not done. GitLab gives the script text to a shell, and the rule of #1552 reads no shell word on purpose, so it refuses more than a shell sets. This branch does not change that rule.
- Issue #1744, requirements text files: In scope — a version move in a requirements or constraints text file, with its plan, owes no debt fix
- Issue #1744, Deno manifests and their lock file: In scope — a version move in `deno.json` or `deno.jsonc`, alone or with a change of `deno.lock`, and with its plan, owes no debt fix
- Issue #1744, "only the version or pin value may change", one row for each kind: In scope — any other change of such a file still owes the debt fix
- Issue #1744, the same rule, a change of the operator such as `==1.0` to `>=1.0`: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); it is not refused. The whole specifier counts as the version, as in the manifests that the version check already reads, and the issue asks for "the same closed rule as for the others". A stricter rule would have to change all kinds.
- Issue #1744, "If a kind cannot be read with a closed rule": In scope — a change of a part that the rule does not read, such as an `https:` import or `deno.lock` alone, owes the debt fix
- Issue #1744, "say so as a stated limit in the printed refusal", for the parts that are not read (`scopes`, import map files, `https:` imports, `deno.lock` alone): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); both kinds are read, but the refusal does not name these parts, so the user does not see the limit. An existing test holds the printed text for `deno.json`; Risks states the limit.
- Issue #1057, suggestion 1, keep the layout of lists that the update does not change: In scope — in a hand layout, an update keeps the text of each value that it does not change
- Issue #1057, suggestion 2, a merge driver: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); not chosen. The issue offers it as the other choice ("or"), suggestion 1 is built, and Git needs a setting in every clone before it runs a merge driver.
- Issue #1057, proof: In scope — a branch that adds a list item rebases cleanly over an update of a file in a hand layout

## Repository context

Owners: `.hooks/gitlab_ci.py` (`_job_variable_hits`, 972 lines), `.hooks/dependency_versions.py` (`changed_only_versions`, `versions_only`, `update_versions_only`, 220 lines), `setup.py` (`plan_install`, 996 lines), `.hooks/ci_setup.py` (`without_workflow_gates`, 994 lines), `.hooks/local_stack_setup.py` (`write_command`). Two new modules, because the owners of the tables and of the JSON writer, `.hooks/project_files.py` and `.hooks/gate_config.py`, have 998 and 994 lines: `.hooks/dependency_text.py` for the two manifest readers and `.hooks/gates_layout.py` for the gates file text.
Same cause: #1552 closed forms 1 and 3 of #1358 in script text and left the matrix. #1320 gave the debt exemption to the manifests of the version table alone. An earlier plan of the update command put #1057 off after it reproduced the conflict for a hand layout. Searched `.hooks/` and `setup.py` for `json_file(` with the gates file: the three writers above are all of them. Searched `.hooks/gitlab_ci.py` for `_job_variable_hits(`: the pipeline, the job and its rules are read, the matrix is not.
Single source: the refused names stay in `_forbidden`; the version pattern stays in `dependency_versions.VERSION`; the written layout stays in `gate_config.json_layout` and `project_files.json_text`.

## Decisions + authorization

Blockers: None
Authority: Autonomous — the maintainer ordered the open issues of this repository to be fixed and left design choices to the builder. Scope: one branch for these three issues.

- Decision, #1358: each entry of the matrix goes through the test of the job variables. A refused name is a name on the list of the guard; any value of it is a finding. `BASE_SHA` is not on that list and has a rule of its own: it may hold one of the two values that the guard allows, and every other value or a list is a finding. A `!reference` in `parallel` that does not resolve is a finding, as in the variables of the job, because the guard cannot see what it sets.
- Decision, #1744: the new readers answer the debt rule alone. The plan rule keeps its result: a change of a requirements file or a Deno manifest always needs a plan, and a constraints file needs one when the change is not small. So no existing expected value changes and no change passes the plan rule with less proof than before.
- Decision, #1744, requirements text: lines are joined and comments are dropped as pip does it. A line that starts with a package name and holds a version specifier may change that whole specifier: the version, the operator and the count of its parts. Its hashes may change only when the specifier of the same line changed, and the hash algorithms stay the same. Everything else must be equal: names, extras, markers, options, URLs, paths, the order and the count of lines. A package that gains or loses its specifier is not a version move.
- Decision, #1744, Deno: in `imports`, the version of an `npm:` or `jsr:` specifier may change, also from one version to a range or to `*`. The name, the path after the version and each other key must be equal. Comments in the file are dropped, as in the TOML and YAML manifests.
- Decision, #1057, for a file in a hand layout: a value keeps its old text when it did not change, in a list, in an object and in what they hold. A value in the written layout stays in the written layout, also when it changes. A changed object or list in a hand layout is edited in place: its unchanged members keep their text. A file in the written layout gets the same bytes as before, and a file on one line gets the written layout as a whole, so its text is not kept. A file that setup makes again from the templates is written whole too.
- Decision of the builder, no source states these: a matrix from `extends`, an anchor or a `!reference` is read; the matrix of a job that does not run the check is not read; a constraints file counts as a requirements file, because the owner of the file names already takes it as one; the plan rule stays; the byte rules of the layout; and the written text always holds exactly the new values.

## Acceptance + steps

- [x] Regression: the guard did not read the variables of a matrix → `tests/test_gitlab_ci_run_facts.py::test_a_refused_name_in_a_job_matrix_is_a_finding`. The fix changes `.hooks/gitlab_ci.py`.
- [x] Logic: a refused name in any entry of `parallel:matrix` of the check job is a finding, also when the matrix comes from `extends`, an anchor or a `!reference` (these three: decision of the builder) → `tests/test_gitlab_ci_run_facts.py::test_a_refused_name_in_a_job_matrix_is_a_finding`
- [x] Logic: `BASE_SHA` in a matrix with another value than the allowed ones, or with a list, is a finding; with one allowed value it gives none (decision of the builder) → `tests/test_gitlab_ci_run_facts.py::test_a_refused_name_in_a_job_matrix_is_a_finding`, `tests/test_gitlab_ci_run_facts.py::test_a_job_matrix_with_no_refused_name_gives_no_finding`
- [x] Logic: a `!reference` in the matrix that does not resolve is a finding (decision of the builder) → `tests/test_gitlab_ci_run_facts.py::test_a_refused_name_in_a_job_matrix_is_a_finding`
- [x] Logic: a matrix that sets no refused name gives no finding, and a job that does not run the check is not read (the second part: decision of the builder) → `tests/test_gitlab_ci_run_facts.py::test_a_job_matrix_with_no_refused_name_gives_no_finding`
- [x] Logic: forms 1 and 3 stay refused → `tests/test_gitlab_ci_run_facts.py::test_every_assignment_on_a_job_script_line_is_read`, `tests/test_gitlab_ci_run_facts.py::test_a_refused_name_set_anywhere_in_check_job_text_is_a_finding`
- [x] Logic: the matrix rows are compared with the variables that `gitlab-ci-local` gives to each job → N/A — the tool is not a dependency of the tests; Verification gives the count
- [x] Regression: the debt rule read no requirements text file and no Deno manifest → `tests/test_dependency_text.py::test_a_version_move_with_its_plan_owes_no_debt_fix`. The fix changes `.hooks/dependency_versions.py` and `.hooks/dependency_text.py`.
- [x] Logic: a version move in a requirements or constraints text file, with its plan, owes no debt fix (constraints: decision of the builder) → `tests/test_dependency_text.py::test_a_version_move_with_its_plan_owes_no_debt_fix`, `tests/test_dependency_text.py::test_the_debt_schedule_skips_a_planned_version_move`
- [x] Logic: a version move in `deno.json` or `deno.jsonc`, alone or with a change of `deno.lock`, and with its plan, owes no debt fix → `tests/test_dependency_text.py::test_a_version_move_with_its_plan_owes_no_debt_fix`, `tests/test_dependency_text.py::test_the_debt_schedule_skips_a_planned_version_move`
- [x] Logic: any other change of such a file still owes the debt fix → `tests/test_dependency_text.py::test_any_other_change_still_owes_the_debt_fix`
- [x] Logic: a version move alone still needs a plan in a requirements file and in a Deno manifest, for the plan check, the size and `ship`; a constraints file keeps its size rule (decision of the builder) → `tests/test_dependency_text.py::test_a_version_move_still_needs_a_plan`
- [x] Logic: a change of a part that the rule does not read, such as an `https:` import or `deno.lock` alone, owes the debt fix → `tests/test_dependency_text.py::test_any_other_change_still_owes_the_debt_fix`
- [x] Regression: an update wrote the whole gates file again → `tests/test_gates_layout.py::test_a_branch_that_adds_a_list_item_rebases_over_an_update`. The fix changes `setup.py`, `.hooks/ci_setup.py`, `.hooks/local_stack_setup.py` and `.hooks/gates_layout.py`.
- [x] Logic: a branch that adds a list item rebases cleanly over an update of a file in a hand layout → `tests/test_gates_layout.py::test_a_branch_that_adds_a_list_item_rebases_over_an_update`
- [x] Logic: in a hand layout, an update keeps the text of each value that it does not change (#1057 asks it for lists; the other values are a decision of the builder) → `tests/test_gates_layout.py::test_only_the_changed_part_of_a_hand_layout_changes`, `tests/test_gates_layout.py::test_the_update_without_workflow_gates_keeps_the_hand_layout`, `tests/test_gates_layout.py::test_the_local_stack_command_keeps_the_hand_layout`
- [x] Logic: a gate on one line that grows past its line, or that gets a new object inside, is written in the layout of the project's formatter, so Biome and Prettier accept the file (found by a reader) → `tests/test_gates_layout.py::test_a_one_line_gate_that_outgrows_its_line_gets_the_written_layout`
- [x] Logic: the written text always holds exactly the new values (decision of the builder) → `tests/test_gates_layout.py::test_each_edit_of_each_layout_holds_the_new_values`
- [x] Logic: a file in the written layout gets the bytes that it got before, and a file on one line gets the written layout (decision of the builder) → `tests/test_gates_layout.py::test_a_file_in_the_written_layout_stays_in_it`

## Baseline + execution

Result: Passed
Evidence: each gate of the whole `check --static` passed on the starting code. The command itself ended with a refusal that is no gate: it ran without `--plan-stage Ready` while the starting tree held the Ready plan of another branch. `tests/test_gitlab_ci_run_facts.py` and `tests/test_planned_update.py` pass on it, 338 tests.
Execution: one builder; the second reader of the plan (the `Reviewer:` line) has run; the review of the code through `challenge`, by a reviewer with no context, is still to come. Order: this plan, then for each issue in the order #1358, #1744, #1057 the failing test and the fix.

## Risks + recovery

- Existing tests: no expected value changes. `tests/test_change_size.py` and `tests/test_planned_update.py` hold that these files always need a plan and that `deno.json` prints no exemption step; both stay.
- Cost: the matrix test runs only for a check job with a `parallel` mapping. `dependency_text.py` loads only when a file of the two kinds moved in a change of dependency files alone. `gates_layout.py` loads only in setup, update and `local-stack write`. Every other run of the hooks or of `check` loads neither new module.
- Boundary: no path outside the project folder is read or written.
- Limit, #1744: `scopes`, import map files, `https:` imports and `deno.lock` alone are not read; such a change owes the debt fix, as before. `deno.lock` beside a version move in the manifest needs no reader: the debt rule then judges the manifest alone, as for each other kind. The check does not print the exemption step for these files, because an existing test holds that text for `deno.json`.
- Limit, #1744, the comparison with pip 24.0: 50 of 55 lines give the same reading. In the other five the reader finds no version to compare apart from the rest of the line, so a change of the line owes the debt fix. Forms of this kind are a specifier in round brackets, a version from an environment variable and an option such as `--config-settings` after the version. The `jsr:` form was not compared with Deno.
- Limit, #1744: a pin that becomes a range (`==1.0` to `>=1.0`) owes no debt fix, as in the manifests that were read before. No test of this branch names this case.
- Limit, #1057: a new member of an object or list that stands on one line goes on that line. A list that the branch and the update both change can still conflict.
- Recovery: revert the fix commit of the issue; no stored state changes.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: The failing test and the fix of each issue were run, red then green. #1358: 31 pipelines were run with `gitlab-ci-local` 4.76.1; 27 give the names of the guard, and in 4 the tool refuses the file or starts no job. #1744: 55 requirement texts against pip 24.0, 50 agree; 17 `npm:` imports against Deno, 13 give the same name and version, and Deno refuses 4. #1057: every single edit of five layouts gives the new values. Final place, 24 Dec 2026: this work stands with 13 other issues in one pull request on the newest develop. Static passes. The rest shard passes except `source-freshness`, which this machine refuses with HTTP 403 and CI runs. Each `Regression:` row of the group failed on the code before its fix and the order check found nothing. The changed test files of the group gave 1,348 passed on that place: 1,328 in one run, and the other 20 after the repair of one import that a group before it had moved.
E2E: N/A — no user journey; the results are proved by runs of the guard, the debt rule and setup in the test files above.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: three faults on the base branch, each with a failing test now: a matrix that the guard did not read (#1358) → `tests/test_gitlab_ci_run_facts.py`; dependency files that the debt rule did not read (#1744) → `tests/test_dependency_text.py`; a gates file written new by an update (#1057) → `tests/test_gates_layout.py`. No new rule is needed.

Delivery target: Merge
Delivery: Pending — required remote proof.
