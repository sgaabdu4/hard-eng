# The loading reads of a capture stay true (#1480, #1044, #1722, #1261, #1325)

Status: Ready

## Outcome + scope

`browser capture` gives the same frame findings in a used session and in a new one, names a later loading state that it did not judge, and finds a failed or empty state that keeps the loading view, also one drawn with SVG shapes. Non-goals: holding each step of a request chain, the retry limit, a new option and a new dependency.
Journeys: N/A — Hard Eng is a command-line gate with no screens; the change is inside `browser capture`.

## Sources + coverage

Sources: issue #1480 with its comments, read in full; issue #1044 with its comments, read in full; issue #1722, read in full; issue #1261, read in full; issue #1325, read in full; the coordinator's brief for builder "a", read in full; the plan of the branch `fix/failure-not-shown-1261`, read in full.
Reviewer: Pending
Deliverables: None

- #1480 a reused capture session gives false findings: In scope — the frame before the code is read from a closed session at the first width
- #1480 a `frame-after-code` result that changes between takes in new sessions: In scope — a frame part counts as after the code only when a second blocked read in a new session misses it too
- #1480 the cause of the unstable result in new sessions: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); not reproduced on a real screen, and the second read removes a result that does not come twice
- #1044 whether a server that is slow on its first API answer gives a one-off `fetch-waterfall`: In scope — a server slow only on its first data reply gives no fetch-waterfall
- #1044 one retry after a no-reply error: Proposal — nothing to build, it is in `.hooks/browser.py` `capture_widths`; yes — user, the coordinator's brief: "if it gives no finding, that test proves the issue is done"
- #1722 form 1, the record names a later loading state that is not judged: In scope — a page that asks for data only after an earlier reply says so in its record
- #1722 form 2, hold and judge each step of the chain: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); one more page load for each step needs a time measure first
- #1261 a failed open that keeps the held loading view is a finding: In scope — a state that goes quiet in the held loading view records its not-shown fault
- #1261 stop retrying, so the long wait goes: In scope — a state that goes quiet in the held loading view records its not-shown fault
- #1261 a page that left the loading view, retries with backoff or never goes quiet: In scope — a page that is past the loading view, still loading or never quiet gets no not-shown fault
- #1261 an emptied reply counts as done at its headers, and a 205 reply fails in the empty open: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); `.hooks/ui_requests.py` is not a file of this builder, and the 5 s quiet time covers a shorter late body
- #1325 SVG skeleton shapes count as a loading view in the failed open: In scope — SVG skeleton shapes are a loading view and an SVG icon in an empty notice is not
- #1325 a skeleton drawn with one SVG shape, or with shapes other than boxes: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); an icon would match one shape

## Repository context

Owners: `.hooks/ui_load_frames.py` owns the state opens; `.hooks/ui_shape.py` adds the two rule names to the table of `ui_measure.py`, which has no free line; new `.hooks/ui_held_view.py` owns the reads of the held view, because `browser.py` is at the limit and the reads are one subject.  `.agents/skills/e2e/references/browser.md` describes the state rules.
`.hooks/capture_fresh.py` names the hook files that change a capture, so it names the new module, and `.hooks/ui_late.py`, which the base left out.
Same cause: the empty open has the same wait as the failed open, so both get the same quiet stop. Click pages take no frame before the code and no state open.
Single source: `QUIET_MS` and the two rule names live once. The busy mark selector stands in `.hooks/ui_held_view.py` and in the frame log of `.hooks/ui_flash.py`; one constant for both is Later, because that file is not a file of this builder.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's brief for builder "a" (these issues in this order, and take the hook, test and browser.md parts of the older branch).

- Decision: the rulings of #1261 stand as the older branch records them: 5 s quiet time, `RETRY_WAITS` as the upper bound, and skeleton boxes count only in the failed open.
- Decision: the second blocked read runs after all loaded and state opens, so it cannot change their session.
- Decision: a later request is a data request of the loaded page that started after the first reply and that the held page did not send. The note is not a finding.
- Decision: an SVG skeleton is an outer `svg` with no text, wider or taller than 64 px, with two or more `rect` shapes.

## Acceptance + steps

- [x] Regression: the frame before the code is read from a closed session at the first width → `tests/test_ui_load_reads_browser.py::test_a_session_that_already_opened_the_page_gives_no_frame_after_code`
- [x] Regression: a frame part counts as after the code only when a second blocked read in a new session misses it too → `tests/test_ui_load_reads_browser.py::test_a_frame_part_counts_as_after_code_only_when_a_second_blocked_read_misses_it`
- [x] Logic: a server slow only on its first data reply gives no fetch-waterfall → `tests/test_ui_load_reads_browser.py::test_a_server_slow_only_on_its_first_data_reply_gives_no_fetch_waterfall`
- [x] Regression: a page that asks for data only after an earlier reply says so in its record → `tests/test_ui_load_reads_browser.py::test_a_page_that_asks_for_data_only_after_a_reply_says_so_in_its_record`
- [x] Regression: a state that goes quiet in the held loading view records its not-shown fault → `tests/test_ui_load_waits_browser.py::test_a_state_that_keeps_the_held_text_is_judged_not_left_unreached`
- [x] Logic: a page that is past the loading view, still loading or never quiet gets no not-shown fault → `tests/test_ui_load_waits_browser.py::test_a_page_with_the_held_text_is_judged_by_its_loading_view` + `tests/test_ui_load_waits_browser.py::test_an_app_that_retries_with_backoff_reaches_its_error_state` + `tests/test_ui_load_waits_browser.py::test_a_held_page_whose_requests_never_stop_ends_at_the_retry_limit`
- [x] Regression: SVG skeleton shapes are a loading view and an SVG icon in an empty notice is not → `tests/test_ui_load_reads_browser.py::test_svg_skeleton_shapes_are_a_loading_view_and_an_icon_is_not`

## Baseline + execution

Result: Passed
Evidence: Base `6f497914e`, the base that the coordinator's brief names. The faults of #1480 show there: the new tests of the used session and of the missing-once page fail.
Execution: one builder. Order: this plan, the failing tests, the change, the guide text, the results.

## Risks + recovery

- An app whose retry gap is longer than 5 s gets `failure-not-shown`. The window is one constant.
- A real first-visit difference between two new sessions is not a finding now. A part that is missing each time still is.
- A request that a timer starts after the first reply is named as later, although no reply starts it. It is a note, not a finding.
- Recovery: revert the change commit.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Red: at the tests commit `bd48692fb`, `tests/test_ui_load_reads_browser.py` and `tests/test_ui_load_waits_browser.py` gave 32 failed and 11 passed. Green after the change: 43 passed. The 46 test files that run a capture or read the changed names, `-n 2`: 1522 passed, 21 failed. The 21 again, on this branch and on the base `6f497914e`: the same 20 fail on both, for causes of this machine, but for one. `test_the_taking_files_are_the_hook_files_that_run_in_a_capture` failed on the base because `ui_late.py` was not named; its own commit repairs it, and `tests/test_capture_freshness.py` gave 76 passed. `hook_work.py --base 6f497914e`: stop, pre-push, session, guard and guard-sibling have counts head <= base and CPU inside the control band.
Not checked: a real screen of an installed project; a model run on the guide text; the second reader.
E2E: N/A — no user journey changes; the tests drive a real browser on local pages.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: the new module and `ui_late.py` show that a hook file that runs in a capture must be named in `TAKING_FILES`; the test for that list found both, so no new check is needed.

Delivery target: Merge
Delivery: Pending — required remote proof.
