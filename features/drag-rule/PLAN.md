# Drag rule: hand-written drags, scroll traps and stills-only motion proof are refused

Status: Ready

## Outcome + scope

The quick check refuses hand-written drag code on the web and a hand-built reorder in Flutter when the project has no maintained drag library, and refuses `touch-action: none` on a list or item and `scroll-behavior: smooth` on a drag list; ship refuses a PR whose UI change adds a drag, swipe or animation when its After holds no video; the Trello Testing move takes a video. Non-goals: the browser drag probe (issue check 2), which waits for the capture branch to merge, and any proof that a recording was taken on the deployed test site.
Journeys: N/A — no user-facing journey; check and ship refusals change.

## Sources + coverage

Sources: issue #1202, read in full, check 2 (browser drag probe) excluded by the coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md), as the coordinator's brief holds the probe until the capture branch merges; Chrome Modern Web Guidance, Rearrange items with drag and drop (https://developer.chrome.com/docs/modern-web-guidance/guides/ui-behaviors/drag-and-drop), read in full.
Reviewer: a fresh Opus reader (issue with comments, the Chrome guide and this plan only, 2026-12-12) found 11 gaps. Repaired: the probe now checks the item never covers the header or title, stays inside the list (or its library overlay does), a cancel animates and reduced motion has no animation, the edge zone size, speed with depth and a clean stop, a short swipe still scrolls, items that finish loading keep their slots, and item width against the list for media; the keyboard row now has a source check for a dnd-kit sensor list without `KeyboardSensor`; the field list narrowing and the field-behind-a-handle reading are Decisions; web swipe marks are named. Declined: none.
Deliverables: None

- #1202 rule 1, a maintained drag library on the web: In scope — A web file with an added hand drag and no drag library fails
- #1202 rule 1, Flutter reorder with ReorderableListView, ReorderableGridView or a maintained package: In scope — A Dart reorder with `onPanUpdate`, `removeAt` and `insert` fails
- #1202 rule 2, `touch-action: none` only on the handle: In scope — `touch-action: none` on a list or item (CSS, inline style, Tailwind) and `scroll-behavior: smooth` on a sortable list fail
- #1202 rule 2, no `scroll-behavior: smooth` on the drag container: In scope — `touch-action: none` on a list or item (CSS, inline style, Tailwind) and `scroll-behavior: smooth` on a sortable list fail
- #1202 rule 2, auto-scroll only near the edge; rule 3 item under the pointer; rule 4 siblings move or a marker shows, drop animation; rule 5 touch long press: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md), as the coordinator's brief holds the probe until the capture branch merges; the browser drag probe measures them (plan in Decisions)
- #1202 rule 5, a keyboard path: In scope — A dnd-kit sensor list without `KeyboardSensor` fails
- #1202 rule 6, stable list while data arrives: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md), as the coordinator's brief holds the probe until the capture branch merges; the probe adds items that finish loading during the drag and checks the slots stay
- #1202 check 3, a frame recording for the PR look evidence: In scope — Ship refuses a PR whose UI patch adds a drag, swipe or animation (web, Flutter, SwiftUI) with no After video
- #1202 check 3, a frame recording for the Testing move: In scope — A Trello move to testing takes `.mp4` and `.webm` proofs
- #1202 check 3, the look review of frames: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md), as the coordinator's brief holds the probe until the capture branch merges; the look reads images that capture writes, and capture code is changing now
- #1202 check 3, taken on the deployed test site: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); no file tells where a video was taken, so the E2E skill and the Trello Testing rule say it in words
- #1202 rule 7 (owner comment, 12 Dec 2026), no text field inside a draggable item: In scope — A text field inside a draggable item fails in React, plain markup, Vue and Flutter
- #1202 rule 7, a drag item at most a quarter of the screen high, media as a grid of tiles: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md), as the coordinator put the item size measure in the probe plan; the browser drag probe measures item height (plan in Decisions)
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
Decision: browser drag probe (issue check 2, after capture merges): a `browser drag` step that opens a list with realistic overflowing data, some items still loading, and drives a real pointer drag with 20 intermediate steps, a touch drag after a 500 ms press, a short touch swipe and an Escape cancel. It logs each frame and fails when: `scrollY` changes before the pointer enters the edge zone (the item's size, at most a third of the container, as the guide sets it), auto-scroll does not speed up with depth or does not stop when the pointer leaves the zone; the dragged item's box is more than 8 px from the pointer, leaves the list's box (a library overlay counts as the item) or overlaps the `header`, `h1` or page title box; the header box moves; no frame shows siblings moving or a drop marker; the drop or the cancel has no `getAnimations()` entry, or any animation runs under `prefers-reduced-motion: reduce` (a second run); the short swipe does not scroll the page; an item that finishes loading moves another item's slot; the dragged item is taller than a quarter of the viewport, or, when items hold an image, wider than half the list (rule 7, tiles not rows). Its frames feed the look review as a recording.
Decision: a text field (rule 7) means a field that takes typed text, as the issue comment says ("an input or text area"); a checkbox, radio, range or file input is a small control that keeps the item compact, so it passes. "Sit behind a separate handle" reads as details reached through a separate button, so a field inside an item with a handle still fails.
Decision: web swipe motion = a `swipe` word or a touch or pointer move handler in an added line; a swipe with neither passes (a stated limit).
Decision: rule text = three Drag rows in the Standard patterns table of `ux.md`; HE-UI-SOURCE names them in one clause. `requirements.md` had 39 bytes left, so the clause takes the place of "keep the app's tokens inside the app", which the import finding itself says (`ui_css_imports.OUTSIDE_STEP`). The motion rule goes in `e2e/SKILL.md` and the Trello Testing line; `he-ship/references/checks.md` had 8 bytes left, and the ship refusal names the fix.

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
- [x] Logic: The real broken drag commit is refused → N/A — the commit is in a private project, so no test may hold it: the quick check on its changed files refuses its two hand-written pointer handler lines and a `touch-action` line
- [ ] Logic: No added hook work → N/A — measured, not tested: `hook_work.py` gives one verdict line per hook entry, each "counts head <= base: yes"
- [x] Logic: No false finding in installed projects → N/A — the projects are private, so no test may hold them: a read-only scan of 34 installed projects gives 0 findings over 1,984 marked files and 10 real draggable items

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --base origin/develop --plan-stage Draft < /dev/null` on the starting code plus this plan (develop 9ee369adf): exit 0; no package read the change, secrets-history and secrets-files passed.
Execution: one builder (this session) on fix/drag-rule; each code-defect review runs through `challenge`, one first round and one closing round.

## Risks + recovery

False findings in installed projects block their work → the read-only scan before review; a false finding narrows the pattern in the same change.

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
