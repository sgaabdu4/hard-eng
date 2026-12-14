# A failed or empty state that keeps the loading view

Status: Complete

## Outcome + scope

In `browser capture`, a state open that still shows the held page's text, with no data request pending and none started in the last 5 s, stops waiting. It still shows the loading view when a loading mark (a busy mark or a running endless animation) shows, or when neither page has a mark and its layout equals the held page's layout. A failed open in that view records `failure-not-shown`, and an empty open `empty-not-shown`; any other page is measured as the reached state, and a reached wait selector counts as reached. Neither fault is named under `states_not_reached`. Delivery: a PR into develop with Refs #1201 and Closes #1261. Non-goals: the held page's own checks, the loaded capture, and the retry upper bound `RETRY_WAITS`.
Journeys: N/A — Hard Eng is a command-line gate with no screens; the change is inside `browser capture`.

## Sources + coverage

Sources: issue #1261 read in full; coordinator task message of 14 Dec 2026 (#1261 build brief) read in full; coordinator ruling of 14 Dec 2026 (choice 3, the 5 s quiet window, the 4 s retry case and the empty state) read in full; `features/loading-shell/PLAN.md` rows and declines that name #1261 read in full.
Reviewer: a second reader (Codex) read only the sources and this plan at `dcf5e1c5c` and found 11 gaps; the coordinator's answer of 14 Dec 2026 accepted 9 and part of 11, all repaired here (reached wait selector and changed view, a growing progress bar, a cleared busy mark, a request pending past 5 s, traffic that never goes quiet, the capture failing on each new finding, the timing fixtures, the early shell guard, the full import trace, the delivery target), and declined item 10 and the final-line part of 11 because process rules live in the brief, not the plan.
Deliverables: None

- #1261 a failed open that keeps the held loading view records "the failure is not shown" in place of not reached: In scope — a state that goes quiet in the held loading view records its not-shown fault
- #1261 stop retrying, so the long wait goes: In scope — capture time of the quiet failed page and the quiet still-loading empty page drops
- Coordinator ruling: fault only when no data request is pending and none started in the last 5 s; `RETRY_WAITS` stays the upper bound: In scope — a data request pending past 5 s is judged only after it lands
- Coordinator ruling: error-after-retries keeps passing, and a case with retries 4 s apart passes: In scope — an app that retries with React Query's default backoff still reaches its error state
- Coordinator ruling: an empty reply followed by a quiet page that still shows the held loading view is not accepted silently: In scope — a state that goes quiet in the held loading view records its not-shown fault
- Coordinator ruling: an empty state with the held text but no loading view is a final page, measured as reached: In scope — a page with the held text that left the loading view is measured as reached
- Coordinator brief: same cause, check the empty-state path for the same wait: In scope — capture time of the quiet failed page and the quiet still-loading empty page drops
- `features/loading-shell/PLAN.md` decline, a failed open that reaches its wait step or changes its view with the same text: In scope — a page with the held text that left the loading view is measured as reached
- `features/loading-shell/PLAN.md` decline, an empty state whose text never changes, such as an icon-only button: In scope — a page with the held text that left the loading view is measured as reached
- Second reader 2, a quiet empty page whose loading view changes size: In scope — a state that goes quiet in the held loading view records its not-shown fault
- Second reader 3, a same-text page that clears its only loading mark without moving: In scope — a page with the held text that left the loading view is measured as reached
- Second reader 4, a request pending past 5 s: In scope — a data request pending past 5 s is judged only after it lands
- Second reader 5, traffic that never goes quiet: In scope — a held page whose data traffic never goes quiet ends at the retry limit
- Second reader 6, each new finding fails the capture and is not also unreached: In scope — a state that goes quiet in the held loading view records its not-shown fault
- Second reader 8, the held early shell and its error text: In scope — an early shell is judged as loading, and its error text is measured
- Second reader 9, the import proof for every changed module: In scope — no timed hook does new work
## Repository context

Owners: `.hooks/ui_load_frames.py` owns the state opens (`state_pages`, `past_held`, `still_held`, `add_states`); `.hooks/browser.py` (`capture_page`) passes each width's held page to them; `.hooks/ui_measure.py` `FINDING_RULES` owns rule names and their owner; `.agents/skills/e2e/references/browser.md` describes the state rules. `ui_load_frames` is imported only by `.hooks/browser.py`.
Same cause: the empty open runs the same `past_held` wait. A probe of the untouched code showed a quiet empty page looked 30 times with one finished request and the held text, then was named not reached, the same as the quiet failed page; both go through the one quiet stop here. The `wait` step path (`_wait_ready`) feeds the same `past_held`, so it gets the same stop. No other state wait reads the held text.
Single source: the 5 s window is one constant, `QUIET_MS`, in `.hooks/ui_load_frames.py`, next to `RETRY_WAITS`; the busy mark selector is one constant, `BUSY` in `.hooks/ui_flash.py`; the two rule names live once in `FINDING_RULES` under States; the request log stays in `.hooks/ui_requests.py`, which already records each request's `start` and `end`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Coordinator task message of 14 Dec 2026 (build #1261 on `fix/failure-not-shown-1261` from develop), its ruling of 14 Dec 2026: "build 3", and its answer to the second reader of 14 Dec 2026.
Decision: 5 s is the quiet window because React Query, a common data library, retries a failed query by default 3 times, 1 s, 2 s and 4 s apart; a gap up to 4 s must not look like a quiet page.
Decision: a loading mark is a shown element (any size, so an empty busy container counts) that is a busy mark, a progress bar, or the target of a running endless animation, also inside open shadow roots and on `<html>` or `<body>`, keyed by what it is: tag and id when it has an id, else tag, role, label, label reference and class. A meter that moves, gets new siblings or changes class keeps its key, and two bars with their own names, also two SVG bars, stay apart. The held page is read against the loaded page first (`loading_view`): a mark the loaded page also shows does not count, and a held page that is blank, or has no other mark and the loaded page's text, is no loading view, so a page with no data request or one that shows saved rows is measured. A loaded page still busy at the settle limit is no reference: its marks are unknown, so the state open keeps the text-only retry wait and never records a not-shown fault. A state page still shows the loading view (`in_loading_view`) when it has the held text and a mark the loaded page lacks, or the held text, no held mark and the held layout signature. A growing progress bar so stays loading, and a page that clears its only busy mark is final even when nothing moved. The retry wait goes on only while the page still shows that view, so a page that changed its view under a polling widget is measured. The busy mark selector moves to one constant, `BUSY` in `.hooks/ui_flash.py`, which the flash frame log and the state open both read.
Decision: a state with wait selector steps that reaches them counts as reached and is measured; only the numeric wait path goes on to the held check.

## Acceptance + steps

- [x] Regression: a state that goes quiet in the held loading view records its not-shown fault, makes the capture fail, and is not named not reached; a page with the held text that left the loading view is measured as reached (`.hooks/ui_load_frames.py`) → `tests/test_ui_load_waits_browser.py::test_a_state_that_keeps_the_held_text_is_judged_not_left_unreached`
- [x] Logic: an unknown loaded page keeps the text wait and never faults, and a bodyless 205 reply reaches the page in the empty open → `tests/test_ui_load_waits_browser.py::test_an_unknown_loaded_page_keeps_the_text_wait_and_never_faults` + `tests/test_ui_load_waits_browser.py::test_a_bodyless_205_reply_reaches_the_page_in_the_empty_open`
- [x] Logic: a held page that shows the loaded page's text, or only a mark the loaded page also shows, is no loading view, so its states are measured → `tests/test_ui_shell_browser.py::test_capture_waits_for_the_app` + `tests/test_ui_loading_browser.py::test_state_opens_leave_the_held_and_loaded_pages_alone` + `tests/test_ui_load_waits_browser.py::test_a_state_that_keeps_the_held_text_is_judged_not_left_unreached` (empty-list-under-an-always-shown-meter case)
- [x] Logic: a data request pending past 5 s is judged only after it lands → `tests/test_ui_load_waits_browser.py::test_an_empty_reply_pending_past_the_quiet_time_is_judged_after_it_lands`
- [x] Logic: an app that retries with React Query's default backoff still reaches its error state, and error-after-retries keeps passing → `tests/test_ui_load_waits_browser.py::test_an_app_that_retries_with_backoff_reaches_its_error_state` + `tests/test_ui_loading_browser.py::test_empty_and_error_states_pass_the_same_measure_rules`
- [x] Logic: a failure that changes its view under a polling widget is measured, and a slow loaded open keeps the retry wait → `tests/test_ui_load_waits_browser.py::test_a_failure_that_changes_its_view_under_a_polling_widget_is_measured` + `tests/test_ui_load_waits_browser.py::test_an_app_that_retries_with_backoff_reaches_its_error_state` (slow-loaded-open case)
- [x] Logic: a held page whose data traffic never goes quiet ends at the retry limit → `tests/test_ui_load_waits_browser.py::test_a_held_page_whose_requests_never_stop_ends_at_the_retry_limit`
- [x] Logic: a reached wait selector is a page with the held text that left the loading view, so it is measured as reached → `tests/test_ui_load_waits_browser.py::test_wait_only_states_leave_no_first_visit_mark_and_count_a_reached_wait_as_reached`
- [x] Logic: an early shell is judged as loading, and its error text is measured → `tests/test_ui_load_waits_browser.py::test_an_early_shell_is_judged_as_loading_and_its_error_text_is_measured`
- [x] Logic: the two rule names belong to the States owner → `tests/test_ui_load_waits_browser.py::test_the_held_state_faults_belong_to_the_states_owner`
- [x] The capture time of the quiet failed page and the quiet still-loading empty page drops → N/A — a timing, not a test; the `failure-keeps-the-held-view` and `empty-keeps-the-skeleton` cases at 1280, two runs each side, in Verification
- [x] Proof that no timed hook does new work: `.hooks/browser.py` is imported by the pre-push runner, so its new type is a lazy `type` alias with a type-check-only import → N/A — not a test; the import trace and `hook_work.py` in Verification

## Baseline + execution

Result: Passed
Evidence: Base develop `2e6460efd`. `tests/test_ui_load_waits_browser.py` at the red tests commit, on the untouched hook code, `pytest -n 6`: 10 failed, each by `AssertionError` (all 6 Regression cases, both reached wait selector cases, the slow reply that keeps the skeleton, and the rule owner), and 5 guards passed (the numeric wait, the backoff retries, the slow reply that shows its notice, the never-quiet page, the early shell). A probe of the untouched retry wait: a retrying page's data request count grows at each look, while a quiet failed page and a quiet empty page keep one finished request and the held text for all 30 looks.
Execution: one builder; the plan, then the failing tests, then the fix; review through `challenge`.

## Risks + recovery

Risk: an app whose retry gap is longer than 5 s gets `failure-not-shown`. Recovery: the fault names the state; the window is one constant.
Risk: a visible part that the page drops without a word when its request fails, so the failed page looks as it did while it waited, gets `failure-not-shown`; two existing capture tests had such pages (a waterfall page that keeps "Loading", a total that never appears). Recovery: show the failure; the finding names the state.
Risk: a loading bar with no id and the same tag, role, label, label reference and class as a mark the loaded page keeps reads as that mark. Recovery: a progress bar needs its own label for screen readers; the layout rule still catches a held skeleton.
Risk: a page whose first data request starts after the first look reads as quiet. Recovery: the fault needs the held loading view still shown, and the measure runs on any other page.
Risk: a loading view with no mark whose drawn elements change size reads as a changed layout, so it is measured rather than faulted. Recovery: the measure still runs on it; a marked view (busy mark, progress bar, endless animation) is caught by its mark.

## ux_reference

N/A — no screen change; Hard Eng is a command-line gate.

## Verification

Result: Passed
Evidence: 2026-12-14 on this branch, rebased on develop `7535ca05d`. Red first: each round's tests were committed before its fix; on the first red commit the waits file had 10 failures, each by `AssertionError`, and 5 guards passed (pre-fix tree in a throwaway checkout); the review round 1 cases failed 8 by assertion, the round 2 card case, the 5 round 4 cases and the round 5 sibling case each failed by assertion. The slow-body case never failed on the old code (see the decline below), so the emptied-reply fix has no failing test. Green: every test file that runs a capture (39 files, `tests/test_ui_load_waits_browser.py` 30 of them) 948 passed at `271ce33be`; after the rebase, 7 focused browser files 230 passed and Complete passed at `f672ae5ed`. An earlier run at `61cd731b4` had 4 failures (two capture-fake gaps, a late total with no failure line, a turning fixture box), repaired in `4b31d6ec5`. Two existing pages now get `failure-not-shown` (a waterfall page that keeps "Loading" on error; their tests now expect it or show the failure). Semgrep `performance.yaml` on the 5 changed hook files: clean. Hook work at `f672ae5` against develop `7535ca0`: pre-push, session and guard counts equal to base (pre-push 617,324 calls, 428 imports, 646 file opens), CPU inside the control band; stop found nothing to check; no new module loads; `.hooks/browser.py` is imported by pre-push and gains only a lazy `type` alias and a type-check-only import. Timing at 1280, before and after in turns, two runs each, on a Mac shared with other sessions: `failure-keeps-the-held-view` before 22.61 s and 15.39 s, after 19.99 s and 18.64 s (no clear drop at this load); `empty-keeps-the-skeleton` before 21.21 s and 19.42 s, after 15.56 s and 14.57 s. The quiet stop ends the wait 5 s after the last data request starts, against up to 8 looks before. Review: round 3 clean at `14a96696b`; rounds 4 and 5 re-read the whole change and found 9 more, fixed or declined below; round 6 clean at `271ce33be`.
E2E: N/A — no user journey; the browser tests drive real captures of local test pages.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: (1) My first wide run on the fix found two false findings (a page with no data request, a page that shows saved rows): the held page was assumed to be a loading view; `loading_view` now reads it against the loaded page. (2) The first review found marks read as one yes or no and keyed by local offsets; marks are now listed per element by page position, and each case has a test. (3) A timing fixture that turned a box made a layout finding come and go under load; fixtures for marks now pulse instead. (4) My emptied-reply fix left the app's fetch open when the rebuilt reply threw (a 205 reply): the review caught it, and the next round showed a 205 reply has no body to rebuild → `tests/test_ui_load_waits_browser.py::test_a_bodyless_205_reply_reaches_the_page_in_the_empty_open`.
Review declined: .hooks/browser.py:666 .hooks/browser.py:690 .hooks/ui_load_frames.py:419 skip the held and loaded snapshots for captures with a selector wait :: one text read and one view read per width, small next to the settle waits; skipping them would pass the wait steps into the held and loaded opens for no change in any finding.
Review declined: .hooks/browser.py:690 a loaded fetch whose body arrives seconds after its headers settles on the skeleton :: the slow-body case of `test_an_empty_reply_pending_past_the_quiet_time_is_judged_after_it_lands` passed on the code before the emptied-reply fix, so this browser hands a small JSON reply to the page only with its body; timing every reply body would hold streaming replies open, and a loaded page caught at the skeleton is the settle wait's limit, not this change's.
Review declined: .hooks/browser.py:688 .hooks/browser.py:695 use the settle result after a numeric wait for the loaded comparison :: with the loaded marks unknown after a settle timeout, the state open never records a not-shown fault and keeps the text wait, so the skipped comparison can no longer cause the false finding.
Review declined: .hooks/ui_requests.py:70 keep a data body that is not emptied, such as a streamed CSV, pending during the state check :: as for the slow loaded body above, this browser gave the page a small reply only with its body, and timing every body would hold streaming replies open.
Review declined: .hooks/ui_load_frames.py:369 end the text-only wait when the held mark goes, after a slow loaded open under a polling widget :: with an unknown loaded page the open keeps develop's text wait and records no fault; ending it would need the loaded marks this case does not have.
Review declined: .hooks/browser.py:695 .hooks/ui_load_frames.py:430 use the settle result after a numeric wait so the loaded page is known :: as declined above for the same lines; this case can only miss a fault, never add a false one, and the state is still measured.
Review declined: tests/test_ui_load_waits_browser.py:242 delay directly in the slow-reply handler :: a direct delay is the fixed wait that `.hooks/real_clock.py` refuses in tests; the timer models a data service that answers later.

Delivery target: PR
Delivery: Pending — required remote proof.
