# Reopen a saved browser sign-in

Status: Ready

## Outcome + scope

A role's saved sign-in reopens a signed-in page for capture and measure. Keep the existing state flag and position proof rules. Use the pinned browser tool and standard libraries.
Journeys: N/A — this change affects a CLI storage flow. It changes no application screen or channel.

## Sources + coverage

Sources: [Issue 1514](https://github.com/sgaabdu4/hard-eng/issues/1514) read in full; implementation brief read in full; two synthetic browser traces read in full.
Reviewer: Second reader (Claude Opus), 19 Dec, on plan 6cebf7778: 9 MUST and 6 SHOULD points; the coordinator ruled on each. The plan adopts one file, store validation, private errors, fresh-session checks and entry-point tests. The same-route proof limitation remains.
Deliverables: None

- Role operator: In scope — A fresh session verifies what signin saved
- Sign-in storage: In scope — IndexedDB is copied only for the signed-in origin
- Capture and measure: In scope — Restore finishes before the app's first IndexedDB read
- Position proof: In scope — Signing in again keeps the same position proof
- Recovery: In scope — Expired state names the role's sign-in page and the signin command
- Browser guide: In scope — The guide lists the stores that signin keeps

## Repository context

Owners: `.hooks/browser.py` handles the CLI, `.hooks/ui_load_frames.py` and `.hooks/browser_states.py` open captures, and `.hooks/ui_regress.py` checks position proof. Move sign-in to `.hooks/browser_signin.py` to stay under the file limit. Put IndexedDB transfer and restore in `.hooks/browser_indexed_db.py`.
Same cause: Issue 1514 reproduced on a fixture. Browser state supports cookies and web storage. The existing start script can race the app and changes the proof when its bytes change. Checked state loading in capture frames, held and loaded views, stepped views, and plain opens used by measure.
Single source: One restore path for both capture and plain opens, and one comparison for the role's login URL. The replay record stays owned by `keep_replay`.

## Decisions + authorization

Blockers: None
Authority: Autonomous implementation in the assigned branch, including local commits and tests. Delivery is for the coordinator.
Decision: Keep the copy under `hardEngIndexedDB` inside `.hard-eng/browser/state/<role>.json`. A pinned-tool probe loaded this extra key and opened a blank intercepted page on the saved origin. Wait for the database transactions to commit before opening the app. Remove only the restore route.

## Acceptance + steps

- [ ] Regression: A fresh session verifies what signin saved and reports the stores saved when the sign-in still cannot reopen → `tests/test_browser_signin.py::test_signin_refuses_unrestorable_login`, `.hooks/browser_indexed_db.py`.
- [ ] An unsuccessful login gets its own failure, a late redirect gets time to finish, and a landing at the login URL without the sign-in form reports that the check cannot tell → `tests/test_browser_signin.py::test_signin_waits_and_distinguishes_the_login_result`.
- [ ] A fresh sign-in opens the landing origin and path without its query or fragment. It removes an old file before the attempt and publishes the new file atomically at mode 600 after verification → `tests/test_browser_signin.py::test_signin_uses_only_the_landing_path_and_replaces_state`.
- [ ] IndexedDB is copied only for the signed-in origin. A capture of the second origin receives none of its records. The fixture also distinguishes localhost from the loopback IP → `tests/test_browser_signin.py::test_signin_saves_only_landing_origin`.
- [ ] Restore finishes before the app's first IndexedDB read. Its first-read flag is checked after starts in `frames_before_code` and the held, loaded and state-page callers of `fresh_open`. The fixture sends no data request → `tests/test_browser_signin.py::test_indexeddb_wait_capture_restores_every_start`.
- [ ] The first read sees the restored value at every width in the stepped capture path from `run_capture` → `tests/test_browser_signin.py::test_indexeddb_click_capture_restores_each_width`.
- [ ] The plain session restores at its initial viewport step. Two measure records compare and have no navigation notes. A plain open that passes the copy refuses with the working order → `tests/test_browser_signin.py::test_indexeddb_measure_restores_on_the_first_step`.
- [ ] Signing in again keeps the same position proof. Base and head from different fixture tokens keep neither token, copy nor any hash of the copy → `tests/test_browser_signin.py::test_indexeddb_refresh_leaves_position_proof`.
- [ ] Regression: Expired state names the role's sign-in page and the signin command even on an immediate redirect without a data request. It keeps no image → `tests/test_browser_capture_pages.py::test_state_redirect_without_requests_names_signin`, `.hooks/ui_load_frames.py`.
- [ ] An expired IndexedDB sign-in that leaves its stores filled still refuses when the app redirects to the role's login URL → `tests/test_browser_signin.py::test_expired_indexeddb_signin_names_login`.
- [ ] A localStorage sign-in with no IndexedDB works with only the state file → `tests/test_browser_signin.py::test_local_storage_signin_uses_only_state`.
- [ ] A failed restore keeps no image. Failure means the copy was not in place before app code ran, a restored database is gone after settle, or a store with saved records holds none → `tests/test_browser_signin.py::test_indexeddb_restore_failure_keeps_no_image`.
- [ ] The pinned tool loads the extended state and carries a large IndexedDB value through eval. Over-limit data refuses with the database name. Time captures with and without the copy → `tests/test_browser_signin.py::test_indexeddb_transport_bound`.
- [ ] The copy restores the version, key paths, key generator and indexes. An index read works and an app opening an older version observes the saved version → `tests/test_browser_signin.py::test_indexeddb_preserves_schema`.
- [ ] Values and keys accept strings, finite numbers, booleans, null, arrays and plain objects where IndexedDB permits them. A Blob, Date, typed array and a key containing a Date refuse by database and store names → `tests/test_browser_signin.py::test_signin_refuses_unsupported_indexeddb`.
- [ ] Dump and restore failures disclose no stored values in either stream, record files or other browser outputs. The transfer never becomes an init script → `tests/test_browser_signin.py::test_indexeddb_failures_keep_saved_values_private`.
- [ ] The hand-steps position refusal points to signin for reusable sign-in state → `tests/test_start_script_proof.py::test_the_recovery_names_the_noted_steps`.
- [ ] The guide lists the stores that signin keeps → N/A — inspect the sentence and check the skill package with skill links and Biome.

## Baseline + execution

Result: Passed
Evidence: `check --quick --plan-stage Draft --base origin/develop` exited 0 and ran the secret scan. The pinned-tool probe opened a site-origin blank page and restored a 256 KiB fixture value with its schema. The starting fixture allowed the localStorage case and failed the new IndexedDB assertions.
Execution: One builder and the coordinator's independent source reader. Move sign-in unchanged, then commit the failing fixtures before changing behavior.

## Risks + recovery

Limits: The app can keep a sign-in outside the copied stores. A stale token that keeps its database and renders a signed-out view at the signed-in URL is only detected if the app redirects to its configured login URL. Same-route signed-out and signed-in records can still compare. Capturing the login URL itself stays allowed.

Limits: Every database on the signed-in origin is copied, including cached app data. Cache hits can change what a held or empty page shows. The request-hold script and the user's start scripts also run on the blank restore page.

## ux_reference

N/A — browser CLI behavior with no change to rendered application screens.

## Verification

Result: Pending
Evidence: Focused browser tests and the rest shard are pending.
E2E: Required — run signin, capture and measure against a local fixture that reads IndexedDB when its script starts.
Real service: N/A — the browser runs against a local synthetic app.
AI calls: N/A — storage and page setup are deterministic.
Retro: Pending.

Delivery target: Merge
Delivery: Pending — required remote proof.
