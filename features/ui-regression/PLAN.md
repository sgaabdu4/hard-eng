# A change that makes a screen worse fails: base and head geometry of each changed screen

Status: Draft

## Outcome + scope

Each check judged the After screen alone, so a change that cut content out of view passed (#1184). Now each capture records, for each element that it measures, its box, whether the viewport and every clipping box show it whole, and whether another element covers its centre. The local UI proof compares each changed screen's head capture with a capture of the same route taken at the merge base, at the same width, window height and steps. It fails an element present on both sides that the base shows whole and the head cuts, or that the base leaves uncovered and the head covers, unless the plan's approved mock shows the same state. Non-goals: #925's Ready-stage measure, its Baseline list, its repair line and its cache (Later); #1088's rules, which fix/capture-land builds.
Journeys: N/A — no product user journey; these are agent tool commands and page measures.

## Sources + coverage

Sources: owner message 1 (the task brief, word for word in the scratch `owner-messages.txt`), read in full; hard-eng issue #1184, read in full; hard-eng issue #925, read in full; hard-eng issue #1088 with its two comments, read in full; the research notes `research-1-metrics.md` and `research-2-before-after.md`, read in full
Reviewer: Pending
Deliverables: None

- Owner message 1, rule 1, and #1184 Mechanism, measure each changed screen at the base and at the head at the same viewports with the same data, and match elements by their measure key: In scope — The local UI proof compares a changed screen's head capture with the base capture of the same route, width, window height and steps
- Owner message 1, rule 2 (a), and #1184 Mechanism 1, fully visible at the base and not fully visible at the head: In scope — A taller composer that cuts an image and its two buttons in the scrolling list fails, though the head capture has no finding
- Owner message 1, rule 2 (b), and #1184 Mechanism 2, not covered at the base and covered at the head: In scope — A control that a new bar covers fails
- Owner message 1, rule 2 (c), and #1184 Mechanism 3, newly flagged by `clipped-control` or `clipped-chrome`: Proposal — no new code: the local UI proof already refuses a head capture with any finding (`ui_proof.capture_set_problem`), so a new clip finding fails today; the test proves it; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Owner message 1, rule 3, and #1184 Proof needed 3, the failure names the element, both boxes and the viewport: In scope — A taller composer that cuts an image and its two buttons in the scrolling list fails, though the head capture has no finding
- Owner message 1, rule 4, and #1184 Proof needed 4, an intended move or removal shown in the approved mock passes, with the record plans use today: In scope — A cut that the approved mock shows passes; at a width that the mock does not cover it fails and names the mock's widths
- Owner message 1, rule 5, a screen with no geometry change needs no further work: In scope — A screen with no change passes
- Owner message 1, the rule has no model call and no threshold: In scope — A taller composer that cuts an image and its two buttons in the scrolling list fails, though the head capture has no finding
- Owner message 1, constraint, new page-script code and the comparison in new modules to keep conflicts with fix/capture-land small: In scope — Limits: page-script code in `.hooks/ui_view.py`, the comparison in `.hooks/ui_regress.py`, at most 3 new lines in `.hooks/ui_measure.py`
- Owner message 1, constraint, do not push until fix/capture-land merged, then rebase: In scope — Delivery: rebase on origin/develop after fix/capture-land merges, then the final checks, PR text and PR
- Owner message 1, constraint, measure code runs in capture runs, not in hooks; run hook_work at the end: In scope — Logic: the hooks do no more work on the base's paths
- Owner message 1, constraint, tests first with the incident fixture and three near misses: In scope — Content cut at the base, an element that moves but stays whole, and a screen with no change all pass
- Owner message 1, constraint, search tests/ for each changed file's path and run every hit; no skip marker: In scope — Logic: focused tests
- Owner message 1, constraint, and #1184 Proof needed 2, merged UI changes in real projects do not newly fail, with the count of screens compared: In scope — Real projects: merged UI changes do not newly fail
- Owner message 1, constraint, the compact plan with its delivery lines, one second reader, one Writing Great Skills Reader on rule text: In scope — Rule text: the ux reference names the base capture
- Owner message 1, constraint, the final checks started together, pr-text, push over HTTPS, `gh pr create` into develop, no watch or merge: In scope — Delivery: rebase on origin/develop after fix/capture-land merges, then the final checks, PR text and PR
- Owner message 1, #925 in scope as far as #1184 needs a base measurement: In scope — A changed screen whose head capture has no base capture is refused with the steps that take one
- #925 Fix, the Ready check measures the plan's route group at the base and lists every finding in the Baseline; a plan with base findings is Ready only when Acceptance names their repair: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the base capture that this plan adds is the measure #925 can read
- #925 Acceptance 3, the base measure is cached by base commit and route group: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); a base capture record already counts at its commit through `capture_fresh.capture_current`, so no second cache is built here
- #1088 Problem 1 and its comments, a short scroll box, nested scroll areas and a last item out of reach: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); fix/capture-land builds them; the incident fixture sizes its list so that the short scroll box rule does not fire
- #1088 Problem 2, captures show only the light data state: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); fix/capture-land owns the full data state
- #1184 Research and the research notes, vision models and aesthetic scores are weak judges of this change; paired DOM geometry catches it: In scope — A taller composer that cuts an image and its two buttons in the scrolling list fails, though the head capture has no finding
- research-2 recommended pipeline step 1, a control pushed out of the first screen fails: In scope — A button that a change pushes below the window fails and names the window
- research-2, an element whose centre the cover test cannot reach is not called covered: In scope — A centre outside the view is not called covered
- Pairing when a label repeats and its count differs between the base and the head: In scope — A repeated label whose count changes is not paired
- A base capture taken by Hard Eng before this change has no view facts: In scope — A base capture without view facts is refused with the steps to capture it again
- A plan whose Surface is New has no base screen: In scope — A new screen needs no base capture

## Repository context

Owners: `.hooks/ui_view.py` (new): the page script part that records each measured element's box, whole-view state, cutting box and cover state; `.hooks/ui_measure.py` inserts it and adds `view` to `measured`. `.hooks/ui_regress.py` (new): pairs base and head records, compares them and reads the approved mock. `.hooks/ui_needs.py`: calls it after the drift check. `.hooks/capture_fresh.py`: `TAKING_FILES` names `ui_view.py`, so a change to it makes earlier captures stale.
Same cause: every UI check judges one picture or one record: `look`, measure findings, drift (`ui_drift.py` compares parts across pages at one commit) and the unchanged pair (`ui_proof.unchanged_problem`, which compares bytes and findings only). No owner compares a screen with itself at the base.
Single source: the measure key is `name(el)` in the measure script; the base commit is `ui_proof.merge_base`; whether a capture counts at a commit is `capture_fresh.capture_current`; the approved mock is the plan's `Proposed:` and `Mock approval:` lines (`plan_order.PROPOSED`, `plan_order.MOCK_APPROVAL`), whose Autonomous web mock is a `browser measure` capture with a record.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)

## Acceptance + steps

- [ ] A taller composer that cuts an image and its two buttons in the scrolling list fails, though the head capture has no finding → `tests/test_ui_view_browser.py::test_a_taller_composer_that_cuts_the_image_and_its_buttons_fails`
- [ ] Content cut at the base, an element that moves but stays whole, and a screen with no change all pass → `tests/test_ui_view_browser.py::test_content_already_cut_at_the_base_passes`, `tests/test_ui_view_browser.py::test_an_element_that_moves_but_stays_whole_passes`
- [ ] A screen with no change passes → `tests/test_ui_view_browser.py::test_a_screen_with_no_change_passes`
- [ ] A control that a new bar covers fails → `tests/test_ui_view_browser.py::test_a_control_that_a_new_bar_covers_fails`
- [ ] A centre outside the view is not called covered → `tests/test_ui_view_browser.py::test_a_centre_outside_the_view_is_not_called_covered`
- [ ] A button that a change pushes below the window fails and names the window → `tests/test_ui_view_browser.py::test_a_button_pushed_below_the_window_fails_and_names_the_window`
- [ ] A repeated label whose count changes is not paired → `tests/test_ui_view_browser.py::test_a_repeated_label_whose_count_changes_is_not_paired`
- [ ] The local UI proof compares a changed screen's head capture with the base capture of the same route, width, window height and steps → `tests/test_ui_regress.py::test_a_worse_head_fails_the_local_ui_proof`
- [ ] A changed screen whose head capture has no base capture is refused with the steps that take one → `tests/test_ui_regress.py::test_a_head_with_no_base_capture_is_refused_with_the_base_steps`
- [ ] A base capture without view facts is refused with the steps to capture it again → `tests/test_ui_regress.py::test_a_base_capture_without_view_facts_is_refused`
- [ ] A new screen needs no base capture → `tests/test_ui_regress.py::test_a_new_screen_needs_no_base_capture`
- [ ] A cut that the approved mock shows passes; at a width that the mock does not cover it fails and names the mock's widths → `tests/test_ui_regress.py::test_a_cut_that_the_approved_mock_shows_passes`, `tests/test_ui_regress.py::test_a_cut_at_a_width_the_mock_does_not_cover_fails`
- [ ] A new clip finding at the head is refused → `tests/test_ui_regress.py::test_a_new_clip_finding_at_the_head_is_refused`
- [ ] Rule text: the ux reference names the base capture → N/A — rule text, read by the Writing Great Skills Reader; `tests/test_skill_links.py` and `biome ci .agents/skills` run on it
- [ ] Logic: focused tests → N/A — the test files that name each changed file's path, listed with counts under Verification
- [ ] Logic: the hooks do no more work on the base's paths → N/A — `hook_work.py --base origin/develop` output under Verification
- [ ] Limits: page-script code in `.hooks/ui_view.py`, the comparison in `.hooks/ui_regress.py`, at most 3 new lines in `.hooks/ui_measure.py` → N/A — line counts under Verification
- [ ] Real projects: merged UI changes do not newly fail → N/A — sealed copies, counts under Verification
- [ ] Delivery: rebase on origin/develop after fix/capture-land merges, then the final checks, PR text and PR → N/A — delivery steps, results under Verification

## Baseline + execution

Result: Pending
Evidence: Base develop `bc1d0bf4a`.
Execution: one builder; the plan rows first, then the failing tests, then the page script, the comparison and the wiring.

## Risks + recovery

A page that scrolls as a document fails when a change pushes an element that the base showed whole below the window; the real-project run counts these cuts apart from cuts by a box. A capture taken at the base needs the app served from the base commit with the same data. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — agent tool command with no user journey; the browser tests run the real measure script in a real browser.
Real service: N/A — the change calls no outside service.

Delivery target: Merge
Delivery: Pending — required remote proof.
