# DESIGN.md is enforced: an edit needs a recorded yes, and page fonts and faint text follow it

Status: Complete

## Outcome + scope

Three HE-UI-SOURCE checks make DESIGN.md binding. A change that edits the project DESIGN.md needs a plan row with the person's recorded yes. A font family in page code must be one that DESIGN.md names. A Tailwind text colour with a see-through amount must still read on a DESIGN.md background. A value in no token also names both ways out, as issue #943 asks. Limits: faint text reads Tailwind only; `next/font/local` and `@fontsource` imports are not read; an icon font passes; a DESIGN.md that names no family judges no font. Non-goals: a baseline or allowlist.
Journeys: N/A — no screen or user flow; a check refuses source and DESIGN.md changes.

## Sources + coverage

Sources: the owner's words "why is design.md not enforced and if design.md needs changing then they should change it right but confirm" (message to the lead of this branch, 2026-12-11), read in full; hard-eng issue #943 (no comments), read in full; the lead's task brief for this branch (what a real project showed, and items 1 to 5), read in full
Reviewer: a second reader (Opus, high effort) read the three sources and this plan only and found 10 gaps. Fixed here: the proof of the rule entry and of the skill line is the judge case, with the file named (`ux.md`); the faint text test checks both ways out; the DESIGN.md writer search covers the whole repository; the missing-token messages of issue #943 have a row; the skill and Dart limits are stated; each check is one plan commit, one failing-test commit and one fix commit; the test fixtures use made-up names and colours; #943 asks for the yes in Decisions and the brief asks for the Proposal row form, and this plan follows the brief.
Deliverables: None

- A DESIGN.md edit with no recorded yes is refused: In scope — A DESIGN.md edit with no recorded yes is refused
- The refusal names both ways out: In scope — refusal names both ways out
- No Hard Eng setup or update change writes a project DESIGN.md: In scope — No Hard Eng setup or update change writes a project DESIGN.md
- A font family in page code that DESIGN.md does not name is refused: In scope — A font family in page code that DESIGN.md does not name is refused
- Generic families always pass: In scope — A DESIGN.md family, a generic family and a variable pass
- Faint text that never reads on a DESIGN.md background is refused: In scope — Faint text that reads on no DESIGN.md background is refused
- Faint text in Dart: In scope — Dart faint text is not read
- Design options use only DESIGN.md fonts and colours: In scope — The design reference says that options use only DESIGN.md fonts and colours
- A value in no token names both ways out (#943): In scope — A value in no token names both ways out
- The rule entry states the three checks: In scope — HE-UI-SOURCE states the three checks
- Old findings are recorded as debt, with no baseline or allowlist: In scope — whole-project check lists old font and faint text lines under HE-UI-SOURCE

## Repository context

Owners: `plan_coverage.py` owns the Proposal row form; `ui_tokens.py` owns the DESIGN.md family and colour parsing; `ui_rules.py` (quick, added lines) and `ui_whole.py` (whole project) own HE-UI-SOURCE; `comments.validate_suppressions` owns the refusal list of a change. The DESIGN.md edit refusal lives in `plan_coverage.py` (`edit_refusals`, reached through `plans.design_edit_refusals`), and the font and faint text rules live in `ui_audit_rules.py`, which already reads DESIGN.md. No new hook file, because the gate cache reads every `.hooks/*.py` file and a new one adds a file open to each hook run.
Same cause: the token rules compare token files with DESIGN.md and never page code with it, and nothing stops a change to DESIGN.md itself. A search of `.hooks`, `setup.py` and `new_project.py` for code that writes a project DESIGN.md found none.
Single source: DESIGN.md is the one owner of fonts and colours. The quick check and the whole-project check call the same `ui_audit_rules` functions. The family comparison reuses `ui_tokens.first_family`, `plain_name` and `colours_in`; the Proposal form reuses `plan_coverage.decided`.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the lead's task for this branch, from the owner's request of 2026-12-11; ship stays with the lead (no push, no PR).
Form of the yes: issue #943 asks for the approval in a plan's Decisions; the lead's brief asks for a row in the existing Proposal form of Sources + coverage. This plan follows the brief, so one form records every yes.

## Acceptance + steps

- [x] A DESIGN.md edit with no recorded yes is refused, text-only edits and deletions included, and the refusal names both ways out (use an existing DESIGN.md value, or ask the person and record their yes in a Proposal row) → `tests/test_design_edit.py::test_a_design_md_edit_with_no_recorded_yes_is_refused`
- [x] A Proposal row with a yes that names DESIGN.md, in a plan changed in the same branch, lets the edit pass → `tests/test_design_edit.py::test_a_proposal_row_with_a_yes_that_names_design_md_lets_the_edit_pass`
- [x] A row with no yes, a row that does not name DESIGN.md, an In scope row, and a plan that the branch did not change do not let the edit pass → `tests/test_design_edit.py::test_a_row_that_is_not_a_recorded_yes_does_not_let_the_edit_pass`
- [x] A row whose first status is In scope does not count as a yes when it quotes a Proposal example → `tests/test_design_edit.py::test_a_quoted_proposal_in_an_in_scope_row_is_not_a_yes`
- [x] A push judges the range since the last push, so a follow-up DESIGN.md edit is covered by the plan that holds the yes anywhere in the branch → `tests/test_design_edit.py::test_a_follow_up_design_md_edit_is_covered_by_the_yes_of_the_branch`
- [x] A project with no `ui_paths`, whose token rules do not read DESIGN.md, and a change with no DESIGN.md edit are not refused → `tests/test_design_edit.py::test_a_project_whose_token_rules_do_not_read_design_md_is_not_refused`
- [x] The refusal is never recorded as debt, so a debt file cannot hide it → `tests/test_design_edit.py::test_the_design_md_refusal_is_not_hidden_by_a_debt_record`
- [x] No Hard Eng setup or update change writes a project DESIGN.md → N/A — a search, not a test: `command grep -rIl "DESIGN.md"` over the repository (tests, features, coverage and scratch left out) finds readers in `.hooks`, the starter template, skill text, and `release_canary.add_documents`, which writes a throwaway canary project that has no `ui_paths`; `setup.py`, `new_project.py` and the update path never write one
- [x] A font family in page code that DESIGN.md does not name is refused in each form (CSS `font-family`, `next/font` import, Tailwind `font-[...]`, JS `fontFamily:`, Dart `fontFamily:` and `GoogleFonts.<name>`), with the way out → `tests/test_ui_design_fonts.py::test_a_font_family_that_design_md_does_not_name_is_refused`
- [x] A DESIGN.md family, a generic family and a variable pass; so do an icon font, a token file, a test and a DESIGN.md that names no family → `tests/test_ui_design_fonts.py::test_a_design_md_family_a_generic_family_and_a_variable_pass`
- [x] The DESIGN.md values are read as YAML reads them: a comment after a family and a quoted colour key are not part of the name → `tests/test_ui_design_fonts.py::test_the_design_md_values_are_read_as_yaml_reads_them`
- [x] Two family names that hold no ASCII letter or digit are compared as written, so one does not authorize the other; a style attribute and a quoted script key are read with the family bounded → the font tests above (`style-attribute`, `quoted-key`, `numeric-name`) and `tests/test_ui_design_fonts.py::test_two_names_that_have_no_latin_letters_are_not_the_same_family`
- [x] A family name is compared by every letter and digit it holds, so two names that share their ASCII part are two families, and a CSS family named by digits is judged → `tests/test_ui_design_fonts.py::test_a_name_that_shares_its_ascii_part_with_a_design_md_family_is_refused` and `tests/test_ui_design_fonts.py::test_a_css_family_of_digits_is_judged`
- [x] The quick check judges only added lines, and the whole-project check lists old font and faint text lines under HE-UI-SOURCE, so the debt record holds them → `tests/test_ui_design_fonts.py::test_the_whole_project_check_lists_old_font_lines_and_the_quick_check_does_not`
- [x] Faint text that reads on no DESIGN.md background is refused: under 4.5:1 with `text-xs`, `text-sm` or `text-base` in the same class list, under 3:1 otherwise, and the refusal names both ways out: a solid DESIGN.md text colour, or a DESIGN.md change with the person's yes → `tests/test_ui_faint_text.py::test_faint_text_that_reads_on_no_design_md_background_is_refused`
- [x] Faint text passes when its best DESIGN.md background reaches the limit, when the token is no DESIGN.md colour, when `text-sm/6` is a line height, and when the class sits in an HTML comment → `tests/test_ui_faint_text.py::test_faint_text_that_reads_on_a_design_md_background_passes`
- [x] The whole-project check lists old faint text lines under HE-UI-SOURCE → `tests/test_ui_faint_text.py::test_the_whole_project_check_lists_old_faint_text_lines`
- [x] A fully opaque utility such as `text-ink/100` is a solid colour and is not judged → `tests/test_ui_faint_text.py::test_a_fully_opaque_utility_is_not_faint_text`
- [x] The faint text rule uses the file text that the token rules already hold, so the quick check opens no page file twice → `tests/test_ui_faint_text.py::test_the_faint_text_rule_uses_the_text_that_the_token_rules_hold`
- [x] A file with no font or faint text mark is not analysed, so the whole-project check adds no per-file work for it → `tests/test_ui_faint_text.py::test_a_file_with_no_font_or_faint_text_mark_is_not_analysed`
- [x] Only the spellings that the font rule reads send a line to the design check → `tests/test_ui_faint_text.py::test_a_line_that_names_no_font_is_not_a_design_mark`
- [x] A value in no token names both ways out (#943): the colour, size, palette and undefined theme colour findings say to use an existing token, or to ask the person and record their yes in a plan row, instead of telling the agent to add the value to DESIGN.md → `tests/test_design_edit.py::test_a_typed_colour_names_both_ways_out_in_the_quick_check`, `tests/test_design_edit.py::test_a_value_in_no_token_names_both_ways_out` and `tests/test_design_edit.py::test_an_undefined_theme_colour_names_both_ways_out`; the journey `tests/test_ui_journey.py::test_raw_button_to_library_journey_end_to_end` now records the yes first
- [x] Dart faint text is not read: `ui_tokens.py` maps the names of token definitions, never the names that screen code uses to reach them, and the whole-project check already refuses a text style in a Dart screen outside `ui_library`, so only library parts set Dart text colours → N/A — the rule reads Tailwind only
- [x] The design reference says that options use only DESIGN.md fonts and colours, unless the option is a DESIGN.md change that the person approves: one line in the Design system rule of `.agents/skills/he-plan/references/ux.md` → N/A — an agent judge run, not a test: agent question case `design-options-design-md` with `--judge` on Claude and on Codex; `tests/test_skill_links.py` keeps the file under its size limit
- [x] HE-UI-SOURCE states the three checks: the entry in `.agents/skills/he/references/requirements.md` → N/A — an agent judge run, not a test: agent question case `design-md-rules` with `--judge` on Claude and on Codex, which asks what the rule refuses for a font, faint text and a DESIGN.md edit; `tests/test_skill_links.py` keeps the file under its size limit
- [x] The hook files run no more work than the base → N/A — a measurement, not a test: `uv run python hook_work.py --base origin/develop --case <installed project>`; the result goes in Verification

## Baseline + execution

Result: Passed
Evidence: 2026-12-11, origin/develop 39dba84f0: the Hard Eng and Canary workflows passed on that commit.
Execution: The lead's implementation sub-agent, this session, one builder. Order: this plan commit first; then for each check one commit for the failing test and one for its fix; then the skill line and the rule entry. Test fixtures use made-up colours, fonts and names.

## Risks + recovery

A project with old faint text or foreign fonts gets the old lines as findings in the whole-project check; the existing debt record holds them, so no change of its own is needed. A DESIGN.md edit now needs a recorded yes in a plan row; an update PR never edits DESIGN.md. Undo: revert the commits.

## ux_reference

N/A — no visible UI; source and DESIGN.md checks change.

## Verification

Result: Passed
Evidence: Red then green, each in its own commit: check 1 (DESIGN.md edit) 10 failed and 3 passed, then 13 passed; check 2 (fonts) 7 failed and 16 passed, then 23 passed; check 3 (faint text) 7 failed and 8 passed, then 15 passed; round 1 of the review 15 failed, then 67 passed; round 2 4 failed, then 77 passed; the early-exit test failed, then passed. Real-tool comparisons: the Python contrast formula against the `ui_measure` JS formula through node, 300 of 300 random inputs equal to two decimals; the Tailwind opacity forms against real Tailwind 4.1.11 output, 11 of 11 forms equal. Not compared with the real packages: the `next/font/google` export names and the `google_fonts` method names. Gates on the rebased head: 98 test files that load a changed hook module, name an edited skill file or are new, 5,261 passed and 1 failed; the failure `tests/test_shards.py::test_a_worker_count_in_the_pytest_settings_leaves_the_shard_files_exact` fails the same way on a clean `origin/develop`, because `-n` is unknown in the local environment (the xdist plugin is missing), so it is not caused by this change. After the last change, 378 focused UI, plan and design tests passed. Semgrep `performance.yaml` on the 7 changed hook files, each alone: 0 findings. `biome ci .agents/skills`: exit 0. Line counts: `comments.py` 999, `plans.py` 996, `ui_rules.py` 995, all at most 1000. Judge: the case `design-md-rules` and the case `design-options-design-md` passed on Claude and on Codex (the skill text has not changed since). Writing Great Skills Reader: Opus, findings fixed in the rework of the rule entry. Hook work against `origin/develop` on `cite-or-die`, `hook_work.py` at head `edfa3fc6d`: imports, file opens, process starts and regex compiles equal on stop, pre-push, session and guard; CPU inside the control band on all; calls equal on stop, session and guard and +69 of 594,669 on pre-push, the parse of a longer mark pattern and 20 cache lookups; importing the UI check modules adds 12 regex compiles, only when a UI candidate exists. Reviews through `challenge --local`: round 1 gave 28 items and round 2 gave 9, each fixed with a failing test first or declined above; round 3 was clean. No finding of `release_canary` flows was needed: the checks only refuse a DESIGN.md change in a project with `ui_paths`, and `release_canary.add_documents` writes a project with none. Logs are in the scratch folder `design-md-rules-logs`.
Review declined: .hooks/plan_coverage.py:109 .hooks/plan_coverage.py:136 tests/test_design_edit.py:83 a recorded yes for one DESIGN.md change can cover another edit of the same branch :: the Proposal form has no key for a single edit, and the person's yes names DESIGN.md for this branch; a stricter match would need a new stored key, which the rule does not need to refuse an edit that has no recorded yes.
Review declined: .hooks/ui_audit_rules.py:767 .hooks/ui_audit_rules.py:771 .hooks/ui_audit_rules.py:784 tests/test_ui_design_fonts.py:46 the font check judges the first family of a list and lets a fallback such as Arial pass :: the first family is the one the page asks for; a fallback after it is the browser's own choice and the rule says generic and fallback names stay free; a list of only unapproved names still fails on its first name.
Review declined: .hooks/ui_audit_rules.py:779 .hooks/ui_audit_rules.py:910 tests/test_ui_design_fonts.py:29 the quick check skips a family added to an existing multi-line next/font import :: the quick check judges only the lines that hold a mark; the whole-project check, which runs in the full check, reads the whole import and lists the family, so it does not reach main.
Review declined: .hooks/ui_audit_rules.py:811 an icon font without icon, symbols or awesome in its name is judged :: the icon exemption is the stated name rule of ui.md; a symbol font such as Wingdings in page code is a niche that the rule does not need to cover.
Review declined: .hooks/ui_audit_rules.py:844 .hooks/ui_rules.py:579 .hooks/ui_rules.py:735 a utility name in a non-class attribute such as title is read as a class :: the rule reads the text-colour/amount form on every added line, as the font rule reads its marks; a title that quotes a faint utility is a niche that gives a clear finding the author can read.
Review declined: .hooks/ui_audit_rules.py:724 tests/fixtures/ui_single_source/tokens-fixed/DESIGN.md:11 a DESIGN.md colour that is already see-through is not a foreground :: its own amount already sets how it reads, and the rule judges solid DESIGN.md colours only; a see-through token judged again would need a second blend model that no project in view needs.
Review declined: .hooks/ui_audit_rules.py:860 text-ink/40 passes in a design whose only colour is ink :: with no other DESIGN.md colour the rule has no background to judge against; the check says nothing instead of guessing a white page.
Review declined: .hooks/ui_audit_rules.py:882 .agents/skills/codebase-design/references/ui.md:20 the PDF and email exemptions skip a whole page file that imports PDFDownloadLink :: they are the same file-level exemptions that every other HE-UI-SOURCE rule uses (`ui_exempt.exemption`); a different rule for these two checks would split one rule in two.
Review declined: .hooks/ui_audit_rules.py:839 .hooks/ui_audit_rules.py:817 a class list that spans several lines loses the small size :: the rule reads the strings of one call on one line (fixed); a list split over lines is a stated limit of the line based checks of HE-UI-SOURCE, and the whole-project check judges the same line.
Review declined: .hooks/plans.py:776 the DESIGN.md edit guard forwards to plan_coverage :: comments.py is at 999 of 1000 lines, so the lazy import and the guard sit in plans.py and the call in comments.py takes one line.
Review declined: .hooks/comments.py:977 a plan cleanup that removes the yes row, pushed after the DESIGN.md edit, is not checked on that push :: a push judges the range since the last push, and the plan-only range holds no DESIGN.md edit; the full check of the whole branch, which runs in CI and before the merge, reads the edit and the plan together and refuses it.
Review declined: .hooks/ui_audit_rules.py:715 a font stack in a YAML folded scalar (`fontFamily: >-`) is read as `>-` :: the quick check reads one-line values and no YAML parser, so that the hook adds no work; a folded stack is a niche, and the token parity check, which parses YAML, reads it in the full check.
Review declined: .hooks/ui_audit_rules.py:670 .hooks/comments.py:54 the quick UI check loads more compiled regexes at import :: the gate's performance rule refuses a regex built inside a function and its cache rule refuses a cache, so each pattern is a module constant; a new hook file would add a file open to every hook run through the gate cache hash; the module loads only when a UI candidate exists, the front matter and the size and icon checks use string work instead of patterns, and the hook_work counts of regex compiles are equal on its case.
Review declined: .hooks/ui_audit_rules.py:926 a font line in a stylesheet is opened a second time after the CSS discovery of the token rules :: the discovery reads a stylesheet that its own store holds and shares no text with a later module; the second open happens only for a file that holds a font mark, and the hook_work counts of file opens are equal on its case.
Review declined: tests/agent_doc_text.py:319 tests/agent_doc_text.py:349 the judge keys grade the refusal and not the way out :: each key grades the refusal that the rule states, and the evidence key must quote the rule sentence, which names the way out; a key for each way out would grade words the rule text already holds.
E2E: N/A — no user journey; each check is proved by tests of the check itself.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call in the code; the judge case of the skill text is an agent check, not a product call.
Retro: No escaped bug from the base branch: these are new checks. The cause of the gap was that the token rules compared token files with DESIGN.md and never page code with it, and nothing refused an edit of DESIGN.md itself; the three checks and their tests close that. A hook change must keep each pattern a module constant, because the gate's performance rule refuses a pattern built inside a function.

Delivery target: Merge
Delivery: Pending — the lead ships; `hard-eng` and `canary` pass on the PR to develop.
