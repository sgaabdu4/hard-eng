# Reopen a saved browser sign-in

Status: Ready

## Outcome + scope

A role's saved sign-in reopens a signed-in page for capture and measure. Capture restores the copy and checks each store's row count before app code runs. It does not check stores after the page opens. Keep the existing state flag, position proof rules, pinned browser tool and standard libraries.
Journeys: N/A — this change affects a CLI storage flow. It changes no application screen or channel.

## Sources + coverage

Sources: [Issue 1514](https://github.com/sgaabdu4/hard-eng/issues/1514) read in full; implementation brief read in full; two synthetic browser traces read in full.
Reviewer: The second plan reader reported 9 MUST and 6 SHOULD points. A code reader and the Writing Great Skills Reader reviewed the first implementation. The coordinator's rulings cover their findings and later reviews. The same-route proof limitation remains.
Deliverables: None

- Role operator: In scope — A fresh session verifies what signin saved
- Sign-in storage: In scope — IndexedDB is copied only for the signed-in origin
- Capture and measure: In scope — Restore finishes before the app's first IndexedDB read
- Position proof: In scope — Signing in again keeps the same position proof
- Recovery: In scope — Expired state names the role's sign-in page and the signin command
- Browser guide: In scope — The guide lists the stores that signin keeps

## Repository context

Owners: `.hooks/browser.py` handles the CLI, `.hooks/ui_load_frames.py` and `.hooks/browser_states.py` open captures, and `.hooks/ui_regress.py` checks position proof. Sign-in, the dump and filtering belong to `.hooks/browser_signin.py`. Restore and verification of the write belong to `.hooks/browser_indexed_db.py`.
Same cause: Issue 1514 reproduced on a fixture. Browser state supports cookies and web storage. The existing start script can race the app and changes the proof when its bytes change. Checked state loading in capture frames, held and loaded views, stepped views, and plain opens used by measure.
Single source: One restore path for both capture and plain opens, and one comparison for the role's login URL. The replay record stays owned by `keep_replay`.

## Decisions + authorization

Blockers: None
Authority: Autonomous implementation in the assigned branch, including local commits and tests. Delivery is for the coordinator.
Decision: Keep the copy under `hardEngIndexedDB` inside `.hard-eng/browser/state/<role>.json`. With a copy, intercept the saved origins before loading native state into a fresh browser. Write IndexedDB on the placeholder, wait for the transactions to commit, remove the placeholder routes, then open the app. The pinned tool restored localStorage, sessionStorage and an HttpOnly cookie without sending the intercepted requests to the app.
Decision: the owner waived the hook-work measure for this release on 19 Dec 2026: "can we just skip the timing check and get them released pls". The measure gave no verdict for the pre-push entry, so that entry is recorded as not measured, never as passed. Every other check, the independent review and CI stay.

## Acceptance + steps

- [ ] Regression: A fresh session verifies what signin saved. When the page returns to login, .hooks/browser_signin.py reports what the saved state can hold and gives the recovery steps from the restore module → `tests/test_browser_signin.py::test_signin_refuses_unrestorable_login`, `.hooks/browser_indexed_db.py`.
- [ ] An unsuccessful login gets its own failure, a late redirect gets time to finish, and a landing at the login URL without the sign-in form reports that the check cannot tell → `tests/test_browser_signin.py::test_signin_waits_and_distinguishes_the_login_result`.
- [ ] A fresh sign-in opens the landing origin and path without its query or fragment. It removes an old file before the attempt and publishes the new file atomically at mode 600 after verification → `tests/test_browser_signin.py::test_signin_uses_only_the_landing_path_and_replaces_state`.
- [ ] IndexedDB is copied only for the signed-in origin. The fixture distinguishes localhost from the loopback IP and accepts a matching cookie → `tests/test_browser_signin.py::test_signin_saves_only_landing_origin`.
- [ ] A saved API cookie, web storage or copy on a sibling host permits capture. An unrelated host fails → `tests/test_browser_indexed_db.py::test_capture_checks_related_hosts`.
- [ ] The first read on the root and app routes sees localStorage, sessionStorage and IndexedDB in 20 fresh sessions. The server receives the HttpOnly cookie on those routes. There is no visit to app code during restore → `tests/test_browser_signin.py::test_first_read_sees_local_storage_and_indexeddb_in_twenty_fresh_sessions`.
- [ ] Restore finishes before the app's first IndexedDB read. Its first-read flag is checked after starts in `frames_before_code` and the held, loaded and state-page callers of `fresh_open`. The fixture sends no data request → `tests/test_browser_signin.py::test_indexeddb_wait_capture_restores_every_start`.
- [ ] The first read sees the restored value at every width in the stepped capture path from `run_capture` → `tests/test_browser_signin.py::test_indexeddb_click_capture_restores_each_width`.
- [ ] The plain session restores at its initial viewport step. Two measure records compare and have no navigation notes. A plain open that passes the copy refuses with the working order → `tests/test_browser_signin.py::test_indexeddb_measure_restores_on_the_first_step`.
- [ ] Sign-in learns which stores still hold rows after a load. An outbox that the app drains does not block a cookie or IndexedDB sign-in → `tests/test_browser_signin.py::test_signin_learns_which_stores_survive_an_outbox_flush`.
- [ ] Three captures after sign-in send no requests from the drained outbox → `tests/test_browser_indexed_db.py::test_three_captures_do_not_resend_the_outbox`.
- [ ] A copy opens with or without a list of stores from an earlier sign-in → `tests/test_browser_indexed_db.py::test_copy_needs_no_kept_list`.
- [ ] Capture permits a store to empty on load or after a click → `tests/test_browser_signin.py::test_capture_allows_the_app_to_empty_a_restored_store`.
- [ ] Measure and plain screenshot permit a store to empty after opening → `tests/test_browser_signin.py::test_plain_image_allows_the_app_to_empty_a_restored_store`.
- [ ] A lost write on the restore page refuses before the real open → `tests/test_browser_indexed_db.py::test_restore_detects_a_lost_write_before_open`.
- [ ] Removing a start script that opens a database allows restore in a fresh session → `tests/test_browser_indexed_db.py::test_plain_restore_recovers_after_removing_the_start_script`.
- [ ] A failed or interrupted restore removes its routes → `tests/test_browser_indexed_db.py::test_plain_restore_removes_routes_when_stopped`.
- [ ] Measure and plain screenshot refuse on the placeholder and pass after the real open → `tests/test_browser_indexed_db.py::test_placeholder_refuses_measure_and_screenshot_until_the_real_open`.
- [ ] Capture and measure skip the restore modules without saved state → `tests/test_browser_indexed_db.py::test_no_state_commands_skip_the_restore_modules`.
- [ ] A plain screenshot skips the restore modules without saved state → `tests/test_browser_indexed_db.py::test_screenshot_without_a_state_note_loads_no_restore_modules`.
- [ ] Capture freshness covers the files used with and without saved state → `tests/test_capture_freshness.py::test_the_taking_files_are_the_hook_files_that_run_in_a_capture`.
- [ ] A stepped capture records a fresh opening after replacing a session → `tests/test_browser_indexed_db.py::test_stepped_capture_records_a_fresh_open_after_replacing_a_session`.
- [ ] A capture started on a reused session records a fresh opening if the restore replaced the session → `tests/test_browser_signin.py::test_indexeddb_copy_capture_records_a_fresh_open_for_a_reused_session`.
- [ ] Signing in again keeps the same position proof. The compared records omit both fixture tokens, the state file path and the copy key → `tests/test_browser_signin.py::test_indexeddb_refresh_leaves_position_proof`.
- [ ] Regression: Expired state names the role's sign-in page and the signin command even on an immediate redirect without a data request. It keeps no image → `tests/test_browser_capture_pages.py::test_state_redirect_without_requests_names_signin`, `.hooks/ui_load_frames.py`.
- [ ] An expired IndexedDB sign-in that leaves its stores filled still refuses when the app redirects to the role's login URL → `tests/test_browser_signin.py::test_expired_indexeddb_signin_names_login`.
- [ ] A localStorage sign-in with no IndexedDB works with only the state file → `tests/test_browser_signin.py::test_local_storage_signin_uses_only_state`.
- [ ] An unsupported database does not block a working cookie sign-in. The command says what it skipped and saves no partial copy → `tests/test_browser_signin.py::test_cookie_signin_passes_with_an_unsupported_database`.
- [ ] A sessionStorage sign-in keeps three signed-in images when capture uses a wait step → `tests/test_browser_signin.py::test_session_storage_signin_keeps_signed_in_screenshots_with_wait_steps`.
- [ ] A broken copy keeps no image. A fresh sign-in repairs it → `tests/test_browser_signin.py::test_indexeddb_restore_failure_keeps_no_image`.
- [ ] A repeat failure points to the project's own browser tests → `tests/test_browser_indexed_db.py::test_restore_failure_after_a_new_signin_gives_a_way_to_prove_the_page`.
- [ ] A cookie sign-in survives a failed dump or an inconclusive check → `tests/test_browser_indexed_db.py::test_cookie_signin_survives_a_failed_dump`.
- [ ] A failed restore, failed count or move before the dump saves the working cookie without a copy → `tests/test_browser_indexed_db.py::test_cookie_signin_skips_an_unusable_copy`.
- [ ] Empty stores at the login URL or on a hash route allow a cookie sign-in → `tests/test_browser_indexed_db.py::test_cookie_signin_at_login_address_with_empty_database`.
- [ ] An error at the landing page names the HTTP status and the role URL → `tests/test_browser_indexed_db.py::test_signin_names_the_http_error_and_role_url`.
- [ ] Reading an oversized store stops at the transfer limit → `tests/test_browser_indexed_db.py::test_oversized_dump_stops_reading_before_the_last_row`.
- [ ] The size warning counts only the database it names → `tests/test_browser_indexed_db.py::test_dump_reports_only_the_named_databases_size`.
- [ ] A fresh sign-in recovers a capture refused after the app upgraded its database → `tests/test_browser_signin.py::test_signin_refresh_recovers_from_an_app_database_upgrade`.
- [ ] The pinned tool carries a quote-heavy copy near the encoded eval size limit. Over-limit data names the database and size → `tests/test_browser_signin.py::test_indexeddb_transport_bound`.
- [ ] The copy restores the version, key paths, auto-increment setting and indexes. An index read works and an app opening an older version observes the saved version → `tests/test_browser_signin.py::test_indexeddb_preserves_schema`.
- [ ] Values and keys accept strings, finite numbers, booleans, null, arrays and plain objects where IndexedDB permits them. A Blob, Date, typed array and a key containing a Date refuse by database and store names → `tests/test_browser_signin.py::test_signin_refuses_unsupported_indexeddb`.
- [ ] Dump and restore failures keep the fixture token out of both streams, browser outputs and live session files outside the state file → `tests/test_browser_signin.py::test_indexeddb_failures_keep_saved_values_private`.
- [ ] The hand-steps position refusal points to signin for reusable sign-in state → `tests/test_start_script_proof.py::test_the_recovery_names_the_noted_steps`.
- [ ] The guide lists the stores that signin keeps → N/A — inspect the sentence and check the skill package with skill links and Biome.

## Baseline + execution

Result: Passed
Evidence: `check --quick --plan-stage Draft --base origin/develop` ran the secret scan, which passed. The starting fixture allowed the localStorage case and failed the IndexedDB assertions. A later pinned-tool probe traced a root script reading IndexedDB too early during native launch. A route installed before native live load blocked that visit and preserved the saved web storage and HttpOnly cookie.
Execution: One builder and the coordinator's independent source reader. Move sign-in unchanged, then commit the failing fixtures before changing behavior.
Test changes: The app may empty its own stores. Capture, measure and screenshot success cases replace the refusals on missing rows after opening. The upgrade case now redirects to login and retries after sign-in. Real restore and count failures beside a working cookie replace the simulated sign-in refusal.

## Risks + recovery

Limits: Sites with the same last two host labels count as related even under a public suffix such as co.uk or a shared host such as github.io. IP addresses and single-label hosts match only themselves. A redirect to a related host can pass even though the browser confines IndexedDB to its original origin.

Limits: Issue #1525 covers a signed-out view at the signed-in address. The address cannot prove the sign-in on a single route or when only the fragment changes. Two such records can still compare. Capturing the login URL itself stays allowed.

Limits: Sign-in observes one test load. A queue that drains later can still have rows in the copy. Verification checks counts before opening the app. It cannot detect a changed value with the same row count.

Limits: A copy includes every database on the signed-in origin, including cached app data. Cache hits can change what a held or empty page shows. The request-hold script and the user's start scripts also run on the blank restore page.

Limits: The existing sessionStorage clear can leave the held and empty test views signed out. The sessionStorage fixture kept all three signed-in screenshots.

## ux_reference

N/A — browser CLI behavior with no change to rendered application screens.

## Verification

Result: Pending
Evidence: The focused run covers both sign-in test files and the cases left unfinished in the earlier run. Both Regression tests loaded and failed by assertion on the earlier pre-fix tree. Final verification is pending.
Capture times: The earlier fixture run recorded three interleaved wall times in `capture-timing.log`. They were 8.616 s, 8.821 s and 8.862 s without the copy, and 8.524 s, 8.221 s and 8.305 s with it. The focused suite was active during the measurement.
Hook work: not measured, waived by the owner; not passed.
E2E: Required — run signin, capture and measure against a local fixture that reads IndexedDB when its script starts.
Real service: N/A — the browser runs against a local synthetic app.
AI calls: N/A — storage and page setup are deterministic.
Retro: Pending.

Delivery target: Merge
Delivery: Pending — required remote proof.
