# Plan checks stop false refusals and show every fault in one run

Status: Draft

## Outcome + scope

Eight plan check faults are fixed. (1) A not-applicable mark inside a sentence needs no reason, a `;` inside brackets or quotes does not split a source, and the mockup and Before messages name the root path and the one picture (#1015). (2) A test name made from a template string matches a plan name when exactly one pattern fits (#1020). (3) A row that names its test in backticks after a sentence repoints like the arrow and colon rows (#987). (4) A Complete plan counts as edited when a commit after the last update touches it, not by git dates (#973). (5) `ship` without `--plan` takes the one plan that the PR adds over a plan that it edits (#1059). (6) A Draft plan checked for Ready shows every Ready error, and the missing second reader is one of them (#1094). (7) A plan refusal waits until the gates have run, so a code fault in the same change shows too (#1028). (8) The baseline repair route names the Draft handoff of a repair plan (#1062). Non-goals: the Stop hook rules of #962: a session with a start record and no changes already gets the no-change notice, and the rest needs a network read in the Stop hook or a record of which session made each edit; other plan errors keep their form.
Journeys: N/A — no product user journey; these are Hard Eng's own plan checks, `check` and `ship` commands.

## Sources + coverage

Sources: the coordinator's task brief of 12 Dec 2026 (nine issues, rules, steps), read in full; hard-eng issue #1015 with comments, read in full; issue #1020 with comments, read in full; issue #987 with comments, read in full; issue #973 with comments, read in full; issue #962 with comments, read in full; issue #1062 with comments, read in full; issue #1059 with comments, read in full; issue #1094 with comments, read in full; issue #1028 with comments, read in full
Reviewer: Pending
Deliverables: None

- #1015 a not-applicable mark inside a sentence needs an inline reason: In scope — A not-applicable mark inside a sentence needs no reason, and one that answers a field still does
- #1015 a `;` in brackets splits a Sources row: In scope — A `;` inside brackets or quotes does not split a source
- #1015 the mockup message does not say the path is from the repository root: In scope — The mockup refusal says the path is from the repository root
- #1015 the Before message does not say one picture: In scope — The Before refusal says it takes one picture
- #1020 a template-string test name never matches a plan row: In scope — A template-string test name matches a plan name when exactly one pattern fits
- #987 a backticked test name after a sentence does not repoint: In scope — A row that names its test in backticks after a sentence repoints as unchanged
- #973 the age check reads git dates: In scope — A Complete plan counts as edited when a commit after the last update touches it
- #962 the Stop hook refuses a Ready plan that waits on an outside fix, and refuses a session with no changes; not done here, since part 1 needs a network read of each blocker in the Stop hook and a record per head, and part 2 needs a record of which session made each edit in a shared checkout: Later — coordinator — Authority: "Keep external or unsupported acceptance gaps explicit." (AGENTS.override.md)
- #1062 the baseline repair route names no Draft handoff: In scope — The baseline repair route names the Draft handoff of a repair plan
- #1059 `ship` without `--plan` can take an older edited plan: In scope — `ship` without `--plan` takes the one plan that the PR adds
- #1094 a Draft plan cannot show its Ready errors before the second reader runs: In scope — A Draft plan checked for Ready shows every Ready error
- #1028 a plan refusal stops `check` before any gate runs: In scope — A plan refusal waits until the gates have run

## Repository context

Owners: `.hooks/plans.py` (`_parse_sections` reason rule for a not-applicable mark, `touched_since_update`, `judged_stage` refusal text), `.hooks/plan_coverage.py` (`ENTRY_END`, `form_errors`), `.hooks/plan_controls.py` (`mockup_problem`), `.hooks/plan_runs.py` (UX Before message, `active_plan_errors`), `.hooks/plan_tests.py` (`missing_tests`, `normalize_acceptance_line`), `.hooks/ship_scope.py` (`plan_in`), `.hooks/change_size.py` (`judged_stage`), `.hooks/gate_runner.py` (`check`), `.hooks/agent_hooks.py` (`failure_summary`), `.agents/skills/he/references/plan-checks.md` (Baseline repair).
Same cause: each fault is its own; searched `.hooks` for other readers of a bare not-applicable mark (only `_parse_sections`), other `;` source splits (only `ENTRY_END`), other git date compares for plan age (only `touched_since_update`; `plan_order` reads author dates by its own written rule), other first-match plan pickers (only `plan_in`), and other early plan stops before gates (only `judged_stage` in `check`; rule findings already wait, #1074).
Single source: the answer form of a not-applicable mark stays in `plans.py`; the source split stays in `plan_coverage.py`; the test-name match stays in `plan_tests.missing_tests`; the age rule stays in `plans.touched_since_update`, which the journeys and soft-rule callers share; the stage refusal stays in `change_size.judged_stage`. Searched `.hooks` and `tests` for copies; none found.

## Decisions + authorization

Blockers: the second reader has not run
Handoff: Clarification
Authority: Autonomous — the coordinator's brief of 12 Dec 2026: "Design choices inside these issues are yours."

## Acceptance + steps

- [ ] A not-applicable mark inside a sentence needs no reason, and one that answers a field still does → `tests/test_plan_acceptance.py::test_a_retro_or_same_cause_line_needs_a_reason_and_real_tests` (a Retro line that holds the mark after "no test or" passes) and `tests/test_plan_acceptance.py::test_the_missing_reason_refusal_names_its_line` (a mark after `;` is still refused and named).
- [ ] A `;` inside brackets or quotes does not split a source → `tests/test_plan_coverage.py::test_a_semicolon_inside_brackets_or_quotes_does_not_split_a_source`: one source entry, read in full; a `;` outside them still splits.
- [ ] The mockup refusal says the path is from the repository root → `tests/test_plan_controls.py::test_a_mockup_outside_the_repository_is_refused_even_with_a_look_record`.
- [ ] The Before refusal says it takes one picture → `tests/test_plan_runs.py::test_a_before_line_with_two_pictures_is_told_to_keep_one`.
- [ ] A template-string test name matches a plan name when exactly one pattern fits → `tests/test_plan_test_names.py::test_a_template_string_test_name_matches_when_one_pattern_fits`: `saves a` is found; a name that no pattern fits, and a name that two patterns fit, are missing.
- [ ] A row that names its test in backticks after a sentence repoints as unchanged → `tests/test_repointed_old_plans.py::test_a_sentence_row_repoints_its_trailing_test_name` (a reference in the middle of a sentence, or with prose after it, stays strict) and `tests/test_old_plan_test_ref_repair.py::test_a_sentence_row_repointed_to_a_missing_test_is_refused`.
- [ ] A Complete plan counts as edited when a commit after the last update touches it → `tests/test_plan_age.py::test_a_plan_counts_as_edited_only_when_a_commit_after_the_update_touches_it`: an edit with an older author date, an edit after a rebased update and an edit in a shallow clone count; a plan that no later commit touches and an edit merged in beside the update stay old.
- [ ] The baseline repair route names the Draft handoff of a repair plan → `tests/test_planning_handoffs.py::test_a_baseline_repair_plan_passes_the_draft_check`: a Draft plan with `Handoff: Clarification` and Blockers that name the failed gates passes the Draft check with a code change, and the Stop notice waits.
- [ ] `ship` without `--plan` takes the one plan that the PR adds → `tests/test_repointed_old_plans.py::test_a_pr_that_adds_one_plan_and_edits_another_names_the_added_plan`: one edited plan is still taken; two added plans keep the file-list order.
- [ ] A Draft plan checked for Ready shows every Ready error → `tests/test_plan_coverage.py::test_a_draft_plan_checked_for_ready_names_every_ready_error`: the missing reader and the acceptance line both show; a plan with no other fault shows the reader line and no acceptance line.
- [ ] A plan refusal waits until the gates have run → `tests/test_rules_then_gates.py::test_a_plan_refusal_waits_until_the_gates_have_run`: the gate fault and the plan refusal both show, and the check still fails; `tests/test_affected_selection.py::test_force_push_base_outside_history_compares_with_parent` still stops at once on a bad base.
- [ ] The Stop summary keeps the plan refusal after a failed gate → `tests/test_rules_then_gates.py::test_the_stop_summary_keeps_the_plan_refusal_after_a_failed_gate`.
- [ ] Hook work stays equal → N/A — a measurement, not a test: `hook_work.py --base origin/develop` on an installed project.

## Baseline + execution

Result: Pending
Evidence: Pending
Execution: One implementation agent, this worktree; red test commit, then the fix commit, per issue; each code-defect review runs through `challenge`.

## Risks + recovery

A Complete plan that counted as old by its dates may now count as edited when a later commit touches it, so the newer plan rules apply to it; that is the intended rule. A plan refusal now comes after the gates, so a refused check takes as long as the gates. Undo: revert the commits.

## ux_reference

N/A — no visible UI; plan checks and command output.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — command checks, proved by tests that run them on real Git repositories.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: Pending
Delivery target: PR
Delivery: Pending — required remote proof.
