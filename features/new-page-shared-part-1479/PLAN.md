# New pages: old faults of an equal shared part, and the old missing reduced-motion guard (#1479)

Status: Complete

## Outcome + scope

Two results for a new page. On a branch that also edits a file that the base holds, an old fault of the shared header, nav or footer counts as old when this page and the base capture of another route show that part with equal pixels and equal boxes. A missing reduced-motion guard counts as old when the base capture of another route has it, this page moves only as that route does, and the branch changes no stylesheet, style source, dependency file or style import line. Non-goals: faults of the accessibility scan, faults that name two or more elements, faults of page content, and a pass on a branch that edits a stylesheet, a style source, a design file or a submodule that the base holds.
Journeys: N/A — no person uses a screen here; the text goes to an agent and a developer who run a command.

## Sources + coverage

Sources: issue #1479, read in full; the open parts table, its two rows for #1479, read in full; the builder brief and its note on the open parts, read in full; the plans of the two earlier batches, `features/new-pages-base-pictures/PLAN.md` and `features/screen-review-scope-1485-1448/PLAN.md`, read in full
Reviewer: a second reader still reads the issue, this plan and the change; the coordinator does that at the end.
Reader: found a bar with a child below the window compared in one place only, style imports missed in comments and new forms, missed style and lock files, an element count that ignored the facts and a compare run twice; each is repaired.
Deliverables: None

- #1479, a new page on a branch that also edits an existing file, such as a router or a menu: In scope — an old fault of a shared part counts when both captures show that part with equal pixels and equal boxes
- #1479, the shared part with other pixels, a moved box, another width or a dirty base capture: In scope — each near miss stays refused
- #1479, a changed stylesheet or design file: In scope — a branch that changes a stylesheet, a style source, a design file or a submodule that the base holds keeps each finding
- #1479, the missing reduced-motion guard on a new page: In scope — the missing guard counts as old when the base capture of another route has it and this page moves only as that route does
- #1479, faults of the accessibility scan, and faults that name two or more elements: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the open parts table: "The accessibility part can close with a note if no project reports it"

## Repository context

Owners: `.hooks/ui_new_page.py` (old faults on a new page); `.hooks/look_region.py` (the pixel compare of two captures); `.hooks/ui_shape.py` (the page script names shared parts); `.hooks/ui_motion.py` (the page script judges motion); `.hooks/ui_measure.py` (999 lines: the record of measured values, no line added)
Same cause: `features/new-pages-base-pictures/PLAN.md` let a new page keep old faults only when the branch edits no file that the base holds. It helped a new page with no other edit, and left the two cases of this plan with a `Later` row. The other place that judges a new fault against a base is `ui_regress.old_finder`, which calls this owner. No other place holds the same rule. Searched `.hooks`.
Single source: "are the pixels of two captures equal" → `look_region`. The picture of a capture record → `look_region.picture_of`, moved out of `SameAsBase`. The boxes of a view → `look_region.view_of`. "Is this a theme file" → `ui_rules.is_theme_path`. The stylesheet endings → `capture_fresh.STYLE_SUFFIXES`. "Can a changed file change a capture" → `capture_fresh.screen_neutral`. Paths searched: `.hooks`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's handover of 23 Dec 2026 orders the fix of #1479, its review and its merge into `develop`, and says "Decide design questions yourself".
Decision: with no edit of a held file, the rule of the earlier batch stays: the facts of the finding decide, and no picture is read.
Decision: with an edit of a held file, a fault is old only when the capture that records it also shows each shared part of that kind with equal pixels and equal boxes. Equal boxes are: the same left edge, width and height of the part, and the same box, cut and cover of each measured element in it, seen from the corner of the part. A header or a nav also keeps its top edge. A footer can start lower or higher, because the length of the page above it differs.
Decision: the box of a shared part holds the part and each shown element in it, so an open menu that hangs below a header is compared too.
Decision: on a picture longer than its window, a part that starts in the first window with its middle in the lower half is also compared in the last window of each picture, where `browser capture` draws a fixed bar, down to the lower edge of the window. So a fixed bar counts as equal only when both places are equal, also when a child of it reaches below the window.
Decision: the capture counts the elements of each finding, with its rule, label and measured facts. A fault is old only when the base capture that records it has at least as many. A capture with no count means one element.
Decision: both captures must say `unmoved`, and each picture must have the width of its window. A capture from before this change has no box of a shared part, so it clears nothing on a branch with an edit.
Decision: a held stylesheet, theme or token file, Tailwind config, design file or submodule keeps each finding. Some faults, such as a slow transition, change no pixel.
Decision: the capture records each motion of the page (kind, name or property, time, count, and the properties that an animation changes). The missing guard is old only when each motion of this page is also in the capture of the other route. So a listed motion that only the new page has stays refused, also when a script file or a class name adds it. The list holds the motion of the shown elements only, not of a pseudo-element, a frame or a script animation.
Decision: for this rule a stylesheet also ends in `.pcss` or `.sss`, a PostCSS config is a style source and `npm-shrinkwrap.json` is a lock file. The lists of the other rules stay as they are.
Decision: for the missing guard, a new stylesheet or theme file counts as a changed one. The guard is a rule of stylesheets.
Decision: a changed script file that held a reduced-motion rule at the base (`prefers-reduced-motion`, `motion-safe:` or `motion-reduce:`) counts as a changed style source for the guard, because the edit can have taken the guard away.
Decision: for the missing guard, a changed or new package manifest or lock file counts as a changed style source, as a package can bring the styles. A style import line is a line that names a stylesheet file or the word `stylesheet`, or holds an import with no name. A changed held file counts too when the tip or the checkout has other such lines than the base, an added line as well, or when it has such a line at the base and another number of comment openers. No comment is parsed.

## Acceptance + steps

- [x] Regression: on a branch that also edits a router file, a new page kept the old footer fault that both captures show in an equal footer → `tests/test_ui_new_page.py::test_an_equal_shared_part_keeps_its_old_fault_on_a_branch_with_an_edit`; fixed files `.hooks/ui_new_page.py`, `.hooks/look_region.py`, `.hooks/ui_shape.py` and `.hooks/ui_measure.py`
- [x] Regression: a new page kept the old missing reduced-motion guard that the base capture of another route records → `tests/test_ui_new_page.py::test_a_new_page_keeps_the_old_missing_motion_guard`; fixed files `.hooks/ui_new_page.py`, `.hooks/ui_motion.py`, `.hooks/ui_shape.py` and `.hooks/ui_measure.py`
- [x] Logic: an old fault of a shared part counts when both captures show that part with equal pixels and equal boxes → `tests/test_ui_new_page.py::test_an_equal_shared_part_keeps_its_old_fault_on_a_branch_with_an_edit`
- [x] Logic: each near miss stays refused: other pixels, a moved box, another width, another number of parts, a moved header, a capture that does not say `unmoved`, a capture with no box of the part, a lost picture, a dirty base capture and a fault that only the new page has → `tests/test_ui_new_page.py::test_a_shared_part_that_is_not_equal_keeps_its_fault`
- [x] Logic: a branch that changes a stylesheet, a style source, a design file or a submodule that the base holds keeps each finding → `tests/test_ui_new_page.py::test_a_changed_style_source_keeps_each_finding`
- [x] Logic: the missing guard counts as old when the base capture of another route has it and this page moves only as that route does → `tests/test_ui_new_page.py::test_a_new_page_keeps_the_old_missing_motion_guard`
- [x] Logic: the missing guard stays refused: own motion of the new page, a changed or new stylesheet, another width, a dirty base capture, a base capture with a guard, and a capture with no record of its motion → `tests/test_ui_new_page.py::test_a_missing_motion_guard_that_may_be_new_stays_refused`
- [x] Logic: an edit of a script file that held a reduced-motion rule keeps the missing guard → `tests/test_ui_new_page.py::test_an_edit_of_a_script_with_a_motion_rule_keeps_the_missing_guard`
- [x] Logic: a fixed bar is compared where the picture draws it → `tests/test_ui_new_page.py::test_a_fixed_bar_is_compared_where_the_picture_draws_it` and `tests/test_ui_new_page.py::test_real_captures_compare_a_fixed_footer_where_the_picture_draws_it`
- [x] Logic: a fault on more elements than the base capture shows stays refused → `tests/test_ui_new_page.py::test_a_fault_on_more_elements_than_the_base_shows_stays_refused`
- [x] Logic: a dependency file or a changed style import line keeps the missing guard, and a kept import does not → `tests/test_ui_new_page.py::test_a_change_that_can_drop_a_style_keeps_the_missing_guard` and `tests/test_ui_new_page.py::test_an_edit_that_keeps_its_style_import_keeps_the_old_missing_guard`
- [x] Logic: a fault with the facts of fewer base elements stays refused, and each place of a part is compared one time → `tests/test_ui_new_page.py::test_a_fault_with_the_facts_of_fewer_base_elements_stays_refused` and `tests/test_ui_new_page.py::test_a_shared_part_is_compared_once_for_each_place`
- [x] Logic: two real captures count the elements of a fault and name the animated properties → `tests/test_ui_new_page.py::test_real_captures_count_the_elements_and_name_the_animated_properties`
- [x] Logic: a lost picture of the base capture keeps the fault, and the refusal names the edited file → `tests/test_ui_new_page.py::test_a_lost_picture_of_the_base_capture_keeps_the_fault`
- [x] Logic: with two real captures, the boxes and the pixels of an equal footer clear its fault, a changed footer and own motion of the new page keep theirs → `tests/test_ui_new_page.py::test_real_captures_clear_only_the_equal_shared_part_and_the_old_motion`

## Baseline + execution

Result: Passed
Evidence: On the base of this change, `tests/test_ui_new_page.py` gave 27 passed. Both Regression tests failed before the fix: the equal footer was refused for the edit of a held file, and the missing guard was refused as a fault of the new page.
Execution: One builder. Order: this plan, the two red tests, the fix of the equal shared part, the fix of the missing guard, the record of the results. A new session with no context reviews through `challenge`.

## Risks + recovery

- A false pass: a held script file changes something that no pixel, box or fact shows. The finding must still be in the base capture of another route with the same facts, so the site had that fault before.
- A false pass for the guard: the new page adds motion that the list does not hold (a pseudo-element, a frame, a script animation), or an element that moves exactly as the site moves.
- A false pass for the guard: an edit drops a module that loads the styles itself, or an import whose line names no stylesheet file, or turns a style import off with code and no comment opener of the list (`/*`, `<!--`, `{#`, `<%#`, `{{--`, triple quotes), so no style import is seen to go.
- A false refusal for the guard: a new comment in a file that imports a style, or an edit of a line that names a stylesheet, also one that changes no style.
- A false pass: a fixed element inside a part whose middle is in the upper half of the window is drawn lower than the part, so its pixels can stay out of the compare.
- A false refusal: a part that does not move with the window, starts in the lower half of the first window and ends below it is also compared in the last window, where the page content can differ.
- A false pass for the guard: a style import is switched off by an edit of another line, such as `media="print"` on its own line or an `if (0)` above it.
- A false refusal: a menu that gets a new entry or marks the current page differs in pixels, so its faults count. A fixed bar at the bottom of a long page also keeps them when the plain page behind its measured place differs. A footer that starts at a fraction of a pixel, or a page background behind a part that differs, can keep them too.
- A false refusal for the guard: any change of a package manifest or lock file keeps it, also one that changes no style.
- The capture tool changes, so an installed project takes its base captures at the update commit. Old captures have no box of a shared part, no motion list and no element count, so they clear nothing more than before.
- Recovery: revert the fix commits. A record with the new keys is valid for the old code, which does not read them.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: After the reader's repair, on the branch over the base of this change. The local copy of the CI red-test proof gave both Regression tests red before the fix, with no order fault and no bad row. `tests/test_ui_new_page.py` gave 103 passed; the new rows of the repair failed before it. The 63 test files that name a changed module or the missing guard gave 1996 passed and 1 failed: one browser sign-in timing test that this change does not reach, which passes when run alone on the branch and on the base of this change; after that run one test helper was retyped, and the new-page tests ran again. `ruff`, `pyrefly`, `check --static` and `check --quick` on its base: no gate failed. Before the repair, on the branch over the base of this change: changed copies of the fix, with the pixel compare, the box compare, the header position or the whole equal gate taken out, each failed the near-miss tests; `check --shard rest` passed its gates but for `source-freshness` and `secrets-history`, which this change does not reach; the hook cost comparison showed no count above the base. A last reader with no context attacked the four joined changes: each earlier hole is closed, and what it found new is repaired with a test row or named under Risks. `hook_work.py` on the joined branch: for stop, pre-push, session, guard and guard-sibling the counts are not above the base.
Not checked: the independent review through `challenge` is still owed; `check --shard rest` and the hook cost comparison after the repair; the full test suite runs in CI; no real site and no second machine; the printed steps of a new page are not run as printed.
E2E: N/A — no user journey; the tests run `browser capture` in a real browser against local pages.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — the product calls no model.
Retro: The first fix let a script edit that removed a reduced-motion rule clear the missing guard — `tests/test_ui_new_page.py::test_an_edit_of_a_script_with_a_motion_rule_keeps_the_missing_guard`. A function over the complexity limit, copied test code and a banned type showed only in the full gates — `None — the gates found them before any push`.

Delivery target: Merge
Delivery: Pending — the CI run of the pull request.
