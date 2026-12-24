# The loading reads of a capture stay true (#1480, #1044, #1722, #1261, #1325)

Status: Complete

## Outcome + scope

`browser capture` gives the same frame findings in a used session and in a new one, names a later loading state that it did not judge, and finds a failed or empty state that keeps the loading view, also one drawn with SVG shapes. Non-goals: holding each step of a request chain, the retry limit, a new option and a new dependency.
Journeys: N/A — Hard Eng is a command-line gate with no screens; the change is inside `browser capture`.

## Sources + coverage

Sources: issue #1480 with its comments, read in full; issue #1044 with its comments, read in full; issue #1722, read in full; issue #1261, read in full; issue #1325, read in full; the coordinator's brief for builder "a", read in full; the plan of the branch `fix/failure-not-shown-1261`, read in full; the faults of a fresh reader in the brief for builder "a2", read in full.
Reviewer: a fresh reader probed the branch and found six faults: a wait selector that the loading page shows, a retry gap over 5 s, controls counted as skeletons, lost session state, a blank read taken once and timestamps counted as a chain.
Deliverables: None

- #1480 a reused capture session gives false findings: In scope — a used session gives no frame-after-code that a new session does not give, or is refused by name
- #1480 a capture drops the state of a session that the person opened: In scope — a session that was already open keeps its state and the record says so
- #1480 a page that is blank before its code in one take only: In scope — a blank-before-code finding counts only when a second blocked read is blank too
- #1480 a `frame-after-code` result that changes between takes in new sessions: In scope — a frame part counts as after the code only when a second blocked read in a new session misses it too
- #1480 the cause of the unstable result in new sessions: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); not reproduced on a real screen, and the second read removes a result that does not come twice
- #1044 whether a cold server that compiles scripts adds request waves: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); not tested, only a slow first data reply is
- #1044 whether a server that is slow on its first API answer gives a one-off `fetch-waterfall`: In scope — a server slow only on its first data reply gives no fetch-waterfall
- #1044 one retry after a no-reply error: Proposal — nothing to build, it is in `.hooks/browser.py` `capture_widths`; yes — user, the coordinator's brief: "if it gives no finding, that test proves the issue is done"
- #1722 form 1, the record names a later loading state that is not judged: In scope — a page that asks for data only after an earlier reply says so in its record
- #1722 a request that differs only by a timestamp is named as a later one: In scope — a number of 10 digits or longer does not make a request new
- #1722 form 2, hold and judge each step of the chain: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); one more page load for each step needs a time measure first, so a late heading, button or filter stays unfound
- #1261 a failed open that keeps the held loading view is a finding: In scope — a state that goes quiet in the held loading view records its not-shown fault
- #1261 stop retrying, so the long wait goes: In scope — a state that goes quiet in the held loading view records its not-shown fault
- #1261 a wait selector that the loading page shows hides the fault: In scope — a wait selector counts as reached only when the held page does not show it
- #1261 a retrying app with a gap over 5 s gets a false fault: In scope — a failed page that sent one request more than once is not judged on quiet alone
- #1325 a control or a small mark counts as a skeleton: In scope — a button, input, link, image or box of 64 px or less is no skeleton
- #1261 a page that left the loading view, retries with backoff or never goes quiet: In scope — a page that is past the loading view, still loading or never quiet gets no not-shown fault
- #1261 an emptied reply counts as done at its headers, and a 205 reply fails in the empty open: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); `.hooks/ui_requests.py` is not a file of this builder, and the 5 s quiet time covers a shorter late body
- #1325 SVG skeleton shapes count as a loading view in the failed open: In scope — SVG skeleton shapes are a loading view and an SVG icon in an empty notice is not
- #1325 a skeleton drawn with one SVG shape, or with shapes other than boxes: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); an icon would match one shape

## Repository context

Owners: `.hooks/ui_load_frames.py` owns the state opens; `.hooks/ui_shape.py` adds the two rule names to the table of `ui_measure.py`, which has no free line; new `.hooks/ui_held_view.py` owns the reads of the held view, because `browser.py` is at the limit and the reads are one subject.  `.agents/skills/e2e/references/browser.md` describes the state rules.
`.hooks/capture_fresh.py` names the hook files that change a capture, so it names the new module.
Same cause: the empty open has the same wait as the failed open, so both get the same quiet stop. Click pages take no frame before the code and no state open.
Single source: `QUIET_MS` and the two rule names live once. The busy mark selector stands in `.hooks/ui_held_view.py` and in the frame log of `.hooks/ui_flash.py`; one constant for both is Later, because that file is not a file of this builder.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's brief for builder "a" (these issues in this order, and take the hook, test and browser.md parts of the older branch).

- Decision: the rulings of #1261 stand as the older branch records them: 5 s quiet time, `RETRY_WAITS` as the upper bound, and skeleton boxes count only in the failed open.
- Decision: the second blocked read runs after all loaded and state opens, so it cannot change their session. It reads a `blank-before-code` finding again too.
- Decision: a failed page that sent one request key more than once is not judged on quiet alone. Evidence: the default retry gaps of RTK Query reach 13 s and TanStack Query with `retry: 4` waits 8 s, both over the 5 s quiet time. The page is waited on to the retry limit and then named under `states_not_reached`. A page with no repeated request keeps the 5 s rule.
- Decision: the capture does not close a session that was already open before the pictures, so a cookie or a setting that the person set counts. Only a page with steps closes it, since it starts from a new session at each width.
- Decision: a later request is a data request of the loaded page that started after the first reply and that the held page did not send. The note is not a finding.
- Decision: an SVG skeleton is an outer `svg` with no text, wider or taller than 64 px, with two or more `rect` shapes.

## Acceptance + steps

- [x] Regression: a used session gives no frame-after-code that a new session does not give, or is refused by name → `tests/test_ui_load_reads_browser.py::test_a_session_that_already_opened_the_page_gives_no_frame_after_code` (fix in `.hooks/ui_load_frames.py`)
- [x] Logic: a used session whose cached script runs past the block is refused by name → `tests/test_ui_load_reads_browser.py::test_a_used_session_whose_kept_script_runs_past_the_block_is_refused_by_name`
- [x] Logic: a session that was already open keeps its state and the record says so → `tests/test_ui_load_reads_browser.py::test_a_session_that_the_person_opened_keeps_its_state_and_the_record_says_so`
- [x] Logic: a blank-before-code finding counts only when a second blocked read is blank too → `tests/test_ui_load_reads_browser.py::test_a_page_counts_as_blank_before_code_only_when_a_second_blocked_read_is_blank`
- [x] Logic: a number of 10 digits or longer does not make a request new → `tests/test_ui_load_reads_browser.py::test_a_request_that_differs_only_by_a_timestamp_is_no_later_request`
- [x] Logic: a wait selector counts as reached only when the held page does not show it → `tests/test_ui_load_waits_browser.py::test_a_wait_selector_that_the_loading_page_shows_does_not_count_as_reached`
- [x] Logic: a failed page that sent one request more than once is not judged on quiet alone → `tests/test_ui_load_waits_browser.py::test_a_failed_page_that_retried_is_not_judged_on_quiet_alone`
- [x] Logic: a button, input, link, image or box of 64 px or less is no skeleton → `tests/test_ui_load_waits_browser.py::test_a_painted_control_or_small_mark_is_no_skeleton`
- [x] Regression: a frame part counts as after the code only when a second blocked read in a new session misses it too → `tests/test_ui_load_reads_browser.py::test_a_frame_part_counts_as_after_code_only_when_a_second_blocked_read_misses_it` (fix in `.hooks/ui_load_frames.py`)
- [x] Logic: a server slow only on its first data reply gives no fetch-waterfall → `tests/test_ui_load_reads_browser.py::test_a_server_slow_only_on_its_first_data_reply_gives_no_fetch_waterfall`

That a real request chain still gives `fetch-waterfall` is proved by the existing test at `tests/test_ui_audit_guards.py:166`. Cold script compilation is not tested.
- [x] Regression: a page that asks for data only after an earlier reply says so in its record → `tests/test_ui_load_reads_browser.py::test_a_page_that_asks_for_data_only_after_a_reply_says_so_in_its_record` (fix in `.hooks/ui_held_view.py` and `.hooks/ui_load_frames.py`)
- [x] Regression: a state that goes quiet in the held loading view records its not-shown fault → `tests/test_ui_load_waits_browser.py::test_a_state_that_keeps_the_held_text_is_judged_not_left_unreached` (fix in `.hooks/ui_held_view.py` and `.hooks/ui_load_frames.py`)
- [x] Logic: a page that is past the loading view, still loading or never quiet gets no not-shown fault → `tests/test_ui_load_waits_browser.py::test_a_page_with_the_held_text_is_judged_by_its_loading_view` + `tests/test_ui_load_waits_browser.py::test_an_app_that_retries_with_backoff_reaches_its_error_state` + `tests/test_ui_load_waits_browser.py::test_a_held_page_whose_requests_never_stop_ends_at_the_retry_limit`
- [x] Regression: SVG skeleton shapes are a loading view and an SVG icon in an empty notice is not → `tests/test_ui_load_reads_browser.py::test_svg_skeleton_shapes_are_a_loading_view_and_an_icon_is_not` (fix in `.hooks/ui_held_view.py`)

## Baseline + execution

Result: Passed
Evidence: Base `c14ded28d`, the branch `group-c1-1623-1764` that the brief names. On the branch before the repairs, 12 of the new tests failed, one for each of the six faults at least.
Execution: one builder. Order: this plan, the failing tests, the change, the guide text, the results.

## Risks + recovery

- An app that sends one request and tries again only after more than 5 s still gets `failure-not-shown`. The window is one constant.
- A page that sends one request twice, as a development build in strict mode does, and keeps its loading view is named as not reached, not as a fault.
- A used session whose cached script runs past the script block is refused with the session name. Closing it loses its state.
- The second blocked read is in a new session without the cookies of a session that was open, so it can remove a part that shows only without them.
- A real request that differs only by a number of 10 digits or longer, such as two long ids, is not named as later.
- A real first-visit difference between two new sessions is not a finding now. A part that is missing each time still is.
- A request that a timer starts after the first reply is named as later, although no reply starts it. It is a note, not a finding.
- Recovery: revert the change commit.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: Red: the new tests of the tests commits fail without the change. The 55 test files that run a capture or name a changed module, `-n 2`, in parts: 1889 passed, 4 failed. Three are `test_check_passes_the_cache_to_all_uv_descendants`, which pass with `UV_NATIVE_TLS` unset. One is `test_display_heading_custom_select_sticky_sidebar_and_parallel_fetches_pass`, which fails on the base `c14ded28d` too.
Not checked: a real screen of an installed project; a model run on the guide text; cold script compilation.
E2E: N/A — no user journey changes; the tests drive a real browser on local pages.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: the old stubs of `TEXT_AND_REQUESTS` failed only in the full run, which the file list of the changed modules covers; no new check is needed.

Delivery target: Merge
Delivery: Pending — required remote proof.
