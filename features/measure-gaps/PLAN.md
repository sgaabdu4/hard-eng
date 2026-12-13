# Measure field text, header-only fold-aways and unreachable scroll ranges

Status: Draft

## Outcome + scope

Three page faults that code can see passed every screen check. A form field with text under 16 px makes iOS Safari zoom the page on focus (#1017). A fold-away section whose header opens only from its small chevron makes users hunt for a small target (#994). A scroll area inside another scroll area on the same axis, or a scroll range that the window or a clipping box cuts with no way to scroll it in, hides content that no capture shows (#1088, comment of 11 Dec 2026). Now `browser measure` and `browser capture` report each as a finding, with no model call. The batch also closes four UI items of #1135: a folder in plan prose owned every file under it (item 4), measure and look disagreed on an empty panel (item 11), a utility class that replaced an inline style could lose to an unlayered rule (item 12), and builders relabelled extra PR pictures to pass look (item 13). Non-goals: the "full data state" capture of #1088 and the Ready-stage base measure of #925, which has its own plan.
Journeys: N/A — no product user journey; these are agent tool commands and page measures.

## Sources + coverage

Sources: hard-eng issues #1017, #994 and #1088 with its two comments, read in full (saved in the scratch folder); the coordinator's batch message of 12 Dec 2026 and its follow-ups, read in full; the coordinator's shared builder rules of 12 Dec 2026, read in full; hard-eng issue #1135 items 4, 11, 12 and 13 and the coordinator's #1135 triage notes, read in full
Deliverables: None

- #1017 Suggestion, a `field-text` finding for `input`, `select` and `textarea` with a computed font size under 16 px at a phone width: In scope — A text field, a select and a text area under 16 px at 390 px fail; a 16 px field, a checkbox and any field at 768 px pass
- #994 Suggestion, for each control with `aria-expanded` whose header row holds visible text outside the control, tap the centre of that text and read `aria-expanded`; no change is a finding: In scope — A header whose title does not open its fold-away fails; a whole-header button, a header whose title also toggles, a title inside a link and a tree row pass
- #994 Suggestion, tap only in a fresh page copy or undo the change, so the capture does not move: In scope — A title that changes the address finds nothing, and each record keeps the captured route
- #994 Suggestion, the tap must not slow a capture: In scope — Logic: the tap runs after the picture and the route read, undoes each change it makes, stops when the page changes in another way, probes at most 12 toggles, and runs only when the page holds an `aria-expanded` control
- #1135 item 4, a folder path in plan prose owns every file under it: In scope — A folder named in plan prose owns no screen file, and the refusal names the plan line that owns the files
- #1135 item 11, give look the measure rule for empty states and add one empty-panel fixture that both must pass: In scope — An empty panel that passes measure is the empty-state pattern that look is told to pass, with the measure's word limit
- #1135 item 12, a static check that each moved class still wins on its element by strength and load order: In scope — An added spacing utility that an unlayered one-class rule on the same element overrides is refused; a rule inside `@layer` and a rule for another property pass
- #1135 item 12, or captures of every route that renders a changed file: Out — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the static check above finds the same fault with no capture, so captures of every route would add page opens and find nothing more
- #1135 item 13, a named label for extra evidence that the look-record check does not require: In scope — An `Evidence:` picture counts in no pair, and the unpaired refusal and he-ship checks name that label
- #994 Suggestion, test both forms at every captured width: In scope — Logic: the browser tests run each form at 390, 768 and 1280 px
- #1088 title case, a scroll box that shows less than one row: Done — develop already holds the `short-scroll-box` rule (72d921d1c, 4c250f620) and `tests/test_ui_scroll_box.py`
- #1088 comment of 9 Dec 2026, rows that open a detail pane with no cue: Done — develop already holds the `row-cue` rule (97205d822) and `tests/test_ui_row_cue.py`
- #1088 comment of 11 Dec 2026, item 2, a scroll area inside another scroll area on the same axis: In scope — A vertical scroll area inside a vertical scroll area fails, naming both boxes and the viewport; a horizontal one inside a vertical one passes
- #1088 comment of 11 Dec 2026, item 3, a scroll range that can never come into view, and a box that clips its content with no scroll: In scope — A scroll area whose lower part the window cuts with no scrolling parent fails, naming the box, the hidden height and the viewport; a list whose last item comes into view passes
- #1088 comment of 11 Dec 2026, measure never scrolls the page: In scope — Logic: the scroll rules read geometry only and never scroll
- #1088 Suggestion 2, a plan names a "full" data state and it is captured too: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the measure rules close the faults that #1088 reports, and a full data state needs a new plan field and seeded data on each project, which is a separate change
- Coordinator batch message and shared builder rules, failing test first for each, Complete against origin/develop, a clean review, hook work, no merge or watch, small edits in `ui_measure.py`: In scope — Delivery: failing tests first, review clean, Complete and hook work after the rebase onto a develop that holds #1241, one PR into develop, not merged or watched
- Repository gate HE-FILE-LENGTH, `ui_measure.py` is at its 1000-line limit: In scope — Limits: the field and scroll rules live outside `ui_measure.py`, and the tap probe in its own module

## Repository context

Owners: `.hooks/ui_faults.py`: the page fault rules in the shared element pass; the field-text rule joins them. `.hooks/ui_rows.py`: the scroll-box rule; the two scroll-range rules join it. `.hooks/ui_fold.py` (new): the fold-away candidate list and the tap probe. `.hooks/browser.py`: `shoot_page` runs the probe after the picture, before the record is written. `.hooks/capture_fresh.py`: `TAKING_FILES` names the new module. `.hooks/ui_plan_owner.py`: which plan lines own screen files. `.hooks/look.py`: the look prompt, which now states the empty-state pattern with the measure's `secondary_words` limit. `.hooks/ui_css_imports.py`: the CSS build order of an app; the lost-utility check joins it, and `ui_audit_rules.audit_findings` calls it. `.hooks/ship_evidence.py` and `.agents/skills/he-ship/references/checks.md`: the PR picture labels.
Same cause: #1135 item 4 — every scope line of a plan, prose included, owned the files its path tokens named, so a folder in prose owned every file under it; only `Owners:`, `Surface:`, `Controls:` and checkbox rows own files now, fixed in `.hooks/ui_plan_owner.py`. The other rules are new; no existing rule judges field text size, a header that does not toggle, a scroll range that cannot come into view, or a utility that an unlayered rule overrides.
Single source: rule owners reach `FINDING_RULES`; the field selector is `FIELDS` in `ui_faults.py`; scroll areas are found once in the `ui_rows.py` walk.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
Decision: the phone width for #1017 is a window under 768 px, so the 390 px capture counts and the 768 and 1280 px captures do not.

## Acceptance + steps

- [ ] A text field, a select and a text area under 16 px at 390 px fail; a 16 px field, a checkbox and any field at 768 px pass → `tests/test_ui_measure_gaps.py::test_field_text_under_16_px_fails_on_a_phone`
- [ ] A header whose title does not open its fold-away fails; a whole-header button, a header whose title also toggles, a title inside a link and a tree row pass → `tests/test_ui_measure_gaps.py::test_a_fold_away_header_must_open_from_its_title`
- [ ] A title that changes the address finds nothing, and each record keeps the captured route → `tests/test_ui_measure_gaps.py::test_a_title_that_changes_the_address_keeps_the_captured_route`
- [ ] A folder named in plan prose owns no screen file, and the refusal names the plan line that owns the files → `tests/test_ui_plan_ownership.py::test_the_refusal_names_the_plan_line_that_owns_the_files`
- [ ] An empty panel that passes measure is the empty-state pattern that look is told to pass, with the measure's word limit → `tests/test_ui_measure_gaps.py::test_an_empty_panel_that_passes_measure_is_the_pattern_look_passes`
- [ ] An added spacing utility that an unlayered one-class rule on the same element overrides is refused; a rule inside `@layer` and a rule for another property pass → `tests/test_ui_lost_utility.py::test_a_utility_that_still_wins_is_kept`
- [ ] An `Evidence:` picture counts in no pair, and the unpaired refusal and he-ship checks name that label → `tests/test_shipping_ui_evidence.py::test_an_evidence_picture_counts_in_no_pair_and_the_refusal_names_its_label`
- [x] Regression: A folder named in plan prose owns no screen file, and the refusal names the plan line that owns the files → `tests/test_ui_plan_ownership.py::test_a_folder_in_plan_prose_owns_no_screen_file` (fails before the fix in `.hooks/ui_plan_owner.py`)
- [ ] A vertical scroll area inside a vertical scroll area fails, naming both boxes and the viewport; a horizontal one inside a vertical one passes → `tests/test_ui_measure_gaps.py::test_a_scroll_range_must_be_able_to_come_into_view`
- [ ] A scroll area whose lower part the window cuts with no scrolling parent fails, naming the box, the hidden height and the viewport; a list whose last item comes into view passes → `tests/test_ui_measure_gaps.py::test_a_cut_scroll_area_names_the_box_the_hidden_height_and_the_window`
- [ ] Logic: the tap runs after the picture and the route read, undoes each change it makes, stops when the page changes in another way, probes at most 12 toggles, and runs only when the page holds an `aria-expanded` control → N/A — code reading and the browser tests
- [ ] Logic: the browser tests run each form at 390, 768 and 1280 px → N/A — the test file above
- [ ] Logic: the scroll rules read geometry only and never scroll → N/A — code reading
- [ ] Limits: the field and scroll rules live outside `ui_measure.py`, and the tap probe in its own module → N/A — line counts under Verification
- [ ] Delivery: failing tests first, review clean, Complete and hook work after the rebase onto a develop that holds #1241, one PR into develop, not merged or watched → N/A — delivery steps, results under Verification

## Baseline + execution

Result: Passed
Evidence: Before each fix its new tests failed on develop 20d054fd6. The gap tests: 7 failed, 9 near misses passed (3 field text, nested scroll, chevron-only header, cut scroll area and its names). The ownership tests: 2 failed, 3 passed. The empty-panel test failed because the look prompt held no empty-state rule, while measure found nothing on the panel. The lost-utility test failed with 0 findings, and its 2 near misses passed. The Evidence-label test failed on the old refusal text.
Execution: one builder, on the #1241 head; #1017, then the scroll rules, then #994.

## Risks + recovery

Each finding refuses a head capture, so a false finding blocks screen work; near misses and a real-project count guard this. Recovery: revert the commits.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — agent tool command with no user journey; the browser tests run the real measure script in a real browser.
Real service: N/A — the change calls no outside service.
