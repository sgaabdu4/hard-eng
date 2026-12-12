# A page action on the row under the title is grouped with the title

Status: Ready
Hotfix: "You build one Hard Eng HOTFIX into main. A client thread holds a PR merge until it lands" — the coordinator's brief of 12 Dec 2026 for issue #1232
Follow-up: None — the reach measure is the only reader of the page title row; the same-cause search found no other place

## Outcome + scope

A control in the page head container, on the title's row or on the row directly under it with no other row between, is grouped and gets no `[far]` fact. A control further down the page, or a far switch in a settings row with no head wrapper, is still judged. Main has no title-row rule yet (develop added it for #1185), so this hotfix brings develop's title-row lines and their tests, then adds the row-below rule. Non-goals: any other reach rule, the develop line-band speed change, PRs into installed projects.
Journeys: N/A — Hard Eng has no app screens; the change is the page measure that look reads.

## Sources + coverage

Sources: issue #1232, read in full; the coordinator's hotfix brief of 12 Dec, read in full; the shared builder brief of 12 Dec, read in full; develop's #1185 title-row lines in `.hooks/ui_measure.py`, read in full
Reviewer: `challenge --local`, one first round and one closing round on the delta
Deliverables: None

- Issue #1232 problem, a page action on the meta row under the title gets a `[far]` fact: In scope — it is grouped when the title and that row share a head wrapper
- Issue #1232 suggestion, a control further down or in a settings row is still judged: In scope — a far switch on the first row under a bare title, and an action two rows under the title, keep their facts
- Issue #1232 text, the action beside the title already passes: In scope — main lacks that rule, so the hotfix ports develop's #1185 lines and tests unchanged

## Repository context

Owners: `.hooks/ui_measure.py` (`pageHead`, `headRow`, `titleRow`, `grouped` in the measure script).
Same cause: `titleRow` is the only place that groups a control with the page title; searched `.hooks` for `titleRow`, `headRow`, `pageHead` and `grouped`; no other reader. Main had none of them; develop holds the #1185 version, which needs the row-below rule when main merges into develop.
Single source: the head container → `headRow`; the page title → `pageHead`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
Hosts: the page measure runs the same in every host and in CI.

## Acceptance + steps

- [ ] Regression: in a head wrapper, an action on the row directly under the title is grouped, while an action two rows under the title and a far control further down keep their facts → `tests/test_look_reach_browser.py::test_an_action_on_the_row_under_the_page_title_is_grouped`, fixed in `.hooks/ui_measure.py`
- [ ] Regression: actions at the right of the title row are grouped; a form row and a card heading row keep their facts → `tests/test_look_reach_browser.py::test_actions_at_the_right_of_the_page_title_row_are_a_page_bar`, fixed in `.hooks/ui_measure.py`
- [ ] Regression: a hidden heading before the shown title is not the page title → `tests/test_look_reach_browser.py::test_a_hidden_heading_before_the_shown_page_title_is_not_the_page_title`, fixed in `.hooks/ui_measure.py`
- [ ] A far switch on the first row under a title with no head wrapper keeps its fact → `tests/test_look_reach_browser.py::test_a_far_switch_on_the_row_under_a_bare_page_title_is_still_far`
- [ ] Regression: a logo heading in the app header is not the page title → `tests/test_look_reach_browser.py::test_a_logo_heading_in_the_app_header_is_not_the_page_title`, fixed in `.hooks/ui_measure.py`
- [ ] The existing reach, bar and select rows keep their result → `tests/test_look_reach_browser.py`, `tests/test_look_reach.py`, `tests/test_look_decision_placement.py`

## Baseline + execution

Result: Pending
Evidence: Pending
Execution: one builder in this worktree: the plan, then the failing tests, then the fix; review through `challenge`, one first round and one closing round on the delta.

## Risks + recovery

- A settings page whose title and first row share a plain wrapper would group that row's control. Recovery: revert the hotfix.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — page measure; the tests run the real measure in a real browser.
Real service: N/A — the measure reads a local page and calls no service.
AI calls: N/A — no AI or paid-media call.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
Closes #1232
