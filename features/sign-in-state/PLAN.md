# Reopen a saved browser sign-in

Status: Complete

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
- Retry a login form check interrupted by navigation: Later — coordinator — Authority: "Scope = user request + accepted constraints" (AGENTS.md, round 5 scope)
- Revisit the six-second limit for a slow login: Later — coordinator — Authority: "Scope = user request + accepted constraints" (AGENTS.md, round 5 scope)

## Repository context

Owners: `.hooks/browser.py` handles the CLI, `.hooks/ui_load_frames.py` and `.hooks/browser_states.py` open captures, and `.hooks/ui_regress.py` checks position proof. Sign-in, the dump and filtering belong to `.hooks/browser_signin.py`. Restore and verification of the write belong to `.hooks/browser_indexed_db.py`.
Same cause: Issue 1514 reproduced on a fixture. Browser state supports cookies and web storage. The existing start script can race the app and changes the proof when its bytes change. Checked state loading in capture frames, held and loaded views, stepped views, and plain opens used by measure.
Single source: One restore path for both capture and plain opens, and one comparison for the role's login URL. The replay record stays owned by `keep_replay`.

## Decisions + authorization

Blockers: None
Authority: Autonomous implementation in the assigned branch, including local commits and tests. Delivery is for the coordinator.
Decision: The IndexedDB copy can add a pass. It can never add a refusal that develop lacks.
Review declined: .hooks/browser_signin.py:187 a failed password retry shown with HTTP 200 at another address than the role URL is saved as a sign-in :: coordinator ruling, review round 2: Hard Eng has no fact about a website that tells a failed-login form from another form; the form test that round 1 asked for refused valid sign-ins in round 2 (an account settings form, a hidden dialog) and still passed a hidden username input, so it is removed. Sign-in still fails if the landing page answers HTTP 400 or higher, if a password field remains visible at the login place after the wait, or if reopening a different landing address returns to the login place. A later capture using the role's saved state still fails when it requests another page and lands at the login place, where `refuse_sign_in_page` refuses it.
Decision: Keep the copy under `hardEngIndexedDB` inside `.hard-eng/browser/state/<role>.json`. With a copy, intercept the saved origins before loading native state into a fresh browser. Write IndexedDB on the placeholder, wait for the transactions to commit, remove the placeholder routes, then open the app. The pinned tool restored localStorage, sessionStorage and an HttpOnly cookie without sending the intercepted requests to the app.
Decision: hook work is measured for this change. On 19 Dec 2026 the timing tool gave no verdict for the pre-push entry (the tool fault of #1526), so the measure was open for one day and was never recorded as passed. On 20 Dec it ran with the tool of the #1526 branch at dddc25f60 against develop 0752f07d1 and gave a verdict for all five entries.

## Acceptance + steps

- [x] Regression: A fresh session verifies what signin saved. When the page returns to login, report what the saved state can hold and give the recovery steps → `tests/test_browser_signin.py::test_signin_refuses_unrestorable_login`, `.hooks/browser_signin.py`.
- [x] Sign-in waits for a late redirect. A password field still visible at the login URL after the wait signals failure. If the page stays there without a visible password field, the check is inconclusive → `tests/test_browser_signin.py::test_signin_waits_and_distinguishes_the_login_result`.
- [x] A fresh sign-in opens the landing origin and path without its query or fragment. It removes the old file before the attempt and publishes the new file atomically at mode 600 → `tests/test_browser_signin.py::test_signin_uses_only_the_landing_path_and_replaces_state`.
- [x] IndexedDB is copied only for the signed-in origin. Capture reports the difference between localhost and the loopback IP once and keeps all three images → `tests/test_browser_signin.py::test_signin_saves_only_landing_origin`.
- [x] Capture notes an unrelated host only when restoring a copy. Sibling hosts pass quietly → `tests/test_browser_indexed_db.py::test_capture_checks_related_hosts`.
- [x] The first read on the root and app routes sees localStorage, sessionStorage and IndexedDB in 20 fresh sessions. The server receives the HttpOnly cookie on those routes. There is no visit to app code during restore → `tests/test_browser_signin.py::test_first_read_sees_local_storage_and_indexeddb_in_twenty_fresh_sessions`.
- [x] Restore finishes before the app's first IndexedDB read. Its first-read flag is checked after starts in `frames_before_code` and the held, loaded and state-page callers of `fresh_open`. The fixture sends no data request → `tests/test_browser_signin.py::test_indexeddb_wait_capture_restores_every_start`.
- [x] The first read sees the restored value at every width in the stepped capture path from `run_capture` → `tests/test_browser_signin.py::test_indexeddb_click_capture_restores_each_width`.
- [x] The plain session restores on its first open or viewport step. Two measure records compare and have no navigation notes → `tests/test_browser_signin.py::test_indexeddb_measure_restores_on_the_first_step`.
- [x] Sign-in learns which stores still hold rows after a load. An outbox that the app drains does not block a cookie or IndexedDB sign-in → `tests/test_browser_signin.py::test_signin_learns_which_stores_survive_an_outbox_flush`.
- [x] Three captures after sign-in send no requests from the drained outbox → `tests/test_browser_indexed_db.py::test_three_captures_do_not_resend_the_outbox`.
- [x] An unavailable copy leaves the native steps and the login redirect guard intact. An unrelated API cookie alone needs no host check → `tests/test_browser_indexed_db.py::test_optional_copy_keeps_the_native_step`.
- [x] Capture permits a store to empty on load or after a click → `tests/test_browser_signin.py::test_capture_allows_the_app_to_empty_a_restored_store`.
- [x] Measure and plain screenshot permit a store to empty after opening → `tests/test_browser_signin.py::test_plain_image_allows_the_app_to_empty_a_restored_store`.
- [x] A lost write or a start script that opens a database leaves the plain open with its cookie and script in a fresh session, without partial rows → `tests/test_browser_indexed_db.py::test_plain_restore_falls_back_to_a_cookie`.
- [x] A failed or interrupted restore removes its routes → `tests/test_browser_indexed_db.py::test_plain_restore_removes_routes_when_stopped`.
- [x] Measure and plain screenshot refuse on the placeholder and pass after the real open → `tests/test_browser_indexed_db.py::test_placeholder_refuses_measure_and_screenshot_until_the_real_open`.
- [x] Capture and measure skip the restore modules without saved state → `tests/test_browser_indexed_db.py::test_no_state_commands_skip_the_restore_modules`.
- [x] A plain screenshot skips the restore modules without saved state → `tests/test_browser_indexed_db.py::test_screenshot_without_a_state_note_loads_no_restore_modules`.
- [x] Capture freshness covers the files used with and without saved state → `tests/test_capture_freshness.py::test_the_taking_files_are_the_hook_files_that_run_in_a_capture`.
- [x] A stepped capture records a fresh opening after replacing a session → `tests/test_browser_indexed_db.py::test_stepped_capture_records_a_fresh_open_after_replacing_a_session`.
- [x] A capture started on a reused session records a fresh opening if the restore replaced the session → `tests/test_browser_signin.py::test_indexeddb_copy_capture_records_a_fresh_open_for_a_reused_session`.
- [x] Signing in again keeps the same position proof. The compared records omit both fixture tokens, the state file path and the copy key → `tests/test_browser_signin.py::test_indexeddb_refresh_leaves_position_proof`.
- [x] Regression: Expired state names the role's sign-in page and the signin command even on an immediate redirect without a data request. It keeps no image → `tests/test_browser_capture_pages.py::test_state_redirect_without_requests_names_signin`, `.hooks/ui_load_frames.py`.
- [x] When capture returns to login again after a fresh sign-in, it keeps no image and tells the operator to stop retrying and report the gap → `tests/test_browser_signin.py::test_expired_indexeddb_signin_names_login`.
- [x] A localStorage sign-in with no IndexedDB works with only the state file → `tests/test_browser_signin.py::test_local_storage_signin_uses_only_state`.
- [x] An unsupported database does not block a working cookie sign-in. The command says what it skipped and saves no partial copy → `tests/test_browser_signin.py::test_cookie_signin_passes_with_an_unsupported_database`.
- [x] A sessionStorage sign-in keeps three signed-in images when capture uses a wait step → `tests/test_browser_signin.py::test_session_storage_signin_keeps_signed_in_screenshots_with_wait_steps`.
- [x] A broken copy produces one note and a cookie still signs in at all widths → `tests/test_browser_signin.py::test_failed_restore_keeps_the_cookie_and_reports_once`.
- [x] An encrypted sign-in skips the copy and prints the native `.json.enc` file path. The file restores the cookie → `tests/test_browser_indexed_db.py::test_signin_preserves_the_encrypted_native_state`.
- [x] A cookie sign-in survives a failed dump or an inconclusive check → `tests/test_browser_indexed_db.py::test_cookie_signin_survives_a_failed_dump`.
- [x] A failed restore, failed count or move before the dump saves the working cookie without a copy → `tests/test_browser_indexed_db.py::test_cookie_signin_skips_an_unusable_copy`.
- [x] Empty stores at the login URL or on a hash route allow a cookie sign-in → `tests/test_browser_indexed_db.py::test_cookie_signin_at_login_address_with_empty_database`.
- [x] An error at the landing page names the HTTP status and the role URL → `tests/test_browser_indexed_db.py::test_signin_names_the_http_error_and_role_url`.
- [x] Reading an oversized store stops at the transfer limit → `tests/test_browser_indexed_db.py::test_oversized_dump_stops_reading_before_the_last_row`.
- [x] The size warning counts only the database it names → `tests/test_browser_indexed_db.py::test_dump_reports_only_the_named_databases_size`.
- [x] A fresh sign-in recovers a capture refused after the app upgraded its database → `tests/test_browser_signin.py::test_signin_refresh_recovers_from_an_app_database_upgrade`.
- [x] The pinned tool carries a quote-heavy copy near the encoded eval size limit. Over-limit data names the database and size → `tests/test_browser_signin.py::test_indexeddb_transport_bound`.
- [x] The copy restores the version, key paths, auto-increment setting and indexes. An index read works and an app opening an older version observes the saved version → `tests/test_browser_signin.py::test_indexeddb_preserves_schema`.
- [x] Values and keys accept strings, finite numbers, booleans, null, arrays and plain objects where IndexedDB permits them. A Blob, Date, typed array and a key containing a Date refuse by database and store names → `tests/test_browser_signin.py::test_signin_refuses_unsupported_indexeddb`.
- [x] Dump and restore failures keep the fixture token out of both streams, browser outputs and live session files outside the state file → `tests/test_browser_signin.py::test_indexeddb_failures_keep_saved_values_private`.
- [x] The hand-steps position refusal points to signin for reusable sign-in state → `tests/test_start_script_proof.py::test_the_recovery_names_the_noted_steps`.
- [x] The guide lists the stores that signin keeps → N/A — inspect the sentence and check the skill package with skill links and Biome.
- [x] A login page that replaces its form with a progress message can finish a late redirect before the state is saved → `tests/test_browser_indexed_db.py::test_signin_waits_for_a_form_free_redirect`.
- [x] A closed dialog at the login address leaves the sign-in check inconclusive when CSS visibility or opacity hides its password field. Sign-in saves the cookie → `tests/test_browser_indexed_db.py::test_signin_ignores_a_closed_dialog_at_the_login_address`.
- [x] A skipped copy and an inconclusive login check each give their own message → `tests/test_browser_indexed_db.py::test_cookie_signin_at_login_address_with_empty_database`.
- [x] Login checks ignore host case and default ports and distinguish a different port → `tests/test_browser_indexed_db.py::test_login_place_matches_browser_origins`.
- [x] SIGTERM during a plain restore unwinds the active routes and closes the session → `tests/test_browser_indexed_db.py::test_plain_restore_cleans_up_on_sigterm`.
- [x] A plain open in a named namespace keeps its native state and starts no restore in the default namespace → `tests/test_browser_indexed_db.py::test_plain_state_keeps_the_requested_namespace`.
- [x] The viewport step records a replaced session even if restoring the copy fails → `tests/test_browser_indexed_db.py::test_viewport_tracks_replacement_after_fallback`.
- [x] After fallback in a reused session the stepped capture records a fresh opening at every width → `tests/test_browser_indexed_db.py::test_capture_records_replacement_after_fallback`.
- [x] After fallback in a reused session the unstepped capture records a plain batch at every width → `tests/test_browser_indexed_db.py::test_capture_records_replacement_after_fallback`.
- [x] Missing capture guidance includes the encrypted sign-in path → `tests/test_look_prepare.py::test_look_prepare_passes_the_saved_sign_in_so_a_signed_in_route_passes_the_push_check`.
- [x] A stepped capture with a copy closes the previous session only once between widths → `tests/test_browser_indexed_db.py::test_stepped_capture_records_a_fresh_open_after_replacing_a_session`.

## Baseline + execution

Result: Passed
Evidence: `check --quick --plan-stage Draft --base origin/develop` ran the secret scan, which passed. The starting fixture allowed the localStorage case and failed the IndexedDB assertions. A later pinned-tool probe traced a root script reading IndexedDB too early during native launch. A route installed before native live load blocked that visit and preserved the saved web storage and HttpOnly cookie.
Execution: One builder and the coordinator's independent source reader. Move sign-in unchanged, then commit the failing fixtures before changing behavior.
Test changes: The app may empty its own stores. Capture, measure and screenshot success cases replace the refusals on missing rows after opening. The upgrade case now redirects to login and retries after sign-in. The native step comparison and cookie fixtures replace the obsolete store list and copy refusal tests.

## Risks + recovery

Limits: Sites with the same last two host labels count as related even under a public suffix such as co.uk or a shared host such as github.io. IP addresses and single-label hosts match only themselves. A redirect to a related host can pass even though the browser confines IndexedDB to its original origin.

Limits: When an app keeps its sign-in in IndexedDB and the restore fails, capture continues as on develop, with a note. It captures a signed-out page at the same address. Issue #1525 tracks this case. The address cannot prove the sign-in when only the fragment changes. Two such records can still compare. Capturing the login URL itself stays allowed.

Limits: Sign-in observes one test load. A queue that drains later can still have rows in the copy. Verification checks counts before opening the app. It cannot detect a changed value with the same row count.

Limits: A copy includes every database on the signed-in origin, including cached app data. Cache hits can change what a held or empty page shows. The request-hold script and the user's start scripts also run on the blank restore page.

Limits: The existing sessionStorage clear can leave the held and empty test views signed out. The sessionStorage fixture kept all three signed-in screenshots.

## ux_reference

N/A — browser CLI behavior with no change to rendered application screens.

## Verification

Result: Passed
Evidence: On the code reviewed in round 3, 703 focused tests passed across 26 files. All 5 static gates, 7 quick gates and 22 gates in the rest shard passed. The three commands exited 1 because the plan was still Ready. Both regression tests passed and each failed by assertion when replayed on the tree before its fix. Three real-browser tests passed in `tests/test_browser_signin.py` — `test_indexeddb_wait_capture_restores_every_start`, `test_indexeddb_click_capture_restores_each_width` and `test_indexeddb_measure_restores_on_the_first_step`. Independent review found 9 blocking points in round 1 and 3 in round 2. We removed the form check outside the login address that drew the round 2 findings. Round 3 was clean.
Capture times: The earlier fixture run recorded three interleaved wall times in `capture-timing.log`. They were 8.616 s, 8.821 s and 8.862 s without the copy, and 8.524 s, 8.221 s and 8.305 s with it. The focused suite was active during the measurement.
Hook work: measured at dddc25f60 against develop 0752f07d1 with `hook_work.py --base origin/develop`: stop, pre-push, session, guard and guard-sibling each gave counts head <= base yes and CPU difference inside the control band yes. The commits after dddc25f60 change only this plan.
E2E: Passed — 3 tests signed in to a local page that reads IndexedDB when its script starts. With the saved state, the first read saw the sign-in on all 21 opens in the wait capture and at all 3 widths in the click capture. Two fresh sessions measured the signed-in page and produced matching position records.
Real service: N/A — the browser runs against a local synthetic app.
AI calls: N/A — storage and page setup are deterministic.
Retro: Pending.

Delivery target: Merge
Delivery: Pending — required remote proof.
