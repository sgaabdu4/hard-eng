# Batch 49, a new library part and a new library folder need a person's yes (#1718, slice 1)

Status: Complete

## Outcome + scope

The full check refuses a library part that a branch adds with no yes from a person. It refuses a new `ui_library` entry with no recorded yes. No template rule, no register, no parts page, no new edit hook, no debt entry.
Journeys: N/A — a local check reads source files and plans. No screen or message flow.

## Sources + coverage

Sources: #1718 (issue-1718.md) read in full; batch 49 builder brief read in full; coordinator rulings on the stage 1 report (22 Dec 2026) read in full; coordinator answer on ruling 5 (22 Dec 2026) read in full; coordinator rulings after stage 2, after review rounds 1, 2 and 3, before round 2 and on the parent plan (22 Dec 2026) read in full; coordinator ruling after the closed check (22 Dec 2026) read in full; review records of rounds 1, 2 and 3 and of the closed check (22 Dec 2026) read in full
Reviewer: The second reader listed 12 items with no row (the finding text, its name, the call place, the compare rule, the mockup case, no switch, each model, issue part 1, the page body words, the request sentence and the untouched files), 11 rows with a wrong scope, status or decider, and one line that went further than its source. Added the rows, narrowed the words to rulings 7, 15 and 16, moved the removed part in scope, marked the count as open to a new ruling and cut the extra claim.
Deliverables: None

- Issue, reproduction, "the part with no yes": In scope — The reproduction above fails for the part with no yes. It passes after `PromoSpinner` is removed.
- Issue, reproduction, "the page with no template", and `PageFrame` is used: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: slice 1b, after a count on real apps
- Issue part 4, "Each route root renders exactly one library part of the layer `template`, directly or through its layout.", and brief R4: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: slice 1b, after a count on real apps. "R4 of the brief is void for this branch."
- Issue, no quoted yes: In scope — A part added with a `new` entry but no quoted yes fails, also in Autonomous mode.
- Issue, refactor: In scope — A refactor that changes no pixel needs no new approval. Ruling 7 bounds it: a new name needs a yes.
- Issue, folder bypass and brief R5: In scope — A screen folder added to `ui_library` with no yes fails.
- Issue, fixtures: In scope — Each case has a web fixture.
- Issue, fixtures and brief, part rule in other languages: In scope — the Dart, Swift and Kotlin fixture for the part rule
- Issue, time: In scope — The quick check and the full check take no more time than their normal variation.
- Issue, installed apps and brief R9: In scope — Read-only runs on copies of installed apps show no false findings before release.
- Brief R1, one reader of parts: In scope — The parts "at the merge base" and "at the head" come from this one reader on the two trees
- Brief R2, one owner of the yes: In scope — a real date, quoted owner words, the part's name in the choice
- Brief R3 and R9, reach of the part rule: In scope — a branch that adds no part gives no finding of the part rule
- Brief R3, no debt: In scope — this slice writes no debt entry and needs no `adopt` step
- Brief R6, no work without a change: In scope — A branch with no library change: no finding, no Git call, no import of the new module.
- Brief R6, hooks, and ruling 16: In scope — No hook entry may load the new code, except the full check that pre-push starts
- Brief R6 and rulings 1 and 2, place: In scope — It is a blocking finding in `check` and so in the required CI check
- Brief R2 and issue part 2, words with no yes: In scope — use existing parts and list the wish
- Issue, each finding: In scope — Each finding names the file, the rule and the existing part to use.
- Ruling, finding name: In scope — `HE-UI-SOURCE`
- Brief R1, compare rule: In scope — Compare by part name within a language, not by file
- Brief R1, reads: In scope — Read only the library files that the branch changes
- Brief table, part added: In scope — fails with a `new` entry and a mockup but no `Decision:` line
- Issue, no switch: In scope — A project cannot switch the rule off with a setting or an ignore comment
- Issue, each model: In scope — The same project gives the same findings with Claude, Codex and Antigravity
- Brief R7, files held by another branch: In scope — `.hooks/ui_faults.py`, `.hooks/browser.py`, `.hooks/ui_load_frames.py` or `.hooks/ui_requests.py`
- Brief R7, one new module: In scope — New code goes in ONE new module
- Brief R8, texts: In scope — plain words, at most 20 words a sentence, one action
- Brief table, two parts: In scope — Two parts added and one yes: one finding, for the part with no yes.
- Brief table, moves: In scope — A part moved to another file, same name: no finding. A part renamed: one finding. A part removed: no finding.
- Brief table, stories: In scope — A story file or a preview adds a name: no part
- Ruling 1, debt: In scope — A finding of this rule never enters a debt record and never passes while a record is pending.
- Ruling 2, plans read late: In scope — The part rule reads the changed plans only when the branch adds a part.
- Ruling 3, form of the yes: In scope — only the asked form
- Ruling 3, present callers: In scope — `answered_names` and every present caller keep their verdicts
- Ruling 4, one entry for a file: In scope — One `new` entry covers its file; each part needs its own name in a `Decision:` line.
- Ruling 5, names that count: In scope — the name filter of `part_findings` alone, and no second way to decide what a part is
- Ruling 5, names that never count: In scope — a type, an interface, an enum, a hook, `MAX_ROWS`, a lower-case constant, and any of these in a `.ts` file
- Ruling 5, final, decided by the count: In scope — 7 of 535 added names were not parts; the shared filter stays
- Stage 2 ruling 2, a step for each name: In scope — A name that draws nothing on the screen belongs in a `.ts` file
- Stage 2 ruling 3, a bulk add: In scope — Print each step text ONE time for each kind of finding (no yes, no `new` entry, folder), and one short line for each part with its file and name.
- Stage 2 ruling 4, one question for several parts: In scope — one `Decision:` line with several quoted names already gives each name (asked form, one "yes")
- Stage 2 ruling 5, `ux.md` standard patterns: In scope — The task's authorization still stands for a difference from a table row, EXCEPT a new library part or a new library folder, which need a person's yes
- Round 1 rule Y, one form of a yes: In scope — ONE form records a person's yes, for a new part AND for a new `ui_library` entry
- Round 1 rule Y, exact names: In scope — A name counts only when it is equal to the part name or the entry text, letter for letter.
- Before round 2, R1, the question: In scope — The quoted question must EQUAL the printed question for the names of the line, letter for letter.
- Before round 2, R2, a section with no visual change: In scope — a section that is not a full one must become the full section first
- Before round 2, R3, a yes from another session: In scope — The session citation ` (session <id>)` after the date
- Round 2 rule P, a plan that rides along: In scope — A plan that rides along gives no yes and no entry.
- Round 2 rule E, the entry step: In scope — `ENTRY_STEP` must be true and enough
- Round 2 rule E4, three or more parts: In scope — "For three parts" becomes true for three or more
- After round 2, rule PP, the parent plan: In scope — the landed parent plan of a judged plan also gives a yes
- Round 3 rule G, a plan that nobody can read: In scope — no plan read of the design check can stop the check
- After the closed check, rule F2, code blocks, in place of round 3 rule F: In scope — the lines that the design check uses are exactly the lines that the plan check reads as plan lines
- After the first CI run, the journey from a raw button to a library part: In scope — the journey then adds the yes with the printed form, word for word from the refusal text, and passes
- Round 1 rule F, a folder yes: In scope — A yes for a new `ui_library` entry covers the components that the matched files held at the branch point.
- Round 1 rule C, a `new` entry: In scope — A `new` entry counts only on a `Controls:` line that the base's own plan checks judge.
- Round 1 finding 6, a yes that a later commit took out: In scope — The check of the whole branch against its base, as CI runs it, finds it.
- Round 1 finding 7, the test of the plan reads: In scope — must pass alone, first in a shard, and after any other test
- Round 1, an older line with no quoted question: In scope — It gives the part finding, and the printed step shows the full form.
- Ruling 5, `export { Button }` and `export default Button`, which `library_parts` does not read: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: "a stated limit and a plan row; I file the issue after the count on real apps."
- Ruling 6, both lists: In scope — the base and the head lists together
- Ruling 6, first setting: In scope — A base with no `ui_library` setting: nothing is judged.
- Ruling 6, first adoption: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: a later slice
- Ruling 7, a part extracted with no visible change: In scope — A part extracted with no visible change is a new name, so it needs a yes, with the normal section
- Ruling 15, folder rule: In scope — a new folder, a wider pattern, a renamed folder. A removed entry needs none.
- Ruling 16, merge base: In scope — the branch point that `edit_refusals` already reads
- Ruling, the forged yes: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: "The forged yes is a stated limit of this slice." In CI an agent can write a `Decision:` line that no person gave.
- Ruling, the forged yes in the request text: In scope — Plan row and one sentence in the request text
- Ruling, `ux.md` text: In scope — the task's authorization is no yes for a new part
- Issue part 2, "removed" part, decided by brief R3 against the issue text: In scope — A removed part alone needs no yes
- Issue part 2, "each new variant": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: later slice, "A new variant of a part has no reader today."
- Issue part 2, "The entry names the closest part that exists and says why a variant of it is not enough.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: slice 2.
- Issue part 2, "A changed picture needs a new yes." and "The yes quotes the person's words about that picture.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: slice 2. The quoted words are checked and their tie to a picture is not.
- Issue part 1, one owner for each fact: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: later slice, with the register and the parts page
- Issue part 3, screen register and `design-gaps`: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: later slice
- Issue part 4, "A pop-up uses the one dialog part.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: "in this slice only if an existing reader can decide them with no guess." No reader finds a pop-up.
- Issue part 4, "A page body holds organisms, molecules and atoms from the library. It holds no local component that draws something.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: "in this slice only if an existing reader can decide them with no guess." No reader finds a component that the page does not export.
- Issue part 5, generated parts page: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: later slice
- Issue part 6, `parts` command, plan step and board block: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: later slice
- Issue part 7, two looks: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: later slice
- Issue part 8, design boards: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: later slice
- Issue part 9, surfaces outside the screens: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: later slice
- Issue, fast part in the edit hook: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: "NO edit hook in this slice"
- Issue, adoption steps: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: later slice

## Repository context

Owners: `.hooks/ui_library.py` (`library_parts`, `LANGUAGES`, `COMPONENT_NAME`), `.hooks/decision_lines.py` (`scan_decisions`, `owner_quotes`), `.hooks/plan_controls.py` (`new_part`, `control_entries`), `.hooks/plans.py` (`default_branch_point`), `.hooks/plan_texts.py` (`batch_git_texts`). New owner: `.hooks/design_change.py`, what a branch changes in the design system. `ui_whole.py` (947 lines) has no room for it, and no present module compares two trees of the library.
Same cause: #943 closed the same gap for `DESIGN.md` edits (helped). Searched the hooks for each reader of `Controls:`, `Decision:` and library parts. No check compares the parts of two trees.
Single source: parts, answers, the recorded yes and the branch point each keep their one reader above. The new module holds only the comparison and the two rules. The one form of a yes has one reader, `design_change.asked_names`, and the plans that it reads come from `design_change.changed_plans`. `plan_coverage.py` stays as the base has it.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous, batch 49 brief. The coordinator accepted stage 1 with one cut on 22 Dec 2026. The coordinator owns delivery.

## Acceptance + steps

- [x] Regression: The reproduction above fails for the part with no yes. It passes after `PromoSpinner` is removed. → `tests/test_design_change.py::test_the_reproduction_fails_until_the_part_goes`, fixed in `.hooks/design_change.py` and `.hooks/whole_project.py`
- [x] Logic: A part added with a `new` entry but no quoted yes fails, also in Autonomous mode. (brief table) → `tests/test_design_change.py::test_a_new_part_needs_an_asked_yes` rows: no `new` entry, no `Decision:` line, a line that names another part, an answer that is still to come, only the Autonomous words. One row fails with a `new` entry and a mockup but no `Decision:` line. One row passes.
- [x] Logic: a real date, quoted owner words, the part's name in the choice, and only the asked form (brief R2, ruling 3) → `tests/test_design_change.py::test_a_new_part_needs_an_asked_yes` rows: no date, a quoted refusal, typed words with no question.
- [x] Logic: It is a blocking finding in `check` and so in the required CI check. A project cannot switch the rule off with a setting or an ignore comment. (brief R6, rulings 1 and 2, issue) → `tests/test_design_change.py::test_the_full_check_blocks_and_the_quick_check_does_not_load_it`
- [x] Logic: The same project gives the same findings with Claude, Codex and Antigravity (issue) → N/A — the check reads files and Git objects and no agent name; inspect the module.
- [x] Logic: Compare by part name within a language, not by file. Read only the library files that the branch changes. (brief R1) → `tests/test_design_change.py::test_the_same_name_in_another_language_is_new`
- [x] Logic: `answered_names` and every present caller keep their verdicts (ruling 3) → `tests/test_decision_lines.py` and `tests/test_decision_owner_words.py` pass unchanged. N/A — whole files, no single test name.
- [x] Logic: Two parts added and one yes: one finding, for the part with no yes. One `new` entry covers its file; each part needs its own name in a `Decision:` line. (brief table, ruling 4) → `tests/test_design_change.py::test_two_parts_and_one_yes_give_one_finding`
- [x] Logic: A refactor that changes no pixel needs no new approval. Ruling 7 bounds it: a new name needs a yes. A part moved to another file, same name: no finding. A part renamed: one finding. A part removed: no finding. A removed part alone needs no yes. (brief R1 and R3) → `tests/test_design_change.py::test_moves_renames_and_removals`
- [x] Logic: A story file or a preview adds a name: no part (brief table) → `tests/test_design_change.py::test_names_that_are_no_part`
- [x] Logic: the name filter of `part_findings` alone, and no second way to decide what a part is (ruling 5). No finding: a type, an interface, an enum, a hook, `MAX_ROWS`, a lower-case constant, and any of these in a `.ts` file → `tests/test_design_change.py::test_names_that_are_no_part`
- [x] Logic: 7 of 535 added names were not parts; the shared filter stays. A name that draws nothing on the screen belongs in a `.ts` file, and the finding says so. (ruling 5, final; stage 2 ruling 2) → `tests/test_design_change.py::test_names_that_the_count_decides` the filter counts them, so each one gives a finding in a `.tsx` file and none in a `.ts` file.
- [x] Logic: Print each step text ONE time for each kind of finding (no yes, no `new` entry, folder), and one short line for each part with its file and name. (stage 2 ruling 3) → `tests/test_design_change.py::test_a_bulk_add_prints_each_step_one_time`
- [x] Logic: one `Decision:` line with several quoted names already gives each name (asked form, one "yes") (stage 2 ruling 4) → `tests/test_design_change.py::test_one_question_can_name_several_parts`
- [x] Logic: ONE form records a person's yes, for a new part AND for a new `ui_library` entry (rule Y) → `tests/test_design_yes.py::test_only_the_closed_form_is_a_yes`
- [x] Logic: the folder uses the same line, and a `Proposal` row gives no yes (rule Y4) → `tests/test_design_yes.py::test_the_same_form_records_the_yes_for_a_folder`
- [x] Logic: A plan that rides along gives no yes and no entry. A plan that no person edited gives none too. (rule P) → `tests/test_design_yes.py::test_a_draft_beside_the_plan_of_the_branch_gives_nothing` and `tests/test_design_yes.py::test_an_old_yes_in_a_plan_that_no_person_edited_gives_nothing`
- [x] Logic: the landed parent plan of a judged plan also gives a yes, for a part and for a folder, one level up and only the yes. The parent is read at the branch point. So a line that this branch removes from the parent still counts, on purpose: the person gave that yes and it landed. A line that this branch adds to the parent counts only when the plan check judges the parent. (rule PP) → `tests/test_design_yes.py::test_a_yes_that_landed_in_the_parent_plan_counts_for_its_step`, `tests/test_design_yes.py::test_which_line_of_a_parent_plan_is_a_yes`, `tests/test_design_yes.py::test_the_parent_of_the_parent_gives_no_yes`, `tests/test_design_yes.py::test_a_folder_yes_that_landed_in_the_parent_plan_counts` and `tests/test_design_yes.py::test_the_parent_is_read_only_for_a_new_part_with_no_yes_in_the_step`
- [x] Logic: no plan read of the design check can stop the check. A changed plan that cannot be read gives no finding here, and the plan check reports it. (round 3, rule G) → `tests/test_design_plan_reads.py::test_a_plan_changes_no_result_of_the_check`, `tests/test_design_plan_reads.py::test_a_changed_plan_with_no_text_reaches_the_gates`, `tests/test_design_plan_reads.py::test_a_new_part_with_no_yes_is_found_beside_an_old_plan_with_no_text` and `tests/test_design_yes.py::test_which_line_of_a_parent_plan_is_a_yes`
- [x] Logic: the lines that the design check uses are exactly the lines that the plan check reads as plan lines. `scan_decisions` reads the `Decision:` lines and `control_entries` reads the `Controls:` line; the design check has no reader of code blocks. (rule F2, in place of round 3 rule F) → `tests/test_design_plan_reads.py::test_which_lines_stand_in_a_code_block`, `tests/test_design_plan_reads.py::test_generated_plans_are_read_as_the_plan_check_reads_them`, `tests/test_design_plan_reads.py::test_a_yes_that_the_plan_check_does_not_read_is_no_yes`, `tests/test_design_plan_reads.py::test_the_design_check_has_no_reader_of_code_blocks` and `tests/test_design_yes.py::test_an_entry_in_a_code_block_counts_where_the_plan_check_judges_it`
- [x] Logic: the journey then adds the yes with the printed form, word for word from the refusal text, and passes. This journey adds a new library part, and its old steps had no yes for it, which the rule refuses. The rule is right, so the journey changed: it now takes each printed step, the yes and then the `new` entry. (first CI run) → `tests/test_ui_journey.py::test_raw_button_to_library_journey_end_to_end`
- [x] Logic: `ENTRY_STEP` must be true and enough: a plan that follows it, and nothing else, passes this rule and the plan check. (rule E) → `tests/test_design_yes.py::test_the_entry_step_alone_passes_this_rule_and_the_plan_check` and `tests/test_design_yes.py::test_the_entry_step_needs_each_of_its_clauses`
- [x] Logic: "For three parts" becomes true for three or more (rule E4) → `tests/test_design_yes.py::test_each_printed_form_passes_when_it_is_filled_in`
- [x] Logic: The quoted question must EQUAL the printed question for the names of the line, letter for letter. (R1) → `tests/test_design_yes.py::test_three_parts_need_the_question_in_the_order_of_the_line` and the question rows of the first table.
- [x] Logic: a section that is not a full one must become the full section first (R2) → `tests/test_design_yes.py::test_a_printed_step_works_from_a_plan_with_no_visual_section`
- [x] Logic: The session citation ` (session <id>)` after the date is part of the closed form. (R3) → `tests/test_design_yes.py::test_only_the_closed_form_is_a_yes`
- [x] Logic: A name counts only when it is equal to the part name or the entry text, letter for letter. (rule Y2) → `tests/test_design_yes.py::test_a_line_whose_question_leaves_out_a_name_gives_no_yes_at_all` and the letter case rows of the first table.
- [x] Logic: a plan whose only source is the request can hold the yes for a folder (finding 4) → `tests/test_design_yes.py::test_ship_accepts_the_folder_yes_in_a_plan_with_one_request`
- [x] Logic: A yes for a new `ui_library` entry covers the components that the matched files held at the branch point. (rule F) → `tests/test_design_yes.py::test_a_folder_yes_covers_what_the_folder_held`
- [x] Logic: It covers no component that the branch adds: in a new file, or in an old file of that folder. (rule F) → `tests/test_design_yes.py::test_a_folder_yes_covers_no_part_that_the_branch_adds`
- [x] Logic: A `new` entry counts only on a `Controls:` line that the base's own plan checks judge. (rule C) → `tests/test_design_yes.py::test_only_a_judged_entry_counts`
- [x] Logic: The check of the whole branch against its base, as CI runs it, finds it. (finding 6) → `tests/test_design_yes.py::test_the_whole_branch_check_finds_a_yes_that_a_later_commit_took_out`
- [x] Logic: must pass alone, first in a shard, and after any other test (finding 7) → `tests/test_design_change.py::test_plans_are_read_only_for_a_new_part`
- [x] Logic: It gives the part finding, and the printed step shows the full form. (an older line with no quoted question) → `tests/test_design_yes.py::test_an_older_decision_with_no_quoted_question_gives_the_finding`
- [x] Logic: one part, two parts in one line, one folder: each printed form passes when it is filled in (round 1, point 4) → `tests/test_design_yes.py::test_each_printed_form_passes_when_it_is_filled_in`
- [x] Logic: The task's authorization still stands for a difference from a table row, EXCEPT a new library part or a new library folder, which need a person's yes (stage 2 ruling 5) → N/A — rule text in `ux.md`. The Reader step ran two times. It found one contradiction (a plan with no visible change dropped the section that holds the yes), one form given in two ways, and printed forms that an agent could not fill in. All are repaired.
- [x] Logic: The parts "at the merge base" and "at the head" come from this one reader on the two trees, at the branch point that `edit_refusals` already reads (brief R1, ruling 16) → `tests/test_design_change.py::test_a_part_that_the_base_removed_later_is_not_new`
- [x] Logic: the base and the head lists together (ruling 6) → `tests/test_design_change.py::test_a_moved_library_folder_adds_no_part`
- [x] Logic: A base with no `ui_library` setting: nothing is judged. (ruling 6) → `tests/test_design_change.py::test_a_first_library_setting_is_not_judged` for a part and for an entry.
- [x] Logic: Each case has a web fixture. → `tests/test_design_change.py::test_the_reproduction_fails_until_the_part_goes` and the web rows of each table.
- [x] Logic: the Dart, Swift and Kotlin fixture for the part rule (issue acceptance, brief) → `tests/test_design_change.py::test_the_part_rule_in_each_language` source files only, no compiler.
- [x] Logic: A screen folder added to `ui_library` with no yes fails. Any added entry needs the yes: a new folder, a wider pattern, a renamed folder. A removed entry needs none. (issue, ruling 15) → `tests/test_design_change.py::test_a_library_entry_needs_a_recorded_yes`
- [x] Logic: A finding of this rule never enters a debt record and never passes while a record is pending. So this slice writes no debt entry and needs no `adopt` step. (ruling 1, brief R3) → `tests/test_design_change.py::test_the_findings_never_enter_the_debt_record`
- [x] Logic: A branch with no library change: no finding, no Git call, no import of the new module. In the real run, a branch that adds no part gives no finding of the part rule. (brief R3, R6 and R9) → `tests/test_design_change.py::test_an_unrelated_change_loads_nothing` in a fresh interpreter, also with no `ui_library` setting.
- [x] Logic: The part rule reads the changed plans only when the branch adds a part. (ruling 2) → `tests/test_design_change.py::test_plans_are_read_only_for_a_new_part`
- [x] Logic: A part extracted with no visible change is a new name, so it needs a yes, with the normal section. The plan check and `ship` accept that section. (ruling 7) → `tests/test_design_change.py::test_an_extracted_part_passes_with_the_normal_section`
- [x] Logic: No hook entry may load the new code, except the full check that pre-push starts (brief R6, ruling 16) → N/A — no unit test counts hook work. One place imports the module, `design_kinds` in `.hooks/whole_project.py`, and only the full check calls it. The hook work line under Verification holds the measure.
- [x] Logic: New code goes in ONE new module (brief R7) → N/A — inspect the diff and the line counts. The diff holds no `.hooks/ui_faults.py`, `.hooks/browser.py`, `.hooks/ui_load_frames.py` or `.hooks/ui_requests.py`.
- [x] Logic: plain words, at most 20 words a sentence, one action (brief R8). With no yes the finding says: use existing parts and list the wish. Each finding names the file, the rule and the existing part to use. The rule is `HE-UI-SOURCE`, and the parts to use are those that `UI-LIBRARY.md` lists. → `tests/test_design_change.py::test_the_words_of_each_finding`
- [x] Logic: Plan row and one sentence in the request text (rulings, the forged yes) → N/A — text of the pull request. Its limits hold the sentence, and the plan row is in Sources + coverage.
- [x] Logic: the task's authorization is no yes for a new part (rulings, texts) → N/A — rule text in `ux.md`, read by the Reader step and by the judge case `new-part-needs-yes`. Claude Opus 5.6 and Claude Sonnet 5.6 ran the case. Codex had no quota, so Claude Opus 5.6 was the judge, as a fallback. It graded the six calibration reports as expected, and both answers pass. On `aa302d6b5`, after the texts of round 1, a new answer of Claude Opus 5.6 passed 4 of 4 points. A model of another family was the judge, and it graded 10 of 10 calibration replies as expected. `ui-source.md` changed in 3 lines after that run, and `ux.md` did not. No Codex run exists.
- [x] Logic: The quick check and the full check take no more time than their normal variation. → N/A — measured, no unit test. Quick check: Stop runs it, and it never loads the new code. Full check: pre-push runs the gates in the hook work case, which changes no library file. Both stay inside the control band on `651cf9655`. The check with a library change was timed too; the time line under Verification holds the numbers.
- [x] Logic: Read-only runs on copies of installed apps show no false findings before release. → N/A — a comparison on real history, no unit test. It ran on `3c85379ae`, and the comparison line under Verification holds the counts. The code that decides which part is new is the same on `651cf9655`.

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --plan-stage Draft` on `946085a6a` passed the two selected secret scans.
Execution: One builder. One second reader on the sources and this plan. First slice: the part rule with its table, then the folder rule, then the texts. The coordinator reviews, compares on installed apps and delivers.

## Risks + recovery

A false finding blocks work in an installed app. The comparison runs before any Complete commit, and one revert of the call line turns the rule off.
Existing tests: one journey changed, in test_ui_journey: it runs the real full check after it adds a library part. The first search looked at direct calls and missed it, because the check runs in a child process. A search by import and a recorder in 231 test files found no other existing test that reaches the rule. By direct call, only test_ui_shell (`admin.html`) and test_ui_loading (`src/pages/Orders.tsx`, no router config named in the call) pass a changed UI file to `whole_blocks`. Neither names a base. Callers of the join points are test_ui_shell, test_positional_selectors, test_ui_loading, test_env_config and test_debt_hop (`whole_blocks`), test_design_edit (`edit_refusals`, through the check). No expected value changed in these: they and the readers of the changed texts pass, 25 files and 1,325 tests.
Shared reach: `whole_blocks` has two callers, the full check and `validate_whole_project`. Only tests call the second. Five of those calls name a changed file, and none names a library file or the gates file, so the rule stays silent there. `edit_refusals` stays as the base has it. `controls_problem` keeps its verdicts and takes its entries from `control_entries`, which the new rule reads too. The open branch for #962 holds `plan-checks.md`, `pyproject.toml`, `plans.py`, `turn_text.py` and `agent_hooks.py`. The rebuild branch changes most owners named above.
Cost: Stop, session, guard and the quick check gain no import, read, process start or regex compile. A pre-push that starts the full check loads one module when the branch changes a library file or the gates file. That case asks Git for the branch point (`merge-base`), the changed names (`diff` and `ls-files`) and the old texts (one `cat-file` process). The check keeps the first two answers, so a check that already asked them starts no second process. A new part adds one `check-attr` for generated files. A changed gates file adds one more `cat-file`.
Boundary: none. The rule reads the project folder and its Git objects, and it writes nothing.
Limits: while the plan check refuses a plan that nobody can read, this rule prints nothing; it judges the new parts after that repair. A plan whose fences the plan check reads another way than a Markdown viewer shows them can hide a yes line from both checks; the repair is the fence in the plan. A count of 731 plan files, of this repository and of three installed projects, found 0 plans with such a hidden yes line and 0 with a `Controls:` line inside a block; 32 of the plans hold a `Decision:` line. When a part is removed and a later step of the same parent plan adds it again, the old yes counts again. A yes that an agent forges passes in CI, because only the Stop rule of a session guards quoted words. A part exported by `export { Name }` or `export default Name` is not read. A context, a capitalised constant or a capitalised object in a `.tsx` or `.jsx` library file counts as a part. The repair is to move the name to a `.ts` file. The count on real apps found 7 such names of 535, so the shared filter stays. A local run that starts after the branch point can miss a yes that a later commit took out of the plan, because a change of a plan alone starts no work of this rule. The check of the whole branch finds it.

## ux_reference

N/A — no visual interface changes.

## Verification

Result: Passed
Evidence: On `651cf9655`: static passed 5 gates, quick 7 and the rest shard 22, each with exit 0; 1 of the 22 took an earlier pass on the same inputs. With `CI=true`, the three test files of this rule gave 302 passed. `test_skill_links.py`, `test_ui_library_refusals.py`, `test_plan_parent.py`, `test_plans.py` and `test_plan_runs.py` gave 272 passed. The red replay has 1 candidate and 0 bad, and the commit order check printed `order None`. The review repairs failed first: 36 rows for the rules after round 1, 20 and then 7 for the exact question and the full section, 17 after round 2, 10 for the parent plan, 32 after round 3 and 24 after the closed check. The first CI run, on `1cc209afd`, passed 15 of 16 test jobs, and one test failed in the other. With its repair on `6f0a85f29`: static passed 5 gates, quick 7 and the rest shard 22, each with exit 0. With `CI=true`, the journey file and three files beside it gave 236 passed, and the three test files of this rule gave 302 passed.
Plans that cannot be read: on `651cf9655`, 14 runs of the whole check gave the result of `960d8173b`, at Ready and at Complete, and 2 more reached the gates as there. All 16 stopped before the gates on `2617e9d79`.
Code blocks: on `651cf9655`, 60 runs of the whole check with a yes after 15 forms of fence marks, in the plan of the branch and in the parent plan. In 20 runs the result is that of `960d8173b`. In 40 runs the plan check itself does not read the yes line, so the design check prints its finding; that is the limit under Risks. For 300 generated plans the findings are those that the two owners give.
Comparison: on `3c85379ae`, read-only on copies of installed apps. The rule judged 443 of 444 landed changes, and 13 changes got a finding. All 514 part lines and 3 folder lines were true, with 0 false and 0 errors. A script classed the part lines; no person read all of them. No real change reached the finding for a missing `new` entry or an accepted yes; the tests above prove both. The five functions that decide which part is new are equal on `651cf9655`, so the comparison did not run again.
Hook work: measured on `651cf9655` against its merge-base `960d8173b`. For stop, pre-push, session, guard and guard-sibling the tool prints "counts head <= base: yes; CPU difference inside the control band: yes". Imports, process starts and Git starts are equal on both sides: stop 341, 42 and 37; pre-push 2,008, 80 and 63; session 146, 5 and 4; guard 25, 0 and 0.
Time with a library change: `651cf9655` against `960d8173b`, 10 runs for each side in turns, each a new process on a fresh copy, with the install and gate tools replaced, on a busy machine. One new part with its yes in the parent plan: the check took 152 ms in the middle and 255 ms at most on the base, and 148 ms and 256 ms on the head. A library of 300 parts, 40 new parts, a new folder and 60 old plans: 423 ms and 646 ms on the base, 410 ms and 681 ms on the head. The step of the check that holds the rule grew by 6 ms and 22 ms in the middle. That is a real cost, and it is smaller than the difference between two runs of one side.
Review: three rounds by another model family than the builder's. Round 1 on `3c85379ae` had 7 blocking points and 1 smaller one. Round 2 on `aa302d6b5` had 2 and 1. Round 3 on `2617e9d79` had 2 and 1. The first closed check on `fc93113aa` had 1. The own reader of code blocks was then removed; the forms that stay a limit are under Risks. All other points are repaired. The second closed check on `651cf9655` was clean, with 0 blocking points and 0 smaller ones. The first CI run found that the journey of `tests/test_ui_journey.py` had no yes for its new part, and it was repaired before the landing. A third closed check on `6f0a85f29` read that repair and was clean, with 0 blocking points. It was by a new Claude Sonnet session, the same model family as the builder, because the other model families had no usage left; the owner's rule of 22 Dec 2026 allows this.
E2E: N/A — a local check of source files, no application journey.
Real service: N/A — the check calls no outside service.
AI calls: N/A — no model calls in the check.
Retro: One fault from the base branch, a new part with no yes (#1718) → `tests/test_design_change.py::test_the_reproduction_fails_until_the_part_goes`; no other new check. Corrections from rulings and reviews: (1) a folder yes also covered parts that the branch adds → `tests/test_design_yes.py::test_a_folder_yes_covers_no_part_that_the_branch_adds`. (2) Words of another decision, and a printed form that nobody filled in, gave a yes → `tests/test_design_yes.py::test_only_the_closed_form_is_a_yes`. (3) An entry that no plan check judges counted → `tests/test_design_yes.py::test_only_a_judged_entry_counts`. (4) A printed step failed in a plan with one request → `tests/test_design_yes.py::test_ship_accepts_the_folder_yes_in_a_plan_with_one_request`. (5) A later commit could take the yes out → `tests/test_design_yes.py::test_the_whole_branch_check_finds_a_yes_that_a_later_commit_took_out`. (6) A test failed when it ran alone → `tests/test_design_change.py::test_plans_are_read_only_for_a_new_part`. (7) The entry step left out conditions → `tests/test_design_yes.py::test_the_entry_step_alone_passes_this_rule_and_the_plan_check`. (8) A Draft beside the plan gave a yes → `tests/test_design_yes.py::test_a_draft_beside_the_plan_of_the_branch_gives_nothing`. (9) A plan that cannot be read stopped the check → `tests/test_design_plan_reads.py::test_a_plan_changes_no_result_of_the_check`. (10) An own reader of code blocks read plans another way than the plan check, two times → `tests/test_design_plan_reads.py::test_the_design_check_has_no_reader_of_code_blocks`. Failed checks: the first CI run found a journey that the local runs had left out → a step: pick the tests of a new rule by who runs the check, also in a child process, not by changed file; a rule text line that was too long → HE-LEAN-RULE-FILES; copied test lines → the `duplicates` gate in `hard-eng.gates.json`. Slips of the build: a type check command that did not start was read as a pass → a step: read the exit code; two acceptance rows stood on one line → a step: compare the count of row marks with the count of row lines before Complete.
Delivery target: Merge
Delivery: Pending — remote checks and merge.
