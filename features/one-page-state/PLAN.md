# One capture record shows one page state (#1438)

Status: Ready

## Outcome + scope

`browser capture` and `browser measure` keep a record only when the picture and the measure come from one page state. A capture also keeps no record of a loaded page that still shows the loading view of the held page. Non-goals: the error view of a failed data request, a new option and a new dependency.
Journeys: N/A — Hard Eng is a command-line gate with no screens; the change is inside `browser capture` and `browser measure`.

## Sources + coverage

Sources: issue #1438 with its comments, read in full; the coordinator's brief for builder "e", read in full.
Reviewer: Pending
Deliverables: None

- #1438 the measure and the picture of one record must come from one page state: In scope — a page that changes between the measure and the picture is measured and pictured again
- #1438 a changed page is measured again within a fixed limit, or ends with a capture fault and no record: In scope — a page whose elements change in every take ends the capture with no record
- #1438 a page with ordinary small movement is no fault: In scope — a page with a clock, a carousel or a ticker keeps its record
- #1438 a loaded open that still shows the held page's loading view when the settle ends is a capture fault: In scope — a loaded page that still shows the held loading view ends the capture with no record
- #1438 a loaded page that only looks like the held page: In scope — a loaded page that sends no data request or changed its text keeps its record
- #1438 find out whether the held open can make the loaded open show an error view in an app that does not retry: In scope — Repository context says whether the held open can make the loaded open show an error view
- #1438 an app that keeps the failure of the held open in browser storage shows its error view in the loaded open: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); clearing the storage between the two opens can also remove the sign-in of the app, so it needs its own design
- #1438 comment, a loaded capture that shows the app's error view must not pass (the text of the loaded page equals the text of the failed-data open): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the coordinator's brief for this work names the loading view only, and this ask stays open on #1438
- #1438 comment, the hold does not pass to the loaded open through session storage: Proposal — nothing to build, the comment rules this cause out; yes — user, the coordinator's brief: "With a fixture, find out whether the held open can make the loaded open show an error view"
- #1438 tests, a fixture page that changes state between the measure and the picture: In scope — a page that changes between the measure and the picture is measured and pictured again
- the coordinator's brief, the late image and font check stays after the comparison: In scope — the late image and font check runs after the comparison
- the coordinator's brief, the added time per capture: In scope — The added time of one capture is measured and stands in the Evidence line

## Repository context

Owners: `shoot_page` in `.hooks/browser.py` takes the picture of each record; `.hooks/ui_held_view.py` owns the cheap reads of a page; `.hooks/ui_load_frames.py` owns the opens of a capture and the wait past the held view. New `.hooks/ui_one_state.py` owns the take of one measure and picture, because `browser.py` is at the limit of 1,000 lines. `.hooks/capture_fresh.py` names the hook files that change a capture, so it names the new module.
Same cause: `browser measure` and a capture with a `click` step keep their records through the same `shoot_page`, so they get the same comparison. Only a capture without a `click` step has a held page, so only it gets the loading view fault.
Single source: the comparison reads the page with the script of the held view (`VIEW_SCRIPT`, loading marks, skeleton bones); the loading view fault reuses `past_held`. No existing code gave this fault: `check_settled` reads only the HTTP status and the blank flag, and `past_held` ran only for the failed and empty opens.
Held open and error view, proved with a fixture on the base: yes, in one case. An app with its own time limit on a data request gives up while the capture holds the request. When it keeps that failure in browser storage, the loaded open shows the error view at each later width, and the capture reports it clean. When it keeps the failure only in the page, the loaded open shows the data, because each open is a new document and the hold key is removed at once. A held request never reaches the server.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's brief for builder "e" (the design of the comparison, the limit of 2 more tries, and the loading view fault).

- Decision: the signature is the set of kinds (element name and role) of the shown elements, the loading marks, the skeleton bones and the text with clock times removed. Positions, sizes and counts are not in it, so movement does not change it.
- Decision: a difference in any part takes the measure and the picture again, at most 2 more times.
- Decision: after the last take, only a difference in kinds, marks or bones is a fault. A page whose text alone changes in each take keeps the last take, so a ticker or a carousel is no fault.
- Decision: the take reads the page before the measure and after the picture. The two reads around the hiding of personal data run in the same script step as the hiding, so hidden emails make no difference.
- Decision: a later take measures the page as the first take left it, with emails, phone numbers and frames hidden, which is what its picture shows. It removes the rings first.
- Decision: the loaded page shows the held loading view when it has the held text with a loading mark or a skeleton bone and does not move past it within the wait of `past_held`, while a data request is open or started in the last 5 s.

## Acceptance + steps

- [ ] Regression: a page that changes between the measure and the picture is measured and pictured again → `tests/test_ui_one_state_browser.py::test_a_page_that_changes_between_the_measure_and_the_picture_is_taken_again`
- [ ] Regression: a page whose elements change in every take ends the capture with no record → `tests/test_ui_one_state_browser.py::test_a_page_that_changes_in_every_take_keeps_no_record`
- [ ] Logic: a page with a clock, a carousel or a ticker keeps its record → `tests/test_ui_one_state_browser.py::test_ordinary_movement_keeps_its_record`
- [ ] Regression: a loaded page that still shows the held loading view ends the capture with no record → `tests/test_ui_one_state_browser.py::test_a_loaded_page_that_still_shows_the_held_loading_view_keeps_no_record`
- [ ] Logic: a loaded page that sends no data request or changed its text keeps its record → `tests/test_ui_one_state_browser.py::test_a_loaded_page_that_only_looks_like_the_held_page_keeps_its_record`
- [ ] Logic: the late image and font check runs after the comparison → `tests/test_ui_one_state_browser.py::test_the_late_check_runs_after_the_comparison`
- [x] Repository context says whether the held open can make the loaded open show an error view → N/A — a finding of a fixture run, not behavior
- [ ] The added time of one capture is measured and stands in the Evidence line → N/A — a measured time is not a repeatable test

## Baseline + execution

Result: Passed
Evidence: On the starting commit (`2e6b929d0`), `check --static` stops on one fault only: the plan of the loading reads waits for its second reader, which the coordinator adds.
Execution: One builder. Order: this plan, the failing tests, the change, the guide text, the record of the results.

## Risks + recovery

- A change of words alone, with the same elements and no loading mark, that happens again in each take is kept as movement.
- A page that changes its kinds of elements faster than one take, such as a carousel with unlike slides each second, ends with the fault.
- A page with moving text is taken three times, so its capture is slower.
- A loaded page with the held text and a decorative loading mark or empty painted box, whose data requests change no text, waits up to 5 s at each width; a request that never ends makes it a fault.
- A loading view that stays after all its requests ended more than 5 s ago is kept as a record, as before.
- Recovery: revert the change commit.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: not run yet.
E2E: N/A — no user journey changes; the tests drive a real browser on local pages.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: not yet.

Delivery target: Merge
Delivery: Pending — required remote proof.
