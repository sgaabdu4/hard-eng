# Capture sessions and dialogs, and tests that do not depend on machine speed

Status: Ready

## Outcome + scope

A capture that closes its session refuses a session with route start scripts (#1435), a dialog that is lost at a later width fails the capture (#1043), and four faults in tests are fixed with no hook change (#1328, #1560, #1736, #1781). Non-goals: no retry, no added wait, no new option, no change of a wait limit of the product, no build ID check.
Journeys: N/A — agents run these commands; no app screen or message flow changes.

## Sources + coverage

Sources: the brief of this batch, read in full; the shared builder rules, read in full; issue #1435, read in full; issue #1043 with its comment, read in full; issue #1328 with its comment, read in full; issue #1560, read in full; issue #1736, read in full; issue #1781, read in full; the triage of batch 93, read in full; the triage of batch 98, read in full.
Reviewer: Not done by the builder — its session had no tool to start a second reader. The coordinator runs the second read of the sources and this plan before the plan is Complete.
Deliverables: None

- #1435 choice 1, "A states capture refuses a session that holds route scripts, and names `AGENT_BROWSER_INIT_SCRIPTS`": In scope — a states capture of a session with route start scripts is refused before anything opens or closes, and the message names `AGENT_BROWSER_INIT_SCRIPTS`
- #1435, "as the way to give start scripts to every width and page": In scope — start scripts from `AGENT_BROWSER_INIT_SCRIPTS` run at each width of each page of a states capture
- #1435, the same loss with `--again` on a record with steps: In scope — a retake of a record with steps is refused in the same way, and a retake or a URL with no steps is not
- #1435, "A session without them behaves exactly as today": In scope — a capture of a session without route start scripts makes the same tool calls as on the base
- #1435 narrow case, a close that returns 0 while the list after it fails: In scope — Risks states what the narrow case can still do
- #1435 choice 2, keep the scripts and record their hashes: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "choice 1 of the issue is decided"
- #1043 suggestion 5, "check `role=dialog` is visible before the shot": In scope — a dialog that was open at the first width and is not open at a later width fails the capture and names the width
- #1043, `role=alertdialog` and an open `<dialog>`, visible only: In scope — each of the three dialog forms is read, and a hidden one does not count
- #1043, a page whose dialog closes at each width the same way, or that has none at the first width: In scope — a page with no open dialog at the first width passes as on the base
- #1043, "count added browser calls and add none for pages with no click steps": In scope — a page without click steps gets no added browser call, and a page with click steps gets one at the first width and one at a later width only after an open dialog
- #1043 suggestions 1 to 4: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "only suggestion 5 is open here"
- #1043 suggestion 6, "No retry loop, load check or queue": In scope — The dialog check adds no retry and no wait
- #1043 comment, the build ID: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "The build ID is #1517"
- #1328, rename the name, the file, both, on the full and the push path: In scope — an old fix plan that a branch only repoints to a renamed test is not judged, for a new test name, a new test file and both, on the full and on the push path
- #1328, a new fix plan as control: In scope — a new fix plan with no `Regression:` row is refused after the same rename
- #1560, one row for `&` and one row for `|` directly after the value: In scope — `&` and `|` directly after a flag value each have a row that fails without its character
- #1560, the repeated row: In scope — No row of the table repeats another row
- #1736, "Take the clock out of the test": In scope — the click tests of the page request file pass when a click reaches the page later than the reaction limit
- #1736, "look for the same 1 second window in the other tests of that file": In scope — the click tests of the page request file pass when a click reaches the page later than the reaction limit
- #1781 suggestion 1, "Find which wait ends first under load": In scope — Repository context names the wait that ends first in a loaded run
- #1781 suggestion 2, tests that are independent of machine speed: In scope — the sign-in result tests use settle limits that a loaded machine can meet
- #1781 suggestion 3, "Keep one test that proves the message when the limit is truly passed": In scope — a sign-in whose tool limit is passed prints the wait limit message
- #1781, "The product limit for a person does not change": In scope — No hook file changes for the four test faults

## Repository context

Owners: `.hooks/browser_states.py` (`run_capture`, `capture_stepped_page`); `.hooks/browser_notes.py` (`route_scripts`, read only); `tests/test_ui_request_keys.py`; `tests/test_local_stack.py`; `tests/test_browser_signin.py` (`role`, the fixture of each sign-in test). `tests/test_plan_order.py` has 991 lines, so the rename test goes to a new file, `tests/test_plan_order_rename.py`.
Same cause: #1435: each close runs `forget_session`; the closes of a capture are in `run_capture`, `capture_stepped_page`, `capture_widths`, `fresh_open` and `set_viewport`. A states file closes between pages, and any steps close between widths, so both are refused; two other closes stay as a limit in Risks. #1043: 47cf30bbd added the status, blank and sign-in checks after the steps and helped; no check read the dialog. #1736: all five tests of the file that click depend on the window. #1781: in loaded runs the settle wait of the page scripts ends first (`settle_ms` 3 s and `action_quiet_ms` 0.5 s). It ends while the page still writes or reads its IndexedDB, so the sign-in saves a page that is not finished and prints the wait limit message with "saved nothing". The 25 s wait of `agent-browser` and the 6 s wait at the login address did not end first. Every test that the issue names uses IndexedDB. The two test pages that write or read it now say that they are busy until they are done.
Single source: the visible test of an element is the browser's own `checkVisibility` with the two options that `.hooks/ui_load_frames.py`, `.hooks/ui_flash.py` and `.hooks/browser.py` also pass. The dialog check writes them out, because `tests/test_browser_indexed_db.py::test_no_state_commands_skip_the_restore_modules` lets a click capture without a saved state import none of the restore modules. The limits of the page scripts are `LIMITS` in `.hooks/ui_measure.py`; the tests set that one dictionary. Searched `.hooks` and `tests`; no copy was found.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's message of 23 Dec 2026: "get all the 220+ issues done" and "giving you full autonomy right now". The coordinator owns the review, the push and the delivery.

- Decision: the refusal comes after the session list is read, because that read drops the script list of a session that is no longer open.
- Decision: the dialog check compares the number of open dialogs. Fewer than at the first width proves that one was lost.

Refusal of a capture, all else exactly as on the base:

| Session holds route start scripts | Source | Steps | Result |
| --- | --- | --- | --- |
| no | any | any | as on the base |
| yes | `--states` | any | refused |
| yes | `--again` | one or more | refused |
| yes | `--again` | none | as on the base |
| yes | URL | none | as on the base |

Dialog check after the click steps, all else exactly as on the base:

| Open at the first width | Open at this width | Result |
| --- | --- | --- |
| none, or the click target was absent there | any | as on the base |
| one or more | the same number or more | as on the base |
| one or more | fewer | refused, names the width |

## Acceptance + steps

- [x] Regression: a states capture of a session with route start scripts is refused before anything opens or closes, and the message names `AGENT_BROWSER_INIT_SCRIPTS` (#1435 suggestion 1) → `tests/test_browser_init_scripts.py::test_a_capture_that_closes_its_session_refuses_route_start_scripts`; fixed file `.hooks/browser_states.py`
- [x] Regression: a dialog that was open at the first width and is not open at a later width fails the capture and names the width (#1043 suggestion 5) → `tests/test_browser_capture_dialogs.py::test_a_dialog_that_is_lost_at_a_later_width_fails_the_capture`; fixed file `.hooks/browser_states.py`
- [x] Logic: start scripts from `AGENT_BROWSER_INIT_SCRIPTS` run at each width of each page of a states capture (#1435 suggestion 1) → `tests/test_browser_init_scripts.py::test_start_scripts_of_the_environment_run_at_each_width_and_page`
- [x] Logic: a retake of a record with steps is refused in the same way, and a retake or a URL with no steps is not (#1435) → `tests/test_browser_init_scripts.py::test_a_capture_that_closes_its_session_refuses_route_start_scripts` and `tests/test_browser_init_scripts.py::test_a_capture_that_keeps_its_session_or_has_no_route_start_scripts_goes_on`
- [x] Logic: a capture of a session without route start scripts makes the same tool calls as on the base (brief) → `tests/test_browser_init_scripts.py::test_a_capture_that_keeps_its_session_or_has_no_route_start_scripts_goes_on`
- [x] Risks states what the narrow case can still do → N/A — a stated limit
- [x] Logic: each of the three dialog forms is read, and a hidden one does not count (brief) → `tests/test_browser_capture_dialogs.py::test_a_dialog_that_is_lost_at_a_later_width_fails_the_capture` and `tests/test_browser_capture_dialogs.py::test_a_page_with_no_lost_dialog_passes`
- [x] Logic: a page with no open dialog at the first width passes as on the base (brief) → `tests/test_browser_capture_dialogs.py::test_a_page_with_no_lost_dialog_passes`
- [x] Logic: a page without click steps gets no added browser call, and a page with click steps gets one at the first width and one at a later width only after an open dialog (brief) → `tests/test_browser_capture_dialogs.py::test_the_dialog_check_adds_only_the_calls_it_needs`
- [x] The dialog check adds no retry and no wait → N/A — the diff shows it
- [x] Logic: an old fix plan that a branch only repoints to a renamed test is not judged, for a new test name, a new test file and both, on the full and on the push path (#1328) → `tests/test_plan_order_rename.py::test_an_old_fix_plan_that_only_follows_a_renamed_test_is_not_judged`
- [x] Logic: a new fix plan with no `Regression:` row is refused after the same rename (#1328) → `tests/test_plan_order_rename.py::test_an_old_fix_plan_that_only_follows_a_renamed_test_is_not_judged`
- [x] Logic: `&` and `|` directly after a flag value each have a row that fails without its character (#1560) → `tests/test_e2e_recording.py::test_the_trace_check_reads_each_shell_form_of_the_suite_run`
- [x] No row of the table repeats another row (#1560) → N/A — a count over the table, recorded in Verification
- [x] Logic: the click tests of the page request file pass when a click reaches the page later than the reaction limit (#1736) → `tests/test_ui_request_keys.py::test_two_requests_at_once_for_one_address_are_no_poll` and `tests/test_ui_request_keys.py::test_a_tab_opened_again_after_another_tab_is_measured_as_its_own_step`
- [x] Repository context names the wait that ends first in a loaded run (#1781) → N/A — a finding, not a behavior
- [x] Logic: the sign-in result tests use settle limits that a loaded machine can meet (#1781) → `tests/test_browser_signin.py::test_signin_refuses_unsupported_indexeddb`
- [x] Logic: a sign-in whose tool limit is passed prints the wait limit message (#1781) → `tests/test_browser_signin_limits.py::test_a_sign_in_past_the_tool_limit_names_the_wait_limit`
- [x] No hook file changes for the four test faults → N/A — the diff shows it

## Baseline + execution

Result: Passed
Evidence: On `01826fbf1`, `tests/test_browser_capture_states.py` and `tests/test_browser_init_scripts.py`: 101 passed.
Execution: One builder and one second reader. Order: this plan, the two failing tests, the two fixes, then the test faults. The coordinator runs the static scan, the `rest` shard, the hook cost comparison and the review on the joined head.

## Risks + recovery

- Existing tests: `run_capture` is reached by `tests/test_browser_capture_states.py`, `tests/test_browser_capture_errors.py`, `tests/test_browser_capture_retry.py` and `tests/test_ui_loading_browser.py`; `capture_stepped_page` by the states tests. No expected value changes.
- Shared reach: both functions serve only `browser capture`.
- Cost: a states capture or a retake with steps opens one small file more. The dialog check adds one `eval` per click page, and one more for each later width when a dialog was open. No import, process start or regex compile is added to a hook run.
- Boundary: the page script returns one number. No page text leaves the page.
- Narrow case of #1435: a close returns 0 and the list read after it fails, so the script list stays. A states capture can no longer start with such a list, so its records are true. What stays: the next plain `open` of that session name runs the old scripts again when the next list read fails too, and a states capture is then refused although the session is closed.
- Limit: a URL capture still loses route scripts when it closes the session itself, which is after a "no reply" error of the tool or with `--state`. The issue speaks of states captures only.
- Limit: after a sign-in, the product itself can still judge a slow page still while its IndexedDB read runs, because the check that reopens the page does not count IndexedDB work. This change leaves the hooks alone; it is a finding for a separate issue.
- Limit: a dialog in a shadow root or a frame is not read, and a dialog that is replaced by another one is not seen. Both pass as on the base.
- Limit: a page that shows a dialog on a phone and the same content in place on a wide screen is now refused after its click steps, by the rule of the brief.
- Recovery: revert the fix commits; no stored state changes.

## ux_reference

N/A — no screen changes; the change is a command message and tests.

## Verification

Result: Pending
Evidence: Local runs by the builder on Linux with 4 processors:
Red: before the fixes 8 cases failed. The route script cases gave exit 0 and a close in place of a refusal; the dialog cases gave no message. The red replay of both `Regression:` tests ends `bad: 0`.
Green: the test files that reach the changed functions gave 282 passed. All sign-in and IndexedDB files gave 119 passed and 1 failed; that one test refused an import that the first dialog fix added, the import is gone, and the file passes.
#1328: with the exemption for old fix plans taken out by hand, the 6 repointed cases failed and the 6 controls passed.
#1560: with `&` or with `|` taken out of the allowed list, exactly its own row failed. The table has 87 rows and no row repeats.
#1736: with each click made 1.5 s late by hand, the six tests of the file that click failed on the base and all 18 tests passed after the change.
#1781: with about 100 busy processes, `test_signin_refuses_unsupported_indexeddb[blob]` failed as in the issue. No tool step failed; `auth login` took about 10 s of its 25 s waits. A second run with the limits cut to a quarter printed that the settle limit ended on the sign-in page. With the two settle limits cut to 5 ms and 1 ms and 32 busy processes, 3 of 9 tests failed before the change and 9 of 9 passed after it.
Known failure, also on the branch point: `tests/test_gate_speed.py::test_stop_with_nothing_changed_starts_no_more_git_commands_than_before` counts 22 Git starts here, on the branch point and on this branch. The other tests of that file, `tests/test_gitlab_ci.py` and the two hook text tests pass.
Checks: `check --quick --plan-stage Ready` passes, and so do format, lint, complexity, annotations, types, dead-code, duplicates and declarations.
Not checked: the other nine tests of #1781 were not seen to fail in the same way one by one; macOS; the static security scan, the `rest` shard, the hook cost comparison and the independent review, which the coordinator runs.
E2E: N/A — no user journey; real browser runs are in the named tests.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: Pending — written when the coordinator sets the plan Complete.

Delivery target: Merge
Delivery: Pending — required remote proof.
