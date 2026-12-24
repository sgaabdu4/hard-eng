# One capture record shows one page state (#1438)

Status: Complete

## Outcome + scope

`browser capture` and `browser measure` take the measure and the picture again when the page changed between them. A page that still changes keeps its last take, marked `page_changed: true`. No record is kept when the loading view shows on one side alone in every take, or when a loaded page still shows the loading view of the held page while a data request stays open. This work does not close #1438: the error view ask of its comment stays open. Non-goals: the error view of a failed data request, a new option and a new dependency.
Journeys: N/A — Hard Eng is a command-line gate with no screens; the change is inside `browser capture` and `browser measure`.

## Sources + coverage

Sources: issue #1438 with its comments, read in full; the coordinator's brief for builder "e", read in full.
Reviewer: a fresh reader probed the branch and found that normal live pages lost their record, that finished pages with a repeated request were refused, that a later take added a false layout shift and that guide sentences were not true; this version repairs them, and the repairs are not read again.
Deliverables: None

- #1438 the measure and the picture of one record must come from one page state: In scope — a page that changes between the measure and the picture is measured and pictured again
- #1438 a changed page is measured again within a fixed limit: In scope — a large page that keeps moving keeps a record marked page_changed
- #1438 a changed page ends with a capture fault and no record: In scope — a page that shows its loading view at every measure and not in the picture keeps no record
- #1438 tests, no record whose picture and findings disagree: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the coordinator's brief keeps the record of a page that keeps moving and marks it `page_changed`, so such a record can disagree
- #1438 a page with ordinary small movement is no fault: In scope — a page with a clock, a carousel or a ticker keeps its record
- the coordinator's brief, a later take adds no layout shift: In scope — a later take adds no layout shift, and a real shift stays a finding
- the coordinator's brief, a finished page that sends a request again is no fault: In scope — a finished page that sends a request again keeps its record
- #1438 a loaded open that still shows the held page's loading view when the settle ends is a capture fault: In scope — a loaded page that still shows the held loading view ends the capture with no record
- #1438 a loaded page that only looks like the held page: In scope — a loaded page that sends no data request or changed its text keeps its record
- #1438 find out whether the held open can make the loaded open show an error view in an app that does not retry: In scope — Repository context says whether the held open can make the loaded open show an error view
- #1438 an app that keeps the failure of the held open in browser storage shows its error view in the loaded open: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); clearing the storage between the two opens can also remove the sign-in of the app, so it needs its own design
- #1438 comment, a loaded capture that shows the app's error view must not pass (the text of the loaded page equals the text of the failed-data open): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the coordinator's brief for this work names the loading view only, and this ask stays open on #1438
- #1438 comment, the hold does not pass to the loaded open through session storage: Proposal — nothing to build, the comment rules this cause out; yes — user, the coordinator's brief: "With a fixture, find out whether the held open can make the loaded open show an error view"
- #1438 tests, a fixture page that changes state between the measure and the picture: In scope — a page that changes between the measure and the picture is measured and pictured again
- the coordinator's brief, the late image and font check stays after the comparison: In scope — the late image and font check runs after the comparison
- the coordinator's brief, the guide names a way out for a page that never stays still: In scope — the guide names the way out for a page that never stays still
- the coordinator's brief, the added time per capture: In scope — The added time of one capture is measured and stands in the Evidence line

## Repository context

Owners: `shoot_page` in `.hooks/browser.py` takes the picture of each record and writes it; `.hooks/ui_held_view.py` owns the cheap reads of a page; `past_loading_view` in `.hooks/ui_load_frames.py` owns the wait and the fault of a loaded page in the held view. `.hooks/ui_one_state.py` owns the take of one measure and picture and the `page_changed` mark, because `browser.py` is near the limit of 1,000 lines. `.hooks/capture_fresh.py` names the hook files that change a capture, so it names this module.
Same cause: `browser measure` and a capture with a `click` step keep their records through the same `shoot_page`, so they get the same comparison. Only a capture without a `click` step has a held page, so only it gets the loading view fault.
Single source: the comparison reads the page with the script of the held view (`VIEW_SCRIPT`, loading marks, skeleton bones); the loading view fault reads marks, skeleton bones and requests with the script of the loaded page (`LOADED`). No existing code gave this fault: `check_settled` reads only the HTTP status and the blank flag, and `past_held` takes a request that was sent twice as proof of a retry, which refused finished pages.
Held open and error view, proved with a fixture on the base: yes, in one case. An app with its own time limit on a data request gives up while the capture holds the request. When it keeps that failure in browser storage, the loaded open shows the error view at each later width, and the capture reports it clean. When it keeps the failure only in the page, the loaded open shows the data, because each open is a new document and the hold key is removed at once. A held request never reaches the server.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's brief for builder "e" (the comparison, the limit of 2 more tries and the loading view fault) and for builder "e3" (no record is lost because a page keeps moving).

- Decision: the signature is the set of kinds (element name and role) of the shown elements, the loading marks, the skeleton bones and the text with clock times removed. Positions, sizes and counts are not in it, so movement does not change it.
- Decision: a difference in any part takes the measure and the picture again, at most 2 more times.
- Decision: after the last take, a page that still differs keeps that take; its record gets `page_changed: true` and the command names it.
- Decision: the one fault of the take: in every take, one side (measure or picture) has a loading mark or skeleton bone that the other lacks and less than half of the other's text. A spinner, typing dots or a toast beside the content leave the text, so they are no loading view.
- Decision: `layout-shift` comes from the first measure, because a take pins fixed boxes and hides text, and the browser keeps those shifts.
- Decision: the take reads the page before the measure and after the picture. The two reads around the hiding of personal data run in the same script step as the hiding, so hidden emails make no difference.
- Decision: a later take measures the page as the first take left it, with emails, phone numbers and frames hidden, which is what its picture shows. It removes the rings first.
- Decision: the loaded page keeps no record only when a data request is open after the settle and the same request is still open through 8 waits of 1 s and their settles, with the held text and a loading mark or skeleton bone of the held page. A page with no open request costs no wait.

## Acceptance + steps

- [x] Regression: a page that changes between the measure and the picture is measured and pictured again → `tests/test_ui_one_state_browser.py::test_a_page_that_changes_between_the_measure_and_the_picture_is_taken_again`; fixed file `.hooks/ui_one_state.py`
- [x] Regression: a large page that keeps moving keeps a record marked page_changed → `tests/test_ui_one_state_browser.py::test_a_large_page_that_keeps_moving_keeps_a_marked_record`; fixed file `.hooks/ui_one_state.py`
- [x] Logic: a page that shows its loading view at every measure and not in the picture keeps no record → `tests/test_ui_one_state_browser.py::test_a_page_in_its_loading_view_at_every_measure_keeps_no_record`
- [x] Logic: a later take adds no layout shift, and a real shift stays a finding → `tests/test_ui_one_state_browser.py::test_a_later_take_adds_no_layout_shift`
- [x] Logic: a finished page that sends a request again keeps its record → `tests/test_ui_one_state_browser.py::test_a_finished_page_that_sends_a_request_again_keeps_its_record`
- [x] Logic: a page with a clock, a carousel or a ticker keeps its record → `tests/test_ui_one_state_browser.py::test_ordinary_movement_keeps_its_record`
- [x] Logic: a loaded page that still shows the held loading view ends the capture with no record → `tests/test_ui_one_state_browser.py::test_a_loaded_page_that_still_shows_the_held_loading_view_keeps_no_record`
- [x] Logic: a loaded page that sends no data request or changed its text keeps its record → `tests/test_ui_one_state_browser.py::test_a_loaded_page_that_only_looks_like_the_held_page_keeps_its_record`
- [x] Regression: a finished page with a painted box or a goal bar and an open live channel keeps its record (second reader) → `tests/test_ui_one_state_browser.py::test_a_finished_page_with_a_live_channel_keeps_its_record`; fix in `.hooks/ui_load_frames.py`
- [x] the late image and font check runs after the comparison → N/A — the diff shows the order: `take` returns before `shoot_page` calls the check
- [x] Repository context says whether the held open can make the loaded open show an error view → N/A — a finding of a fixture run, not behavior
- [x] the guide names the way out for a page that never stays still → N/A — guide text in the browser reference of the e2e skill, not behavior
- [x] The added time of one capture is measured and stands in the Evidence line → N/A — a measured time is not a repeatable test

## Baseline + execution

Result: Passed
Evidence: On the starting commit, `check --static` stops on one fault only: the plan of the loading reads waits for its second reader, which the coordinator adds.
Execution: One builder. Order: this plan, the failing tests, the change, the guide text, the record of the results.

## Risks + recovery

- A record marked `page_changed` can hold a picture and findings of two states. A page that never stays still gets the mark at each take; pausing the movement in the test set-up removes it.
- A loading view with half or more of the text of the loaded content, such as on a page whose header holds most of its words, is no fault: the record is kept and marked.
- A poll that replaces most of the page's text with a spinner or skeleton counts as a loading view while it shows. When all 3 takes meet it, the record is refused; this depends on timing.
- A change that comes and goes between two reads is not seen.
- A shift that happens only after the first measure is not reported.
- A finished page whose text equals the held page's, with a moving dot and a data request that stays open (a long poll) is refused. With only a painted box or a bar with a value it keeps its record and prints a note, so a still skeleton that waits for ever is kept too. A `fetch` reply that streams and has sent its headers is not an open request.
- A loading view whose requests have all ended, such as an app between two tries, is kept as a record.
- A loaded page with a slow poll that is open after the settle costs about 4 s more at that width.
- A page that keeps changing is taken three times, so its capture is slower.
- Recovery: revert the change commits.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On 24 Dec 2026, on the code with the second reader's repair: the 2 cases of the live channel and the 3 cases of a loaded page in or like the held view pass. The test files that name a changed module gave 1,286 passed in the second reader's copy; one failed there and on the base, because that machine has an old Git. CI runs the whole suite.
Time: one capture of 3 widths of a local page with 120 cards, three runs on each side on a shared machine: a still page 19.6 to 20.1 s without this change and 18.8 to 20.0 s with it; a page whose words change every 50 ms 19.7 to 21.3 s without and 26.0 to 27.5 s with it, about 6 s more for 2 more takes at each width.
Normal pages tried: an unlike-slides carousel, typing dots, a toast every 4 s and a poll with a 0.5 s spinner with 1, 50, 120 and 400 cards each keep their record; so do static, clock, countdown, marquee, busy region, load-more line, email and frame, slow poll, data rows, retry and streamed-reply pages in a capture.
`hook_work.py`: not run for this plan.
E2E: N/A — no user journey changes; the tests drive a real browser on local pages.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Agent case: a new Claude agent answered 2 questions on the changed rules from the guide alone; 2 of 2 right against a rubric written first.
Codex is not tested: the owner chose the Claude test only for changed rule text.
Retro: the first signature read ran in its own step and missed a change that came right after the personal data was hidden, so the two reads now run in that step. The first version was tested on small pages only, where a take is short; the tests now use 120 cards, a fixed bar and a repeated request. No escaped bug.

Delivery target: Merge
Delivery: Pending — required remote proof.
