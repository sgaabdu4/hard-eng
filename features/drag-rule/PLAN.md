# Drag rule: hand-written drags, scroll traps and stills-only motion proof are refused

Status: Ready

## Outcome + scope

The quick check refuses hand-written drag code on the web and a hand-built reorder in Flutter when the project has no maintained drag library, and refuses `touch-action: none` on a list or item and `scroll-behavior: smooth` on a drag list; ship refuses a PR whose UI change adds a drag, swipe or animation when its After holds no video; the Trello Testing move takes a video; `browser drag` drags an item with real mouse steps and fails a page jump, a lost item, a covered or moving header, no room made, a drop with no animation (or one under reduced motion), a list that does not overflow and a long item. Non-goals: a touch drag, swipe, cancel or auto-scroll speed run (the browser tool has no touch move), a ship gate that needs a drag record, and any proof that a recording was taken on the deployed test site.
Journeys: N/A — no user-facing journey; check and ship refusals change.

## Sources + coverage

Sources: issue #1202 with its comment, read in full; Chrome Modern Web Guidance, Rearrange items with drag and drop (https://developer.chrome.com/docs/modern-web-guidance/guides/ui-behaviors/drag-and-drop), read in full.
Reviewer: a fresh Opus reader (issue with comments, the Chrome guide and this plan only, 2026-12-12) found 11 gaps. Repaired: the probe checks the item never covers the header or title, follows the pointer at its grab offset (a library overlay counts), the edge zone size (the item's height, at most a third of the view), no animation under reduced motion, and item width against the list for media; the cancel, auto-scroll speed, short swipe and loading-item runs are Later rows with their reason; the keyboard row now has a source check for a dnd-kit sensor list without `KeyboardSensor`; the field list narrowing and the field-behind-a-handle reading are Decisions; web swipe marks are named. Declined: none.
Deliverables: None

- #1202 rule 1, a maintained drag library on the web: In scope — A web file with an added hand drag and no drag library fails
- #1202 rule 1, Flutter reorder with ReorderableListView, ReorderableGridView or a maintained package: In scope — A Dart reorder with `onPanUpdate`, `removeAt` and `insert` fails
- #1202 rule 2, `touch-action: none` only on the handle: In scope — `touch-action: none` on a list or item (CSS, inline style, Tailwind) and `scroll-behavior: smooth` on a sortable list fail
- #1202 rule 2, no `scroll-behavior: smooth` on the drag container: In scope — `touch-action: none` on a list or item (CSS, inline style, Tailwind) and `scroll-behavior: smooth` on a sortable list fail
- #1202 check 2 and rules 2 to 4, no page jump, item under the pointer, header still, siblings make room or a marker shows, drop animation unless reduced motion, realistic overflowing data: In scope — A real mouse drag on a page that jumps and drops with no animation fails `browser drag`; a page that keeps every rule passes
- #1202 rule 2, auto-scroll speeds up with depth and stops cleanly; rule 4, a cancel animates: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); each needs its own driven run and a fixture, after this first probe lands
- #1202 check 2 and rule 5, a touch drag after a long press, and a short swipe still scrolls: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the browser tool gives a trusted touch tap but no touch move (tried 2026-12-12), and page-made touch events are what the issue blames
- #1202 check 2, the probe as a ship gate: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); drag records live in the ignored browser folder and need a freshness tie to the head, as captures have, which is its own change
- #1202 rule 5, a keyboard path: In scope — A dnd-kit sensor list without `KeyboardSensor` fails
- #1202 rule 6, stable list while data arrives: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the probe cannot make the app's items load, so the project's own journey with loading items is the proof
- #1202 check 3, a frame recording for the PR look evidence: In scope — Ship refuses a PR whose UI patch adds a drag, swipe or animation (web, Flutter, SwiftUI) with no After video
- #1202 check 3, a frame recording for the Testing move: In scope — A Trello move to testing takes `.mp4` and `.webm` proofs
- #1202 check 3, the look review of frames: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the look reads images, and frame input for it is its own change; the probe's frame log judges the motion now
- #1202 check 3, taken on the deployed test site: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); no file tells where a video was taken, so the E2E skill and the Trello Testing rule say it in words
- #1202 rule 7 (owner comment, 12 Dec 2026), no text field inside a draggable item: In scope — A text field inside a draggable item fails in React, plain markup, Vue and Flutter
- #1202 rule 7, a drag item at most a quarter of the screen high, media as a grid of tiles: In scope — Each broken drag rule is a fault in the judge
- Chrome guide, `touch-action: none` on the handle only, no `scroll-behavior: smooth` on the container: In scope — `touch-action: none` on a list or item (CSS, inline style, Tailwind) and `scroll-behavior: smooth` on a sortable list fail
- Chrome guide, no library named and hand-written pointer code taught: In scope — A web file with an added hand drag and no drag library fails
- Coordinator rule, new module beside the UI source checks, the owner only calls it: In scope — The quick check refuses a hand drag through HE-UI-SOURCE
- Coordinator rule, a failing case first with a small fixture per kind: In scope — Each refusal commit follows a `Failing tests:` commit
- Coordinator rule, no added hook work: In scope — No added hook work
- Owner goal, no false findings: In scope — No false finding in installed projects

## Repository context

Owners: `.hooks/comments.py::ui_source_check` (HE-UI-SOURCE quick check on added lines); `.hooks/ui_rules.py::ui_findings` (the existing rules); `.hooks/ui_proof.py::ship_problem` (UI evidence of a PR, counts After videos); `.agents/skills/trello-coordinator/scripts/trello_board/commands.py::check_move_args` (Testing move proof suffixes); `.agents/skills/he-plan/references/ux.md` (UI rules); `.agents/skills/e2e/SKILL.md` (recorded proof); `.hooks/requirement_registry.py` + `tests/test_rule_proofs.py` (HE-UI-SOURCE proof row).
Same cause: N/A — new checks; no earlier fix of this cause. #851 is the same still-picture gap for flashes, fixed by frame logs in `ui_flash.py`, which judge flashes only.
Single source: the drag patterns, library names and motion patterns have one owner, `.hooks/ui_drag.py`; `ui_proof` imports the motion test from it. `comments.DRAG_MARKS` is only the cheap substring filter that decides whether to import it, as `UI_MARKS` is for `ui_rules` (searched `.hooks/` for `pointermove`, `touch-action`, `dnd-kit`, `Reorderable`, `keyframes`: no other copy).

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator's brief for this builder in this session: build checks 1 and 3 of #1202, plan check 2, failing case first, push and open the PR into develop; do not watch or merge.

Decision: the Chrome guide teaches hand-written Pointer Events code and names no library; the issue's rule 1 (a maintained library) wins, because the owner set it after a hand-written drag reached a tester broken. The guide's other rules (handle-only `touch-action`, no smooth scroll, lift not clone, FLIP, reduced motion) agree with the issue and feed the checks and the probe.
Decision: maintained web drag libraries = `@dnd-kit/*`, `@atlaskit/pragmatic-drag-and-drop`, `sortablejs`, `vue-draggable-plus`, `svelte-dnd-action`, `@angular/cdk`, `react-aria`, `react-aria-components`, `@react-aria/dnd`, `@formkit/drag-and-drop`, `@hello-pangea/dnd`, `@shopify/draggable` (npm registry, 2026-12-12: each published since 2025-02 and not deprecated). Left out: `react-beautiful-dnd` (deprecated), `dragula`, `vuedraggable`, `react-sortablejs`, `@thisbeyond/solid-dnd` (no release since 2023 or earlier; the last two need `sortablejs`, which passes).
Decision: Flutter passes when the file uses a `Reorderable` widget (the SDK's `ReorderableListView`, `ReorderableList`, `SliverReorderableList`, or a package's `ReorderableGridView`, `ReorderableBuilder`) or `pubspec.yaml` lists `flutter_reorderable_grid_view`, `reorderable_grid`, `reorderable_grid_view`, `animated_reorderable_list` or `super_drag_and_drop` (pub.dev, 2026-12-12).
Decision: a web hand drag = an added move handler line (`pointermove`, `mousemove`, `touchmove` in any framework spelling; a `removeEventListener` line is no second finding) in a file that also reads pointer coordinates (`clientX`, `pageX` and the like), writes a position (`translate`, `style.top`, `style.left`, `top:`, `left:`), names a drag (`drag`) and shows a reorder or drop (`reorder`, `sortable`, `arrayMove`, `splice(`, `moveBefore(`, `insertBefore(`, `drop`, `swap`). A file without one of them passes. A canvas, a resizer, a hover tooltip or a bottom-sheet pull misses at least one; the first scan found one sheet pull, which the reorder part now passes. A drag whose reorder lives only in another file passes (a stated limit).
Decision: a draggable item (rule 7) = the element that holds `draggable` (not `false`), `ref={set…NodeRef}`, `<VueDraggable>`, `v-draggable`, `use:dndzone` or `cdkDrag`, or any `ref={…}` in a file that calls `useSortable(`, `useDraggable(` or `draggable({`; in Dart, a `Draggable`, `LongPressDraggable` or `Reorderable…` widget. Its lines run until indentation returns to the opening line. A text field = `<input>` (not checkbox, radio, hidden, file or range), `<textarea>`, a component named `…Input`, `…TextField` or `…TextArea`, `contenteditable`, or Flutter `TextField`, `TextFormField`, `CupertinoTextField`. A field in another file than the item passes (a stated limit); the probe's item size measure covers it.
Decision: a list or item = a CSS selector or a markup line whose words hold `list`, `item`, `row`, `card`, `ul`, `ol`, `li`, `tr`, `tbody`, `sortable`, `draggable`, `dropzone` or `reorder`; a handle word (`handle`, `grip`, `grabber`) passes `touch-action: none`.
Decision: motion in a PR = an added patch line of a changed UI file with a drag mark, `@keyframes`, a CSS `animation`, a Tailwind `animate-` class, the Web Animations `.animate(`, `startViewTransition`, a Flutter `AnimationController`, `Animated*` widget, `Hero(`, `Dismissible(`, or SwiftUI `withAnimation`, `.animation(`, `DragGesture`. Plain CSS `transition` is left out (a stated limit): most are colour fades on hover, and a video for each would block ordinary changes.
Decision: the recording test is the attachment type `video/*` in the After. A one-frame video still passes (a stated limit): counting frames needs the video bytes and a decoder that CI does not have.
Decision: the Trello move cannot see the change, so it only accepts `.mp4` and `.webm` as proof; the skill says a drag, swipe or animation card needs one.
Decision: browser drag probe (issue check 2, built on the merged capture code): `browser drag --session S --name NAME --item SELECTOR --to SELECTOR` puts a frame log in the open page (`ui_drag_probe.LOG_JS`, a `requestAnimationFrame` loop), drives `mouse move`, `mouse down`, 20 `mouse move` stops and `mouse up` through the browser tool, waits 800 ms and reads the log. A plain Python judge (`ui_drag_probe.drag_faults`) fails: a scroll change while the pointer is outside the edge zone (the item's height, at most a third of the view); the header or `h1` box moving while the page has not scrolled, or the followed box overlapping it; the item leaving the pointer, measured as drift from the grab offset (more than 8 px in over 20% of held frames; any same-size box counts, so a library overlay passes); no sibling moving and no change inside the list while held; a drop with no running animation and no box change over 2 frames, or any running animation under `prefers-reduced-motion: reduce`; a list that does not overflow its view; an item taller than a quarter of the viewport, or a media item wider than half the list. It writes `<name>-drag.json` and exits 1 on any fault. The page script lives in its own module, imported only by the `drag` branch, so capture loads none of it.
Decision: a text field (rule 7) means a field that takes typed text, as the issue comment says ("an input or text area"); a checkbox, radio, range or file input is a small control that keeps the item compact, so it passes. "Sit behind a separate handle" reads as details reached through a separate button, so a field inside an item with a handle still fails.
Decision: web swipe motion = a `swipe` word or a touch or pointer move handler in an added line; a swipe with neither passes (a stated limit).
Decision: rule text = one Drag and reorder row in the Standard patterns table of `ux.md` (the table holds at most 12 rows, `tests/test_ui_pages.py`); HE-UI-SOURCE names it in one clause. `requirements.md` had 39 bytes left, so the clause takes the place of "keep the app's tokens inside the app", which the import finding itself says (`ui_css_imports.OUTSIDE_STEP`). The motion rule goes in the Drag part of `e2e/references/browser.md` and the Testing move of `trello-coordinator/references/run.md`, not the always-loaded `SKILL.md` files, which are at their size limits (`tests/test_look_craft.py`); `he-ship/references/checks.md` had 8 bytes left, and the ship refusal names the fix.

## Acceptance + steps

- [x] Logic: A web file with an added hand drag and no drag library fails; with a listed library in its own or a parent `package.json` it passes → `tests/test_ui_drag.py::test_hand_drag_without_a_library_fails`, `tests/test_ui_drag.py::test_hand_drag_with_a_library_passes`, `tests/test_ui_drag.py::test_a_library_in_the_workspace_root_passes`
- [x] Logic: A file without one hand-drag part passes (no coordinates, no position write, no drag word, no reorder) → `tests/test_ui_drag.py::test_one_part_missing_from_a_hand_drag_passes`
- [x] Logic: React, Vue, Svelte 4 and 5, Angular and plain DOM move handler spellings each hit → `tests/test_ui_drag.py::test_each_framework_move_handler_hits`
- [x] Logic: `touch-action: none` on a list or item (CSS, inline style, Tailwind) and `scroll-behavior: smooth` on a sortable list fail; on a handle, a canvas or `html` they pass → `tests/test_ui_drag.py::test_scroll_trap_on_a_list_fails`, `tests/test_ui_drag.py::test_scroll_rule_on_a_handle_or_page_passes`
- [x] Logic: A Dart reorder with `onPanUpdate`, `removeAt` and `insert` fails; with a `Reorderable` widget or `reorderable_grid` in `pubspec.yaml` it passes; a drag callback with no reorder passes → `tests/test_ui_drag.py::test_flutter_hand_reorder_fails`, `tests/test_ui_drag.py::test_flutter_reorder_with_a_widget_or_package_passes`
- [x] Logic: A text field inside a draggable item fails in React, plain markup, Vue and Flutter, also when only the field line is added; no field, a field outside the item, a checkbox or `draggable={false}` passes → `tests/test_ui_drag.py::test_a_text_field_inside_a_draggable_item_fails`, `tests/test_ui_drag.py::test_a_draggable_item_without_a_text_field_passes`, `tests/test_ui_drag.py::test_a_field_added_into_an_old_draggable_item_fails`
- [x] Logic: The quick check refuses a hand drag through HE-UI-SOURCE; tests and comments are exempt → `tests/test_ui_drag.py::test_the_quick_check_refuses_a_hand_drag`, `tests/test_ui_drag.py::test_tests_and_comments_are_exempt`
- [x] Logic: Ship refuses a PR whose UI patch adds a drag, swipe or animation (web, Flutter, SwiftUI) with no After video, and not for a colour transition, a spinner, a comment, a test or a removal → `tests/test_ui_drag.py::test_ship_refuses_a_motion_change_whose_after_holds_no_video`, `tests/test_ui_drag.py::test_a_motion_line_needs_a_recording`, `tests/test_ui_drag.py::test_a_line_without_new_motion_needs_no_recording`, `tests/test_ui_drag.py::test_removed_motion_needs_no_recording`
- [x] Logic: A Trello move to testing takes `.mp4` and `.webm` proofs → `tests/test_trello_board.py::test_testing_proof_must_be_an_image_or_a_video`
- [x] Logic: A dnd-kit sensor list without `KeyboardSensor` fails; with it, it passes → `tests/test_ui_drag.py::test_a_sensor_list_without_the_keyboard_sensor_fails`
- [x] Logic: Each refusal commit follows a `Failing tests:` commit → N/A — commit order is history, not a test: on this branch each `Failing tests:` commit comes before the fix commit it names, and each red run failed for the named reason before the fix
- [x] A real mouse drag on a page that jumps and drops with no animation fails `browser drag`; a page that keeps every rule passes → `tests/test_ui_drag_probe.py::test_a_real_mouse_drag_is_judged_frame_by_frame`
- [x] Logic: Each broken drag rule is a fault in the judge; a clean drag and an edge-zone scroll are not → `tests/test_ui_drag_probe.py::test_each_broken_rule_is_a_fault`, `tests/test_ui_drag_probe.py::test_a_drag_that_keeps_every_rule_passes`, `tests/test_ui_drag_probe.py::test_scrolling_in_the_edge_zone_is_no_page_jump`
- [x] Logic: The real broken drag commit is refused → N/A — the commit is in a private project, so no test may hold it: the quick check on its changed files refuses its two hand-written pointer handler lines and a `touch-action` line
- [ ] Logic: No added hook work → N/A — measured, not tested: `hook_work.py` gives one verdict line per hook entry, each "counts head <= base: yes"
- [x] Logic: No false finding in installed projects → N/A — the projects are private, so no test may hold them: a read-only scan of 34 installed projects gives 0 findings over 1,984 marked files and 10 real draggable items; a replay of the last 150 commits of each (1,839 UI commits, 188 with a drag mark) gives 0 drag refusals, and 33 commits that need a video, each one a real animation (Framer Motion, animation classes, `@keyframes`, Flutter animated widgets) after the first replay's 3 false hits (screen text with "swipe", `animation: none`, an `animation` parameter) were fixed with their own failing cases

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --base origin/develop --plan-stage Draft < /dev/null` on the starting code plus this plan (develop 9ee369adf): exit 0; no package read the change, secrets-history and secrets-files passed.
Execution: one builder (this session) on fix/drag-rule.

## Risks + recovery

False findings in installed projects block their work → the read-only scan before review; a false finding narrows the pattern in the same change.

Review declined: .hooks/ui_drag_probe.py:77 .hooks/ui_drag_probe.py:132 a drag overlay with `opacity: 0` keeps its box and counts as following the pointer :: an invisible overlay is a rare page fault that the frame boxes cannot see; the look of the frames is a Later row, and the motion video that ship requires shows it. Stated limit.
Review declined: .hooks/ui_drag.py:279 .hooks/ui_drag.py:257 .hooks/ui_drag.py:295 a drag mark or field inside a multiline web comment can count :: the drag check uses the same comment-line filter as every other HE-UI-SOURCE check; a commented field inside a draggable row of an installed project was not found in the scan of 34 projects or the replay of 1,839 UI commits. Stated limit.
Review declined: .hooks/ui_drag.py:315 .hooks/comments.py:54 adding `removeAt` and `insert` beside an old pan handler passes :: the quick check judges added lines; it needs a hand pan handler already in the file, and marking every `removeAt(` line would load the drag module for ordinary list edits. Stated limit.
Review declined: .hooks/ui_drag.py:302 a second sensor list without the keyboard sensor passes when another list in the file has one :: two dnd-kit sensor lists in one file did not occur in the scan or the replay; the keyboard path is a Drag row rule the review reads. Stated limit.
Review declined: .hooks/comments.py:707 .hooks/ui_drag.py:297 AGENTS.override.md:17 a marked UI line now imports the drag module and reads its file :: this is the new check's own work, done only for lines with a drag mark; `hook_work.py` on an installed project gives counts head <= base for every hook entry, as the rule asks.
Review declined: .hooks/ui_drag_probe.py:70 a native drag can reorder rows on `dragover`, end over a row that refuses the drop, and pass :: under the browser tool's mouse steps Chrome sends `dragend` and no `drop` event even for a page that accepts the drop (tested on the native fixture), so the drop result cannot be read; the probe judges where the item ends against the target. Stated limit.
Review declined: .hooks/ui_drag_probe.py:182 a title inside a nested list pane that auto-scrolls is not judged in those frames :: a title inside the scrolling list moves with the list by design; the header rule is about a page header outside the list.
Review declined: .hooks/ui_drag_probe.py:73 a live-region node added inside the list counts as a drop marker :: drag libraries put their announcement region outside the list (at the end of the body); a node added inside the list during a drag is the drop marker or placeholder in every library in the plan's list. Stated limit.
Review declined: .hooks/ui_drag_probe.py:80 a loading spinner inside a sortable row counts as drop motion :: a row that syncs with a running spinner while it is dropped is rare, and the motion video that ship requires shows the drop. Stated limit.
Review declined: .hooks/ui_drag.py:61 a tooltip `onPointerMove` added beside a `drag-handle` class needs a video :: a pointer-move handler added in a patch that names a drag is drag code in the cases found; a video of a tooltip costs one recording, while missing a drag's motion is the fault this issue is about.
Review declined: .agents/skills/trello-coordinator/scripts/trello_board/commands.py:132 a Done move takes a video proof, and `upload` returns a link for a video :: a video is valid proof for any move, and before this change `upload` embedded a video as a picture, which Trello does not show; only Testing needs a video, which run.md states.
Review declined: .hooks/comments.py:54 .hooks/comments.py:704 .hooks/ui_drag.py:47 the quick-check marks miss `Draggable(` and `LongPressDraggable(` lines :: disproved: `"raggable"` is a drag mark (`.hooks/comments.py:71`), and it matches both constructors.

## ux_reference

N/A — no screen changes; check refusals only.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey; the checks run as Python functions on fixtures.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
