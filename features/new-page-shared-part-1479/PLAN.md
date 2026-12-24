# New pages: old faults of an equal shared part, and the old missing reduced-motion guard (#1479)

Status: Ready

## Outcome + scope

Two results for a new page. On a branch that also edits a file that the base holds, an old fault of the shared header, nav or footer counts as old when this page and the base capture of another route show that part with equal pixels and equal boxes. A missing reduced-motion guard counts as old when the base capture of another route has it, this page moves only as that route does, and the branch changes no stylesheet or style source. Non-goals: faults of the accessibility scan, faults that name two or more elements, faults of page content, and a pass on a branch that edits a stylesheet, a style source, a design file or a submodule that the base holds.
Journeys: N/A — no person uses a screen here; the text goes to an agent and a developer who run a command.

## Sources + coverage

Sources: issue #1479, read in full; the open parts table, its two rows for #1479, read in full; the builder brief and its note on the open parts, read in full; the plans of the two earlier batches, `features/new-pages-base-pictures/PLAN.md` and `features/screen-review-scope-1485-1448/PLAN.md`, read in full
Reviewer: a second reader still reads the issue, this plan and the change; the coordinator does that at the end.
Deliverables: None

- #1479, a new page on a branch that also edits an existing file, such as a router or a menu: In scope — an old fault of a shared part counts when both captures show that part with equal pixels and equal boxes
- #1479, the shared part with other pixels, a moved box, another width or a dirty base capture: In scope — each near miss stays refused
- #1479, a changed stylesheet or design file: In scope — a branch that changes a stylesheet, a style source, a design file or a submodule that the base holds keeps each finding
- #1479, the missing reduced-motion guard on a new page: In scope — the missing guard counts as old when the base capture of another route has it and this page moves only as that route does
- #1479, faults of the accessibility scan, and faults that name two or more elements: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the open parts table: "The accessibility part can close with a note if no project reports it"

## Repository context

Owners: `.hooks/ui_new_page.py` (old faults on a new page); `.hooks/look_region.py` (the pixel compare of two captures); `.hooks/ui_shape.py` (the page script names shared parts); `.hooks/ui_motion.py` (the page script judges motion); `.hooks/ui_measure.py` (1,000 lines: the record of measured values, no line added)
Same cause: `features/new-pages-base-pictures/PLAN.md` let a new page keep old faults only when the branch edits no file that the base holds. It helped a new page with no other edit, and left the two cases of this plan with a `Later` row. The other place that judges a new fault against a base is `ui_regress.old_finder`, which calls this owner. No other place holds the same rule. Searched `.hooks`.
Single source: "are the pixels of two captures equal" → `look_region`. The picture of a capture record → `look_region.picture_of`, moved out of `SameAsBase`. The boxes of a view → `look_region.view_of`. "Is this a theme file" → `ui_rules.is_theme_path`. The stylesheet endings → `capture_fresh.STYLE_SUFFIXES`. "Can a changed file change a capture" → `capture_fresh.screen_neutral`. Paths searched: `.hooks`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's handover of 23 Dec 2026 orders the fix of #1479, its review and its merge into `develop`, and says "Decide design questions yourself".
Decision: with no edit of a held file, the rule of the earlier batch stays: the facts of the finding decide, and no picture is read.
Decision: with an edit of a held file, a fault is old only when the capture that records it also shows each shared part of that kind with equal pixels and equal boxes. Equal boxes are: the same left edge, width and height of the part, and the same box, cut and cover of each measured element in it, seen from the corner of the part. A header or a nav also keeps its top edge. A footer can start lower or higher, because the length of the page above it differs.
Decision: the box of a shared part holds the part and each shown element in it, so an open menu that hangs below a header is compared too.
Decision: both captures must say `unmoved`, and each picture must have the width of its window. A capture from before this change has no box of a shared part, so it clears nothing on a branch with an edit.
Decision: a held stylesheet, theme or token file, Tailwind config, design file or submodule keeps each finding. Some faults, such as a slow transition, change no pixel.
Decision: the capture records each motion of the page (kind, name or property, time, count). The missing guard is old only when each motion of this page is also in the capture of the other route. So motion that only the new page has stays refused, also when a script file or a class name adds it.
Decision: for the missing guard, a new stylesheet or theme file counts as a changed one. The guard is a rule of stylesheets.

## Acceptance + steps

- [ ] Regression: on a branch that also edits a router file, a new page kept the old footer fault that both captures show in an equal footer → `tests/test_ui_new_page.py::test_an_equal_shared_part_keeps_its_old_fault_on_a_branch_with_an_edit`; fixed files `.hooks/ui_new_page.py`, `.hooks/look_region.py`, `.hooks/ui_shape.py` and `.hooks/ui_measure.py`
- [ ] Regression: a new page kept the old missing reduced-motion guard that the base capture of another route records → `tests/test_ui_new_page.py::test_a_new_page_keeps_the_old_missing_motion_guard`; fixed files `.hooks/ui_new_page.py`, `.hooks/ui_motion.py`, `.hooks/ui_shape.py` and `.hooks/ui_measure.py`
- [ ] Logic: an old fault of a shared part counts when both captures show that part with equal pixels and equal boxes → `tests/test_ui_new_page.py::test_an_equal_shared_part_keeps_its_old_fault_on_a_branch_with_an_edit`
- [ ] Logic: each near miss stays refused: other pixels, a moved box, another width, another number of parts, a moved header, a capture that does not say `unmoved`, a capture with no box of the part, a lost picture, a dirty base capture and a fault that only the new page has → `tests/test_ui_new_page.py::test_a_shared_part_that_is_not_equal_keeps_its_fault`
- [ ] Logic: a branch that changes a stylesheet, a style source, a design file or a submodule that the base holds keeps each finding → `tests/test_ui_new_page.py::test_a_changed_style_source_keeps_each_finding`
- [ ] Logic: the missing guard counts as old when the base capture of another route has it and this page moves only as that route does → `tests/test_ui_new_page.py::test_a_new_page_keeps_the_old_missing_motion_guard`
- [ ] Logic: the missing guard stays refused: own motion of the new page, a changed or new stylesheet, another width, a dirty base capture, a base capture with a guard, and a capture with no record of its motion → `tests/test_ui_new_page.py::test_a_missing_motion_guard_that_may_be_new_stays_refused`
- [ ] Logic: with two real captures, the boxes and the pixels of an equal footer clear its fault, a changed footer and own motion of the new page keep theirs → `tests/test_ui_new_page.py::test_real_captures_clear_only_the_equal_shared_part_and_the_old_motion`

## Baseline + execution

Result: Passed
Evidence: On `136512ab1`, `tests/test_ui_new_page.py` gave 27 passed.
Execution: One builder. Order: this plan, the two red tests, the fix of the equal shared part, the fix of the missing guard, the record of the results. A new session with no context reviews through `challenge`.

## Risks + recovery

- A false pass: a held script file changes something that no pixel, box or fact shows. The finding must still be in the base capture with the same facts, so the fault was there before.
- A false pass for the guard: the new page adds a new element that moves exactly as the site moves. The page has no new kind of motion, and the guard that is missing is the old one.
- A false refusal: a menu that gets a new entry or marks the current page differs in pixels, so its faults count. A fixed bar at the bottom, a footer that starts at a fraction of a pixel, or a page background behind a part that differs also keeps the faults.
- The capture tool changes, so an installed project takes its base captures at the update commit. Old captures have no box of a shared part and no motion list, so they clear nothing more than before.
- Recovery: revert the fix commits. A record with the new keys is valid for the old code, which does not read them.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Pending.
