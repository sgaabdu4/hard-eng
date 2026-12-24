# The sign-in waits for the reopened page's database work and names what the page did not save

Status: Complete

## Outcome + scope

The wait of the reopened sign-in page also counts its open IndexedDB work, inside the present settle limit, and a sign-in that ends with nothing saved says that nothing was saved in time and not that a step passed its limit (#1820); non-goals: no limit grows, no other wait changes, no new option.
Journeys: N/A — a command line step; the person runs the same one command, with no screen, field or message channel.

## Sources + coverage

Sources: issue #1820, read in full; the coordinator brief for this change, read in full.
Reviewer: a second reader (a separate agent run, 24 Dec 2026) read the change against `develop` and found one fault: the words "can restore in time" read as if the later run is late. They now say "saved nothing in time that a later run can restore".
Deliverables: None

- "Count open IndexedDB work in the settle wait of the reopened sign-in page": In scope — a sign-in whose reopened page writes its database late, but inside the settle limit, saves that record
- "inside the present limit (no limit grows)": In scope — a sign-in whose reopened page writes its database late, but inside the settle limit, saves that record
- "When the wait ends with nothing saved, say that the page saved nothing in time and not that a step passed its limit": In scope — a sign-in that ends with nothing saved says that nothing was saved in time, and names no wait limit
- "The message for a step that truly passed its limit stays": In scope — a tool step that fails keeps the wait limit message
- "a page whose database write ends late but inside the limit is saved": In scope — a sign-in whose reopened page writes its database late, but inside the settle limit, saves that record
- "one that ends after the limit gives the new words": In scope — a sign-in that ends with nothing saved says that nothing was saved in time, and names no wait limit
- "a page that holds a database open but idle does not slow the sign-in": In scope — a page that holds a database open and idle ends no wait at the settle limit
- "put your tests in a new file": In scope — a sign-in whose reopened page writes its database late, but inside the settle limit, saves that record
- "A slow real app can still meet it. That was not seen in a project.": In scope — a sign-in whose reopened page writes its database late, but inside the settle limit, saves that record

## Repository context

Owners: `.hooks/browser_signin.py` (`reopen`, the wait of the reopened page; `landing_page`, the wait of the sign-in page; `signin`, the messages); `.hooks/ui_requests.py` (`settle_script`, which counts IndexedDB opens and transactions when `storage` is set).
Same cause: `bb0f16c15` (#1558) made the wait of the sign-in page count IndexedDB work; it helped there and left the wait of the reopened page without it. The other callers of the settle wait take images and save no sign-in, so they stay. The sign-in page wait already counts this work, so the source's cause is right for the reopened page only. A sign-in page whose write takes longer than the settle limit still saves nothing.
Single source: `settle_script` owns what a wait counts, and `signin` owns the words of the refused sign-in; searched `.hooks` for `settled_after_moves` and `did not complete` and found no copy of either rule.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's message of 23 Dec 2026, "get all the 220+ issues done", and "giving you full autonomy right now".

## Acceptance + steps

- [x] Regression: a sign-in whose reopened page writes its database late, but inside the settle limit, saves that record → `tests/test_browser_signin_late.py::test_signin_waits_for_a_late_write_on_the_reopened_page`; fixed file `.hooks/browser_signin.py`
- [x] Regression: a sign-in that ends with nothing saved says that nothing was saved in time, and names no wait limit → `tests/test_browser_signin_late.py::test_signin_says_nothing_was_saved_in_time`; fixed file `.hooks/browser_signin.py`
- [x] Logic: a page that holds a database open and idle ends no wait at the settle limit → `tests/test_browser_signin_late.py::test_an_idle_database_connection_does_not_slow_the_sign_in`
- [x] Logic: a tool step that fails keeps the wait limit message → `tests/test_browser_signin_late.py::test_a_failed_login_step_keeps_the_wait_limit_message`

The words of the refused sign-in, by the facts that decide them; all else exactly as on the base:

| A tool step of the sign-in fails | The saved state holds nothing | Words |
| --- | --- | --- |
| yes | not read | "did not complete within the wait limit", as on the base |
| no | yes | "did not complete" and "saved nothing in time that a later run can restore" |
| no | no | no refusal, as on the base |

## Baseline + execution

Result: Passed
Evidence: Base `4707ee6db` is `develop`. The 56 tests of the three sign-in test files passed on it, and the tests of the two Regression rows failed on it (4 failed).
Execution: One builder. Plan, then the failing tests, then the fix.

## Risks + recovery

Existing tests of the changed functions: `tests/test_browser_signin.py`, `tests/test_browser_signin_empty.py` and `tests/test_browser_signin_transit.py` run the sign-in. One expected value changes: the text that `tests/test_browser_signin_empty.py` looks for now holds "in time". Shared reach: only `browser signin` calls `reopen`. Cost: a page that keeps IndexedDB busy without end now holds the reopened wait to the present settle limit, as the sign-in page wait already does. Boundary: the saved state and what is read into it do not change. Recovery: revert the fix commits.

## ux_reference

N/A — no screen changes; one command line message and one wait change.

## Verification

Result: Passed
Evidence: The new tests failed before the fix (4 failed, 2 passed) and the sign-in, browser, IndexedDB and loading test files passed after it (191 passed). The idle connection test and the failed login test were proved by hand: an open that is counted without end failed the first, and the wait limit words removed failed the second. The quick check passed its 7 gates and reported one plan fault, the second reader that has not run. Dead code, duplicates, declarations, complexity, annotations, types and hot paths passed. The red replay gave no bad result. The hook text tests passed. In the gate speed and GitLab files 95 tests passed and 1 failed, a Stop count of Git commands that also fails on the base. Not checked: macOS, Windows and a real project app. On the joined branch, on `develop` at `3519891d8`: the 160 test files that name a changed module gave 7,646 passed and 10 failed, and the same 10 fail on plain `develop` on this machine. Red replay: 11 candidates, `order: None`, `bad: 0`. Hook cost for session, Stop and guard: "counts head <= base: yes; CPU difference inside the control band: yes". For pre-push there is no verdict, because the security gate of its sample project fails on this machine on the base too. Static at Complete passes. The `rest` shard passes but for source-freshness, whose registry this machine cannot reach. The types gate also passes for macOS.
E2E: Passed — `browser signin` in a real browser: `tests/test_browser_signin_late.py`, all pass.
Real service: N/A — no outside service call changes.
AI calls: N/A — no AI or paid-media calls.
Retro: Escaped bug — the wait of the reopened page on `develop` did not count database work; prevention `tests/test_browser_signin_late.py::test_signin_waits_for_a_late_write_on_the_reopened_page`. The words that named a wait limit for an empty save — same plan, `tests/test_browser_signin_late.py::test_signin_says_nothing_was_saved_in_time`.

Delivery target: Merge
Delivery: Pending — required remote proof.
