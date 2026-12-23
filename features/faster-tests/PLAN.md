# The slowest test files run faster

Status: Ready

## Outcome + scope

The slowest groups of test files need less time, with the same tests and the same checks. Non-goals: a higher time limit, fewer tests, a skipped test, a shorter quiet wait for a page that can start work, and a change of the test split.
Journeys: N/A — Hard Eng has no app screens; the change is the speed of its tests and of its browser tool.

## Sources + coverage

Sources: N/A — the request of this session, "make the slowest test files faster", is the only source; `AGENTS.md` and `AGENTS.override.md` are project rules.
Deliverables: None

## Repository context

Owners: `SETTLE_SCRIPT` in `.hooks/ui_requests.py` owns the wait after a page opens; `release` and `release_template` in `tests/conftest.py` own the projects of the update tests.
Same cause: Searched `.hooks/` for `action_quiet_ms`, `settle_ms`, `setTimeout` and `sleep`: `SETTLE_SCRIPT` is the only place that waits a fixed quiet time after each open. The other loops end when their state is reached.
Single source: `LIMITS` in `.hooks/ui_measure.py` stays the only place of the 500 ms.

## Decisions + authorization

Blockers: None
Authority: The maintainer asked for this work in the session of 23 Dec 2026. A pull request needs a word of the maintainer; no merge and no release.

- Decision: the tool skips the 500 ms quiet wait only when a page cannot start any work: no script, frame, object, media, refresh, event attribute, custom element, shadow root or running movement, and no request seen. Each other page waits as before.
- Decision: the wait is not made shorter for tests alone, because then the tests would not prove the tool that projects use.

## Acceptance + steps

- [ ] Logic: a plain page does not wait, and each kind of page that can start work still waits → `tests/test_ui_load_waits_browser.py::test_only_a_page_that_cannot_start_work_skips_the_quiet_wait`
- [ ] Logic: a page whose layout still moves after load is captured when it is still → `tests/test_ui_frames_browser.py::test_capture_waits_while_the_layout_still_shifts_after_load`
- [ ] The browser test files pass with the change in `.hooks/ui_requests.py` → N/A — a run of all of them proves it; the result is in Verification
- [ ] The update tests are measured, and a safe saving is made where one exists → N/A — a time is no fixed test result; the times are in Verification

## Baseline + execution

Result: Passed
Evidence: On `adc93c1`, 78 browser test files need about 7,265 of 18,727 seconds of test work in CI. `test_a_chosen_row_is_filled_whole_and_no_divider_touches_the_fill[fill-on-the-row-with-dividers]` takes 9.5 seconds here, and 12 waits of 0.51 seconds are 6.1 of them.
Execution: One builder. Order: measure, failing test, change, all browser tests, then the update tests.

## Risks + recovery

- Risk: a page could start work in a way that the list does not name. Each such page then gets its picture up to 500 ms earlier; images, fonts and open requests are still waited for.
- Recovery: revert the change commit; each page then waits as before.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Pending — the result of all browser test files and the times.
E2E: Required — `browser` opens and measures pages in a real browser: all browser test files pass.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — none.
Retro: Pending

Delivery target: PR
Delivery: Pending — the checks of the pull request.
