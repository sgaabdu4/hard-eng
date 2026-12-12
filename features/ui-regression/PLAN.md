# A change that makes a screen worse fails: base and head geometry of each changed screen

Status: Complete

## Outcome + scope

Each check judged the After screen alone, so a change that cut content out of view passed (#1184). Now each capture records, for each element that it measures, its box, whether the viewport and every clipping box show it whole, and whether another element covers its centre. The local UI proof compares each changed screen's head capture with a capture of the same route taken at the merge base, at the same width, window height and steps. It fails an element present on both sides that the base shows whole and the head cuts, or that the base leaves uncovered and the head covers, unless the plan's approved mock shows the same state. Non-goals: #925's Ready-stage measure, its Baseline list, its repair line and its cache (Later); the #1088 items (Later); density signals that need a threshold (Later).
Journeys: N/A — no product user journey; these are agent tool commands and page measures.

## Sources + coverage

Sources: owner message 1 (the task brief, word for word in the scratch `owner-messages.txt`), read in full; hard-eng issue #1184, read in full; hard-eng issue #925, read in full; hard-eng issue #1088 with its two comments, read in full; the research notes `research-1-metrics.md` and `research-2-before-after.md`, read in full
Reviewer: a second reader (a separate agent) read only the six sources and this plan, in one round: 4 source items with no row, 8 rows with a wrong status or line, 4 acceptance lines with no source (plus 1 borderline), 1 contradicted claim, 0 private names. Fixed: rows for the research steps left out, the density signals, the #1088 row cue and #925 Acceptance 1 and 2; rule 2 (c) In scope; the incident line names both boxes and the window; rows for same data, the measure key, the near misses, no skip marker, the plan shape and the no-model rule; the #925 Acceptance 3 reason; Proposal rows for the cover, repeated label, old base capture and new screen lines; the rule text line removed, as no skill text changes; the research credit and the capture-land claims; the delivery trigger is the task owner's word. Declined: none.
Deliverables: None

- Owner message 1, rule 1, and #1184 Mechanism, measure each changed screen at the base and at the head at the same viewports with the same data, and match elements by their measure key: In scope — The local UI proof compares a changed screen's head capture with the base capture of the same route, width, window height and steps, and pairs elements by their measure key
- Owner message 1, the same data on both sides: In scope — A changed screen whose head capture has no base capture is refused with the steps that take one from the base commit with the same data
- Owner message 1, rule 2 (a), and #1184 Mechanism 1, fully visible at the base and not fully visible at the head: In scope — A two-pane screen whose taller composer cuts an image and its two buttons in the scrolling list fails and names the element, both boxes and the window, though develop's checks find nothing on it
- Owner message 1, rule 2 (b), and #1184 Mechanism 2, not covered at the base and covered at the head: In scope — A control that a new bar covers fails
- Owner message 1, rule 2 (c), and #1184 Mechanism 3, newly flagged by `clipped-control` or `clipped-chrome`: In scope — A new clip finding at the head is refused
- Owner message 1, rule 3, and #1184 Proof needed 3, the failure names the element, both boxes and the viewport: In scope — A two-pane screen whose taller composer cuts an image and its two buttons in the scrolling list fails and names the element, both boxes and the window, though develop's checks find nothing on it
- Owner message 1, rule 4, and #1184 Proof needed 4, an intended move or removal shown in the approved mock passes, with the record plans use today: In scope — A cut that the approved mock shows passes; at a width that the mock does not cover it fails and names the mock's widths
- Owner message 1, rule 5, a screen with no geometry change needs no further work, so nothing slower for unchanged screens: In scope — A screen with no change passes, with no step past the comparison of its two records
- Owner message 1, the rule has no model call and no threshold: In scope — Logic: the comparison makes no model call and reads no threshold
- Owner message 1, constraint, new page-script code and the comparison in new modules to keep conflicts with fix/capture-land small: In scope — Limits: page-script code in `.hooks/ui_view.py`, the comparison in `.hooks/ui_regress.py`, at most 3 new lines in `.hooks/ui_measure.py`
- Owner message 1, constraint, do not push until the task owner says fix/capture-land merged, then rebase: In scope — Delivery: rebase on origin/develop after the task owner says fix/capture-land merged, then the final checks, PR text and PR
- Owner message 1, constraint, measure code runs in capture runs, not in hooks; run hook_work at the end: In scope — Logic: the hooks do no more work on the base's paths
- Owner message 1, constraint, tests first with a two-pane incident fixture that develop's checks pass: In scope — A two-pane screen whose taller composer cuts an image and its two buttons in the scrolling list fails and names the element, both boxes and the window, though develop's checks find nothing on it
- Owner message 1, constraint, near miss: content that was already out of view at the base: In scope — Content cut at the base passes
- Owner message 1, constraint, near miss: an element that moved but stays fully visible: In scope — An element that moves but stays whole passes
- Owner message 1, constraint, near miss: a screen with no change: In scope — A screen with no change passes, with no step past the comparison of its two records
- Owner message 1, constraint, search tests/ for each changed file's path and run every hit; no skip marker: In scope — Logic: focused tests, with no skip marker
- Owner message 1, constraint, and #1184 Proof needed 2, merged UI changes in real projects do not newly fail, with the count of screens compared: In scope — Real projects: merged UI changes compared, with the count and each new failure and its cause
- Owner message 1, constraint, the compact plan with its delivery lines and one second reader; a Writing Great Skills Reader only if rule text changes: In scope — Plan: compact, with the delivery lines, one second reader and no rule text change
- Owner message 1, constraint, the final checks started together, pr-text, push over HTTPS, `gh pr create` into develop, no watch or merge: In scope — Delivery: rebase on origin/develop after the task owner says fix/capture-land merged, then the final checks, PR text and PR
- Owner message 2, one first review round and one closing round on the delta; fix only findings a real project or run can reach; decline the rest in the plan: In scope — Review: one first round and one closing round, with declines in the plan
- Owner message 2, review round 1 findings that a real run can reach, a picture drawn as an inline chart and a fixed control inside a moved clipping panel: In scope — An inline chart, and a fixed button inside a moved clipping panel, fail when the head cuts them
- Owner message 1, #925 in scope as far as #1184 needs a base measurement: In scope — A changed screen whose head capture has no base capture is refused with the steps that take one from the base commit with the same data
- #925 Fix, the Ready check measures the plan's route group at the base and lists every finding in the Baseline; a plan with base findings is Ready only when Acceptance names their repair: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the base capture that this plan adds is the measure that #925 can read
- #925 Acceptance 1, a plan for a route with old findings at the base fails Ready and lists them, and passes with a repair line: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); part of the Ready-stage measure
- #925 Acceptance 2, a route with no findings at the base passes Ready with no new line: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); part of the Ready-stage measure
- #925 Acceptance 3, the base measure is cached by base commit and route group, so a repeat Ready check takes no new capture: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); part of the Ready-stage measure, which this plan does not build
- #1088 Problem 1 and its second comment, a short scroll box, nested scroll areas and a last item out of reach: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the fix/capture-land branch holds `tests/test_ui_scroll_box.py`; the incident fixture keeps its list over half the window, so that rule does not fire on it
- #1088 first comment, rows that open a detail pane show no cue: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the fix/capture-land branch holds `tests/test_ui_row_cue.py`
- #1088 Problem 2, captures show only the light data state: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); not a geometry comparison
- #1184 Research and the research notes, vision models and aesthetic scores are weak judges of this change; paired DOM geometry catches it: In scope — A two-pane screen whose taller composer cuts an image and its two buttons in the scrolling list fails and names the element, both boxes and the window, though develop's checks find nothing on it
- research-2 recommended pipeline step 1, a control pushed out of the first screen fails: In scope — A button that a change pushes below the window fails and names the window
- research-1 item 1 and the research-2 signals, a list that gets shorter without a cut, a primary action that moves region, fewer rows in the first screen: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); owner message 1 fails only cut and covered elements, with no threshold, and these signals need one
- research-2 pipeline steps 2 to 6 and research-1 items 2 to 7 (density thresholds, pixel diff, model judges, a person, the single-image look): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); owner message 1 rules out a model call and a threshold; the look step stays as it is
- An element whose centre the cover test cannot reach: Proposal — it is not called covered, so the cover rule makes no claim that elementFromPoint cannot check; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- A label that repeats with a different count at the base and the head: Proposal — that label is not paired, since an index pair would compare different elements after a row is added; labels with equal counts still pair; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- A base capture taken by Hard Eng before this change has no view facts: Proposal — it is refused with the steps to capture it again, so the rule never passes for want of facts; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- A plan whose Surface is New has no base screen; a Mock surface applied to an existing route still has one: Proposal — a New surface needs no base capture, and a Mock surface does, since a real redesign used Mock for existing routes; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)

## Repository context

Owners: `.hooks/ui_view.py` (new): the page script part that records each measured element's box, whole-view state, cutting box and cover state; `.hooks/ui_measure.py` inserts it and adds `view` to `measured`. `.hooks/ui_regress.py` (new): pairs base and head records, compares them and reads the approved mock. `.hooks/ui_needs.py`: calls it after the drift check. `.hooks/capture_fresh.py`: `TAKING_FILES` names `ui_view.py`, so a change to it makes earlier captures stale.
Same cause: every UI check judges one picture or one record: `look`, measure findings, drift (`ui_drift.py` compares parts across pages at one commit) and the unchanged pair (`ui_proof.unchanged_problem`, which compares bytes and findings only). No owner compares a screen with itself at the base.
Single source: the measure key is `name(el)` in the measure script; the base commit is `plans.default_branch_point`; whether a capture counts at a commit is `capture_fresh.capture_current`; the approved mock is the plan's `Proposed:` and `Mock approval:` lines (`plan_order.PROPOSED`, `plan_order.MOCK_APPROVAL`), whose Autonomous web mock is a `browser measure` capture with a record.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)

## Acceptance + steps

- [x] A two-pane screen whose taller composer cuts an image and its two buttons in the scrolling list fails and names the element, both boxes and the window, though develop's checks find nothing on it → `tests/test_ui_view_browser.py::test_a_taller_composer_that_cuts_the_image_and_its_buttons_fails`
- [x] Content cut at the base passes → `tests/test_ui_view_browser.py::test_content_already_cut_at_the_base_passes`
- [x] An element that moves but stays whole passes → `tests/test_ui_view_browser.py::test_an_element_that_moves_but_stays_whole_passes`
- [x] A screen with no change passes, with no step past the comparison of its two records → `tests/test_ui_view_browser.py::test_a_screen_with_no_change_passes`
- [x] A control that a new bar covers fails → `tests/test_ui_view_browser.py::test_a_control_that_a_new_bar_covers_fails`
- [x] A centre outside the view is not called covered → `tests/test_ui_view_browser.py::test_a_centre_outside_the_view_is_not_called_covered`
- [x] A button that a change pushes below the window fails and names the window → `tests/test_ui_view_browser.py::test_a_button_pushed_below_the_window_fails_and_names_the_window`
- [x] A repeated label whose count changes is not paired → `tests/test_ui_view_browser.py::test_a_repeated_label_whose_count_changes_is_not_paired`
- [x] An inline chart, and a fixed button inside a moved clipping panel, fail when the head cuts them → `tests/test_ui_view_browser.py::test_an_inline_chart_that_the_list_cuts_fails`, `tests/test_ui_view_browser.py::test_a_fixed_button_inside_a_moved_clipping_panel_fails`
- [x] The local UI proof compares a changed screen's head capture with the base capture of the same route, width, window height and steps, and pairs elements by their measure key → `tests/test_ui_regress.py::test_a_worse_head_fails_the_local_ui_proof`, `tests/test_ui_regress.py::test_every_clean_capture_set_of_a_route_group_is_compared`, `tests/test_ui_regress.py::test_the_base_capture_named_for_the_head_set_wins_over_a_newer_one`, `tests/test_ui_regress.py::test_a_local_base_branch_with_no_remote_ref_still_compares`
- [x] A changed screen whose head capture has no base capture is refused with the steps that take one from the base commit with the same data → `tests/test_ui_regress.py::test_a_head_with_no_base_capture_is_refused_with_the_base_steps`, `tests/test_ui_regress.py::test_a_head_taken_after_steps_gets_the_measure_steps_for_its_base`
- [x] A base capture without view facts is refused with the steps to capture it again → `tests/test_ui_regress.py::test_a_base_capture_without_view_facts_is_refused`
- [x] A new screen needs no base capture → `tests/test_ui_regress.py::test_a_new_screen_needs_no_base_capture`, `tests/test_ui_regress.py::test_a_mock_surface_of_an_existing_route_still_needs_a_base_capture`
- [x] A cut that the approved mock shows passes; at a width that the mock does not cover it fails and names the mock's widths → `tests/test_ui_regress.py::test_a_cut_that_the_approved_mock_shows_passes`, `tests/test_ui_regress.py::test_a_cut_at_a_width_the_mock_does_not_cover_fails`, `tests/test_ui_regress.py::test_a_responsive_mock_covers_each_width_of_its_capture_set`, `tests/test_ui_regress.py::test_a_mock_of_another_route_does_not_pass_a_cut`, `tests/test_ui_regress.py::test_a_cut_that_the_mock_shows_does_not_hide_a_new_cover`
- [x] A new clip finding at the head is refused → `tests/test_ui_regress.py::test_a_new_clip_finding_at_the_head_is_refused`
- [x] Logic: the comparison makes no model call and reads no threshold → N/A — code reading of `.hooks/ui_view.py` and `.hooks/ui_regress.py`, recorded under Verification
- [x] Logic: focused tests, with no skip marker → N/A — the test files that name each changed file's path, listed with counts under Verification
- [x] Logic: the hooks do no more work on the base's paths → N/A — `hook_work.py --base origin/develop` output under Verification
- [x] Limits: page-script code in `.hooks/ui_view.py`, the comparison in `.hooks/ui_regress.py`, at most 3 new lines in `.hooks/ui_measure.py` → N/A — line counts under Verification
- [x] Real projects: merged UI changes compared, with the count and each new failure and its cause → N/A — sealed copies, counts under Verification
- [x] Plan: compact, with the delivery lines, one second reader and no rule text change → N/A — this file; the refusal text gives the base steps, so no skill text changes
- [x] Review: one first round and one closing round, with declines in the plan → N/A — `challenge --local` results under Verification
- [x] Delivery: rebase on origin/develop after the task owner says fix/capture-land merged, then the final checks, PR text and PR → N/A — delivery steps, results under Verification

## Baseline + execution

Result: Passed
Evidence: Base develop `bc1d0bf4a`, in a clean detached checkout: the 37 test files that name `ui_measure`, `ui_needs` or `capture_fresh` gave 937 passed in 531 s. On the base measure script, the incident's base and head pages (`tests/view_pages.py`) each gave 0 findings.
Execution: one builder; the plan rows first, then the failing tests, then the page script, the comparison and the wiring.

## Risks + recovery

A page that scrolls as a document fails when a change pushes an element that the base showed whole below the window; the real-project run counts these cuts apart from cuts by a box. A capture taken at the base needs the app served from the base commit with the same data. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Red then green: on base code, 12 of the 15 first new tests failed (the 3 that passed are the new-screen and mock near misses and the clip refusal that develop already makes); all 15 pass on the branch. The Mock surface test failed on the first build and passes after the New-only skip. Review round 1: the 10 new or changed tests failed on the code of `4827d0eb8` and pass after the fix. The closing review, the Complete check and hook work run on this head; their results are in the PR text.
Real projects: sealed clones (no remote) of 5 installed web projects. For 5 merged screen commits each, the parent and the commit were served with the project's own dev server and captured at 390, 768 and 1280 px with the head measure script; then each route and width was compared. One project serves error pages without its backend secrets, so it gave no pair. In the other 4, 120 pairs ran and 102 were compared (in one project the 2 oldest commits did not serve), and 77 of those had changed pictures. 3 commits gave lines, all window cuts, none a cut by a box: (1) a currency picker commit made a control 343 px wide at x 76 on a 390 px page, so the window cut it; no existing finding caught it, and the project fixed it 6 commits later in a commit named for that fault; true. (2) A hero card grew 52 px, so a small pill in a stat picture left the first screen at 768 px; true by the rule, low impact. (3) A full redesign moved the main buttons below the first screen at 390 and 768 px (9 lines); true by the rule; its plan says `Surface: Mock` for existing routes, which first skipped the comparison, so the rule now skips only New, and this intended redesign passes once its approved mock is a `browser measure` capture at each width that changes. So 2 merged changes would newly fail, both true by the rule, and 1 more needs its mock at each width. Recount after the rebase on develop `6e3f195a8`, whose measure key reads the first characters differently, with the final comparison and view script: 120 pairs ran and 90 were compared (a capture that timed out under machine load and 3 commits that did not serve left 30 out); the lines are the same true ones: the currency control (1) and the redesign (9); the hero commit did not serve this time, so its 1 line was not rechecked.
Review: round 1 (`challenge --local` on `4827d0eb8`, 20 findings). Fixed with a failing test first: every clean capture set of a route group is compared; the base is the default branch point, with a refusal when it is unknown; the base capture named for the head set wins; the base steps keep the head's measure steps and its saved state, and say to rebase when the base's Hard Eng is older; a responsive mock covers each width of its capture set; the mock must show the same route; cut and cover are judged apart; the mock is read only when lines exist; a fixed or absolute element finds its clipping box through transform, filter, perspective, contain and will-change; an inline chart counts as a picture; this plan's real-project line names the new failures. Declined: the `Review declined:` lines below.
Review declined: .hooks/ui_regress.py:157 a prototype capture can stand in for the base capture :: `capture_current` refuses a dirty capture or one whose screen files changed, so a prototype on the base commit does not count
Review declined: .hooks/ui_regress.py:257 a head capture without view facts is skipped :: a capture taken before this change is stale, since `TAKING_FILES` names `ui_view.py`
Review declined: .hooks/ui_regress.py:121 two tabs with the same verbs pair as one screen :: the base capture named for the head's capture set wins, so tabs captured under their own names pair correctly
Review declined: .hooks/ui_view.py:27 a scroll panel moved by a transform clips at its untransformed height :: no real project or run reached it
Review declined: .hooks/ui_view.py:43 a clip-path inset cuts an element that the view calls whole :: no real project or run reached it, and captures wait for animations to settle
Review declined: .hooks/ui_view.py:43 the 1 px cut tolerance hides a 1 px cut :: it absorbs sub-pixel noise and is the same at both sides
Review declined: .hooks/ui_view.py:45 the centre of an inline element comes from its first line box :: the box centre can fall between lines
Review declined: .hooks/ui_view.py:49 an overlay with pointer-events none is not a cover :: owner rule 2 (b) defines cover by elementFromPoint
Review declined: .hooks/ui_view.py:68 the `view_script` wrapper returns a constant :: the taking-files test sees a module only through a called function
Review declined: tests/test_capture_freshness.py:668 the test switches the checkout under an imported module :: it is test-only and passes
E2E: N/A — agent tool command with no user journey; the browser tests run the real measure script in a real browser.
Real service: N/A — the change calls no outside service.

Retro: (1) Mechanical, the types gate refused an untyped empty list and the complexity gate a function at 11 → the quick and static gates of HE Build, which caught both before any push; no new check. (2) Judgement, review round 1 found 11 reachable faults → each has a failing test first, such as `tests/test_ui_regress.py::test_every_clean_capture_set_of_a_route_group_is_compared`; the review method is unchanged. (3) Mechanical, a Mock surface plan skipped the comparison, found by the real-project run → `tests/test_ui_regress.py::test_a_mock_surface_of_an_existing_route_still_needs_a_base_capture`. (4) Outside cause, shard tests failed under an ad hoc test command without the coverage plugin → None — the project's own `uv run` passes them; the run used the wrong environment.

Delivery target: Merge
Delivery: Pending — required remote proof.
