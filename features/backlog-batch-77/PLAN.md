# Backlog batch 77: the deploy and CI file readers read inline forms, alternatives and quoted braces (#1668, #1644, #1745, #1671)

Status: Ready

## Outcome + scope

The production deploy rule reads a CI file as YAML gives it, judges each `||` alternative, and prints no finding count in its release flow steps; the secret name reader reads past a quoted `}}`. Non-goals: the launcher skip of #1550, the staging rules, and the condition forms that the reader does not judge today.
Journeys: N/A — a setup check changes; no app screen or message flow changes.

## Sources + coverage

Sources: the coordinator's builder brief and shared batch rules of 23 Dec 2026, read in full; the batch file of batch 77, read in full; issue #1668, read in full; issue #1644 with its comment, read in full; issue #1745, read in full; issue #1671, read in full; issue #1550, read in full
Reviewer: not run; this builder has no tool that starts a subagent, and the agent command line in this container is not signed in, so the second read is still owed by the coordinator.
Deliverables: None

- #1668, "Read the whole file through one structure reader, then judge.": In scope — a file that YAML loads gets one verdict from the loaded document
- #1668, "Do not mix a line reader and a structure reader in one verdict.": In scope — a file that YAML loads gets one verdict from the loaded document
- #1668, the inline forms of triggers, rule lists and templates: In scope — a file in flow style gets the findings of its block twin
- #1668, "Needs chain.": In scope — a needs chain limits a job at any depth
- #1668, "Environment expression.": In scope — an environment expression skips each way that picks another name
- #1668, "Inline template.": In scope — a template gives its rules to a job in both styles
- #1668, "scalars that YAML does not give back as plain strings (those keep today's result)": In scope — a number in a field that the rule reads keeps the result of the line reader
- #1644, "The judge must read a top-level `||` as \"one arm is enough to run\".": In scope — a condition with `||` admits each way that one of its arms admits
- #1644, "One test row for each of the six forms above, red first.": In scope — each of the six forms of the report is refused
- #1644, "Parse the original file first. Put the branch name in after the parse, in the condition values only.": In scope — the default branch name goes in after the YAML load
- #1644, "The rule runs only in `check` without `--quick` and in `adopt`. A fix must add no work to a hook.": In scope — the hook work measure shows no added work
- #1644, "Compare findings on real CI files before landing.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1745, "A printed number must be true or absent.": In scope — the release flow steps print no count
- #1671, "Find the end of an expression with a small scanner that skips quoted strings": In scope — a quoted string does not end an expression
- #1671, "Keep the result for every expression that holds no quoted `}}`.": In scope — an expression with no quoted `}}` gives the names it gave before
- #1550, all four rows: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- An alternative is judged as the same condition alone, so the answer of `A || B` is the answer of `A` plus the answer of `B`: Proposal — an arm that the reader cannot read adds no way; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- A test of the event name keeps the other events out, in each condition: Proposal — `github.event_name == 'workflow_dispatch'` no longer reports a push, and a payload test such as `github.event.pull_request.merged` is false on a push; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- `$CI_PIPELINE_SOURCE == "push"` sets no branch limit: Proposal — a job whose only limit is this test now gets a finding, because each branch push meets it; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- A bare `$CI_COMMIT_BRANCH` as one arm of `||` sets no branch limit: Proposal — alone it stays a limit that the reader cannot follow, as before; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- A number in a field that the rule reads: Proposal — the whole file is read line by line, so a condition of that file that is split over lines is not joined; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- The release flow steps after the count goes: Proposal — the branch is always `hotfix/release-flow`, and the update sentence says "if one is open"; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."

## Repository context

Owners: `.hooks/release_deploys.py` (`outline`, `judged`, `chosen`, `github_hits`, `rule_ways`, `release_hits`, `move_steps`); `.hooks/release_staging.py` (`ci_document`, `unwrapped`); `.hooks/ci_secret_upload.py` (`github_secret_names`).
Same cause: the earlier partial fix of #1644 (PR 1679) joined folded conditions in a file with no `||`; it helped, and this change replaces it. Other places that read a CI file for this rule: the staging reader, which already reads the loaded document and keeps a `||` condition as one arm, so it is not changed. Other places that cut an expression at the first `}}`, found by a search of `.hooks` for `{{`: `uploads_on_failure` removes the marks and cuts nothing; `suite_shell.EXPRESSION` cuts at the first `}}` of one shell word and reads no secret, so it is not changed.
Single source: one judge in `.hooks/release_deploys.py` serves both readers of a CI file; `unwrapped` moves there from the staging reader, which imports it. The expression pattern has one owner in `.hooks/ci_secret_upload.py`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's handover prompt of 23 Dec 2026 orders the backlog batches and their delivery: "Decide design questions yourself."
Decision: when YAML loads a file, the rule builds its tree from the loaded document and does not read the lines. The line reader stays for a file that does not load, for a run without PyYAML, and for a file with a number in a field that the rule reads.
Decision: the rule now reports what GitHub and GitLab resolve from anchors, aliases and merge keys, also in a block file.

## Acceptance + steps

- [ ] Regression: a condition with `||` admits each way that one of its arms admits, and it limits the job only when every arm limits it → `tests/test_production_conditions.py::test_a_condition_admits_what_each_arm_admits`; fixed files `.hooks/release_deploys.py` and `.hooks/release_staging.py`
- [ ] Regression: each of the six forms of the report is refused, and the default branch name goes in after the YAML load → `tests/test_production_conditions.py::test_the_six_reported_forms_are_refused`; fixed file `.hooks/release_deploys.py`
- [ ] Regression: a test of the event name keeps the other events out → `tests/test_production_conditions.py::test_an_event_test_keeps_a_way_out`; fixed file `.hooks/release_deploys.py`
- [ ] Regression: a file in flow style gets the findings of its block twin, and a file that YAML loads gets one verdict from the loaded document → `tests/test_production_structure.py::test_a_flow_style_file_gets_the_findings_of_its_block_twin`; fixed file `.hooks/release_deploys.py`
- [ ] Regression: a needs chain limits a job at any depth, unless the job runs after a skip → `tests/test_production_structure.py::test_a_needs_chain_limits_a_job_at_any_depth`; fixed file `.hooks/release_deploys.py`
- [ ] Regression: an environment expression skips each way that picks another name → `tests/test_production_structure.py::test_an_environment_expression_skips_each_way_that_picks_another_name`; fixed file `.hooks/release_deploys.py`
- [ ] Logic: a template gives its rules to a job in both styles → `tests/test_production_structure.py::test_a_template_gives_its_rules_in_both_styles`
- [ ] Logic: a number in a field that the rule reads keeps the result of the line reader → `tests/test_production_structure.py::test_a_number_in_a_field_the_rule_reads_keeps_the_line_reader_result`
- [ ] Regression: the release flow steps print no count; they say that the new branch may owe a cut and name the command that prints the number → `tests/test_release_deploys.py::test_the_move_steps_print_no_count`; fixed file `.hooks/release_deploys.py`
- [ ] Regression: a quoted string does not end an expression, and an expression with no quoted `}}` gives the names it gave before → `tests/test_ci_secret_upload.py::test_a_quoted_string_does_not_end_an_expression`; fixed file `.hooks/ci_secret_upload.py`
- [ ] Stated: GitHub's expression library and actionlint agree with the readers on generated inputs → N/A — the tools are not installed with the project; the counts are in Verification
- [ ] Stated: the hook work measure shows no added work → N/A — a measure of the hook command lines; the result is in Verification

## Baseline + execution

Result: Passed
Evidence: On the branch point, `uv run --no-sync pytest -n 2` of the release, staging, secret upload and local stack test files gave 609 passed and 1 failed. The failed test is `test_a_reftable_clone_still_names_its_default_branch`, because git on this machine has no `--ref-format` option.
Execution: One builder; the tests first, then the counted steps, the secret reader, the judge and the structure reader. The review runs through `challenge`.

## Risks + recovery

- Limit: the rule can report more than before. A project with a `||` condition, an inline trigger or an anchor may get a new finding, and `adopt` cannot hide it.
- Limit: an arm that the reader does not know, such as a call of a function with no branch word, counts as no limit, as the same condition alone does.
- Limit: no comparison ran on CI files of installed projects, because this machine holds none.
- Recovery: revert the commits of this branch.

## ux_reference

N/A — no screen changes; the change is a setup check.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey; the tests above call the rule as `check` does.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
