# Reopen a saved browser sign-in

Status: Ready

## Outcome + scope

A role's saved sign-in reopens a signed-in page for capture and measure. Keep the existing state flag and position proof rules. Use the pinned browser tool and standard libraries.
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

Owners: `.hooks/browser.py` handles the CLI, `.hooks/ui_load_frames.py` and `.hooks/browser_states.py` open captures, and `.hooks/ui_regress.py` checks position proof. Sign-in and the IndexedDB dump belong to `.hooks/browser_signin.py`. Restore and store checks belong to `.hooks/browser_indexed_db.py`.
Same cause: Issue 1514 reproduced on a fixture. Browser state supports cookies and web storage. The existing start script can race the app and changes the proof when its bytes change. Checked state loading in capture frames, held and loaded views, stepped views, and plain opens used by measure.
Single source: One restore path for both capture and plain opens, and one comparison for the role's login URL. The replay record stays owned by `keep_replay`.

## Decisions + authorization

Blockers: None
Authority: Autonomous implementation in the assigned branch, including local commits and tests. Delivery is for the coordinator.
Decision: Keep the copy under `hardEngIndexedDB` inside `.hard-eng/browser/state/<role>.json`. With a copy, intercept the saved origins before loading native state into a fresh browser. Write IndexedDB on the placeholder, wait for the transactions to commit, remove the placeholder routes, then open the app. The pinned tool restored localStorage, sessionStorage and an HttpOnly cookie without sending the intercepted requests to the app.
Decision: the owner waived the hook-work measure for this release on 19 Dec 2026: "can we just skip the timing check and get them released pls". The measure gave no verdict for the pre-push entry, so that entry is recorded as not measured, never as passed. Every other check, the independent review and CI stay.

## Acceptance + steps

- [ ] Regression: A fresh session verifies what signin saved and reports the stores saved when the sign-in still cannot reopen → `tests/test_browser_signin.py::test_signin_refuses_unrestorable_login`, `.hooks/browser_indexed_db.py`.
- [ ] An unsuccessful login gets its own failure, a late redirect gets time to finish, and a landing at the login URL without the sign-in form reports that the check cannot tell → `tests/test_browser_signin.py::test_signin_waits_and_distinguishes_the_login_result`.
- [ ] A fresh sign-in opens the landing origin and path without its query or fragment. It removes an old file before the attempt and publishes the new file atomically at mode 600 after verification → `tests/test_browser_signin.py::test_signin_uses_only_the_landing_path_and_replaces_state`.
- [ ] IndexedDB is copied only for the signed-in origin. The fixture distinguishes localhost from the loopback IP and accepts a matching cookie → `tests/test_browser_signin.py::test_signin_saves_only_landing_origin`.
- [ ] A saved API cookie, web storage or copy on a sibling host permits capture. An unrelated host fails → `tests/test_browser_indexed_db.py::test_capture_checks_related_hosts`.
- [ ] The first read on the root and app routes sees localStorage, sessionStorage and IndexedDB in 20 fresh sessions. The server receives the HttpOnly cookie on those routes. There is no visit to app code during restore → `tests/test_browser_signin.py::test_first_read_sees_local_storage_and_indexeddb_in_twenty_fresh_sessions`.
- [ ] Restore finishes before the app's first IndexedDB read. Its first-read flag is checked after starts in `frames_before_code` and the held, loaded and state-page callers of `fresh_open`. The fixture sends no data request → `tests/test_browser_signin.py::test_indexeddb_wait_capture_restores_every_start`.
- [ ] The first read sees the restored value at every width in the stepped capture path from `run_capture` → `tests/test_browser_signin.py::test_indexeddb_click_capture_restores_each_width`.
- [ ] The plain session restores at its initial viewport step. Two measure records compare and have no navigation notes. A plain open that passes the copy refuses with the working order → `tests/test_browser_signin.py::test_indexeddb_measure_restores_on_the_first_step`.
- [ ] Sign-in learns which stores still hold rows after a load. An outbox that the app drains does not block a cookie or IndexedDB sign-in → `tests/test_browser_signin.py::test_signin_learns_which_stores_survive_an_outbox_flush`.
- [ ] Measure refuses before keeping an image when app code empties a store that still held rows after sign-in → `tests/test_browser_signin.py::test_measure_refuses_after_the_app_empties_the_saved_store`.
- [ ] A capture started on a reused session records a fresh opening if the restore replaced the session → `tests/test_browser_signin.py::test_indexeddb_copy_capture_records_a_fresh_open_for_a_reused_session`.
- [ ] Signing in again keeps the same position proof. The compared records omit both fixture tokens, the state file path and the copy key → `tests/test_browser_signin.py::test_indexeddb_refresh_leaves_position_proof`.
- [ ] Regression: Expired state names the role's sign-in page and the signin command even on an immediate redirect without a data request. It keeps no image → `tests/test_browser_capture_pages.py::test_state_redirect_without_requests_names_signin`, `.hooks/ui_load_frames.py`.
- [ ] An expired IndexedDB sign-in that leaves its stores filled still refuses when the app redirects to the role's login URL → `tests/test_browser_signin.py::test_expired_indexeddb_signin_names_login`.
- [ ] A localStorage sign-in with no IndexedDB works with only the state file → `tests/test_browser_signin.py::test_local_storage_signin_uses_only_state`.
- [ ] An unsupported database does not block a working cookie sign-in. The command says what it skipped and saves no partial copy → `tests/test_browser_signin.py::test_cookie_signin_passes_with_an_unsupported_database`.
- [ ] A sessionStorage sign-in keeps three signed-in images when capture uses a wait step → `tests/test_browser_signin.py::test_session_storage_signin_keeps_signed_in_screenshots_with_wait_steps`.
- [ ] A failed restore keeps no image. Failure means the copy was not in place before app code ran, or a store that the app kept at sign-in is now missing or empty → `tests/test_browser_signin.py::test_indexeddb_restore_failure_keeps_no_image`.
- [ ] A failed restore or store count in the sign-in check names the database and store and gives the sign-in guidance → `tests/test_browser_indexed_db.py::test_signin_reports_a_gap_when_its_own_check_fails`.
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

## Risks + recovery

Limits: Two unrelated sites with the same last two host labels count as related. IP addresses and single-label hosts match only themselves.

Limits: The app can keep a sign-in outside the copied stores. A stale token that keeps its database and renders a signed-out view at the signed-in URL is only detected if the app redirects to its configured login URL. Same-route signed-out and signed-in records can still compare. Capturing the login URL itself stays allowed.

Limits: A store that the app empties on some loads can cause a capture to fail. A new sign-in learns which stores still hold rows. A store can lose the sign-in row and still pass if other rows remain.

Limits: If the app empties every saved store and shows a signed-out view at the same URL, the check cannot tell. It saves no copy and warns that captures may be signed out.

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
