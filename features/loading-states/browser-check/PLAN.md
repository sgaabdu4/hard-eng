# Loading states, step 3: the browser check

Status: Ready
Parent: features/loading-states/PLAN.md

## Outcome + scope

Each width of `browser capture` also judges the page before its code runs and the page with its data requests held: a blank page or a missing frame part before the code runs fails, the held page passes the same measure rules, and a frame part that moves or is missing from loading to loaded fails; the frame log counts an unmarked placeholder by the drop and recovery of main's text (#1201 check 3, #1022 item 1).
Journeys: N/A — Hard Eng is a command-line gate with no screens; the change adds findings to the existing capture record.

## Sources + coverage

Sources: issue #1201 read in full, comments included; issue #1022 read in full; issue #997 read in full, comments included; coordinator message of 12 Dec 2026 that capture-land merged read in full; coordinator message on the #1201 check 3 comment read in full; coordinator's common builder brief of 12 Dec 2026 read in full.
Reviewer: none for this step plan yet; the closing `challenge` round reads it with the code.
Deliverables: None

- #1201 Check 3, no blank screen and the static frame before the app's code runs: In scope — The page with its scripts blocked is not blank and shows the frame parts of the loaded page
- #1201 comment, the loading state measured with the same rules and a static frame that does not move: In scope — The page with its data requests held passes the same measure rules, and no frame part moves or is missing from loading to loaded
- #1022 item 1, an unmarked placeholder: In scope — An unmarked placeholder fails by the drop and recovery of its region's text; a list that really empties passes
- Coordinator message: "build the throttled-browser check for loading and empty states (check 3) on the merged capture code": In scope — The capture record lists every new finding under the States owner
- No client names anywhere: In scope — No client or project name, local path or project revision appears in code, tests, plans or PR text

## Repository context

Owners: `.hooks/browser.py::capture_page` (each width of a capture), `.hooks/ui_requests.py` (`HOLD_SCRIPT`, `SETTLE_SCRIPT`), `.hooks/ui_flash.py` (`FRAME_LOG_JS`, `FLASH_FINDINGS_JS`), `.hooks/ui_measure.py::FINDING_RULES`, `.hooks/capture_fresh.py::TAKING_FILES`. New module `.hooks/ui_load_frames.py` holds the frame script and the comparison, since `ui_measure.py` is at 998 lines.
Same cause: N/A — new rules, not a bug fix; the existing `blank-main` rule already judges blank frames after an action, and the existing `page-loading` rule judges a marked text drop.
Single source: the blank-page test moves from `SETTLE_SCRIPT` into one constant that the frame script reuses; frame part names live only in `.hooks/ui_load_frames.py`.

## Decisions + authorization

Blockers: None
Decision: see the parent's check 3 Decision line: blocked scripts stand for "before the main bundle finishes", and a session storage key holds every fetch and XHR for one open.
Decision: the blocked opens of all widths come first in the session, because a probe showed a script file kept in the browser's cache from an earlier open runs past the request block (in 12 blocked opens, 8 listed the script file as loaded and 2 drew the app's frame); a frame that still reports a loaded script file stops the capture with a close-session message, so a blocked open never passes by chance.
Decision: frame parts are the outermost visible `header`, `nav`, `h1`, `[role=banner]` and `[role=navigation]` elements, keyed by tag and order; a box moves when an edge differs by more than 1 px.
Authority: Autonomous — coordinator message of 12 Dec 2026: "build the throttled-browser check for loading and empty states (check 3) on the merged capture code. Then the usual gates, PR into develop, send me the head. Do not merge or watch it."

## Acceptance + steps

- [ ] Logic: The page with its scripts blocked is not blank and shows the frame parts of the loaded page, at each width of a capture: an empty mount node and a canvas app fail, a prerendered shell and server-rendered markup pass (#1201 Check 3); a script file that ran past the block stops the capture → `tests/test_ui_loading_browser.py::test_page_before_its_code_shows_the_frame` + `tests/test_ui_loading_browser.py::test_a_script_file_that_ran_past_the_block_stops_the_capture`
- [ ] Logic: The page with its data requests held passes the same measure rules, and no frame part moves or is missing from loading to loaded (#1201 comment) → `tests/test_ui_loading_browser.py::test_held_requests_keep_the_frame_in_place`
- [ ] Logic: An unmarked placeholder fails by the drop and recovery of its region's text; a list that really empties passes (#1022 item 1) → `tests/test_ui_flash_guards.py::test_unmarked_placeholder_counts_by_text_drop_and_recovery`
- [ ] Logic: The capture record lists every new finding under the States owner, and the measure verdict fails on each (coordinator message) → `tests/test_ui_loading_browser.py::test_new_findings_fail_the_capture_record`
- [ ] Logic: No client or project name, local path or project revision appears in code, tests, plans or PR text → N/A — no test proves an absence; a search of the branch diff and the PR text for the name of each local installed project finds none, and `pr-text` passes

## Baseline + execution

Result: Passed
Evidence: see the parent plan's baseline.
Execution: one builder (this session); failing browser tests first, then the hold key and settle change, the frame script and comparison, the capture steps and the frame log change.

## Risks + recovery

- Risk: a capture takes about three times as long per width. Recovery: the two extra opens skip the screenshot, the image checks and the sign-in check; the time is reported.
- Risk: every carried capture in installed projects goes stale at the next update. Recovery: none needed; a capture file edit always does this, and the report names it.
- Limits: an app whose data request is not a fetch or XHR (a socket, a server-sent stream) shows its loaded state while held; the empty state is not captured (#997).

## ux_reference

N/A — no screen change; Hard Eng is a command-line gate.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey; the browser tests drive real captures of fixture pages.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
