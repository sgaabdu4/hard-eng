# DESIGN.md is enforced: an edit needs a recorded yes, and page fonts and faint text follow it

Status: Ready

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

- [ ] A DESIGN.md edit with no recorded yes is refused, text-only edits and deletions included, and the refusal names both ways out (use an existing DESIGN.md value, or ask the person and record their yes in a Proposal row) → `tests/test_design_edit.py::test_a_design_md_edit_with_no_recorded_yes_is_refused`
- [ ] A Proposal row with a yes that names DESIGN.md, in a plan changed in the same branch, lets the edit pass → `tests/test_design_edit.py::test_a_proposal_row_with_a_yes_that_names_design_md_lets_the_edit_pass`
- [ ] A row with no yes, a row that does not name DESIGN.md, an In scope row, and a plan that the branch did not change do not let the edit pass → `tests/test_design_edit.py::test_a_row_that_is_not_a_recorded_yes_does_not_let_the_edit_pass`
- [ ] A project with no `ui_paths`, whose token rules do not read DESIGN.md, and a change with no DESIGN.md edit are not refused → `tests/test_design_edit.py::test_a_project_whose_token_rules_do_not_read_design_md_is_not_refused`
- [ ] The refusal is never recorded as debt, so a debt file cannot hide it → `tests/test_design_edit.py::test_the_design_md_refusal_is_not_hidden_by_a_debt_record`
- [ ] No Hard Eng setup or update change writes a project DESIGN.md → N/A — a search, not a test: `command grep -rIl "DESIGN.md"` over the repository (tests, features, coverage and scratch left out) finds readers in `.hooks`, the starter template, skill text, and `release_canary.add_documents`, which writes a throwaway canary project that has no `ui_paths`; `setup.py`, `new_project.py` and the update path never write one
- [ ] A font family in page code that DESIGN.md does not name is refused in each form (CSS `font-family`, `next/font` import, Tailwind `font-[...]`, JS `fontFamily:`, Dart `fontFamily:` and `GoogleFonts.<name>`), with the way out → `tests/test_ui_design_fonts.py::test_a_font_family_that_design_md_does_not_name_is_refused`
- [ ] A DESIGN.md family, a generic family and a variable pass; so do an icon font, a token file, a test and a DESIGN.md that names no family → `tests/test_ui_design_fonts.py::test_a_design_md_family_a_generic_family_and_a_variable_pass`
- [ ] The quick check judges only added lines, and the whole-project check lists old font and faint text lines under HE-UI-SOURCE, so the debt record holds them → `tests/test_ui_design_fonts.py::test_the_whole_project_check_lists_old_font_lines_and_the_quick_check_does_not`
- [ ] Faint text that reads on no DESIGN.md background is refused: under 4.5:1 with `text-xs`, `text-sm` or `text-base` in the same class list, under 3:1 otherwise, and the refusal names both ways out: a solid DESIGN.md text colour, or a DESIGN.md change with the person's yes → `tests/test_ui_faint_text.py::test_faint_text_that_reads_on_no_design_md_background_is_refused`
- [ ] Faint text passes when its best DESIGN.md background reaches the limit, when the token is no DESIGN.md colour, and when `text-sm/6` is a line height → `tests/test_ui_faint_text.py::test_faint_text_that_reads_on_a_design_md_background_passes`
- [ ] The whole-project check lists old faint text lines under HE-UI-SOURCE → `tests/test_ui_faint_text.py::test_the_whole_project_check_lists_old_faint_text_lines`
- [ ] A value in no token names both ways out (#943): the colour and size findings say to use an existing token, or to ask the person and record their yes in a plan row, instead of telling the agent to add the value to DESIGN.md → `tests/test_design_edit.py::test_a_value_in_no_token_names_both_ways_out`; the journey `tests/test_ui_journey.py::test_raw_button_to_library_journey_end_to_end` now records the yes first
- [ ] Dart faint text is not read: `ui_tokens.py` maps the names of token definitions, never the names that screen code uses to reach them, and the whole-project check already refuses a text style in a Dart screen outside `ui_library`, so only library parts set Dart text colours → N/A — the rule reads Tailwind only
- [ ] The design reference says that options use only DESIGN.md fonts and colours, unless the option is a DESIGN.md change that the person approves: one line in the Design system rule of `.agents/skills/he-plan/references/ux.md` → N/A — an agent judge run, not a test: agent question case `design-md-rules` with `--judge` on Claude and on Codex; `tests/test_skill_links.py` keeps the file under its size limit
- [ ] HE-UI-SOURCE states the three checks: the entry in `.agents/skills/he/references/requirements.md` → N/A — an agent judge run, not a test: the same agent question case, which asks what the rule refuses for a font, faint text and a DESIGN.md edit; `tests/test_skill_links.py` keeps the file under its size limit
- [ ] The hook files run no more work than the base → N/A — a measurement, not a test: `uv run python hook_work.py --base origin/develop --case <installed project>`; the result goes in Verification

## Baseline + execution

Result: Passed
Evidence: 2026-12-11, origin/develop 39dba84f0: the Hard Eng and Canary workflows passed on that commit.
Execution: The lead's implementation sub-agent, this session, one builder. Order: this plan commit first; then for each check one commit for the failing test and one for its fix; then the skill line and the rule entry. Test fixtures use made-up colours, fonts and names. Each code review runs through `challenge`.

## Risks + recovery

A project with old faint text or foreign fonts gets the old lines as findings in the whole-project check; the existing debt record holds them, so no change of its own is needed. A DESIGN.md edit now needs a recorded yes in a plan row; an update PR never edits DESIGN.md. Undo: revert the commits.

## ux_reference

N/A — no visible UI; source and DESIGN.md checks change.

## Verification

Result: Pending
Evidence: Pending — the focused tests, the gates and the reviews run after the build.
E2E: N/A — no user journey; each check is proved by tests of the check itself.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call in the code; the judge case of the skill text is an agent check, not a product call.
Retro: Pending

Delivery target: Merge
Delivery: Pending — the lead ships; `hard-eng` and `canary` pass on the PR to develop.
