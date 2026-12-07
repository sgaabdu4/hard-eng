# Judge a cross-site frame and the wrapper its library adds as one box, before and after capture hides it

Status: Complete

## Outcome + scope

A checkout page with a hosted card frame gave measure findings that no project change can clear: contrast on Hard Eng's own frame holder, height motion on the frame's wrapper and on the holder, and a near-edge from the frame, which its library places 4 px outside its container. Now one owner says what a frame box is: a cross-site frame the page cannot read, or the capture holder that replaced one; a holder of a same-origin frame, an `object` or an `embed` is not one. The owner also finds which elements stand around a frame box (the closed group). The outermost element of the group stands for the frame; every element inside it is skipped by the contrast, text, motion and geometry rules. Axe findings stay on the frame element and the project's elements, and are dropped only inside the frame document and on the parts the frame's library adds. Every holder's label is skipped, and capture shows no holder for a frame the page hid. A second measure in one session, after capture hid the frame, gives the same findings as the first.
Journeys: N/A — no product user journey; these are agent tool commands and measure rules.

## Sources + coverage

Sources: the task owner's frame-box brief (client report, cause found so far, fix design, tests and checks), read in full; the task owner's second-reader findings and rulings on `ca1453a95`, read in full
Reviewer: Second reader (a separate agent, 2026-12-07) read the brief and this plan at ca1453a95: 6 blocking points (holders of same-origin frames, object and embed counted as frame boxes; every axe rule dropped inside the group; no contrast near miss; Semgrep log without output; plan wording; real pages were embed markup). All fixed with failing tests first in 6cc61f6f1 and 21d120492, code in c7177af55.
Deliverables: None

- Brief report 1, contrast at the holder inside the frame wrapper and at a holder at the page end: In scope — The card form gives no frame finding in either page state
- Brief report 2, height motion at the holder and at the frame wrapper, which the project's CSS does not set: In scope — The card form gives no frame finding in either page state
- Brief report 3, near-edge of the frame 4 px outside its container: In scope — The card form gives no frame finding in either page state
- Brief cause, the holder copies the frame's style and fails contrast, and the #928 frame skip does not reach it or the wrapper: In scope — The card form gives no frame finding in either page state
- Brief fix 1, one owner for a frame box that every frame skip asks: In scope — Logic: one owner says what a frame box is
- Brief fix 2, the closed group stops at the first ancestor with other visible content: In scope — A frame holder whose parent also holds project text leaves that parent judged
- Brief fix 2, hidden or zero-size children, such as the library's aria-hidden input, do not count: In scope — The card form gives no frame finding in either page state
- Brief fix 3, the outermost group element stands for the frame for geometry and motion: In scope — A project transition on the frame's mount is found
- Brief fix 3, geometry judges the outermost element: In scope — A frame mount 4 px off the text edge is found
- Brief fix 4, contrast and every text rule skip the holder and its text: In scope — The card form gives no frame finding in either page state
- Brief fix 5, a same-origin frame keeps today's behaviour: In scope — A same-origin frame in the same wrapper keeps its findings
- Brief fix 5, the project's own faults are still found: In scope — Project text beside the frame group keeps its contrast finding
- Brief fix 5, a misaligned outermost element is still found: In scope — A frame mount 4 px off the text edge is found
- Brief tests, capture at 390, 768 and 1280 gives no finding on the card form: In scope — Capture of the card form gives no frame finding
- Brief checks, measure time on the 1,244-element page is no slower: In scope — Logic: the page script is no slower
- Brief checks, measure on installed projects with a cross-site frame, develop against this branch: In scope — Embed markup pages with live third-party frames hold, not the projects' own pages
- Brief report 1, the holder at the page end, where capture showed a grey label for a frame that the page hid with the `hidden` attribute or at size 0 (the holder copies only id, class and style): In scope — Capture shows no holder for a frame the page hides
- Reader 1, holders of same-origin unreadable frames, `object` and `embed` became frame boxes, so their project wrappers were judged in the first measure and skipped in the second; ruling: only a holder of a frame the page cannot read from another site counts: In scope — An embed's wrapper is judged before and after capture
- Reader 2, the group dropped every axe rule inside it; ruling: keep axe findings on the frame element and on project elements, and drop only those inside the frame document and on the parts the frame's library adds: In scope — An untitled frame in a project wrapper keeps its frame-title finding
- Reader 3, a project element beside the group with a contrast fault is still found: In scope — Project text beside the frame group keeps its contrast finding
- Reader 4, Semgrep and ruff with full output kept: In scope — Logic: the page script is no slower
- Reader 6, the grey label of a hidden frame in client pictures is a Hard Eng fault, fixed here if small: In scope — Capture shows no holder for a frame the page hides

## Repository context

Owners: `.hooks/ui_measure.py` (`SHOWN_JS`, what the measure rules see, and the axe filters `behind_script`, `decoration_script`, `readable_frames_script`); `.hooks/browser.py` (the capture page script that swaps a frame it cannot read for a holder); `.hooks/ui_motion.py` and `.hooks/ui_shape.py` read the shared element pass.
Same cause: the frame tests were `opaqueFrame` in `ui_motion.py` and the path walk in `readable_frames_script` (`ui_axe.py`); both now ask the owner.
Single source: the holder mark (`data-hard-eng-frame`, with the value `opaque` when the page could not read the frame) is written by `browser.py` and read only by the owner.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Acceptance + steps

- [x] The card form gives no frame finding in either page state → `tests/test_ui_frames_browser.py::test_the_card_form_gives_no_frame_finding_in_either_page_state`: a project mount div, the library's wrapper with a -4px margin and an inline height transition, a cross-site frame (localhost against 127.0.0.1) with inline height and opacity transitions, an aria-hidden input, and at the page end a frame hidden by inline style and one hidden by the `hidden` attribute, measured twice in one session at 390, 768 and 1280 (the test checks 0 holders before the first measure and 3 before the second). Red on `04a09a869` at each width: wrapper height motion, motion-guard and the input's aria-hidden-focus in the first state, and the holder's contrast, height motion and near-edge in the second. Green after. The `hidden` frame came after the fix: capture's holder does not copy that attribute, so the holder shows at the page end, and develop flags its label's contrast there (a scratch probe on develop: contrast at `div[data-hard-eng-frame=""]:nth-child(4)` and `(5)`, the form of report item 1); the test with it fails on develop and passes on this branch.
- [x] Capture of the card form gives no frame finding → `tests/test_ui_frames_browser.py::test_capture_of_the_card_form_gives_no_frame_finding`: red on `04a09a869` (the wrapper's motion findings at each width), green after.
- [x] A project transition on the frame's mount is found → `tests/test_ui_frames_browser.py::test_a_project_transition_on_the_frame_mount_is_found`: the mount's 300 ms height transition alone in both states; red on `04a09a869` (the wrapper's 350 ms and the holder's findings came too), green after.
- [x] A frame mount 4 px off the text edge is found → `tests/test_ui_frames_browser.py::test_a_frame_mount_off_the_text_edge_is_found`: near-edge 24 against 28 at the mount in both states; red on `04a09a869` (no edge finding: the bare frame was no box, and the holder sat at 24), green after. The outermost group element now counts as a box for the geometry rules, so both page states judge the same box.
- [x] A frame holder whose parent also holds project text leaves that parent judged → `tests/test_ui_frames_browser.py::test_a_frame_holder_beside_project_text_leaves_its_parent_judged`: the parent's own 300 ms height transition is found in both states, and nothing from the holder; red on `04a09a869`, green after. The holder's label now sits in a child element, so it is inside the group even when the holder is the outermost element.
- [x] A same-origin frame in the same wrapper keeps its findings → `tests/test_ui_frames_browser.py::test_a_same_origin_frame_in_the_same_wrapper_keeps_its_findings`: the wrapper's and the frame's height motion in both states, with no holder; green before and after. The #928 tests in the same file stay green, among them the opaque frame's own resize, which motion still skips on the frame box itself.
- [x] An embed's wrapper is judged before and after capture → `tests/test_ui_frames_browser.py::test_a_wrapper_around_an_embed_is_judged_before_and_after_capture`: a same-origin PDF `embed` with a border in a wrapper 4 px off the text edge gives near-edge 24 against 28 in both states. Red on `6cc61f6f1` (no edge in the second state: the embed's holder counted as a frame box, and the group top stood at 24), green on `c7177af55`. The embed has a border because a bare embed is no box in the first state while its grey holder is one in the second, as on develop.
- [x] An untitled frame in a project wrapper keeps its frame-title finding → `tests/test_ui_frames_browser.py::test_an_untitled_frame_in_a_project_wrapper_keeps_its_frame_title_finding`: a cross-site frame with no title, alone in a project div, gives axe `frame-title` in the first state. Red on `6cc61f6f1` (dropped as an element inside the group), green on `c7177af55`. After capture the frame is a holder div, which axe does not check for a title, on develop too.
- [x] Project text beside the frame group keeps its contrast finding → `tests/test_ui_frames_browser.py::test_project_text_beside_the_frame_group_keeps_its_contrast_finding`: grey project text next to the card mount gives the same contrast finding in both states, and nothing else; green before and after (a near miss).
- [x] Capture shows no holder for a frame the page hides → `tests/test_ui_frames_browser.py::test_capture_shows_no_holder_for_a_frame_the_page_hides`: after a measure, only the card frame's holder shows; the holders of the `hidden` frame, a borderless 0 by 0 frame and the library's hidden frame do not. Red on `21d120492` (3 holders shown), green on `c7177af55`.
- [x] Logic: one owner says what a frame box is → N/A — code reading: `opaqueFrame`, `frameBox`, `frameTops`, `framed` and `frameParts` live only in `SHOWN_JS` of `.hooks/ui_measure.py`; `frameBox` takes a holder only with the `opaque` mark; `shown` drops every element inside a group and every holder's label, so the element pass, `visible`, the texts and the controls skip them; motion (`.hooks/ui_motion.py`) skips a frame box, the shared pass (`.hooks/ui_shape.py`) counts a group top as a box and names no finding after text inside a group, `behind_script` drops axe findings only on the library's parts between the frame and the group top and on holder labels, and `readable_frames_script` (moved from `.hooks/ui_axe.py`) uses `opaqueFrame`. A search of the hooks folder for `iframe,frame`, `contentDocument` and `hard-eng-frame` finds only that owner and the capture page script in `.hooks/browser.py`, which decides what to read and mask, not what a rule skips.
- [x] Logic: the page script is no slower → N/A — timed, not a test: the card form page of the tests (17 elements, 3 cross-site frames, so the group path runs), 2 interleaved calls a side in each of 2 rounds: new 5.4, 5.3, 5.3 and 5.3 ms, old 5.4, 5.4, 5.3 and 5.3 ms (paired gap 0.0 to -0.1 ms). The 1,244-element page has no frame, so it times only the added frame query and set lookup: each call the median of 50 page script runs after 1 warm run, 2 interleaved calls a side in each of 2 rounds, on a Mac at load 350 to 415: round 1 new 116.6 and 115.0 ms, old 124.9 and 115.3 ms (paired median -4.30 ms); round 2 new 113.8 and 113.4 ms, old 110.9 and 115.5 ms (+0.40 ms). The sign changes, so the gap is noise. Ruff format and check on the 5 changed hook files and the test file: 6 files already formatted, all checks passed; Semgrep `performance.yaml` and `python.yaml` on the 5 changed hook files on `c7177af55`: 13 rules, 0 findings.
- [x] Embed markup pages with live third-party frames hold, not the projects' own pages → N/A — a run with live frames, not a test; the projects' own pages are not checked: 3 installed projects hold a cross-site frame (p1 a hosted card form on its checkout page, p2 a video and a map frame on its listing pages, p3 a sandboxed preview frame on a signed-in admin page). Their pages need their own backends, so the check used each project's own embed markup and options with the live third-party frames, measured twice in one session at 390, 768 and 1280, develop against this branch. p1 shape (the live card form with p1's options and Stripe's public test key): develop gives the wrapper's height motion and motion-guard in the first state and the holder's contrast, height motion and a 4 px near-edge in the second, at each width; all false (the library's and Hard Eng's own). This branch gives only `press-style` on the page's own button, which both sides give. p2 shape (live video and map frames in p2's wrapper markup): develop only, the holder contrast for both frames in the second state, false; this branch only, `off-scale-radius` 16 px on the rounded wrapper of each frame, true against the test scale of 4, 8 and 12 (a visible 16 px corner); not checked against p2's DESIGN.md. p3 is not checked: its frame has its own border and sits beside text, so its group is the frame alone, as #928 already judged it. Rerun on `c7177af55`: the same lines on this branch at every width and in both states.

## Baseline + execution

Result: Passed
Evidence: Base develop `c71d3dc52`. A scratch page of the reported form, measured twice in one session at 390 and 1280: the first measure gives height motion on the wrapper and motion-guard; the second adds a near-edge of the holder against the text edge (20 against 24), height motion on the holder and axe contrast on the holder.
Execution: one builder; failing tests, then the owner and its readers.

## Risks + recovery

The outermost group element now counts as a box for the geometry rules, so a cross-site embed with no border is judged by the edge and corner rules where it was not before. A holder of a same-origin frame, an `object` or an `embed` is still a grey box in the second measure where the bare element was no box in the first, as on develop. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Tests: the 64 test files that load a changed hook module (`browser`, `ui_measure`, `ui_motion`, `ui_shape` or `ui_axe`, directly or through the browser and measure helpers), `-n 6`. On `c7177af55`, at load 210 to 245: 1,420 passed, 0 failed, in 1,281 s. Before the reader fixes, on `7e9c7ca3c` at load 350 to 415: 1,415 passed, 1 failed, `tests/test_ui_frames_browser.py::test_capture_waits_for_scripts_the_page_loads_after_load` (the five-script chain did not end inside the 3 s settle limit at 768); it and the two other capture wait tests then passed alone (3 passed, load 145). The settle wait is in `.hooks/ui_requests.py`, which this change does not touch. The frame file alone: 16 passed four times before the reader fixes; 20 passed twice after them. The file's shard weight in `hard-eng.shard-times.json` went from 9,217 to 21,447 ms: its 20 tests took 2.33 times the 8 before in one run. `ruff format` and `ruff check` passed; Semgrep `performance.yaml` and `python.yaml` on the 5 changed hook files: 13 rules, 0 findings. `.hooks/browser.py` is at 998 lines and gets no new import.
E2E: N/A — agent tool command with no user journey; the tests drive the real `browser measure` and `browser capture` commands in the real browser.
Real service: N/A — no remote service; the real-project run is under Acceptance.
AI calls: N/A — the change adds no AI call.
Retro: The #928 tests measured each page once in a session, but capture swaps a frame it cannot read for a holder, so every later measure in that session judged the holder and the frame's wrapper. This escaped bug is now caught by `tests/test_ui_frames_browser.py::test_the_card_form_gives_no_frame_finding_in_either_page_state`, which measures twice in one session and checks that the holder is there. A rule that skips page parts is tested in both page states: before and after capture changes the page.

Delivery target: Merge
Delivery: Pending — required remote proof.
