# Release 3 step 1: doc checks, doc audit and design research

Status: Ready
Parent: features/docs-and-design-release-3/PLAN.md

## Outcome + scope

`check` fails a core doc that links a missing file, a core doc that names a file the branch removed, and a README that keeps starter lines. Two new references (doc audit, design research) and short rule lines in workflow.md, review.md, ux.md and new-design.md. Non-goals: any agent hook change, a doc map, a starter refresh job, a doc audit command.

## Sources + coverage

Sources: N/A — this step covers all of the parent plan's rows; the parent lists the sources.

## Repository context

Owners:
- `.hooks/whole_project.py`: `validate_whole_project` builds `texts` (every tracked text file) once and lists finding kinds; `unnamed_markdown` is the model for a markdown kind. New kinds join that list.
- `.hooks/rule_files.py`: `link_targets` reads a line's link targets; `dead_links` checks rule-file links. Reuse both for core docs; do not write a second link reader.
- `.hooks/comments.py`: the change check holds `added`, `removed` and the base `point`; `whole_refusals` calls `validate_whole_project`. `.hooks/text_walls.py` `old_names` is the model for reading renames with one `git diff -M --name-status -z` call.
- Rule text: `.agents/skills/he/references/workflow.md` (Context line), `.agents/skills/code-review/references/review.md`, `.agents/skills/he-plan/references/ux.md` (Standard patterns route), `.agents/skills/he-plan/references/new-design.md` (Steps 1 and 2). Size limits: `tests/test_skill_links.py` (8,000 bytes per skill, 36,000 per reference).
- Agent cases: `tests/agent_checks.py`.
- New projects: `new_project.py` (`SCAFFOLDS` commands, `kept_files`, `drop_template_comments`); tests in `tests/test_new_project.py`.
Same cause: see the parent plan.
Single source: one tuple of core doc names in the new module; one starter data file; `rule_files.link_targets` for links.

## Decisions + authorization

Blockers: None
Handoff: None
Decisions: the parent plan's Decisions apply in full. Builder notes:
- New module `.hooks/doc_checks.py` owns the core doc names, the three checks, the starter match and their headers; whole-project kinds call it with `texts` and `names`; the branch check is called from `comments.validate_suppressions` only when `full` is true, with the base point.
- `new_project.py` (repository root) deletes a README the starter wrote when `kept_files` held no README, using `doc_checks`' starter match; it sits beside `drop_template_comments`.
- Starter lines: `.hooks/doc_starters.json` with each starter's name and version and its lines of 30 or more characters, minus generic lines. Build it from the real starter packages (create-vite 9.4.0, create-next-app 16.5.0, `flutter create` app and package, the Appwrite Dart function starter, `bun init`), never from memory.
- `doc-audit.md` follows the two trial briefs (stale lines; delete with three evidence parts) in Writing Great Skills form. `design-research.md` follows the Gemini draft with the corrections in the parent plan.
Authority: see the parent plan.

## Acceptance + steps

Doc checks:
- [ ] A core doc that links a missing file fails check → `tests/test_doc_checks.py::test_a_core_doc_that_links_a_missing_file_fails_check`.
- [ ] A link into a git-ignored folder, a submodule or a symlink passes in a core doc that is not a rule file → `tests/test_doc_checks.py::test_a_link_into_an_ignored_folder_a_submodule_or_a_symlink_passes`.
- [ ] A core doc that names a file this branch removed fails check → `tests/test_doc_checks.py::test_a_core_doc_that_names_a_file_this_branch_removed_fails_check`.
- [ ] A README that keeps two starter lines fails check → `tests/test_doc_checks.py::test_a_readme_that_keeps_two_starter_lines_fails_check`.
- [ ] Plans, ADRs, changelogs, handovers and dot-folders other than the Copilot rule file are never read by the doc checks → `tests/test_doc_checks.py::test_plans_adrs_changelogs_handovers_and_dot_folders_other_than_the_copilot_rule_file_are_never_read`.
- [ ] A branch that deletes no file makes no extra git call → `tests/test_doc_checks.py::test_a_branch_that_deletes_no_file_makes_no_extra_git_call`.
- [ ] A quick check runs none of the doc checks → `tests/test_doc_checks.py::test_a_quick_check_runs_none_of_the_doc_checks`.
- [ ] A new project made from a starter keeps no starter README → `tests/test_new_project.py::test_a_new_project_made_from_a_starter_keeps_no_starter_readme`.

Rule text:
- [ ] The UX rules route an unsettled pattern to design research → N/A — rule text; `tests/test_skill_links.py`; agent cases in Verification.
- [ ] The design research reference labels each source and ranks shipped work over concept shots → N/A — rule text; agent cases in Verification.
- [ ] The new design steps follow the design research reference → N/A — rule text; `tests/test_skill_links.py`.
- [ ] The doc audit reference lists stale lines with code evidence and skips plans, ADRs, changelogs, handovers and todo lists → N/A — rule text; agent case in Verification.
- [ ] The doc audit reference deletes a doc only with finished-work, facts-elsewhere and no-broken-mention evidence, and fixes every mention → N/A — rule text; agent case in Verification.
- [ ] The workflow rules route a doc audit request to the doc audit reference → N/A — rule text; `tests/test_skill_links.py`.
- [ ] The workflow rules name the form of living docs → N/A — rule text; `tests/test_skill_links.py`.
- [ ] The review rules flag a stale core doc and a prose wall → N/A — rule text; `tests/test_skill_links.py`.

## Baseline + execution

Result: Passed
Evidence: see the parent plan (`origin/develop` 22c086181 green).
Execution: one builder, failing tests first; replay of the three checks on the 25 local repositories before review.

## Risks + recovery

See the parent plan.

## ux_reference

N/A — no visible change in Hard Eng.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user-facing journey.
Real service: N/A — no outside service.

Delivery target: Merge
Delivery: Pending — required remote proof.
