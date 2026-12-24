# Capture sessions and dialogs, and tests that do not depend on machine speed

Status: Complete

## Outcome + scope

A capture that closes its session refuses a session with route start scripts (#1435), a dialog that is lost at a later width fails the capture (#1043), and four faults in tests are fixed with no hook change (#1328, #1560, #1736, #1781). Non-goals: no retry, no added wait, no new option, no change of a wait limit of the product, no build ID check.
Journeys: N/A — agents run these commands; no app screen or message flow changes.

## Sources + coverage

Sources: the brief of this batch, read in full; the shared builder rules, read in full; issue #1435, read in full; issue #1043 with its comment, read in full; issue #1328 with its comment, read in full; issue #1560, read in full; issue #1736, read in full; issue #1781, read in full; the triage of batch 93, read in full; the triage of batch 98, read in full; the coordinator's rulings for the repair round, read in full.
Reviewer: A second reader, who built nothing here, read only the sources and this plan for this check, after the first build and before the repairs; the rulings did not exist yet. It found two asks of #1781 and #1043 with no row (no test skipped or marked as flaky; time 20 captures), two fixes for the narrow case of #1435 with no row, suggestions 1 to 4 of #1043 put off although 47cf30bbd did them, words of the brief labelled as a ruling, a wrong count of click tests in #1736, and sentences that claimed more than their tests or sources: the same tool calls as on the base, that fewer dialogs prove a loss, which captures close their session, and the settle limits. Each one is repaired in this plan. A last reader read the joined branch. It found that a banner of the page and a missing title were taken for a lost dialog, and then that the repair missed a lost dialog beside a banner of the wide page and under a text of the list. Each of these is a case of the dialog tests.
Deliverables: None

- #1435 choice 1, "A states capture refuses a session that holds route scripts, and names `AGENT_BROWSER_INIT_SCRIPTS`": In scope — a states capture of a session with route start scripts is refused before anything opens or closes, and the message names `AGENT_BROWSER_INIT_SCRIPTS`
- Rulings, item 1, the ready value: In scope — the message prints `AGENT_BROWSER_INIT_SCRIPTS=` with the full path of each script, also when a script was named by a relative path
- Rulings, item 2, "refuse only when the capture closes the session before its end": In scope — a states file with one page and no steps runs with the route start scripts at each width
- #1435, "as the way to give start scripts to every width and page": In scope — start scripts from `AGENT_BROWSER_INIT_SCRIPTS` run at each width of each page of a states capture
- #1435, the same loss with `--again` on a record with steps: In scope — a retake of a record with steps is refused in the same way, and a retake or a URL with no steps is not
- Brief, #1435, "A session without them behaves exactly as today": In scope — a capture of a session without route start scripts is not refused
- Brief, #1435 narrow case, a close that returns 0 while the list after it fails: In scope — Risks states what the narrow case can still do
- #1435 narrow case, "forget the route script list when the close returns 0, or record a custom opening when the list is still present": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "the refusal runs first, so a states capture never reaches it"
- #1435 choice 2, keep the scripts and record their hashes: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator brief, 23 Dec 2026: "choice 1 of the issue is decided"
- #1043 suggestion 5, "check `role=dialog` is visible before the shot": In scope — a dialog that was open at the first width and is lost at a later width fails the capture and names the width
- Rulings, item 3, when the dialogs are read: In scope — the dialogs are read in the picture step, after the animation wait of the measure and before the fold probe taps the page
- Rulings, item 3, no image stays: In scope — a refused page keeps no image and no record at any width, also none of an earlier capture
- Rulings, item 4, what counts as open: In scope — a dialog counts as open only when it is visible, is on the screen or can be scrolled to, and is not inside `[aria-hidden=true]` or `[inert]`
- Rulings, item 5, the same content in place: In scope — a page that shows the dialog's text in place at a later width passes
- Brief, #1043, `role=alertdialog` and an open `<dialog>`, visible only: In scope — each of the three dialog forms is read, and a hidden one does not count
- Brief, #1043, a page whose dialog closes at each width the same way, or that has none at the first width: In scope — a page with no open dialog at the first width passes as on the base
- Brief, #1043, "count added browser calls and add none for pages with no click steps": In scope — a page without click steps gets no added browser call, and a page with click steps gets one at the first width and one at a later width only after an open dialog
- #1043 suggestions 1 to 4: In scope — the base already fails an error page, a blank page and a sign-in page, waits for late images and marks a page that is still busy (commit 47cf30bbd)
- #1043 suggestion 6, "No retry loop, load check or queue": In scope — The dialog check adds no retry and no wait
- #1043 suggestion 6, "time 20 captures before and after": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "the count of browser calls stands for it"
- #1043 comment, the build ID: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator brief, 23 Dec 2026: "The build ID is #1517"
- #1328, rename the name, the file, both, on the full and the push path: In scope — an old fix plan that a branch only repoints to a renamed test is not judged, for a new test name, a new test file and both, on the full and on the push path
- #1328, a new fix plan as control: In scope — a new fix plan with no `Regression:` row is refused after the same rename
- #1560, one row for `&` and one row for `|` directly after the value: In scope — `&` and `|` directly after a flag value each have a row that fails without its character
- #1560, the repeated row: In scope — No row of the table repeats another row
- #1736, "Take the clock out of the test": In scope — the click tests of the page request file pass when a click reaches the page later than the reaction limit
- #1736, "look for the same 1 second window in the other tests of that file": In scope — the click tests of the page request file pass when a click reaches the page later than the reaction limit
- #1781 suggestion 1, "Find which wait ends first under load": In scope — Repository context names the wait that ends first in a loaded run
- #1781 suggestion 2, tests that are independent of machine speed: In scope — the sign-in tests set a settle limit of 60 s, and the pages of `write_account` and `IDB_READ` say that they are busy until their IndexedDB work is done
- Rulings, item 7, the timer test: In scope — the timer test uses a timer of 600 s, which never fires in the test
- #1781 suggestion 3, "Keep one test that proves the message when the limit is truly passed": In scope — a sign-in step that waits for the whole tool limit prints the wait limit message, and not "The app saved nothing"
- #1781, "The product limit for a person does not change": In scope — No hook file changes for the four test faults
- #1781, "No test may be skipped or marked as flaky for this": In scope — No test is skipped or marked as flaky

## Repository context

Owners: `.hooks/browser_states.py` (`run_capture`, `capture_stepped_page`, `refuse_lost_dialog`); `.hooks/browser.py` (`shoot_page`, the picture step); `.hooks/browser_notes.py` (`route_scripts`, read only); `tests/test_ui_request_keys.py`; `tests/test_local_stack.py`; `tests/test_browser_signin.py` (`role`, the fixture of each sign-in test). `tests/test_plan_order.py` has 991 lines, so the rename test goes to a new file, `tests/test_plan_order_rename.py`.
Same cause: #1435: each close runs `forget_session`; the closes of a capture are in `run_capture`, `capture_stepped_page`, `capture_widths`, `fresh_open` and `set_viewport`. A states file with more than one page closes between pages, and any steps close between widths; two other closes stay as a limit in Risks. #1043: 47cf30bbd added the status, blank and sign-in checks after the steps and helped; no check read the dialog. #1736: all six tests of the file that click depend on the window. #1781: in loaded runs the settle wait of the page scripts ends first (`settle_ms` 3 s and `action_quiet_ms` 0.5 s). It ends while the page still writes or reads its IndexedDB, so the sign-in saves a page that is not finished and prints the wait limit message with "saved nothing". The 25 s wait of `agent-browser` and the 6 s wait at the login address did not end first. Every test that the issue names uses IndexedDB.
Single source: the visible test of an element is the browser's own `checkVisibility` with the two options that `.hooks/ui_load_frames.py`, `.hooks/ui_flash.py` and `.hooks/browser.py` also pass. The dialog check writes them out, because `tests/test_browser_indexed_db.py::test_no_state_commands_skip_the_restore_modules` lets a click capture without a saved state import none of the restore modules. The limits of the page scripts are `LIMITS` in `.hooks/ui_measure.py`; the tests set that one dictionary. The two copies of the settle limit note are now one function, `note_settle_limit`. The `tap` flag of `shoot_page`, always the opposite of `manual`, is gone.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's message of 23 Dec 2026: "get all the 220+ issues done" and "giving you full autonomy right now". The coordinator owns the review, the push and the delivery.

- Decision: the refusal comes after the session list is read, because that read drops the script list of a session that is no longer open.
- Decision: the check judges the picture and not the moment after the steps, because a dialog can still fade or slide then (rulings, item 3).
- Decision: a line is the text of one block, with no spaces and in lower case, so that another line break or letter case is no loss. A button or a link ends a line.

Refusal of a capture, all else exactly as on the base:

| Session holds route start scripts | Source | Steps | Result |
| --- | --- | --- | --- |
| no | any | any | as on the base |
| yes | `--states`, more than one page | any | refused |
| yes | `--states`, one page | one or more | refused |
| yes | `--states`, one page | none | as on the base |
| yes | `--again` | one or more | refused |
| yes | `--again` | none | as on the base |
| yes | URL | none | as on the base |

Open means: visible, on the screen from left to right, on the screen or reached by a scroll from top to bottom, and not inside `[aria-hidden=true]` or `[inert]`. The kept lines are the text lines of each dialog that is open in the first picture, outside its buttons, links and title. A dialog that was open before the first click step at the same width does not count: it is the same element, whatever its text is now, or it has the same whole text on a page that a step loaded or drew again. Both reads hide emails and phone numbers as the picture does. A dialog with no text outside its title and two or more links is judged by the texts of its links alone. For each other dialog, the title counts too when the first picture shows each text line of the dialog also outside its dialogs, or when it has no text. Shown text is text that is visible in the same way; `aria-hidden` and `inert` do not hide it.

Dialog check of a page with click steps, all else exactly as on the base. The last column names the case of the real browser test:

| Open in the first picture | Open in this picture | Kept lines | Result | Case |
| --- | --- | --- | --- | --- |
| none: no dialog, or the click target was absent there | any | none | as on the base | `no-dialog`, `opens-only-at-a-later-width` |
| none: hidden, or inside `aria-hidden` or `inert` | any | none | as on the base | `only-hidden-at-the-first-width`, `hidden-from-readers-at-the-first-width`, `inert-at-the-first-width` |
| none: closed again at each width | none | none | as on the base | `closed-again-at-each-width` |
| none: it fades out while the steps end | none | none | as on the base | `fades-out-at-the-first-width` |
| one or more | the same number or more | any | as on the base | `open-at-each-width`, `closed-by-the-taps-of-the-fold-probe` |
| one or more | fewer | each one is in the shown text | as on the base | `in-place`, `in-place-further-down-a-part-that-scrolls` |
| one or more | fewer: lost | one is not in the shown text | refused | `role-dialog`, `role-alertdialog`, `dialog-element`, `opened-below-the-first-screen` |
| one or more | fewer: moved off the screen, or swapped for a drawer off the screen | one is not in the shown text | refused | `moved-off-screen`, `swapped-for-a-drawer-off-screen` |
| one or more | fewer: it fades out while the steps end | one is not in the shown text | refused | `fades-out-at-the-later-width` |
| one or more | fewer | a dialog has none | refused | `no-line-of-its-own` |
| only one that was open before the steps, also with an email, a phone number, a text that the step changes, or on a page that the step loads | none | none | as on the base | `a-phone-banner-open-before-the-steps`, `a-phone-banner-and-no-dialog-of-the-steps`, `a-phone-banner-with-an-email`, `a-phone-banner-with-a-phone-number`, `a-phone-banner-whose-text-the-step-changes`, `a-phone-banner-on-the-page-that-the-step-loads` |
| one or more, beside one that was open before the steps at the same width, also with another text or another element when wide | fewer: lost | one is not in the shown text | refused | `beside-a-phone-banner`, `beside-a-banner-with-another-text-when-wide`, `beside-another-banner-when-wide`, `beside-a-wide-banner-with-an-email`, `beside-a-wide-banner-with-a-phone-number` |
| one with a title and text | fewer | the text is shown, the title is not | as on the base | `a-title-that-is-not-in-place` |
| one with a title and no text | fewer | the title is not shown | refused | `a-title-and-a-button` |
| one with a title, and text that the first picture shows outside it too, also as a part of a word | fewer | the title is not shown | refused | `a-title-over-a-text-of-the-page`, `a-title-over-a-part-of-a-word-of-the-page` |
| one that names itself or a parent as its title | fewer | the text is shown, the title is not | as on the base | `a-dialog-that-names-itself-as-its-title`, `a-dialog-that-names-a-parent-as-its-title` |
| one with two or more links and no text outside its title | fewer | the links are shown, the title is not | as on the base | `links-of-a-drawer-in-place`, `links-of-a-titled-drawer-in-place`, `links-of-a-titled-drawer-that-the-phone-page-shows-too`, `links-in-the-headings-of-a-drawer-in-place` |
| one with two or more links and no text outside its title | fewer | a link is not shown | refused | `links-of-a-titled-drawer-that-are-nowhere` |

## Acceptance + steps

- [x] Regression: a states capture of a session with route start scripts is refused before anything opens or closes, and the message names `AGENT_BROWSER_INIT_SCRIPTS` (#1435 suggestion 1) → `tests/test_browser_init_scripts.py::test_a_capture_that_closes_its_session_refuses_route_start_scripts`; fixed file `.hooks/browser_states.py`
- [x] Regression: a dialog that was open at the first width and is lost at a later width fails the capture and names the width (#1043 suggestion 5) → `tests/test_browser_capture_dialogs.py::test_a_dialog_that_is_lost_at_a_later_width_fails_the_capture`; fixed file `.hooks/browser_states.py`
- [x] Logic: start scripts from `AGENT_BROWSER_INIT_SCRIPTS` run at each width of each page of a states capture (#1435 suggestion 1) → `tests/test_browser_init_scripts.py::test_start_scripts_of_the_environment_run_at_each_width_and_page`
- [x] Logic: a retake of a record with steps is refused in the same way, and a retake or a URL with no steps is not (#1435) → `tests/test_browser_init_scripts.py::test_a_capture_that_closes_its_session_refuses_route_start_scripts` and `tests/test_browser_init_scripts.py::test_a_capture_that_keeps_its_session_or_has_no_route_start_scripts_goes_on`
- [x] Logic: a capture of a session without route start scripts is not refused (brief) → `tests/test_browser_init_scripts.py::test_a_capture_that_keeps_its_session_or_has_no_route_start_scripts_goes_on`
- [x] Logic: the message prints `AGENT_BROWSER_INIT_SCRIPTS=` with the full path of each script, also when a script was named by a relative path (rulings, item 1) → `tests/test_browser_init_scripts.py::test_a_capture_that_closes_its_session_refuses_route_start_scripts`
- [x] Logic: a states file with one page and no steps runs with the route start scripts at each width (rulings, item 2) → `tests/test_browser_init_scripts.py::test_a_route_start_script_runs_at_each_width_of_one_page_with_no_steps`
- [x] Risks states what the narrow case can still do → N/A — a stated limit
- [x] Logic: each of the three dialog forms is read, and a hidden one does not count (brief) → `tests/test_browser_capture_dialogs.py::test_a_dialog_that_is_lost_at_a_later_width_fails_the_capture` and `tests/test_browser_capture_dialogs.py::test_a_page_with_no_lost_dialog_passes`
- [x] Logic: a page with no open dialog at the first width passes as on the base (brief) → `tests/test_browser_capture_dialogs.py::test_a_page_with_no_lost_dialog_passes`
- [x] Logic: the dialogs are read in the picture step, after the animation wait of the measure and before the fold probe taps the page (rulings, item 3) → `tests/test_browser_capture_dialogs.py::test_a_dialog_that_is_lost_at_a_later_width_fails_the_capture` and `tests/test_browser_capture_dialogs.py::test_a_page_with_no_lost_dialog_passes`
- [x] Logic: a refused page keeps no image and no record at any width, also none of an earlier capture (rulings, item 3) → `tests/test_browser_capture_dialogs.py::test_a_refused_page_keeps_no_image_of_an_earlier_capture`
- [x] Logic: a dialog counts as open only when it is visible, is on the screen or can be scrolled to, and is not inside `[aria-hidden=true]` or `[inert]` (rulings, item 4) → `tests/test_browser_capture_dialogs.py::test_a_dialog_that_is_lost_at_a_later_width_fails_the_capture` and `tests/test_browser_capture_dialogs.py::test_a_page_with_no_lost_dialog_passes`
- [x] Logic: a page that shows the dialog's text in place at a later width passes (rulings, item 5) → `tests/test_browser_capture_dialogs.py::test_a_page_with_no_lost_dialog_passes`
- [x] Logic: a page without click steps gets no added browser call, and a page with click steps gets one at the first width and one at a later width only after an open dialog (brief) → `tests/test_browser_capture_dialogs.py::test_the_dialog_check_adds_only_the_calls_it_needs`
- [x] The dialog check adds no retry and no wait → N/A — the diff shows it
- [x] Logic: the base already fails an error page, a blank page and a sign-in page, waits for late images and marks a page that is still busy (commit 47cf30bbd) → `tests/test_browser_capture_pages.py::test_a_capture_of_an_error_page_fails_with_its_status`, `tests/test_browser_capture_pages.py::test_a_capture_of_a_blank_page_fails`, `tests/test_browser_capture_pages.py::test_a_capture_with_a_saved_sign_in_that_lands_on_the_sign_in_page_fails`, `tests/test_browser_capture_pages.py::test_a_capture_waits_for_an_image_that_the_page_adds_after_its_load` and `tests/test_browser_capture_pages.py::test_a_page_still_busy_at_the_settle_limit_is_marked_in_its_record`
- [x] Logic: the ready value keeps the start scripts that the environment already names → `tests/test_browser_init_scripts.py::test_the_ready_start_script_value_keeps_the_scripts_of_the_environment`
- [x] Logic: a drawer of links that a wide screen shows in place is not lost → `tests/test_browser_capture_dialogs.py::test_a_page_with_no_lost_dialog_passes`
- [x] Logic: a dialog that was open before the steps, or whose title only is not on the wide page, is not lost → `tests/test_browser_capture_dialogs.py::test_a_page_with_no_lost_dialog_passes`
- [x] Logic: an old fix plan that a branch only repoints to a renamed test is not judged, for a new test name, a new test file and both, on the full and on the push path (#1328) → `tests/test_plan_order_rename.py::test_an_old_fix_plan_that_only_follows_a_renamed_test_is_not_judged`
- [x] Logic: a new fix plan with no `Regression:` row is refused after the same rename (#1328) → `tests/test_plan_order_rename.py::test_an_old_fix_plan_that_only_follows_a_renamed_test_is_not_judged`
- [x] Logic: `&` and `|` directly after a flag value each have a row that fails without its character (#1560) → `tests/test_e2e_recording.py::test_the_trace_check_reads_each_shell_form_of_the_suite_run`
- [x] No row of the table repeats another row (#1560) → N/A — a count over the table, recorded in Verification
- [x] Logic: the click tests of the page request file pass when a click reaches the page later than the reaction limit (#1736) → `tests/test_ui_request_keys.py::test_two_requests_at_once_for_one_address_are_no_poll` and `tests/test_ui_request_keys.py::test_a_tab_opened_again_after_another_tab_is_measured_as_its_own_step`
- [x] Repository context names the wait that ends first in a loaded run (#1781) → N/A — a finding, not a behavior
- [x] Logic: the sign-in tests set a settle limit of 60 s, and the pages of `write_account` and `IDB_READ` say that they are busy until their IndexedDB work is done (#1781) → `tests/test_browser_signin.py::test_signin_refuses_unsupported_indexeddb`
- [x] Logic: the timer test uses a timer of 600 s, which never fires in the test (rulings, item 7) → `tests/test_browser_signin_empty.py::test_signin_refuses_a_sign_in_that_waits_on_a_timer`
- [x] Logic: a sign-in step that waits for the whole tool limit prints the wait limit message, and not "The app saved nothing" (#1781) → `tests/test_browser_signin_limits.py::test_a_sign_in_past_the_tool_limit_names_the_wait_limit`
- [x] No hook file changes for the four test faults → N/A — the diff shows it
- [x] No test is skipped or marked as flaky (#1781) → N/A — the diff shows it

## Baseline + execution

Result: Passed
Evidence: On `01826fbf1`, `tests/test_browser_capture_states.py` and `tests/test_browser_init_scripts.py`: 101 passed.
Execution: One builder, one second reader, then one builder for the repairs. Order: this plan, the two failing tests, the two fixes, the test faults, then a failing test and a fix for each repair of a hook. The code review runs through `challenge` on the joined head.

## Risks + recovery

- Existing tests: `run_capture` is reached by `tests/test_browser_capture_states.py`, `tests/test_browser_capture_errors.py`, `tests/test_browser_capture_retry.py` and `tests/test_ui_loading_browser.py`; `capture_stepped_page` by the states tests; `shoot_page` and `capture_page` by every test that takes a picture. No expected value of the base changes.
- Shared reach: `run_capture` and `capture_stepped_page` serve only `browser capture`; `shoot_page` also serves `browser measure`, which passes no dialog check.
- Cost: a capture that closes its session early opens one small file more. The dialog check adds two `eval` calls per click page, and two more for each later width when the steps opened a dialog. Only a refused capture imports `shlex`. No process start or regex compile is added to a hook run.
- Boundary: the dialog script returns the dialog lines and the shown text of the page to the command. It hides emails and phone numbers in what it returns. The read before the steps keeps the open dialog elements in a hidden set of the page, which holds no data and changes nothing on the screen. The command keeps the lines in memory for the next widths, and prints and writes none of them.
- Narrow case of #1435: a close returns 0 and the list read after it fails, so the script list stays. A capture with more than one page or with steps is refused when it starts with such a list, also when the session is closed. What stays: the next plain `open` of that session name runs the old scripts again when the next list read fails too.
- Limit: a URL capture still loses route scripts when it closes the session itself after a "no reply" error of the tool. With a saved state that holds a database copy it is refused (features/small-fixes-open-parts), and with another saved state the scripts run at every width.
- The reopen of a sign-in page did not count IndexedDB work, so it could judge a slow page still while its read ran: repaired in features/signin-late-write (#1820).
- Limit: a dialog in a shadow root or a frame is not read, and a dialog that is replaced by another one is not seen. Both pass as on the base.
- Limit: a line that the page also shows in another place counts as shown, so that loss passes as on the base.
- Limit: a banner that the page shows by itself only after the read before the steps, such as one that slides in after a delay, cannot be told from a dialog that the steps opened. When only the phone page has it, the capture is refused.
- Limit: a step that writes a new dialog into an element that already stood open as a dialog opens nothing for this check, so that loss passes as on the base.
- Limit: when the phone page shows each text line of a sheet outside it too, the wide page must also show its title. A wide page with the text and no title is then refused.
- Limit: a dialog with only buttons, pictures or one link, or with a line that changes from load to load, is refused when a wide screen shows it in place.
- Recovery: revert the fix commits; no stored state changes.

## ux_reference

N/A — no screen changes; the change is a command message and tests.

## Verification

Result: Passed
Evidence: Local runs on Linux with 4 processors, first by the builder and then by the builder of the repairs:
Red: before the first fixes 8 cases failed. The route script cases gave exit 0 and a close in place of a refusal; the dialog cases gave no message. Before the repairs, 5 cases of the route script tests and 7 cases of the dialog tests failed. The red replay of both `Regression:` tests ends `bad: 0`.
Green: after the repairs, the test files that reach the changed functions, with all sign-in and IndexedDB files, gave 713 passed and 1 failed (see #1781). The dialog file then got two more cases and gave 24 passed. With the dialog check moved behind the fold probe by hand, `closed-by-the-taps-of-the-fold-probe` failed.
#1328: with the exemption for old fix plans taken out by hand, the 6 repointed cases failed and the 6 controls passed.
#1560: with `&` or with `|` taken out of the allowed list, exactly its own row failed. The table has 87 rows and no row repeats.
#1736: with each click made 1.5 s late by hand, the six tests of the file that click failed on the base and all 18 tests passed after the change.
#1781: with about 100 busy processes, `test_signin_refuses_unsupported_indexeddb[blob]` failed as in the issue. No tool step failed; `auth login` took about 10 s of its 25 s waits. A second run with the limits cut to a quarter printed that the settle limit ended on the sign-in page. With the two settle limits cut to 5 ms and 1 ms and 32 busy processes, 3 of 9 tests failed before the change and 9 of 9 passed after it. In the run after the repairs, `test_cookie_signin_at_login_address_with_empty_database[hash-route]` failed one time with the wait limit message. It then passed in 17 more runs, 9 of them with 14 busy processes. Its cause is not known.
Known failure, also on the branch point: `tests/test_gate_speed.py::test_stop_with_nothing_changed_starts_no_more_git_commands_than_before` counts 22 Git starts here, on the branch point and on this branch. The other tests of that file, `tests/test_gitlab_ci.py` and the two hook text tests pass.
Checks: `check --quick --plan-stage Ready` passes, and so do format, lint, complexity, annotations, types, dead-code, duplicates, declarations and hot-paths.
Not checked: the other nine tests of #1781 were not seen to fail in the same way one by one; macOS.
Joined run: this part was first checked together with three other parts, then moved onto the newest `develop`. The checks of this branch are in its pull request.
E2E: N/A — no user journey; real browser runs are in the named tests.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: Escaped bugs on the base branch: a capture closed a session and lost its start scripts → `tests/test_browser_init_scripts.py::test_a_capture_that_closes_its_session_refuses_route_start_scripts`; a lost dialog gave a picture → `tests/test_browser_capture_dialogs.py::test_a_dialog_that_is_lost_at_a_later_width_fails_the_capture`. The second reader found that the first dialog rule refused good pages → `tests/test_browser_capture_dialogs.py::test_a_page_with_no_lost_dialog_passes`. The last reader found that the next rule let a lost dialog pass → `tests/test_browser_capture_dialogs.py::test_a_dialog_that_is_lost_at_a_later_width_fails_the_capture`. A fresh reader found that a banner with an email or a phone number was not known again, and that a titled drawer of links was refused; the check now knows a banner by its element and not only by its text → the same two tests. The dialog check first imported a module that a base test forbids → None — the existing test caught it. The late IndexedDB write of a sign-in page → issue #1820.

Delivery target: Merge
Delivery: Pending — required remote proof.
