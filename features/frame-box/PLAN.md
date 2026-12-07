# Judge a cross-site frame and the wrapper its library adds as one box, before and after capture hides it

Status: In progress

## Outcome + scope

A checkout page with a hosted card frame gave measure findings that no project change can clear: contrast on Hard Eng's own frame holder, height motion on the frame's wrapper and on the holder, and a near-edge from the frame, which its library places 4 px outside its container. Now one owner says what a frame box is (an opaque frame or Hard Eng's holder) and which elements stand around it (the closed group). The outermost element of the group stands for the frame; every element inside it is skipped by the contrast, text, motion and geometry rules, and axe findings inside it are dropped. A second measure in one session, after capture hid the frame, gives the same findings as the first. Non-goals: a frame that a capture holder makes visible when the page hid it with a tag rule (Later).
Journeys: N/A — no product user journey; these are agent tool commands and measure rules.

## Sources + coverage

Sources: the task owner's frame-box brief (client report, cause found so far, fix design, tests and checks), read in full
Reviewer: Pending
Deliverables: None

- Brief report 1, contrast at the holder inside the frame wrapper and at a holder at the page end: In scope — The card form gives no frame finding in either page state
- Brief report 2, height motion at the holder and at the frame wrapper, which the project's CSS does not set: In scope — The card form gives no frame finding in either page state
- Brief report 3, near-edge of the frame 4 px outside its container: In scope — The card form gives no frame finding in either page state
- Brief cause, the holder copies the frame's style and fails contrast, and the #928 frame skip does not reach it or the wrapper: In scope — The card form gives no frame finding in either page state
- Brief fix 1, one owner for a frame box that every frame skip asks: In scope — Logic: one owner says what a frame box is
- Brief fix 2, the closed group stops at the first ancestor with other visible content; hidden or zero-size children do not count: In scope — A frame holder whose parent also holds project text leaves that parent judged
- Brief fix 3, the outermost group element stands for the frame for geometry and motion: In scope — A project transition on the frame's mount is found
- Brief fix 3, geometry judges the outermost element: In scope — A frame mount 4 px off the text edge is found
- Brief fix 4, contrast and every text rule skip the holder and its text: In scope — The card form gives no frame finding in either page state
- Brief fix 5, a same-origin frame keeps today's behaviour: In scope — A same-origin frame in the same wrapper keeps its findings
- Brief fix 5, the project's own faults and a misaligned outermost element are still found: In scope — A frame mount 4 px off the text edge is found
- Brief tests, capture at 390, 768 and 1280 gives no finding on the card form: In scope — Capture of the card form gives no frame finding
- Brief checks, measure time on the 1,244-element page is no slower: In scope — Logic: the page script is no slower
- Brief checks, measure on installed projects with a cross-site frame, develop against this branch: In scope — The branch holds on real installed projects

## Repository context

Owners: `.hooks/ui_measure.py` (`SHOWN_JS`, what the measure rules see, and the axe filters `behind_script`, `decoration_script`, `readable_frames_script`); `.hooks/browser.py` (the capture page script that swaps a frame it cannot read for a holder); `.hooks/ui_motion.py` and `.hooks/ui_shape.py` read the shared element pass.
Same cause: the frame tests were `opaqueFrame` in `ui_motion.py` and the path walk in `readable_frames_script` (`ui_axe.py`); both now ask the owner.
Single source: the holder mark is written by `browser.py` and read only by the owner.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Acceptance + steps

- [ ] The card form gives no frame finding in either page state → `tests/test_ui_frames_browser.py::test_the_card_form_gives_no_frame_finding_in_either_page_state`
- [ ] Capture of the card form gives no frame finding → `tests/test_ui_frames_browser.py::test_capture_of_the_card_form_gives_no_frame_finding`
- [ ] A project transition on the frame's mount is found → `tests/test_ui_frames_browser.py::test_a_project_transition_on_the_frame_mount_is_found`
- [ ] A frame mount 4 px off the text edge is found → `tests/test_ui_frames_browser.py::test_a_frame_mount_off_the_text_edge_is_found`
- [ ] A frame holder whose parent also holds project text leaves that parent judged → `tests/test_ui_frames_browser.py::test_a_frame_holder_beside_project_text_leaves_its_parent_judged`
- [ ] A same-origin frame in the same wrapper keeps its findings → `tests/test_ui_frames_browser.py::test_a_same_origin_frame_in_the_same_wrapper_keeps_its_findings`
- [ ] Logic: one owner says what a frame box is → N/A — code reading: the frame tests in `.hooks/ui_motion.py`, `.hooks/ui_axe.py` and `.hooks/ui_shape.py` read the owner in `.hooks/ui_measure.py`; the holder comes from `.hooks/browser.py`
- [ ] Logic: the page script is no slower → N/A — timed, not a test
- [ ] The branch holds on real installed projects → N/A — a run on real projects, not a test

## Baseline + execution

Result: Pending
Evidence: Base develop `c71d3dc52`. A scratch page of the reported form, measured twice in one session at 390 and 1280: the first measure gives height motion on the wrapper and motion-guard; the second adds a near-edge of the holder against the text edge (20 against 24), height motion on the holder and axe contrast on the holder.
Execution: one builder; failing tests, then the owner and its readers.

## Risks + recovery

The outermost group element now counts as a box for the geometry rules, so an embed with no border is judged by the edge and corner rules where it was not before. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — agent tool command with no user journey; the tests drive the real `browser measure` and `browser capture` commands in the real browser.
Real service: N/A — no remote service; the real-project run is under Acceptance.
AI calls: N/A — the change adds no AI call.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
