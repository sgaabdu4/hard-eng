# Backlog batch 85: motion that keeps moving, placeholders and remounts below `main`, and spinners beside a shared skeleton part (#1024, #1022, #1201)

Status: Complete

## Outcome + scope

`browser measure` finds movement that keeps on under reduced motion, a side bar, tab list or tab panel that is made again, and a placeholder in one section or tab panel; the loading rule names the project's shared skeleton part and finds a spinner beside it. Non-goals: the interaction and long-frame timing of #1023, realistic table data, and new rule text.
Journeys: N/A — check code of Hard Eng changes; no app screen or message flow changes.

## Sources + coverage

Sources: the batch 85 brief of 23 Dec 2026, read in full; the shared builder rules of 23 Dec 2026, read in full; issue #1024, read in full; issue #1022, read in full; issue #1201 with its five comments, read in full; issue #1023 with its comment, read in full
Reviewer: a second reader read the sources and this plan, and a reader of the code tried the change in the real browser. The plan reader found a missing revisit row, missing rows and limits and unclear sentences; the code reader found false findings on kept-alive tabs, fade-ins, tab lists of a new path and drops with new words, a missed revisit, and faults of the spinner files and icons; all are repaired here, and a long blocking handler stays a limit.
Deliverables: None

- #1024 reduced motion, "report any transform, translate, scale or rotate run that is still on": In scope — an animation that no `DESIGN.md` declares and that still moves under reduced motion is a `motion-limits` finding
- #1024 short movement and movement in a status region under reduced motion: Proposal — an undeclared run of at most 500 ms in total, and a run in a status region, a progress bar or a busy region, is quiet, so a short or status-region movement is not found; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- #1024, "Report script-driven frame animations as \"not checked\".": In scope — motion by a running Web Animation or by a changing inline movement value is reported as not checked
- #1024 keyframe properties and entry motion of overlays: In scope — the parts of #1024 that the base already has stay as before
- #1024, "one emulation call and one pass per capture. Time it.": In scope — the time of a measure and of the frame log is recorded before and after
- #1022, "Add `aside` and `[role=tablist]` to the bars": In scope — an aside or a tab list that goes away and comes back on the same path is a `frame-remount`
- #1022 aside and tab list, which ones count: Proposal — an aside in content and a tab list in a dialog are quiet, a tab list is quiet when the path changed, and a side bar or tab list made again after a further action is not reported; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- #1022, the share of the nearest `[role=tabpanel]`, `section` or `article` of the used control: In scope — a placeholder in one section, article or tab panel of a long `main` is a `page-loading`
- #1022 a drop that is no placeholder: Proposal — a drop that shows a new word other than "loading", such as a success text, and an article that is itself removed are quiet, so a placeholder with a new word is not found; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- #1022 fade-in: Proposal — text that is only transparent still counts as text, so a panel that fades in is no placeholder; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- #1022, "A placeholder passes on the first visit to a new route part below a kept layout": In scope — a new route part is quiet on its first visit, and an in-page tab is not
- #1022 item 5, "On a revisit, and inside in-page tabs, it fails.": In scope — a placeholder in a section on a path seen before is a `page-loading`
- #1022, "Fail when the first node is no longer connected.": In scope — a tab panel that is made again on the way back is a `frame-remount`
- #1022 the time of that test: Proposal — the tab panel is judged after the new panel shows, so a panel that is kept alive and put back is quiet; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- #1022, "A drop with no recovery (a filter that really empties a list) passes.": In scope — a list that only empties and a new route part give no `page-loading`
- #1022 unmarked placeholders by drop and recovery on `main`: In scope — the parts of #1022 that the base already has stay as before
- #1022, "Keep each per-frame step O(changed nodes), and time the hold script before and after.": Proposal — the frame log reads the used section or panel on each frame after a press, and the text of a dropped part while it looks for new words, so its cost follows that part and not the changed nodes; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- #1022, "Report \"not checked\" for tab lists with no ARIA roles.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1201, a finding on a skeleton "names it as a skeleton and gives the fix": In scope — an endless finding on a skeleton says that it is a skeleton and gives the fix
- #1201, which element is a skeleton: Proposal — an element with no text, not in an SVG, inside a `skeleton` or `shimmer` class or slot, or at least 32 px wide with `animate-pulse` or a skeleton animation name; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- #1201, "A spinner animation in UI source of a project with a shared skeleton part is a finding": In scope — a spinner, in a project with a shared skeleton part, is a loading finding, except as in the Proposal row
- #1201, which spinner counts: Proposal — a spinner that the source shows in a button, a motion button or a menu item is the state of an action and is quiet; so is a file whose name ends in `button`, `sonner`, `toaster` or `toast`, or is `spinner` or `loader`; a `…Loader` part counts where it is used only when the project defines it with a spinner; a spinner in a stylesheet alone is not read; the drag rule keeps its spinner exemption, because it only asks for a video; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- #1201, "The loading rule's refusal names the project's shared skeleton part by its file and name.": In scope — the loading refusal names the shared skeleton part by its name and file
- #1201 recorded loading findings: Proposal — the added words go in the header of the findings, so recorded findings stay old; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- #1201 source rules, loading, empty and error states, and the early shell: In scope — the parts of #1201 that the base already has stay as before
- #1201 comment of 12 Dec, the static frame "must not move when the data arrives": In scope — the parts of #1201 that the base already has stay as before
- #1201 check 4, realistic long table data: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1201 "Related lesson", a test isolates its own data: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1201 rule 3 and check 2, a build-time shell for each route, and check 3, a throttled E2E check of each route: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1201, "only on parts that change", and the shared part named before an agent writes a brief or a plan: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1023, interaction-slow and long-frame: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the issue asks for a fixed CPU slowdown, and the browser tool has none
- #1023 pressed-shift and hidden-size: In scope — the parts of #1023 that the base already has stay as before

## Repository context

Owners: `.hooks/ui_motion.py` (the motion page script and the reduced pass); `.hooks/ui_flash.py` (the frame log and its findings); `.hooks/ui_loading.py` (the loading rule); `.hooks/browser.py` and `.hooks/ui_measure.py` (one line each passes the reduced pass and the note); `.hooks/look_facts.py` and `.hooks/look_records.py` (the "not checked" lines); `.hooks/ui_whole.py` and `.hooks/whole_project.py` (the header of the UI findings).
Same cause: the reduced pass of `e553a48bf` judged only declared animations (helped, too narrow); the drop and recovery run of the frame log judged only `main` (helped, too narrow). Other places searched: `BARS` of `ui_measure` is the page-bar rule, not the frame log, and stays; `_without_spinners` of `ui_drag` only decides whether a change needs a video.
Single source: the endless allowance, the reduced pass and the frame log each have one owner above; the loading refusal stays the one owner of loading findings; no rule or constant is copied.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's handover prompt of 23 Dec 2026 orders the batch: "Decide design questions yourself."
Decision: the added words of a loading refusal go in the header of the UI findings, not in a finding line. `hard-eng.debt.json` keys a finding by its line, so a changed line would turn each recorded loading finding into a new one.
Decision: "not checked" for script motion is read from two facts that need no new page hook: a running Web Animation that moves, and an inline movement value that changes within 100 ms.
Decision: #1023 is left out. The issue's comment asks for a fixed CPU slowdown, and `agent-browser` 0.45.1 has no CPU throttle.

## Acceptance + steps

- [x] Regression: an animation that no `DESIGN.md` declares and that still moves under reduced motion is a `motion-limits` finding; one that stops, fades, is paused, is short, has no movement or sits in a status region is quiet → `tests/test_ui_motion_browser.py::test_an_undeclared_animation_that_keeps_moving_under_reduced_motion_is_found`; fixed files `.hooks/ui_motion.py`, `.hooks/browser.py` and `.hooks/ui_measure.py`
- [x] Logic: motion by a running Web Animation or by a changing inline movement value is reported as not checked in the facts of the image and in the verdict; still inline values, a finished animation, CSS animations and a status region are quiet → `tests/test_ui_motion_browser.py::test_motion_that_script_drives_is_reported_as_not_checked`
- [x] Regression: an aside or a tab list that goes away and comes back on the same path is a `frame-remount`; an aside in content and a tab list in a dialog are quiet → `tests/test_ui_flash_guards.py::test_a_side_bar_or_a_tab_list_that_goes_away_and_comes_back_is_a_frame_remount`; fixed file `.hooks/ui_flash.py`
- [x] Logic: a tab list of another path is no `frame-remount`, also when it is made after the path changed → `tests/test_ui_flash_guards.py::test_a_tab_list_of_another_path_is_no_frame_remount`
- [x] Regression: a placeholder in one section, article or tab panel of a long `main` is a `page-loading`; kept rows, a list that only empties and a new route part give no `page-loading` → `tests/test_ui_flash_guards.py::test_a_section_that_shows_a_placeholder_inside_a_long_main_is_a_page_loading` and `tests/test_ui_flash_guards.py::test_a_tab_panel_is_judged_on_its_own_and_kept_on_the_way_back`; fixed file `.hooks/ui_flash.py`
- [x] Logic: a drop that shows a success text and an article that is itself removed give no `page-loading`; a placeholder that says only "Loading" and one inside a kept article still do → `tests/test_ui_flash_guards.py::test_a_drop_that_shows_new_words_or_removes_its_article_is_no_placeholder`
- [x] Regression: a placeholder in a section on a path seen before is a `page-loading`, and on the first visit it is quiet → `tests/test_ui_flash_guards.py::test_a_section_placeholder_on_a_path_seen_before_is_a_page_loading`; fixed file `.hooks/ui_flash.py`
- [x] Logic: a tab panel that is made again on the way back is a `frame-remount`; a first visit, a panel kept hidden, a panel kept alive and put back, a fade-in and one shared panel are quiet; a new route part is quiet on its first visit, and an in-page tab is not → `tests/test_ui_flash_guards.py::test_a_tab_panel_is_judged_on_its_own_and_kept_on_the_way_back`
- [x] Regression: an endless finding on a skeleton says that it is a skeleton and gives the fix; a small dot, a pulse with text and a spinner get no such words → `tests/test_ui_motion_browser.py::test_an_endless_finding_on_a_skeleton_names_it_and_gives_the_fix`; fixed file `.hooks/ui_motion.py`
- [x] Regression: a spinner, in a project with a shared skeleton part, is a loading finding, except as in the Proposal row → `tests/test_ui_spinners.py::test_a_spinner_is_found_outside_a_button_where_a_shared_skeleton_part_exists`; fixed file `.hooks/ui_loading.py`
- [x] Regression: only a file named `spinner` or `loader` is a spinner's own part, so a page loader is found in its file and where it is used → `tests/test_ui_spinners.py::test_only_a_spinner_part_owns_its_file_and_a_page_loader_is_found_where_used`; fixed file `.hooks/ui_loading.py`
- [x] Logic: a spinner icon that the source shows only in a button, a motion button or a menu item is quiet → `tests/test_ui_spinners.py::test_a_spinner_that_the_source_shows_inside_an_action_is_quiet`
- [x] Logic: a project with no shared skeleton part gets no spinner finding → `tests/test_ui_spinners.py::test_a_spinner_is_not_found_in_a_project_with_no_shared_skeleton_part`
- [x] Regression: the loading refusal names the shared skeleton part by its name and file → `tests/test_ui_spinners.py::test_the_loading_refusal_names_the_shared_skeleton_part_and_its_file`; fixed files `.hooks/ui_loading.py`, `.hooks/ui_whole.py` and `.hooks/whole_project.py`
- [x] Logic: recorded loading findings stay old when a shared skeleton part appears → `tests/test_ui_spinners.py::test_recorded_loading_findings_stay_old_when_a_shared_skeleton_part_appears`
- [x] Logic: the parts of #1024 that the base already has stay as before → `tests/test_ui_motion_browser.py::test_a_keyframe_animation_of_a_layout_property_is_found` and `tests/test_ui_motion_browser.py::test_an_overlay_that_appears_with_no_motion_is_found` (both exist, no change)
- [x] Logic: the parts of #1022 that the base already has stay as before → `tests/test_ui_flash_guards.py::test_unmarked_placeholder_counts_by_text_drop_and_recovery` (exists, no change)
- [x] Logic: the parts of #1201 that the base already has stay as before → `tests/test_ui_loading.py::test_loading_branch_keeps_static_frame`, `tests/test_ui_loading.py::test_loading_branch_needs_a_skeleton`, `tests/test_ui_loading_browser.py::test_held_requests_keep_the_frame_in_place`, `tests/test_ui_loading_browser.py::test_empty_and_error_states_pass_the_same_measure_rules` and `tests/test_ui_shell_browser.py::test_a_page_that_keeps_its_shell_keeps_no_image` (all exist, no change)
- [x] Logic: the parts of #1023 that the base already has stay as before; the judge code of those two rules is unchanged → N/A — no change to those rules; their tests run with the changed files
- [x] Stated: the time of a measure and of the frame log is recorded before and after → N/A — a time is not a pass or fail; the numbers are in Verification

## Baseline + execution

Result: Passed
Evidence: On the first branch point, `4707ee6db`, `uv run --no-sync pytest -n 2 -q` of `tests/test_ui_motion_browser.py`, `tests/test_ui_flash_guards.py` and `tests/test_ui_loading.py` gave 95 passed, exit 0.
Execution: One builder; all failing tests first, then #1024, #1022 and #1201. The review runs through `challenge`.

## Risks + recovery

- Limit: tab libraries that unmount hidden panels by default, among them Base UI, Headless UI and React Aria, get a `frame-remount` on a revisit, so a project can see new findings on its next measure. The fix is the keep-mounted option: `keepMounted`, `unmount={false}` or `shouldForceMount`.
- Limit: a side bar or tab list made again after a further action is not reported, nor a tab list made again while the path changes.
- Limit: a section or tab panel placeholder counts only when it starts within 1 second of the press, so a press handler that blocks longer hides it.
- Limit: the used control must be inside the section, article or tab panel.
- Limit: a placeholder that shows a new word, such as a skeleton below a new title, is not found. An accordion that shows the next answer after a gap can still read as a placeholder.
- Limit: a spinner icon that the source passes on in another way, such as through a function, is reported in a button too. A spinner from a stylesheet alone or from a package with another name, and a `…Loader` from a package, is not read.
- Limit: "not checked" for script motion reads inline values and Web Animations. A canvas, a changed attribute or a script that moves `left` or `top` is not seen.
- Recovery: revert the commits of this branch.

## ux_reference

N/A — no screen changes; the change is check code.

## Verification

Result: Passed
Evidence: On `develop` at `6f4e47b32`. The 235 test files that name a changed module or changed here gave, with `CI=true`, 9055 passed and 2 failed; both fail the same way on the base: one in `tests/test_doc_checks.py` and one in `tests/test_trello_health.py`. After a last change to constants of the loading rule, the 19 test files that name that rule gave 526 passed, exit 0. The red proof found each of the 9 Regression tests red before its fix. `check --static` and `check --quick` gave exit 0. `--shard rest` gave exit 1: only `source-freshness` failed, with HTTP 403 from a registry, and it owes the 9 regression proofs to a tests gate. `hook_work.py` against the base printed `counts head <= base: yes` and `CPU difference inside the control band: yes` for stop, pre-push, session, guard and guard-sibling.
Time: frame log, median per changed frame of 3 rounds, base and head: a swap of 1000 rows 6.1 and 5.8 ms; after a press in a section of 1500 rows 1.2 and 1.6 ms; while 500 rows stay after 1500, 0.6 and 1.3 ms. A whole measure, median of 7, two rounds, on the head before the repairs of the frame log: a still page 0.35 and 0.35 s before, 0.37 and 0.33 s after; a page with a spinner 0.39 and 0.38 s before, 0.43 and 0.41 s after.
Real libraries: a tab pair of each of Radix, MUI, Vue KeepAlive, Base UI, Headless UI, React Aria and Framer Motion was measured. No first visit gave a finding. On the way back, Base UI, Headless UI, React Aria and a keyed Framer Motion panel, which unmount the panel, gave `frame-remount`; the others gave none.
Review: the joined group goes through `challenge`; an earlier round on a group with this change found no fault in it.
Not checked: a real app project, macOS, the whole test suite on one head.
E2E: N/A — no user journey; each rule is proved by tests on pages in the real browser.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: The first tests had only pages that must be found or plainly quiet, so ordinary good pages were reported → `tests/test_ui_flash_guards.py::test_a_tab_panel_is_judged_on_its_own_and_kept_on_the_way_back` and `tests/test_ui_flash_guards.py::test_a_drop_that_shows_new_words_or_removes_its_article_is_no_placeholder` now fail for those faults.

Delivery target: Merge
Delivery: Pending — required remote proof.
