# Measure field text, header-only fold-aways and unreachable scroll ranges

Status: Ready

## Outcome + scope

Three page faults that code can see passed every screen check. A form field with text under 16 px makes iOS Safari zoom the page on focus (#1017). A fold-away section whose header opens only from its small chevron makes users hunt for a small target (#994). A scroll area inside another scroll area on the same axis, or a scroll range that the window or a clipping box cuts with no way to scroll it in, hides content that no capture shows (#1088, comment of 11 Dec 2026). Now `browser measure` and `browser capture` report each as a finding, with no model call. The batch also closes four UI items of #1135: a folder in plan prose owned every file under it (item 4), measure and look disagreed on an empty panel (item 11), a utility class that replaced an inline style could lose to an unlayered rule (item 12), and builders relabelled extra PR pictures to pass look (item 13). Non-goals: the "full data state" capture of #1088, and the rest of #925, which #1241 covers.
Journeys: N/A — no product user journey; these are agent tool commands and page measures.

## Sources + coverage

Sources: hard-eng issues #1017, #994 and #1088 with its two comments, read in full (saved in the scratch folder); the coordinator's batch message of 12 Dec 2026 and its follow-ups, read in full; the coordinator's shared builder rules of 12 Dec 2026, read in full; hard-eng issue #1135 items 4, 11, 12 and 13 and the coordinator's #1135 triage notes, read in full
Reviewer: second reader started by the coordinator, 1 round on 13 Dec 2026: 13 items (plan statuses and authority, the #994 message, the toggle start value, probe speed and centre tap, the sideways axis, the clipped box, split acceptance lines and a plain line match, the look_facts note, the item 12 entry point and side match, the label tests and rule-text gates, the delivery lines, the Proposal rows); each repaired, and the look_facts note is a Later row with its reason. Writing Great Skills Reader on the checks.md change, started by the coordinator, 1 round on 13 Dec 2026: 1 quoted sentence (checks.md line 60), no meaning change and no rule that the code lacks; the sentence now has the Reader's wording
Deliverables: None

- #1017 Suggestion, a `field-text` finding for `input`, `select` and `textarea` with a computed font size under 16 px at a phone width: In scope — A text field, a select and a text area under 16 px at 390 px fail; a 16 px field, a checkbox and any field at 768 px pass
- #1017 phone width: Proposal — a phone width is a window under 768 px, so only the 390 px capture counts; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #1017 field types: Proposal — checkbox, radio, range, color, file, image and hidden inputs show no typed text, so they are left out; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #994 Suggestion, for each control with `aria-expanded` whose header row holds visible text outside the control, tap the centre of that text and read `aria-expanded`; no change is a finding: In scope — A header whose title does not open its fold-away fails at 390, 768 and 1280 px; a whole-header button, a header whose title also toggles, a title inside a link, a tree row, a top-bar menu toggle, a Sort by dropdown and a title under a stretched header button pass
- #994 Suggestion, report "a fold-away header opens only from its small button; make the whole header the button": In scope — The fold finding names the title and gives #994's message
- #994 Suggestion, undo the change, so the capture does not move: In scope — The probe leaves each toggle at its start value, and a title that changes the address finds nothing and keeps the captured route
- #994 Suggestion, tap only in a fresh page copy: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); capture opens the page again for each width, and the probe runs after the picture and the route read and undoes each change, so a fresh copy would add a page open per width and change no record
- #994 Suggestion, test both forms at every captured width: In scope — A header whose title does not open its fold-away fails at 390, 768 and 1280 px; a whole-header button, a header whose title also toggles, a title inside a link, a tree row, a top-bar menu toggle, a Sort by dropdown and a title under a stretched header button pass
- #1088 Suggestion 1, so no capture gets slower: In scope — A page with no fold candidate runs no probe
- #994 probe limits: Proposal — the probe waits one frame per tap, stops after 12 toggles or 1.5 s per page, and runs from `capture` only, since `measure` keeps its session for the next step; tree, table, grid and option rows, popup toggles and toggles whose content is a nav, dialog, menu or listbox are no fold-away headers; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #1088 title case, a scroll box that shows less than one row: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); develop already holds the `short-scroll-box` rule (72d921d1c, 4c250f620) and `tests/test_ui_scroll_box.py`, so the row is closed
- #1088 comment of 9 Dec 2026, rows that open a detail pane with no cue: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); develop already holds the `row-cue` rule (97205d822) and `tests/test_ui_row_cue.py`, so the row is closed
- #1088 comment of 11 Dec 2026, item 2, a scroll area inside another scroll area on the same axis (overflow-y or overflow-x), naming both boxes and the viewport: In scope — A scroll area inside another scroll area on the same axis fails on the vertical and the sideways axis; a sideways one inside a vertical one and a menu list pass
- #1088 comment of 11 Dec 2026, item 2, name both boxes and the viewport: In scope — Each scroll finding names its boxes and the window: nested-scroll its box, the outer box and the axis, clipped-box its box and the hidden height
- #1088 comment of 11 Dec 2026, item 3, the part of a box that the window cuts off with no scrolling parent: In scope — A scroll area whose lower part the window cuts with no scrolling parent fails, naming the box, the hidden height and the viewport; a scroll area that fits the window and one below the fold of a scrolling page pass
- #1088 comment of 11 Dec 2026, item 3, a box that clips its content with no scroll at all: In scope — A box that clips its rows with no scroll fails; a one-line ellipsis, line-clamped text, a closed fold panel, a decorative shape and a box with a show-more control pass
- #1088 clipped-box limits: Proposal — a box counts only when it hides at least one whole text row; ellipsis, line clamps, closed panels, positioned decoration, boxes beside a reveal control and rows of an inner scroll area are left out; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #1088 comment of 11 Dec 2026, item 3, a clipping parent that cuts a scroll area on a page that scrolls: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); on a page that scrolls, the cut needs the parent's height against the scroll area's at each width, and none of the p1 to p5 pages shows one; the window cut covers the reported fault
- #1088 comment of 11 Dec 2026, measure never scrolls the page: In scope — Logic: the scroll rules read geometry only and never scroll
- #1088 Suggestion 2, a plan names a "full" data state and it is captured too: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the measure rules close the faults that #1088 reports, and a full data state needs a new plan field and seeded data on each project, which is a separate change
- #925 rest, the Ready-stage base measure, its repair line and its cache: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); #1241 makes old findings non-blocking, so the late restart that #925 reports no longer happens, and its base capture records act as the cache; a new Ready block for every installed project is not built
- #1135 item 4, read ownership only from the plan's scope fields: In scope — A folder named in plan prose owns no screen file
- #1135 item 4, print the plan line that made a path owned: In scope — The refusal names the plan line that owns the files
- #1135 item 11, give look the measure rule for empty states and add one empty-panel fixture that both must pass: In scope — An empty panel that passes measure is the empty-state pattern that look is told to pass, with the measure's word limit
- #1135 item 11, both must pass the fixture: In scope — One real look run on the empty-panel pictures is clean
- #1135 triage notes, item 11, annotate `empty_share` in `look_facts.py`: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); look keys hash the measured text lines, so a changed `empty area:` line would make every kept look record stale once, while the prompt sentence reaches look and leaves each key as it was
- #1135 item 12, a static check that each moved class still wins on its element by strength and load order: In scope — A spacing utility that an unlayered one-class rule on the same element overrides is refused in the full check
- #1135 item 12, near misses: In scope — A rule inside `@layer`, a rule for another property, a rule for another side, a stylesheet imported into a layer and a class name with no scale step pass
- #1135 item 12 scope: Proposal — the check judges padding and margin utilities against unlayered one-class rules in a build that imports `tailwindcss`, where every utility is layered, so load order does not change the result; other utilities, unlayered utility builds and compound selectors are not checked, and it runs in the full check only, so pre-push and Stop do no more work; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #1135 item 12, or captures of every route that renders a changed file: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the static check above finds the same fault with no capture, so captures of every route would add page opens and find nothing more
- #1135 item 13, a named label for extra evidence: In scope — An `Evidence:` picture counts in no pair, and the unpaired refusal names that label
- #1135 item 13, he-ship names the label: In scope — he-ship checks name the `Evidence:` label
- #1135 item 13, that the look-record check does not require: In scope — The PR check needs no look line for an `Evidence:` picture
- AGENTS.override.md and the shared builder rules, changed rule text: In scope — Rule text: the tests that read checks.md, `tests/test_skill_links.py` and `biome ci` pass; one Claude and one Codex `tests/agent_checks.py --judge` case that reads checks.md passes; the Writing Great Skills Reader reads the checks.md change
- Coordinator batch message and shared builder rules: In scope — Delivery: failing tests first; ruff, ruff format, pyrefly and Semgrep `performance.yaml` on the changed hook files; new modules in `pyproject.toml` `known_first_party`; the quick and static gates; `pr-text --body-file` passes; Complete against origin/develop; a clean review; hook work where each entry reads `counts head <= base: yes`; one PR into develop after #1241 merges, not merged or watched
- Repository gate HE-FILE-LENGTH, `ui_measure.py` is at its 1000-line limit: In scope — Limits: the field and scroll rules live outside `ui_measure.py`, and the tap probe in its own module

## Repository context

Owners: `.hooks/ui_faults.py`: the page fault rules in the shared element pass; the field-text rule joins them. `.hooks/ui_rows.py`: the scroll-box rule; the two scroll-range rules join it. `.hooks/ui_fold.py` (new): the fold-away candidate list and the tap probe. `.hooks/browser.py`: `shoot_page` runs the probe after the picture, before the record is written. `.hooks/capture_fresh.py`: `TAKING_FILES` names the new module. `.hooks/ui_plan_owner.py`: which plan lines own screen files. `.hooks/look.py`: the look prompt, which now states the empty-state pattern with the measure's `secondary_words` limit. `.hooks/ui_lost_utility.py` (new): the lost-utility check, which reads the app's CSS files and its unlayered one-class rules. `.hooks/ui_whole.py`: the full-check UI findings; it calls the lost-utility check, so pre-push and Stop never run it. `pyproject.toml`: `known_first_party` names `ui_fold` and `ui_lost_utility`. `.hooks/ship_evidence.py` and `.agents/skills/he-ship/references/checks.md`: the PR picture labels.
Same cause: #1135 item 4 — every scope line of a plan, prose included, owned the files its path tokens named, so a folder in prose owned every file under it; only `Owners:`, `Surface:`, `Controls:` and checkbox rows own files now, fixed in `.hooks/ui_plan_owner.py`. The other rules are new; no existing rule judges field text size, a header that does not toggle, a scroll range that cannot come into view, or a utility that an unlayered rule overrides.
Single source: rule owners reach `FINDING_RULES`; the field selector is `FIELDS` in `ui_faults.py`; scroll areas are found once in the `ui_rows.py` walk.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
Decision: the phone width for #1017 is a window under 768 px, so the 390 px capture counts and the 768 and 1280 px captures do not.
Decision: the #1088 "full data state" capture is a Later row, since the measure rules close the faults that #1088 reports.
Decision: #1241 covers the rest of #925, so this batch drops #925 and the release closes it through #1241.
Decision: the batch builds on the #1241 head and opens its PR only after #1241 is in develop.

## Acceptance + steps

- [ ] A text field, a select and a text area under 16 px at 390 px fail; a 16 px field, a checkbox and any field at 768 px pass → `tests/test_ui_measure_gaps.py::test_field_text_under_16_px_fails_on_a_phone`
- [ ] A header whose title does not open its fold-away fails at 390, 768 and 1280 px; a whole-header button, a header whose title also toggles, a title inside a link, a tree row, a top-bar menu toggle, a Sort by dropdown and a title under a stretched header button pass → `tests/test_ui_measure_gaps.py::test_a_fold_away_header_must_open_from_its_title`
- [ ] The fold finding names the title and gives #994's message → `tests/test_ui_measure_gaps.py::test_a_fold_header_finding_says_to_make_the_whole_header_the_button`
- [ ] The probe leaves each toggle at its start value, and a title that changes the address finds nothing and keeps the captured route → `tests/test_ui_measure_gaps.py::test_the_probe_leaves_each_toggle_at_its_start_value`, `tests/test_ui_measure_gaps.py::test_a_title_that_changes_the_address_keeps_the_captured_route`
- [ ] A page with no fold candidate runs no probe → `tests/test_ui_measure_gaps.py::test_a_page_with_no_fold_candidate_runs_no_probe`
- [x] Regression: A folder named in plan prose owns no screen file → `tests/test_ui_plan_ownership.py::test_a_folder_in_plan_prose_owns_no_screen_file` (fails before the fix in `.hooks/ui_plan_owner.py`)
- [ ] The refusal names the plan line that owns the files → `tests/test_ui_plan_ownership.py::test_the_refusal_names_the_plan_line_that_owns_the_files`
- [ ] An empty panel that passes measure is the empty-state pattern that look is told to pass, with the measure's word limit → `tests/test_ui_measure_gaps.py::test_an_empty_panel_that_passes_measure_is_the_pattern_look_passes`
- [ ] One real look run on the empty-panel pictures is clean → N/A — the look line under Verification
- [ ] A spacing utility that an unlayered one-class rule on the same element overrides is refused in the full check → `tests/test_ui_lost_utility.py::test_a_utility_that_an_unlayered_rule_overrides_is_refused`
- [ ] A rule inside `@layer`, a rule for another property, a rule for another side, a stylesheet imported into a layer and a class name with no scale step pass → `tests/test_ui_lost_utility.py::test_a_utility_that_still_wins_is_kept`, `tests/test_ui_lost_utility.py::test_a_utility_that_shares_no_side_layer_or_scale_is_kept`
- [ ] An `Evidence:` picture counts in no pair, and the unpaired refusal names that label → `tests/test_shipping_ui_evidence.py::test_an_evidence_picture_counts_in_no_pair_and_the_refusal_names_its_label`
- [ ] he-ship checks name the `Evidence:` label → `tests/test_shipping_ui_evidence.py::test_he_ship_checks_name_the_evidence_label`
- [ ] The PR check needs no look line for an `Evidence:` picture → `tests/test_pr_text.py::test_remote_check_accepts_a_ui_change_with_pictures_or_an_unchanged_note`
- [ ] A scroll area inside another scroll area on the same axis fails on the vertical and the sideways axis; a sideways one inside a vertical one and a menu list pass → `tests/test_ui_measure_gaps.py::test_a_scroll_range_must_be_able_to_come_into_view`
- [ ] A scroll area whose lower part the window cuts with no scrolling parent fails, naming the box, the hidden height and the viewport; a scroll area that fits the window and one below the fold of a scrolling page pass → `tests/test_ui_measure_gaps.py::test_a_cut_scroll_area_names_the_box_the_hidden_height_and_the_window`, `tests/test_ui_measure_gaps.py::test_a_scroll_range_must_be_able_to_come_into_view`
- [ ] A box that clips its rows with no scroll fails; a one-line ellipsis, line-clamped text, a closed fold panel, a decorative shape and a box with a show-more control pass → `tests/test_ui_measure_gaps.py::test_a_scroll_range_must_be_able_to_come_into_view`
- [ ] Each scroll finding names its boxes and the window: nested-scroll its box, the outer box and the axis, clipped-box its box and the hidden height → `tests/test_ui_measure_gaps.py::test_a_scroll_finding_names_the_boxes_and_the_window`
- [ ] Logic: the scroll rules read geometry only and never scroll → N/A — code reading
- [ ] Limits: the field and scroll rules live outside `ui_measure.py`, and the tap probe in its own module → N/A — line counts under Verification
- [ ] Rule text: the tests that read checks.md, `tests/test_skill_links.py` and `biome ci` pass; one Claude and one Codex `tests/agent_checks.py --judge` case that reads checks.md passes; the Writing Great Skills Reader reads the checks.md change → N/A — results under Verification
- [ ] Delivery: failing tests first; ruff, ruff format, pyrefly and Semgrep `performance.yaml` on the changed hook files; new modules in `pyproject.toml` `known_first_party`; the quick and static gates; `pr-text --body-file` passes; Complete against origin/develop; a clean review; hook work where each entry reads `counts head <= base: yes`; one PR into develop after #1241 merges, not merged or watched → N/A — delivery steps, results under Verification

## Baseline + execution

Result: Passed
Evidence: Before each fix its new tests failed on develop 20d054fd6. The gap tests: 7 failed, 9 near misses passed (3 field text, nested scroll, chevron-only header, cut scroll area and its names). The ownership tests: 2 failed, 3 passed. The empty-panel test failed because the look prompt held no empty-state rule, while measure found nothing on the panel. The lost-utility test failed with 0 findings, and its 2 near misses passed. The Evidence-label test failed on the old refusal text.
Execution: one builder, on the #1241 head; #1017, then the scroll rules, then #994, then #1135 items 4, 11, 12 and 13, then the second reader's 13 repairs, each with its failing test first.

## Risks + recovery

Each finding refuses a head capture, so a false finding blocks screen work; near misses and a real-project count guard this. Recovery: revert the commits.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — agent tool command with no user journey; the browser tests run the real measure script in a real browser.
Real service: N/A — the change calls no outside service.

Delivery target: Merge
Delivery: Pending — required remote proof: CI on the batch PR into develop, which opens after #1241 merges.
