# Drag rule: hand-written drags, scroll traps and stills-only motion proof are refused

Status: Draft

## Outcome + scope

The quick check refuses hand-written drag code on the web and a hand-built reorder in Flutter when the project has no maintained drag library, and refuses `touch-action: none` on a list or item and `scroll-behavior: smooth` on a drag list; ship refuses a PR whose UI change adds a drag, swipe or animation when its After holds no video; the Trello Testing move takes a video. Non-goals: the browser drag probe (issue check 2), which waits for the capture branch to merge, and any proof that a recording was taken on the deployed test site.
Journeys: N/A — no user-facing journey; check and ship refusals change.

## Sources + coverage

Sources: issue #1202, read in full, check 2 (browser drag probe) excluded by the coordinator — Authority: "Do not start it until I tell you capture-land has merged; plan it now" (coordinator brief, this session); Chrome Modern Web Guidance, Rearrange items with drag and drop (https://developer.chrome.com/docs/modern-web-guidance/guides/ui-behaviors/drag-and-drop), read in full.
Reviewer: Pending — a second reader runs on the issue, the guide and this plan before the first review.
Deliverables: None

- #1202 rule 1, a maintained drag library on the web: In scope — A web file whose added lines hold a pointer, mouse or touch move handler that positions a dragged element fails when no maintained drag library is a dependency
- #1202 rule 1, Flutter reorder with ReorderableListView, ReorderableGridView or a maintained package: In scope — A Dart file whose added lines hold a hand drag callback in a list reorder fails when it uses no reorder widget and no reorder package is a dependency
- #1202 rule 2, `touch-action: none` only on the handle: In scope — `touch-action: none` on a list or item fails; on a handle it passes
- #1202 rule 2, no `scroll-behavior: smooth` on the drag container: In scope — `scroll-behavior: smooth` on a list or drag container fails
- #1202 rule 2, auto-scroll only near the edge; rule 3 item under the pointer; rule 4 siblings move or a marker shows, drop animation; rule 5 touch long press: Later — coordinator — Authority: "Do not start it until I tell you capture-land has merged; plan it now" (coordinator brief, this session); the browser drag probe measures them (plan in Decisions)
- #1202 rule 5, a keyboard path; rule 6, stable list while data arrives: Proposal — a maintained library gives the keyboard sensor, and the probe's realistic overflowing data covers loading items; no separate source check, because code cannot tell a missing keyboard path from one in a library; yes — coordinator, brief "make the rule a check where code can decide it" (this session)
- #1202 check 3, a frame recording for the look review and the Testing move: In scope — Ship refuses a PR whose UI patch adds a drag, swipe or animation and whose After holds no video; the Trello Testing move accepts a video proof
- #1202 check 3, the look review of frames: Later — coordinator — Authority: "Do not start it until I tell you capture-land has merged; plan it now" (coordinator brief, this session); the look reads images that capture writes, and capture code is changing now
- #1202 check 3, taken on the deployed test site: Proposal — a stated limit; no file tells where a video was taken; yes — coordinator, brief "make the rule a check where code can decide it" (this session)
- #1202 rule 7 (owner comment, 12 Dec 2026), no text field inside a draggable item: In scope — A text field inside a draggable item fails; a field outside the item, a checkbox or an item that is not draggable passes
- #1202 rule 7, a drag item at most a quarter of the screen high, media as a grid of tiles: Later — coordinator — Authority: "Add the input-inside-draggable refusal to your source check now, and the item size measure to the browser probe plan" (coordinator message, this session); the browser drag probe measures item height (plan in Decisions)
- Chrome guide, `touch-action: none` on the handle only, no `scroll-behavior: smooth` on the container: In scope — `touch-action: none` on a list or item fails; on a handle it passes
- Chrome guide, no library named and hand-written pointer code taught: Proposal — the issue's library rule wins, as the owner set it after the miss; the report names the conflict; yes — coordinator, brief "Hard Eng must enforce good drags as machine checks" (this session)
- Coordinator rule, new module beside the UI source checks, the owner only calls it: In scope — The drag rules live in `.hooks/ui_drag.py`; `comments.ui_source_check` calls it on a cheap mark hit
- Coordinator rule, a failing case first with a small fixture per kind: In scope — Each refusal has a fixture that fails before the change and a near-miss fixture that passes
- Coordinator rule, no added hook work: In scope — Hook work on an installed project shows head at or under base for each entry
- Owner goal, no false findings: In scope — A read-only scan of installed projects' sources gives no false finding

## Repository context

Owners: `.hooks/comments.py::ui_source_check` (HE-UI-SOURCE quick check on added lines); `.hooks/ui_rules.py::ui_findings` (the existing rules); `.hooks/ui_proof.py::ship_problem` (UI evidence of a PR, counts After videos); `.agents/skills/trello-coordinator/scripts/trello_board/commands.py::check_move_args` (Testing move proof suffixes); `.agents/skills/he-plan/references/ux.md` (UI rules); `.agents/skills/e2e/SKILL.md` (recorded proof); `.hooks/requirement_registry.py` + `tests/test_rule_proofs.py` (HE-UI-SOURCE proof row).
Same cause: N/A — new checks; no earlier fix of this cause. #851 is the same still-picture gap for flashes, fixed by frame logs in `ui_flash.py`, which judge flashes only.
Single source: the drag patterns, library names and motion patterns have one owner, `.hooks/ui_drag.py`; `ui_proof` imports the motion test from it. `comments.DRAG_MARKS` is only the cheap substring filter that decides whether to import it, as `UI_MARKS` is for `ui_rules` (searched `.hooks/` for `pointermove`, `touch-action`, `dnd-kit`, `Reorderable`, `keyframes`: no other copy).

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator's brief for this builder in this session: build checks 1 and 3 of #1202, plan check 2, failing case first, push and open the PR into develop; do not watch or merge.

Decision: maintained web drag libraries = `@dnd-kit/*`, `@atlaskit/pragmatic-drag-and-drop`, `sortablejs`, `vue-draggable-plus`, `svelte-dnd-action`, `@angular/cdk`, `react-aria`, `react-aria-components`, `@react-aria/dnd`, `@formkit/drag-and-drop`, `@hello-pangea/dnd`, `@shopify/draggable` (npm registry, 2026-12-12: each published since 2025-02 and not deprecated). Left out: `react-beautiful-dnd` (deprecated), `dragula`, `vuedraggable`, `react-sortablejs`, `@thisbeyond/solid-dnd` (no release since 2023 or earlier; the last two need `sortablejs`, which passes).
Decision: Flutter passes when the file uses a `Reorderable` widget (the SDK's `ReorderableListView`, `ReorderableList`, `SliverReorderableList`, or a package's `ReorderableGridView`, `ReorderableBuilder`) or `pubspec.yaml` lists `flutter_reorderable_grid_view`, `reorderable_grid`, `reorderable_grid_view`, `animated_reorderable_list` or `super_drag_and_drop` (pub.dev, 2026-12-12).
Decision: a web hand drag = an added move handler line (`pointermove`, `mousemove`, `touchmove` in any framework spelling; a `removeEventListener` line is no second finding) in a file that also reads pointer coordinates (`clientX`, `pageX` and the like), writes a position (`translate`, `style.top`, `style.left`, `top:`, `left:`), names a drag (`drag`) and shows a reorder or drop (`reorder`, `sortable`, `arrayMove`, `splice(`, `moveBefore(`, `insertBefore(`, `drop`, `swap`). A file without one of them passes. A canvas, a resizer, a hover tooltip or a bottom-sheet pull misses at least one; the first scan found one sheet pull, which the reorder part now passes. A drag whose reorder lives only in another file passes (a stated limit).
Decision: a draggable item (rule 7) = the element that holds `draggable` (not `false`), `ref={set…NodeRef}`, `<VueDraggable>`, `v-draggable`, `use:dndzone` or `cdkDrag`, or any `ref={…}` in a file that calls `useSortable(`, `useDraggable(` or `draggable({`; in Dart, a `Draggable`, `LongPressDraggable` or `Reorderable…` widget. Its lines run until indentation returns to the opening line. A text field = `<input>` (not checkbox, radio, hidden, file or range), `<textarea>`, a component named `…Input`, `…TextField` or `…TextArea`, `contenteditable`, or Flutter `TextField`, `TextFormField`, `CupertinoTextField`. A field in another file than the item passes (a stated limit); the probe's item size measure covers it.
Decision: a list or item = a CSS selector or a markup line whose words hold `list`, `item`, `row`, `card`, `ul`, `ol`, `li`, `tr`, `tbody`, `sortable`, `draggable`, `dropzone` or `reorder`; a handle word (`handle`, `grip`, `grabber`) passes `touch-action: none`.
Decision: motion in a PR = an added patch line of a changed UI file with a drag mark, `@keyframes`, a CSS `animation`, a Tailwind `animate-` class, the Web Animations `.animate(`, `startViewTransition`, a Flutter `AnimationController`, `Animated*` widget, `Hero(`, `Dismissible(`, or SwiftUI `withAnimation`, `.animation(`, `DragGesture`. Plain CSS `transition` is left out (a stated limit): most are colour fades on hover, and a video for each would block ordinary changes.
Decision: the recording test is the attachment type `video/*` in the After. A one-frame video still passes (a stated limit): counting frames needs the video bytes and a decoder that CI does not have.
Decision: the Trello move cannot see the change, so it only accepts `.mp4` and `.webm` as proof; the skill says a drag, swipe or animation card needs one.
Decision: browser drag probe (issue check 2, after capture merges): a `browser drag` step that opens a list with realistic overflowing data, drives a real pointer drag with 20 intermediate steps and a touch drag after a 500 ms press, and logs each frame: `scrollY` (must stay the same until the pointer enters the edge zone), the dragged item's box against the pointer (within 8 px), the `header`/`h1` box (must not move), sibling boxes or a drop marker (one frame must show a change), the drop's `getAnimations()` (one animation unless `prefers-reduced-motion: reduce`), and the dragged item's height (at most a quarter of the viewport height, rule 7). Its frames feed the look review as a recording.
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
- [ ] Logic: The real broken drag commit is refused → the quick check on its changed files, result in Verification
- [ ] Logic: No added hook work → `hook_work.py` verdict lines, each "counts head <= base: yes"
- [ ] Logic: No false finding in installed projects → read-only scan count in Verification

## Baseline + execution

Result: Pending
Evidence: Pending — `python3 .hooks/hard-eng.py check --base origin/develop --plan-stage Draft < /dev/null` on the starting code.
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
