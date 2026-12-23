# Backlog batch 85: motion that keeps moving, placeholders and remounts below `main`, and spinners beside a shared skeleton part (#1024, #1022, #1201)

Status: Draft

## Outcome + scope

`browser measure` finds movement that keeps on under reduced motion, a side bar, tab list or tab panel that is made again, and a placeholder in one section or tab panel; the loading rule names the project's shared skeleton part and finds a spinner beside it. Non-goals: the interaction and long-frame timing of #1023, realistic table data, and new rule text.
Journeys: N/A — check code of Hard Eng changes; no app screen or message flow changes.

## Sources + coverage

Sources: the batch 85 brief of 23 Dec 2026, read in full; the shared builder rules of 23 Dec 2026, read in full; issue #1024, read in full; issue #1022, read in full; issue #1201 with its five comments, read in full; issue #1023 with its comment, read in full
Reviewer: Pending
Deliverables: None

- #1024 reduced motion, "report any transform, translate, scale or rotate run that is still on": In scope — an animation that no `DESIGN.md` declares and that still moves under reduced motion is a `motion-limits` finding
- #1024, "Report script-driven frame animations as \"not checked\".": In scope — motion that script drives is reported as not checked
- #1024 keyframe properties and entry motion of overlays: In scope — the parts of #1024 that the base already has stay as before
- #1024, "one emulation call and one pass per capture. Time it.": In scope — the time of a measure is recorded before and after
- #1022, "Add `aside` and `[role=tablist]` to the bars": In scope — an aside or a tab list that goes away and comes back is a `frame-remount`
- #1022, the share of the nearest `[role=tabpanel]`, `section` or `article` of the used control: In scope — a placeholder in one section or tab panel of a long `main` is a `page-loading`
- #1022, "A placeholder passes on the first visit to a new route part below a kept layout": In scope — a new route part is quiet on its first visit, and an in-page tab is not
- #1022, "Fail when the first node is no longer connected.": In scope — a tab panel that is made again on the way back is a `frame-remount`
- #1022, "A drop with no recovery (a filter that really empties a list) passes.": In scope — a list that only empties is quiet
- #1022 unmarked placeholders by drop and recovery on `main`: In scope — the parts of #1022 that the base already has stay as before
- #1022, "Keep each per-frame step O(changed nodes), and time the hold script before and after.": Proposal — the frame log reads only the used section or panel on each frame, after a press, so its cost follows that part and not the changed nodes; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- #1022, "Report \"not checked\" for tab lists with no ARIA roles.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1201, a finding on a skeleton "names it as a skeleton and gives the fix": In scope — an endless finding on a skeleton says that it is a skeleton and gives the fix
- #1201, "A spinner animation in UI source of a project with a shared skeleton part is a finding": In scope — a spinner outside a button, in a project with a shared skeleton part, is a loading finding
- #1201, "The loading rule's refusal names the project's shared skeleton part by its file and name.": In scope — the loading refusal names the shared skeleton part by its name and file
- #1201 source rules, loading, empty and error states, and the early shell: In scope — the parts of #1201 that the base already has stay as before
- #1201 check 4, realistic long table data: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1201, which spinner counts: Proposal — a spinner in a button or in a file named `…button` or `…spinner` is the state of an action or the spinner's own part and is quiet; a spinner in a stylesheet alone is not read; the drag rule keeps its spinner exemption, because it only asks for a video; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- #1201 rule 3 and check 2, a build-time shell for each route, and check 3, a throttled E2E check of each route: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1201, "only on parts that change", and the shared part named before an agent writes a brief or a plan: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1023, interaction-slow and long-frame: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1023 pressed-shift and hidden-size: In scope — the parts of #1023 that the base already has stay as before

## Repository context

Owners: `.hooks/ui_motion.py` (the motion page script and the reduced pass); `.hooks/ui_flash.py` (the frame log and its findings); `.hooks/ui_loading.py` (the loading rule); `.hooks/browser.py` and `.hooks/ui_measure.py` (one line each passes the reduced pass and the note); `.hooks/look_facts.py` and `.hooks/look_records.py` (the "not checked" lines); `.hooks/whole_project.py` (the header of the UI findings).
Same cause: the reduced pass of `e553a48bf` judged only declared animations (helped, too narrow); the drop and recovery run of the frame log judged only `main` (helped, too narrow). Other places searched: `BARS` of `ui_measure` is the page-bar rule, not the frame log, and stays; `_without_spinners` of `ui_drag` only decides whether a change needs a video.
Single source: the endless allowance, the reduced pass and the frame log each have one owner above; the loading refusal stays the one owner of loading findings; no rule or constant is copied.

## Decisions + authorization

Blockers: a second reader has not read this plan. The builder of this batch has no tool that starts a subagent, and the headless `claude` command is not signed in there. A reader reads the sources and this plan, the builder repairs the findings, and then the plan is Ready.
Handoff: Clarification
Authority: Autonomous — the owner's handover prompt of 23 Dec 2026 orders the batch: "Decide design questions yourself."
Decision: the added words of a loading refusal go in the header of the UI findings, not in a finding line. `hard-eng.debt.json` keys a finding by its line, so a changed line would turn each recorded loading finding into a new one.
Decision: "not checked" for script motion is read from two facts that need no new page hook: a running Web Animation that moves, and an inline movement value that changes within 100 ms.
Decision: #1023 is left out. The issue's comment asks for a fixed CPU slowdown and one repeat. `agent-browser` 0.45.1 has no CPU throttle, a repeat would press the control a second time, and a wall-clock limit fails for load.

## Acceptance + steps

- [ ] Regression: an animation that no `DESIGN.md` declares and that still moves under reduced motion is a `motion-limits` finding; one that stops, fades, is paused, is short, has no movement or sits in a status region is quiet → `tests/test_ui_motion_browser.py::test_an_undeclared_animation_that_keeps_moving_under_reduced_motion_is_found`; fixed files `.hooks/ui_motion.py`, `.hooks/browser.py` and `.hooks/ui_measure.py`
- [ ] Logic: motion that script drives is reported as not checked in the facts of the image and in the verdict; still inline values, a finished animation, CSS animations and a status region are quiet → `tests/test_ui_motion_browser.py::test_motion_that_script_drives_is_reported_as_not_checked`
- [ ] Regression: an aside or a tab list that goes away and comes back is a `frame-remount`; an aside in content and a tab list in a dialog are quiet → `tests/test_ui_flash_guards.py::test_a_side_bar_or_a_tab_list_that_goes_away_and_comes_back_is_a_frame_remount`; fixed file `.hooks/ui_flash.py`
- [ ] Regression: a placeholder in one section or tab panel of a long `main` is a `page-loading`; kept rows, a list that only empties and a new route part are quiet → `tests/test_ui_flash_guards.py::test_a_section_that_shows_a_placeholder_inside_a_long_main_is_a_page_loading` and `tests/test_ui_flash_guards.py::test_a_tab_panel_is_judged_on_its_own_and_kept_on_the_way_back`; fixed file `.hooks/ui_flash.py`
- [ ] Logic: a tab panel that is made again on the way back is a `frame-remount`; a first visit, a panel kept hidden and one shared panel are quiet; a new route part is quiet on its first visit, and an in-page tab is not → `tests/test_ui_flash_guards.py::test_a_tab_panel_is_judged_on_its_own_and_kept_on_the_way_back`
- [ ] Regression: an endless finding on a skeleton says that it is a skeleton and gives the fix; a small dot, a pulse with text and a spinner get no such words → `tests/test_ui_motion_browser.py::test_an_endless_finding_on_a_skeleton_names_it_and_gives_the_fix`; fixed file `.hooks/ui_motion.py`
- [ ] Regression: a spinner outside a button, in a project with a shared skeleton part, is a loading finding → `tests/test_ui_loading.py::test_a_spinner_is_found_outside_a_button_where_a_shared_skeleton_part_exists`; fixed file `.hooks/ui_loading.py`
- [ ] Logic: a project with no shared skeleton part gets no spinner finding → `tests/test_ui_loading.py::test_a_spinner_is_not_found_in_a_project_with_no_shared_skeleton_part`
- [ ] Regression: the loading refusal names the shared skeleton part by its name and file → `tests/test_ui_loading.py::test_the_loading_refusal_names_the_shared_skeleton_part_and_its_file`; fixed files `.hooks/ui_loading.py` and `.hooks/whole_project.py`
- [ ] Logic: recorded loading findings stay old when a shared skeleton part appears → `tests/test_ui_loading.py::test_recorded_loading_findings_stay_old_when_a_shared_skeleton_part_appears`
- [ ] Logic: the parts of #1024 that the base already has stay as before → `tests/test_ui_motion_browser.py::test_a_keyframe_animation_of_a_layout_property_is_found` and `tests/test_ui_motion_browser.py::test_an_overlay_that_appears_with_no_motion_is_found` (both exist, no change)
- [ ] Logic: the parts of #1022 that the base already has stay as before → `tests/test_ui_flash_guards.py::test_unmarked_placeholder_counts_by_text_drop_and_recovery` (exists, no change)
- [ ] Logic: the parts of #1201 that the base already has stay as before → `tests/test_ui_loading.py::test_loading_branch_keeps_static_frame` (exists, no change)
- [ ] Logic: the parts of #1023 that the base already has stay as before: no file of those two rules changes its judge → N/A — no change to those rules; their tests run with the changed files
- [ ] Stated: the time of a measure is recorded before and after → N/A — a time is not a pass or fail; the numbers are in Verification

## Baseline + execution

Result: Passed
Evidence: On the branch point, `uv run --no-sync pytest -n 2 -q` of `tests/test_ui_motion_browser.py`, `tests/test_ui_flash_guards.py` and `tests/test_ui_loading.py` gave 95 passed, exit 0.
Execution: One builder; all failing tests first, then #1024, #1022 and #1201. The review runs through `challenge`.

## Risks + recovery

- Limit: a tab library that unmounts hidden panels by default now gets a `frame-remount` on a revisit. The fix is its keep-mounted option.
- Limit: a success text that replaces a section for a moment and then gives way to the form again reads as a placeholder, as it already does for `main`.
- Limit: "not checked" for script motion reads inline values and Web Animations. A canvas, a changed attribute or a script that moves `left` or `top` is not seen.
- Recovery: revert the commits of this branch.

## ux_reference

N/A — no screen changes; the change is check code.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey; each rule is proved by tests on pages in the real browser.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
