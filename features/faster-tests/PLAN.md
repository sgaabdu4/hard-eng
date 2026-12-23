# The slowest test files run faster

Status: Ready

## Outcome + scope

The slowest groups of test files need less time, with the same tests and the same checks. Non-goals: a higher time limit, fewer tests, a skipped test, a shorter wait in the browser tool itself, and a change of the test split.
Journeys: N/A — Hard Eng has no app screens; the change is the speed of its tests.

## Sources + coverage

Sources: N/A — the request of this session, "make the slowest test files faster", is the only source; `AGENTS.md` and `AGENTS.override.md` are project rules.
Deliverables: None

## Repository context

Owners: `SETTLE_SCRIPT` in `.hooks/ui_requests.py` owns the wait after a page opens; `release` and `release_template` in `tests/conftest.py` own the projects of the update tests; `capture` in `tests/ui_capture.py` owns the capture of a test page.
Same cause: Searched `.hooks/` for `action_quiet_ms`, `settle_ms`, `setTimeout` and `sleep`: `SETTLE_SCRIPT` is the only place that waits a fixed quiet time after each open. The other loops end when their state is reached.
Single source: `LIMITS` in `.hooks/ui_measure.py` stays the only place of the 500 ms.

## Decisions + authorization

Blockers: None
Authority: The maintainer asked for this work in the session of 23 Dec 2026. A pull request needs a word of the maintainer; no merge and no release.

- Decision: the browser tool keeps its full 500 ms quiet wait. A first version skipped it in the tool for a page that seemed unable to start work. A review found real pages with a wrong picture and one missed broken image, so that version is reverted.
- Decision: only the shared test helper `capture` skips the wait, and only for a test page whose text has nothing that can load, run or move. These pages are known and fixed; the tests that do not use the helper still prove the full wait.
- Decision: the prepared update projects are packed once, and Git does not compress throwaway test repositories.

## Acceptance + steps

- [ ] Logic: a test page that breaks 400 ms after its load is still found broken → `tests/test_ui_capture_sharing.py::test_a_page_that_breaks_after_its_load_still_gets_the_full_quiet_time`
- [ ] Logic: the tool still waits while the layout moves after load → `tests/test_ui_frames_browser.py::test_capture_waits_while_the_layout_still_shifts_after_load`
- [ ] The test files that use the shared `capture` pass with unchanged expected results → N/A — a run of all of them proves it; the result is in Verification
- [ ] The update tests pass and need less time → N/A — a time is no fixed test result; the times are in Verification

## Baseline + execution

Result: Passed
Evidence: On `adc93c1`, 78 browser test files need about 7,265 of 18,727 seconds of test work in CI. `test_a_chosen_row_is_filled_whole_and_no_divider_touches_the_fill[fill-on-the-row-with-dividers]` takes 9.5 seconds here, and 12 waits of 0.51 seconds are 6.1 of them.
Execution: One builder. Order: measure, failing test, change, all browser tests, then the update tests.

## Risks + recovery

- Risk: a new test page could change after its load in a way that the helper does not name. Its test then sees the page too early; projects are not affected.
- Recovery: revert the commit of the helper; each test page then waits as before.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Pending — the result of all browser test files and the times.
E2E: Required — `browser` opens and measures pages in a real browser: the test files that use the shared `capture` pass.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — none.
Retro: Pending

Delivery target: PR
Delivery: Pending — the checks of the pull request.
