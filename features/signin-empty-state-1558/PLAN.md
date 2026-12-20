# The sign-in landing sees IndexedDB work in flight

Status: Complete

## Outcome + scope

`browser signin` saves the sign-in of a page that is still writing it to IndexedDB after login, so it no longer saves an empty state with exit 0. When `signin` picks its landing, the settle step counts each IndexedDB open and transaction in flight as busy; capture and measure settle as before. Not in scope: a page that waits on a timer before it writes (#1576), a write still in flight at the 3 s settle limit, IndexedDB work in a web worker, and a sign-in kept where the saved state cannot hold it.
Journeys: N/A — `browser signin` is a command-line step; no app screen or message changes.

## Sources + coverage

Sources: [#1558](https://github.com/sgaabdu4/hard-eng/issues/1558) read in full; the coordinator's task message and its two answers in this session read in full.
Reviewer: A second reader (opus, given only the two sources and the plan) found 15 points. Accepted: the run counts go in rows (3), this line (9), a scan proves the dead-code rows (10), the forced proof names the #1558 tests (12), and the empty-state refusal is a coordinator choice (1, 15), now #1576. Answered: the kept 36-byte state has one code path, a dump that found no database (2); the coordinator ruled that a completion condition inside the settle limit is not a wait (8, 11); the shared settle change was narrowed to the sign-in landing (14). Declined: the `FailedCheck` answer went to the coordinator and changes no code (4); the branch is named under Execution (5); the template keeps `Delivery target: Merge` while the coordinator gives the word (6); name privacy and the check report are ship steps, not rows (7); the new test is the every-time form of the family's fault (13).
Deliverables: None.

- Sign-in tests that fail now and then (#1558): In scope — The two CI tests and the three tests of #1558 pass with the shared sign-in write held in flight
- An empty saved state with exit 0: In scope — A sign-in whose page after login writes its sign-in to IndexedDB in flight for longer than the quiet window saves that sign-in and exits 0
- No retry, wait or rerun rule: In scope — The fix adds no retry, sleep or rerun rule, and the 3 s settle limit and the 500 ms quiet window stay the same
- The coordinator's conditions for the completion condition: In scope — Capture and measure of a page with no IndexedDB work take no more time than before, inside the control band
- Refusal of a saved state that holds nothing (#1558, suggestion 2): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 20 Dec 2026: "Keep this branch to the settle fix. The refusal of an empty state changes a product rule that four tests state on purpose, so it is its own issue." Filed as [#1576](https://github.com/sgaabdu4/hard-eng/issues/1576).
- Unused `urllib.request` import in `tests/test_updates.py`: In scope — The no-network update test runs without the unused `urllib.request` import
- Unused `index` loop variable in `.hooks/backend_queries.py`: In scope — The Supabase query check reads each `from()` match without the unused loop index

## Repository context

Owners: `.hooks/ui_requests.py` (the page log that every session loads first, and the settle script that reads it); `.hooks/ui_load_frames.py` (`settled`, `settled_after_moves`); `.hooks/browser_signin.py` (`landing_page`, `save_page_state`, `verify_page_state`); `tests/test_browser_signin.py` (`login_page`, `write_account`, the shared sign-in fixtures).
Same cause: The settle step sees fetches, XHR, files, fonts, images and layout shifts, but not IndexedDB work, so a page that writes its sign-in to IndexedDB and then moves on looks still after 500 ms when the write is slow. `landing_page` then takes that page as the landing, `save_page_state` saves before the write, and the check reopens the same page, which is not the login page, so `signin` exits 0 with a 36-byte state. Earlier fixes: none of this cause; `f8efa23982` changed the wait at the login address only (no effect). Other places: capture, measure and the sign-in check also settle without seeing IndexedDB work. Applied to all of them, the rule made a capture of a page that writes to IndexedDB every 200 ms take 40.4 s instead of 10.5 s, with the same images and findings, so only the sign-in landing turns it on; a capture does not save a sign-in, and an early capture is already marked by its settle limit. A forced run found 43 tests of the two browser test files with this cause, the two CI failures and the three tests of #1558 among them.
Single source: The busy rule lives only in `SETTLE_SCRIPT` and the page log only in `HOLD_SCRIPT`, both in `.hooks/ui_requests.py`; one `storage` flag of `settle_script`, passed through `settled`, turns the IndexedDB part on. Searched `.hooks/` for `action_quiet_ms` and `settle_ms`: `ui_measure.py` waits for animations and groups fetches, and `ui_shell.py` waits for the early-shell mark; neither judges stillness, so no copy.

## Decisions + authorization

Blockers: None.
Authority: Autonomous — the coordinator's message in this session: "#1558 ... no other builder has it. Take it." The PR waits for the coordinator's "merge" or "hold".

## Acceptance + steps

- [x] Regression: A sign-in whose page after login writes its sign-in to IndexedDB in flight for longer than the quiet window saves that sign-in and exits 0, for a cookie app and an IndexedDB app → `tests/test_browser_signin_transit.py::test_signin_waits_for_an_indexeddb_write_in_flight` fails on develop with a 36-byte state and passes after the change to `.hooks/ui_requests.py`, `.hooks/ui_load_frames.py` and `.hooks/browser_signin.py`.
- [x] The two CI tests and the three tests of #1558 pass with the shared sign-in write held in flight → `tests/test_browser_signin.py::test_signin_learns_which_stores_survive_an_outbox_flush`, `tests/test_browser_indexed_db.py::test_cookie_signin_skips_an_unusable_copy`, `tests/test_browser_indexed_db.py::test_plain_restore_falls_back_to_a_cookie`, `tests/test_browser_indexed_db.py::test_plain_restore_cleans_up_on_sigterm` and `tests/test_browser_indexed_db.py::test_placeholder_refuses_measure_and_screenshot_until_the_real_open` fail in the forced run on develop and pass in it after the fix; the plugin text is in the PR body and the counts are in Verification.
- [x] The natural four-worker runs of the two browser test files are counted after the fix beside the 1 failed run in 21 before → N/A — a rate that this many runs cannot prove; the counts are in Verification, and the forced run carries the proof.
- [x] Sign-ins that save nothing still pass as before → `tests/test_browser_signin.py::test_signin_uses_only_the_landing_path_and_replaces_state`, `tests/test_browser_signin.py::test_signin_waits_and_distinguishes_the_login_result` and `tests/test_browser_indexed_db.py::test_signin_names_the_http_error_and_role_url` pass unchanged.
- [x] Capture and measure of a page with no IndexedDB work take no more time than before, inside the control band → N/A — a timing; before, after and control medians are in Verification.
- [x] The fix adds no retry, sleep or rerun rule, and the 3 s settle limit and the 500 ms quiet window stay the same → N/A — read in the whole branch diff, tests included.
- [x] The no-network update test runs without the unused `urllib.request` import → `tests/test_updates.py::test_no_network_names_the_address_and_the_step` passes, and skylos 5.13.0 reports no unused import there at the head (it did on develop).
- [x] The Supabase query check reads each `from()` match without the unused loop index → `tests/test_backend_queries.py::test_a_supabase_query_naming_a_missing_column_or_table_fails` passes, and skylos 5.13.0 reports no unused variable there at the head (it did on develop).

## Baseline + execution

Result: Passed
Evidence: develop `8458e1c525` push CI passed (both required checks); the forced in-flight write on develop code: 43 failed, 57 passed, 44 landings on `/finish.html`; the two browser test files with four workers: 1 failed run in 21 on this Mac.
Execution: One builder (this session), on branch `fix/signin-empty-state-1558` from develop `8458e1c525`. Order: the two dead-code commits, the plan rows, the failing test, the fix. Each code-defect review runs through `challenge`.

## Risks + recovery

- A page that waits on a timer before it writes still looks still, so `signin` can save an empty state with exit 0. This is not covered here; #1576 holds the choice between a refusal and a warning.
- An IndexedDB write still in flight at the 3 s settle limit is taken as done, as a fetch is today. IndexedDB work in a web worker is not seen.
- A sign-in landing on a page that writes to IndexedDB all the time settles to the 3 s limit: 4.5 s instead of 1.9 s for one probe page. Recovery: revert the fix commit.

## ux_reference

N/A — no screen changes; `browser signin` is a command-line step.

## Verification

Result: Passed
Evidence: Red first: the new test failed on develop code in all 160 cases of four runs (40 one at a time, 40 with four workers, 80 in two four-worker runs at once); each landed on `/finish.html`, saved a 36-byte state and held no IndexedDB copy. After the fix it passed all 280 cases of the same runs (200 in the two runs at once), each landing on `/app.html`. With the transaction count removed it failed all 10 transaction cases and passed all 10 open cases. With a write that the account page reads as signed out, all 10 IndexedDB cases exit 1. An earlier form timed its hold from page load and failed 29 of 40 with four workers: in each pass the sign-in steps before the landing outlasted the hold. The hold now starts when the settle step first reads the page's navigation timing. Forced run (the shared sign-in write held 1.5 s, the two browser test files, four workers): develop 43 failed, 57 passed, 44 landings on `/finish.html`; head 100 passed, no landing on `/finish.html`. Natural runs of the same two files, two four-worker streams at once: 22 of 22 passed, 1,452 landings, none on `/finish.html` (before: 1 failed run in 21). At the head, 176 passed: the four test files that read the settle and page-log scripts, the three nothing-saved sign-in tests (five cases), the update test and the 30 query tests. Capture of a page with no IndexedDB work, 6 runs each, median: before 10.959 s, after 10.890 s, control 11.095 s (after minus before -0.069 s; control band 0.135 s). Measure, 60 runs each: before 0.312 s, after 0.250 s, control 0.251 s. Both timings ran before review removed a one-time guard from the IndexedDB counter, which a page with no IndexedDB work never runs. skylos 5.13.0 at the head: the unused import and the unused loop index are gone; the false `FailedCheck` finding (used in a type note) stays. hot-paths: 0 findings on the four changed hook files. `challenge`: 4 rounds; rounds 1 and 2 found test gaps, fixed; rounds 3 and 4 clean, the last at `345e8673e3`. `hook_work.py` standard case: stop and pre-push counts head <= base: yes, CPU inside the control band: yes. An installed project: session, guard and guard-sibling yes; stop and pre-push no verdict, as that project has no change to check.
E2E: N/A — no user journey; the browser tests drive a real browser against fixture pages.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: (1) Fault on develop (#1558), also the two CI failures of the skylos pin PR: the settle step did not see IndexedDB work, so a slow sign-in write saved an empty state with exit 0, and the test gate caught it only now and then under load → `tests/test_browser_signin_transit.py::test_signin_waits_for_an_indexeddb_write_in_flight`, which fails on develop in every case. (2) The plan check refused the first Ready plan twice: source rows in quote marks, and two sources with no second reader → None — the plan check caught both at its own stage. (3) The first fix changed every settle and made one capture take 40.4 s instead of 10.5 s → None — the reach probe caught it before commit; the reason is on the Same cause line. (4) Review round 1: the test held no transaction, and the counter had a guard it did not need → the transaction case of the same test; the guard is gone. (5) Review round 2: the IndexedDB case wrote a value that the account page read as signed out, and the test still passed → in the same test, a signed-out reopen now goes to login. (6) The test form timed from page load failed on develop only 19 of 20 on a quiet machine → in the same test, the hold starts with the settle step. (7) Two natural runs failed because I changed the page log while they ran and the browser restarted → None — my own edit during a local proof run, not a code fault.

Delivery target: Merge
Delivery: Pending — required remote proof.
