# Reopen a saved browser sign-in

Status: Draft

## Outcome + scope

A role's saved sign-in reopens a signed-in page for capture and measure. Keep the existing state flag and position proof rules. Use the pinned browser tool and standard libraries.
Journeys: N/A — this change affects a CLI storage flow. It changes no application screen or channel.

## Sources + coverage

Sources: [Issue 1514](https://github.com/sgaabdu4/hard-eng/issues/1514) read in full; implementation brief read in full; two synthetic browser traces read in full.
Reviewer: Pending independent source review by the coordinator.
Deliverables: None

- Role operator: In scope — A fresh session verifies what signin saved.
- Sign-in storage: In scope — IndexedDB is copied only for the signed-in origin.
- Capture and measure: In scope — Restore finishes before the app's first IndexedDB read.
- Position proof: In scope — Signing in again keeps the same position proof.
- Recovery: In scope — Expired state names the role's sign-in page and the signin command.
- Browser guide: In scope — The guide lists the stores that signin keeps.

## Repository context

Owners: `.hooks/browser.py` handles the CLI, `.hooks/ui_load_frames.py` and `.hooks/browser_states.py` open captures, and `ui_regress.py` checks position proof. Move sign-in to `.hooks/browser_signin.py` to stay under the file limit.
Same cause: Issue 1514 reproduced on a fixture. Browser state supports cookies and web storage. The existing start script can race the app and changes the proof when its bytes change. Checked state loading in capture frames, held and loaded views, stepped views, and plain opens used by measure.
Single source: One restore path for both capture and plain opens, and one comparison for the role's login URL. The replay record stays owned by `keep_replay`.

## Decisions + authorization

Blockers: Quick baseline and independent source review are pending.
Handoff: Clarification
Authority: Autonomous implementation in the assigned branch, including local commits and tests. Delivery is for the coordinator.
Decision: Restore on a blank, intercepted page on the saved origin and wait for the database transactions to commit before opening the app.

## Acceptance + steps

- [ ] Regression: A fresh session verifies what signin saved and reports the stores saved when the sign-in still cannot reopen → `tests/test_browser_signin.py::test_signin_refuses_unrestorable_login`, `.hooks/browser_signin.py`.
- [ ] IndexedDB is copied only for the signed-in origin. A second origin receives none of its records → `tests/test_browser_signin.py::test_signin_saves_only_landing_origin`.
- [ ] Restore finishes before the app's first IndexedDB read, including repeat captures and a plain open followed by measure. The fixture sends no data request → `tests/test_browser_signin.py::test_indexeddb_opens_before_app_code`.
- [ ] Signing in again keeps the same position proof. Neither state file appears in the record → `tests/test_browser_signin.py::test_indexeddb_opens_before_app_code`.
- [ ] Expired state names the role's sign-in page and the signin command even on an immediate redirect without a data request. It keeps no image → `tests/test_browser_capture_pages.py::test_state_redirect_without_requests_names_signin`.
- [ ] A localStorage sign-in with no IndexedDB works with only the state file → `tests/test_browser_signin.py::test_local_storage_signin_uses_only_state`.
- [ ] A database larger than the shell argument limit restores without passing its contents as arguments → `tests/test_browser_signin.py::test_indexeddb_opens_before_app_code`.
- [ ] A Blob that cannot be saved faithfully fails with its database and store names and no contents → `tests/test_browser_signin.py::test_signin_refuses_blob`.
- [ ] A same-URL signed-out view cannot be detected from its URL. A same-URL fixture must still read its saved IndexedDB on its first open, and failed restores must keep no image → `tests/test_browser_signin.py::test_indexeddb_opens_before_app_code`.
- [ ] The guide lists the stores that signin keeps → `tests/test_skill_links.py`, Biome and inspection of `.agents/skills/e2e/references/browser.md`.

## Baseline + execution

Result: Pending
Evidence: Quick Draft plan check pending. The public issue and synthetic traces describe the existing failures.
Execution: One builder and the coordinator's independent source reader. Move sign-in unchanged, then commit the failing fixtures before changing behavior.

## Risks + recovery

The app can keep a sign-in outside the copied stores. The fresh session check identifies a return to the configured login URL. An app that renders both views at one URL needs app-specific evidence to distinguish them.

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
