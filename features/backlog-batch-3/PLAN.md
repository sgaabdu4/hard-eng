# Backlog batch 3: printed steps and refusals that send an agent the wrong way

Status: Ready

## Outcome + scope

Five printed texts or refusals of Hard Eng now name a way out that works (issues 1416, 1395, 1398, 1464, 1471). Non-goals: a release step that collects reference lines (1398 suggestions 2 and 3), a pre-push gate that compares iOS lock files (1471 suggestion 2), reading the prepared update's rule list (1395 suggestion 1).
Journeys: N/A — Hard Eng has no app screens; each change is a printed line of a command.

## Sources + coverage

Sources: N/A — the coordinator's brief of 2026-12-20 is the only source; it quotes the five issues and their acceptance words.

## Repository context

Owners: `.hooks/plan_coverage.py` (`EDIT_REFUSAL`) and `.agents/skills/he/references/ui-source.md` for 1416; `.hooks/requirement_registry.py` (`validate_requirements`) for 1395; `.hooks/pr_text.py` (`pull_problem`, `ready_problem`, `local_body_problems`) and a new `.hooks/closing_words.py` for 1398, because `pr_text.py` holds 992 lines and the rule would take it past 1,000; `.hooks/ship_actions.py` (`run`) for 1464; `.hooks/freshness.py` (`repair_text`) for 1471.
Same cause: each fault is a printed text that names no way out that works. The plan acceptance refusal in `.hooks/plans.py` ("acceptance names unknown, retired or untested requirements") has the same gap for 1395; another builder owns that file in this batch, so it stays open and the report names it.
Single source: the closing words list lives only in `closing_words.py`; the merge notice text only in `ship_actions.py`; the iOS refresh command reuses the `flutter build ios --config-only` form that `regression_red.py` already runs.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator's brief names the five issues, their order and their acceptance; no push and no pull request here.

## Acceptance + steps

- [x] Regression: 1416, "the refusal text names the three ways out in that order; the refusal itself is unchanged for a token edit and for a prose edit" → `tests/test_design_edit.py::test_the_design_md_refusal_names_dropping_the_edit_first` fails before the fix in `.hooks/plan_coverage.py` and `.agents/skills/he/references/ui-source.md`; the reference line says the same in the fewest words.
- [x] Regression: 1395, "Or its refusal says: describe the rule in words until the update lands" → `tests/test_requirements.py::test_an_unknown_hard_eng_id_names_describing_the_rule_in_words` fails before the fix in `.hooks/requirement_registry.py`; an unknown project rule ID gets no such hint.
- [x] Regression: 1398, "pr-text refuses a closing word ... before an issue number when the PR base is not the default branch. The refusal names Refs #N." → `tests/test_closing_words.py::test_a_closing_word_into_a_base_that_is_not_the_default_branch_is_refused` fails before the fix in `.hooks/pr_text.py` and `.hooks/closing_words.py`.
- [x] 1398 near misses pass with no finding: the closing word in a code span, a closing word with no issue number, a reference line, a closing line into the default branch → `tests/test_closing_words.py::test_a_closing_line_that_github_ignores_or_that_reaches_the_default_branch_passes`
- [x] Regression: 1464, "After ship --stage merge, print one fact: run later steps from the main checkout" → `tests/test_merge_landing.py::test_a_passed_merge_stage_says_once_to_run_later_steps_from_the_main_checkout` fails before the fix in `.hooks/ship_actions.py`; no line after the ready stage or after a failed merge.
- [x] Regression: 1471, "The printed Flutter update step also refreshes iOS resolution" → `tests/test_freshness_steps.py::test_the_flutter_update_step_refreshes_the_ios_lock_files_only_with_an_ios_folder` fails before the fix in `.hooks/freshness.py`; a project with no iOS folder keeps today's text.
- [x] 1471: the local bump command still reads the Flutter steps → `tests/test_dependency_bump.py::test_the_bump_reads_the_flutter_step_with_the_ios_refresh`

## Baseline + execution

Result: Passed
Evidence: On `8458e1c52`, the focused test files of the five owners pass: 309 passed, exit 0.
Execution: One builder, issues in the brief's order: a red test commit, then a fix commit for each; static and quick checks once at the end. Review runs through `challenge` by the coordinator.

## Risks + recovery

The closing words rule can refuse a pull request body that passed before. Recovery: write the reference form, or revert the fix commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Each red test failed on the code before its fix and passes after it. Focused runs: 240, 391 and 623 passed, plus 28 after the test moves. `check --base origin/develop --static` and `--quick`: every gate passed; each exits 1 only because the plan is Ready, not Complete. Commit order check: no problem. Not checked: a real iOS resolve on a Mac; the rest shard; hook timing (`hook_work.py`).
E2E: N/A — each change is a printed line of a command, proved by the tests above.
Real service: N/A — no service is called; a real iOS resolve needs a Mac and is not checked.
AI calls: N/A — no AI call.
Retro: Escaped bugs: each of the five faults passed the tests gate on its PR, because no test read the printed text or the refusal for that case; the gate is the tests gate, and each Regression row above names the case that fails before its fix. Two new test files would have passed 1,000 lines; HE-FILE-LENGTH caught it, and the tests moved to sibling files → None — the existing check worked.

Delivery target: Merge
Delivery: Pending — required remote proof.
