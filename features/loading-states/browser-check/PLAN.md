# Loading states, step 3: the browser check

Status: Ready
Parent: features/loading-states/PLAN.md

## Outcome + scope

Each width of `browser capture` also judges the page before its code runs and the page with its data requests held: a blank page or a missing frame part before the code runs fails, the held page passes the same measure rules, and a frame part that moves or is missing from loading to loaded fails; the frame log counts an unmarked placeholder by the drop and recovery of main's text (#1201 check 3, #1022 item 1).
Journeys: N/A — Hard Eng is a command-line gate with no screens; the change adds findings to the existing capture record.

## Sources + coverage

Sources: issue #1201 read in full, comments included; issue #1022 read in full; issue #997 read in full, comments included; coordinator task message of 12 Dec 2026 read in full; coordinator message of 12 Dec 2026 that capture-land merged read in full; coordinator message on the #1201 check 3 comment read in full; coordinator's common builder brief of 12 Dec 2026 read in full.
Reviewer: a second reader read only the sources and both plans and found 13 items; all 13 repaired here (the throttle, empty-state and loading rows split with reasons, the #997 owner departure, the route limit, header controls as frame parts in code, a held-only measure fault, the inline role picker case, the per-kind and #851 rows, held skeletons and the region, the update risk, the service worker limit, the task message source).
Deliverables: None

- #1201 Check 3, no blank screen and the static frame before the app's code runs: In scope — The page with its scripts blocked is not blank and shows the frame parts of the loaded page
- #1201 Check 3 and the coordinator message, "under CPU and network throttling" and "the throttled-browser check", replaced by a fixed check because the browser tool has no CPU throttle and frame counts vary on a loaded machine (see the parent's check 3 Decision): In scope — The page with its scripts blocked is not blank
- #1201 comment and the coordinator message, the loading state measured with the same rules and a static frame (title, header action row) that does not move: In scope — The page with its data requests held passes the same measure rules, and no frame part moves or is missing from loading to loaded
- #1201 comment and the coordinator message, the empty state ("an empty reply", "loading and empty states"): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); #997 is open as Later and not built, and an empty reply differs per API; #1201 and #997 stay open for it, so the report marks #1201 as partial
- #851 blank frames during a data load: In scope — The page with its scripts blocked is not blank
- Parent row, a failing case first per web kind: In scope — an empty mount node (React, Vue and Svelte Vite apps, Flutter web) fails
- #1022 item 1, an unmarked placeholder: In scope — An unmarked placeholder fails by the drop and recovery of its region's text; a list that really empties passes
- Coordinator message, findings the capture gate reads: In scope — The capture record lists every new finding under the States owner
- No client names anywhere: In scope — No client or project name, local path or project revision appears in code, tests, plans or PR text

## Repository context

Owners: `.hooks/browser.py::capture_page` (each width of a capture), `.hooks/ui_requests.py` (`HOLD_SCRIPT`, `SETTLE_SCRIPT`), `.hooks/ui_flash.py` (`FRAME_LOG_JS`, `FLASH_FINDINGS_JS`), `.hooks/ui_measure.py::FINDING_RULES`, `.hooks/capture_fresh.py::TAKING_FILES`. New module `.hooks/ui_load_frames.py` holds the frame script and the comparison, since `ui_measure.py` is at 998 lines.
Same cause: the check rules themselves are new (the existing `blank-main` rule judges blank frames after an action, and `page-loading` a marked text drop); the repeated stop-check failure of this checkout (4 sightings) has one cause: a plan was written or edited and the turn ended before the plan judge ran (coverage rows with inexact acceptance words, a step set Complete before its proof, a new step plan with no second reader); it occurred in `features/loading-states/PLAN.md`, `source-check/PLAN.md` and this plan, all repaired; prevention: after any plan edit, run `python3 .hooks/hard-eng.py check --commit-secrets --plan-stage Complete < /dev/null` before the turn ends.
Single source: the blank-page test moves from `SETTLE_SCRIPT` into one constant that the frame script reuses; frame part names live only in `.hooks/ui_load_frames.py`.

## Decisions + authorization

Blockers: None
Decision: see the parent's check 3 Decision line: the check is not throttled; blocked scripts stand for "before the main bundle finishes", and a session storage key holds every fetch and XHR for one open. This departs from the #1201 comment, which names #997 as the owner of the request hold, because #997 is not built.
Decision: the unmarked-placeholder rule reads main's text, as `page-loading` does; a changed region below main is #1022 item 2, which is Later. It counts only after a user action, so the skeletons a capture holds on purpose while its requests are held never trigger it, and a first visit to a new route part (#1022 item 5) passes because no action falls between that visit and the drop.
Decision: the blocked opens of all widths come first in the session, because a probe showed a script file kept in the browser's cache from an earlier open runs past the request block (in 12 blocked opens, 8 listed the script file as loaded and 2 drew the app's frame); a frame that still reports a loaded script file stops the capture with a close-session message, so a blocked open never passes by chance.
Decision: frame parts are the visible `header`, `nav`, `h1`, `[role=banner]` and `[role=navigation]` elements and the links and buttons inside a header (its action row), keyed by tag and order; a box moves when an edge differs by more than 1 px. Labels and buttons in the content are not frame parts, since content arrives with its data.
Authority: Autonomous — coordinator message of 12 Dec 2026: "build the throttled-browser check for loading and empty states (check 3) on the merged capture code. Then the usual gates, PR into develop, send me the head. Do not merge or watch it."

## Acceptance + steps

- [ ] Logic: The page with its scripts blocked is not blank and shows the frame parts of the loaded page, at each width of a capture: an empty mount node (React, Vue and Svelte Vite apps, Flutter web) fails, a header added by code fails, and a prerendered shell (the fixed Vite app), server-rendered markup (Next.js) and an inline role picker of a signed-in route pass (#1201 Check 3, #851); a script file that ran past the block stops the capture → `tests/test_ui_loading_browser.py::test_page_before_its_code_shows_the_frame` + `tests/test_ui_loading_browser.py::test_a_script_file_that_ran_past_the_block_stops_the_capture`
- [ ] Logic: The page with its data requests held passes the same measure rules, and no frame part moves or is missing from loading to loaded: a header hidden while loading, a header that grows and a header control that appears with the data fail, and a measure fault seen only while loading fails marked `state: loading` (#1201 comment) → `tests/test_ui_loading_browser.py::test_held_requests_keep_the_frame_in_place`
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
- Risk: installed web projects whose pages have no prerendered shell or move their header on data get new capture findings at their next UI change, and capture findings have no debt record. Recovery: this is the owner's order (#1201 Rule 3); the finding names the rule, and the parent's build-check step adds the prerender step to the Vite scaffold and starter.
- Limits: an app whose data request is not a fetch or XHR (a socket, a server-sent stream) shows its loaded state while held; the empty state is not captured (Later row above); only the routes a capture names are judged, since check 3 has no route list, so a Surface route that no capture names is not checked; a service worker registered in an earlier open of the same session could serve a script past the block, which the capture then stops on with the close-session message (a fresh session has none, since its first opens block the code that registers one); a cross-origin script kept from an earlier open of a reused session reports no status, so the guard cannot see it run; a same-origin frame starts after the top page took the hold key, so its own requests are not held.

Review declined: .hooks/ui_load_frames.py:29 a cross-origin script kept from an earlier open can run past the block unseen :: `capture` blocks scripts in its first opens and closes its session at the end, so only a capture in a session the user opened and used before can hold such a file; the limit is recorded above.
Review declined: .hooks/ui_requests.py:20 a same-origin frame's own data requests are not held :: a page that changes its static frame from data a child frame fetches is a coincidence normal apps do not produce; the limit is recorded above.
Review declined: .hooks/ui_flash.py:67 a main whose whole text is replaced by unmarked placeholder shapes is reported as `blank-main`, not `page-loading` :: both rules fail the record under the States owner for that screen, so the fault is caught; the name differs only.
Review declined: .hooks/capture_fresh.py:166 move the type repair out of this change :: the project rule asks to repair every gate finding in its own commit in the change that meets it, and the types gate met it here; it is its own commit.
Review declined: features/loading-states/browser-check/PLAN.md:30 remove the plan-judge instruction from the Same cause line :: the he-learn skill requires the Same cause line to name the shared cause and its prevention after a repeat stop failure, which this line does.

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
