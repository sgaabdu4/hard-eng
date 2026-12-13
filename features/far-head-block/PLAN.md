# A page action on the row under the title is grouped with the title

Status: Complete
Hotfix: "You build one Hard Eng HOTFIX into main. A client thread holds a PR merge until it lands" — the coordinator's brief of 12 Dec 2026 for issue #1232
Follow-up: None — the reach measure is the only reader of the page title row; the same-cause search found no other place

## Outcome + scope

A page action on the title's row, or on the first row directly after the title's block in a shared wrapper, is grouped and gets no `[far]` fact, whatever comes after that row. A control further down the page, a row in a list item, form, card or region, and a far switch or field, are still judged. Main has no title-row rule yet (develop added it for #1185), so this hotfix brings develop's title-row lines and their tests, then adds the row-below rule. Non-goals: any other reach rule, the develop line-band speed change, PRs into installed projects.
Journeys: N/A — Hard Eng has no app screens; the change is the page measure that look reads.

## Sources + coverage

Sources: issue #1232, read in full; the coordinator's hotfix brief of 12 Dec, read in full; the shared builder brief of 12 Dec, read in full; develop's #1185 title-row lines in `.hooks/ui_measure.py`, read in full
Reviewer: `challenge --local`, one first round and one closing round on the delta
Deliverables: None

- Issue #1232 problem, a page action on the meta row under the title gets a `[far]` fact: In scope — an action on the first row after the title block is grouped, with the list below it in the same wrapper
- Issue #1232 suggestion, a control further down or in a settings row is still judged: In scope — A far switch on a settings row under the title keeps its fact
- Issue #1232 text, the action beside the title already passes: In scope — actions at the right of the title row are grouped

## Repository context

Owners: `.hooks/ui_measure.py` (`pageHead`, `headRow`, `titleRow`, `underTitle`, `grouped` in the measure script).
Same cause: `titleRow` and `underTitle` are the only places that group a control with the page title; searched `.hooks` for `titleRow`, `headRow`, `pageHead` and `grouped`; no other reader. Main had none of them; develop holds the #1185 version, which needs the row-below rule when main merges into develop.
Single source: the head container → `headRow`; the page title → `pageHead`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
Hosts: the page measure runs the same in every host and in CI.

## Acceptance + steps

- [x] Regression: an action on the first row after the title block is grouped, with the list below it in the same wrapper; in the second row, or inside the first item of a list under the title, it keeps its fact → `tests/test_look_reach_browser.py::test_an_action_on_the_first_row_after_the_title_block_is_grouped_above_a_list`, fixed in `.hooks/ui_measure.py`
- [x] Regression: an action on the row directly under the title is grouped, also with a link beside the title, and as an input button; with a subtitle row between, or in its own form, card or region, it keeps its fact, and so does a far control further down → `tests/test_look_reach_browser.py::test_an_action_on_the_row_under_the_page_title_is_grouped`, fixed in `.hooks/ui_measure.py`
- [x] Regression: actions at the right of the title row are grouped; a form row and a card heading row keep their facts → `tests/test_look_reach_browser.py::test_actions_at_the_right_of_the_page_title_row_are_a_page_bar`, fixed in `.hooks/ui_measure.py`
- [x] Regression: a hidden heading before the shown title is not the page title → `tests/test_look_reach_browser.py::test_a_hidden_heading_before_the_shown_page_title_is_not_the_page_title`, fixed in `.hooks/ui_measure.py`
- [x] Regression: A far switch on a settings row under the title keeps its fact, with the title directly in `main`, in a plain wrapper that holds the list, or in a wrapper with a single row → `tests/test_look_reach_browser.py::test_a_far_switch_on_a_settings_row_under_the_page_title_is_still_far`, fixed in `.hooks/ui_measure.py`
- [x] Regression: a logo heading in the app header is not the page title → `tests/test_look_reach_browser.py::test_a_logo_heading_in_the_app_header_is_not_the_page_title`, fixed in `.hooks/ui_measure.py`
- [x] The existing reach rows keep their result: a row under a bare title, page bars and named selects under a bare title → `tests/test_look_reach_browser.py::test_the_measure_records_the_gap_and_row_of_a_control_and_its_text`, `tests/test_look_reach_browser.py::test_a_control_in_a_sticky_or_wide_page_bar_or_a_control_group_has_no_reach_fact`, `tests/test_look_reach_browser.py::test_a_native_select_is_named_by_its_label_and_not_by_its_options`

## Baseline + execution

Result: Passed
Evidence: on main's code the red commit's tests fail (4 failed, 6 passed in `tests/test_look_reach_browser.py`); the settings-list case passes on main, so it guards the rule rather than proving the bug
Execution: one builder in this worktree: the plan, then the failing tests, then the fix; review through `challenge`, one first round and one closing round on the delta.

## Risks + recovery

- A far plain button on the first row after a title in a shared wrapper is grouped even when that row is a content row; switches, fields, list items, forms, cards and regions stay judged. Recovery: revert the hotfix.

Review declined: .hooks/ui_measure.py:762 .hooks/ui_measure.py:763 the page title search misses `role=banner` and `role=main` :: these lines are develop's #1185 lines, ported unchanged; #1232 is the row-below rule, and both roles on a page head are rare.
Review declined: .hooks/ui_measure.py:767 a picture or chart row between the title and the meta row does not count as a row between :: a head with a picture between the title and its count row is rare; text and control rows count.
Review declined: .hooks/ui_measure.py:770 the control box map is built on pages with no title and for toolbar controls :: it is one box read per control after layout, which the reach loop already did for each named control; no result changes.
Review declined: .hooks/ui_measure.py:774 a count that wraps in a narrow column beside a top-aligned action reads as a lower row :: a head count is short and sits on one line; a wrapped count beside a top-aligned action is rare.
Review declined: .hooks/ui_measure.py:774 an open dropdown below the meta row adds a lower row :: the measure reads the page in its settled state, and a capture with an open menu in the head is a different, rare state.
Review declined: .hooks/ui_measure.py:771 a labelled section that holds the count and the action inside the page header keeps the action far :: a labelled section for a one-row count in the head is rare; a section that does not hold the title is a card boundary, as the issue asks.
Review declined: .hooks/plan_order.py:288 .hooks/ui_proof.py:114 .hooks/native_ui.py:116 .hooks/flutter_screens.py:74 .hooks/flutter_screens.py:92 .hooks/flutter_screens.py:87 points on the mock order, screen proof and widget guideline checks :: this branch does not change these files; they came from main's #1236 hotfix through the rebase, so its own follow-up owns them.
Review declined: .hooks/turn_rules.py:429 a cited session can clear a skip the user declined :: this branch does not change this file; it came from main's #1246 hotfix through the rebase, so that hotfix's follow-up owns it.
Review declined: .hooks/ui_measure.py:768 a heading stretched beside a column of stacked rows overlaps them all :: this is develop's #1185 title-row overlap, ported unchanged; a stretched heading beside stacked action rows is rare.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: `tests/test_look_reach_browser.py`, `tests/test_look_reach.py` and `tests/test_look_decision_placement.py` 34 passed; `tests/test_look_decision_reach.py`, `tests/test_ui_quality.py`, `tests/test_ui_shape_browser.py` and `tests/test_ui_text_rows.py` 98 passed before the review fixes; at the final rule the reach set 35 passed; hook work against main 5623dc7 on cite-or-die at the first-row rule (f1503fa), before the closing-round fixes to the same function: pre-push, session and guard "counts head <= base: yes", stop found nothing to check; the rebase onto main 261c178 left `.hooks/ui_measure.py` unchanged; Semgrep `performance.yaml` 0 findings on `.hooks/ui_measure.py`; ruff, ruff format and pyrefly clean on the changed files; Complete against main passed every gate it ran, and CI runs tests, performance and security
E2E: N/A — page measure; the tests run the real measure in a real browser.
Real service: N/A — the measure reads a local page and calls no service.
AI calls: N/A — no AI or paid-media call.
Retro: main lacked develop's #1185 title-row rule, so the issue's "already passes" case also failed on main; the ported tests now guard it on both branches

Delivery target: Merge
Delivery: Pending — required remote proof.
Closes #1232
