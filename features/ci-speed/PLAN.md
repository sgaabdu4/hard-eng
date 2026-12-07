# Faster CI: the headless shell, old browser copies removed, a shared test browser, and canary reuse

Status: Complete

## Outcome + scope

Issue #915 step 1 is done. Every `browser` step runs a pinned chrome-headless-shell, checked by version and checksum. Old browser copies are removed after each install. Two CI speed changes ride along. The release canary on main follows a covered develop push to the PR that ran the new-project jobs. So it does not run them again. Hard Eng's own capture tests share one browser per test worker and clear all site state between cases. Non-goals: #915 steps 2 to 5 (one shared Chrome for `browser` sessions, the journey runner, the ported suite, the Playwright check). Also no change to the shard split code.
Journeys: N/A — Hard Eng has no app screens; the change is the browser tool, test helpers and the release canary.

## Sources + coverage

Sources: issue #915 body and its two comments, read in full
Reviewer: A second reader read only the issue and this plan. It found 12 source items with no row, 9 rows with a wrong status or a line that did not prove the item, and 2 acceptance lines that carried a plan rule. Repaired: rows for each acceptance bullet, fix 3's CI job, fix 5's no-dead-end rule, the agent-browser pin and idle limit, the checksum and old agent-browser versions; fix 1 is In scope as the measured table; the Playwright download row cites comment 1; Proposal rows for which copy stays and for Windows. Declined: the maintainer as a role, which asks for no outcome; the test parallelism remark, which asks for no change; the line that runs the pinned shell whatever the environment names, which is how "every step" holds; the shared test browser and canary reuse, which no source names and the Outcome marks as extra work.
Deliverables: None

- #915 direction: agent-browser for all browser work, project E2E included: Later — user, issue #915 comment of 2026-12-06 14:33
- #915 direction: one browser instead of many (decided in that comment: one browser per session stays, and the saving comes from the headless shell): Later — user, issue #915 comment of 2026-12-06 14:33
- #915 fix 1 and acceptance: measure first, and a measured table before the design is fixed: In scope — The measured table is in issue #915 comment 2
- #915 fix 1 and acceptance: session isolation in a shared Chrome (the comment found shared sessions share cookies and storage): Later — user, issue #915 comment of 2026-12-06 14:33
- #915 fix 2: one shared Chrome with one context per session (turned down in that comment): Later — user, issue #915 comment of 2026-12-06 14:33
- #915 fix 3 and acceptance: a journey runner with a failure picture, exit code 1 and 4 journeys in parallel, run in the CI E2E job: Later — user, issue #915 comment of 2026-12-06 14:33
- #915 fix 4 and acceptance: a ported real suite that catches the same seeded faults: Later — user, issue #915 comment of 2026-12-06 14:33
- #915 fix 5 and acceptance: the full check fails a fixture with `@playwright/test`, and no project is left with no path to pass: Later — user, issue #915 comment of 2026-12-06 14:33
- #915 comment 2, step 1: chrome-headless-shell for every step, pinned by version: In scope — Every step runs the pinned shell, whatever browser the environment names
- #915 comment 2, step 1: the shell checked by its checksum: In scope — The shell installs once from an archive with the pinned checksum
- #915 comment 2, step 1: agent-browser pinned too, and a 5-minute idle limit: In scope — The agent-browser pin and the 5-minute idle limit were already on the base
- #915 comment 2, step 1: the shell for every platform: Proposal — Windows is left out of the shell pins, because `ensure_tool` needs `fcntl`; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #915 comment 1: after each install, remove old Chrome for Testing copies that no running process uses: In scope — Old browser copies go unless pinned or in use
- #915 comment 1: which copy stays: Proposal — the pinned copy stays, not the newest copy on disk, plus each copy in use; nothing goes when the running processes cannot be listed; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #915 comment 1: remove old agent-browser package versions in the shared tool folder: In scope — old agent-browser versions beside the pinned one go
- #915 comment 1: remove Playwright's browser downloads once a project has moved to the runner: Later — user, issue #915 comment of 2026-12-06 13:55
- #915 comment 1 acceptance: 4 old copies and 1 in use keep only the newest and the one in use: In scope — Old browser copies go unless pinned or in use

## Repository context

Owners: `.hooks/browser_engine.py` (new: shell path, checked install, removal of old copies), `.hooks/browser.py` (`ensure_tool`, `checkout_space`, the AppArmor profile), `.hooks/tool_setup.py` (`SHELL_VERSION`, `SHELL_SHA256`), `.hooks/tool_pins.py` (the shell pin's freshness), `.hooks/capture_fresh.py` (`TAKING_FILES` gains `browser_engine.py`), `release_canary.py` (`proven_revision`, `push_outputs`), `tests/conftest.py` and the capture test helpers (the shared worker browser), `hard-eng.shard-times.json`.
Same cause: the canary followed one hop from a main merge and found no runs at the develop tip. So all 13 targets ran again on main pushes. The shard spread was checked and needs no code: an earlier develop commit already moved the weights to CI-measured times.
Single source: the shell pin lives once in `tool_setup` and `tool_pins` reads it; the in-use test of a copy is one function in `browser_engine`, which ship cleanup calls too.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: "feel free to use opsu 5.5 as subagents etc and then let's get this all done and fixed in parallel and released asap pls" (the person, this session)

## Acceptance + steps

- [x] A main push follows a covered develop push to the PR that ran the new projects (5 cases; red on base: "a covered develop push" and "a failed lookup at the develop tip"; green: 90 passed in the canary files) → `tests/test_canary_reuse.py::test_a_main_push_follows_a_covered_develop_push_to_the_pr_that_ran_the_new_projects`
- [x] Near misses run every target: other files at the feature head or the develop tip, a failed job at the feature head, a failed lookup at hop 2 → `tests/test_canary_reuse.py::test_a_push_runs_the_new_projects_when_the_pr_did_not_prove_them` + `tests/test_canary_reuse.py::test_a_push_runs_the_new_projects_when_a_lookup_stalls`
- [x] A second capture reuses the browser and sees no cookie or storage of the first (seeded faults: real close kept, cookie clear dropped, local storage clear dropped; each fails it) → `tests/test_ui_capture_sharing.py::test_a_second_capture_reuses_the_browser_and_sees_no_cookie_or_storage_of_the_first`
- [x] The next case sees no state that the case before it left, for 7 kinds (red with the old clear: IndexedDB, service worker, Cache Storage and HTTP cache failed; green: 10 passed) → `tests/test_ui_capture_sharing.py::test_the_next_case_sees_no_state_that_the_case_before_it_left`
- [x] The end of the test session closes the worker browser; a failed clear closes the shared browser → `tests/test_ui_capture_sharing.py::test_the_end_of_the_test_session_closes_the_worker_browser` + `tests/test_ui_capture_sharing.py::test_a_failed_clear_closes_the_shared_browser`
- [x] The taking files are the hook files that run in a capture, `browser_engine.py` included → `tests/test_capture_freshness.py::test_the_taking_files_are_the_hook_files_that_run_in_a_capture`
- [x] The shell installs once from an archive with the pinned checksum; another checksum or a failed download is refused and leaves nothing → `tests/test_browser_engine.py::test_the_shell_installs_once_from_an_archive_with_the_pinned_checksum` + `tests/test_browser_engine.py::test_an_archive_with_another_checksum_is_refused_and_leaves_nothing` + `tests/test_browser_engine.py::test_a_failed_download_is_refused_with_its_reason_and_leaves_nothing`
- [x] Old browser copies go unless pinned or in use: of 4 old copies and 1 in use, only the pinned copy and the one in use stay, and old agent-browser versions beside the pinned one go; a copy in use under its resolved path stays; nothing goes when the running processes cannot be listed (rows red before, green after) → `tests/test_browser_engine.py::test_old_browser_copies_go_unless_pinned_or_in_use` + `tests/test_browser_engine.py::test_a_copy_in_use_under_its_resolved_path_stays` + `tests/test_browser_engine.py::test_nothing_goes_when_the_running_processes_cannot_be_listed`
- [x] The measured table is in issue #915 comment 2; the builder's own shell measures are in Verification → N/A — a measurement, not a test
- [x] The agent-browser pin and the 5-minute idle limit were already on the base: agent-browser 0.45.0 in `TOOL_VERSIONS`, and `AGENT_BROWSER_IDLE_TIMEOUT_MS` 300000 in `checkout_space` → N/A — no code added for them
- [x] Every tool path shares one shell install, and an old copy goes after the install (fault "no wiring" fails it); parallel first runs install the shell once → `tests/test_browser.py::test_every_tool_path_shares_one_shell_install` + `tests/test_browser.py::test_parallel_first_runs_install_the_shell_once`
- [x] Every step runs the pinned shell, whatever browser the environment names (fault "variable dropped" fails it) → `tests/test_browser.py::test_every_step_runs_the_pinned_shell_whatever_browser_the_environment_names`
- [x] The sandbox refusal checks the profile text, not only that the file exists → `tests/test_browser_sandbox.py::test_refuses_switching_off_the_sandbox`
- [x] A PDF page has nothing to show in the shell, and the open is refused → `tests/test_browser_documents.py::test_a_session_cannot_open_a_pdf_to_measure`
- [x] A capture retaken on a new browser engine is read as a new picture; an unchanged image is not sent again → `tests/test_look_carry.py::test_a_capture_retaken_on_a_new_browser_engine_is_read_as_a_new_picture`
- [x] A trailing shell pin fails once its stable release is old enough (newer stable 3 days: fail; 1 day: pass; not in the dated list, older or current: pass) → `tests/test_tool_pins.py::test_a_trailing_shell_pin_fails_once_its_stable_release_is_old_enough`
- [x] The quick-check warm test gets its own uv cache (before: 1 passed then 1 failed on one shared cache; after: passed twice) → `tests/test_tool_setup.py::test_a_new_pin_is_installed_online_once_before_quick_checks`

## Baseline + execution

Result: Passed
Evidence: Base CI: the Hard Eng push run on develop 04746196d passed (https://github.com/sgaabdu4/hard-eng/actions/runs/47731115506). Base local run of the 10 capture helper files, `-n 4` worksteal: 404 passed, 882 s wall, 232 captures saved for comparison. A second base pair: 609 s, then 704 s.
Execution: one builder; the canary first, then the shared test browser and its full clear. Then the weights, then the shell switch and the removal of old copies. The join wired the removal into ship cleanup.

## Risks + recovery

- The AppArmor profile was never run with the shell's own sandbox on; the container check used root and `--no-sandbox`. That is the main risk for the first CI run.
- The headless shell opens no PDF or other download, so such a page shows nothing and keeps no image.
- Windows is left out of the shell pins: `ensure_tool` needs `fcntl`.
- Recovery: revert the commits; the next `browser` run installs the old browser again.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Canary replay (read-only GitHub reads) over 31 main pushes in the 7 days before 2026-12-06 11:41 UTC: base skips 1, new skips 31, 0 still run; the one push the base already skipped ran no new-project job, so the replay agrees with history. Estimated saving: 30 x (336 - 36) s, about 150 wall-min a week. A covered case makes 9 lookups. `release_canary.py` stays at 1000 lines. Shared test browser, 10 helper files, `-n 4`: new 431 s against base 882 s; second pair 370 s against 609 s; 232 of 232 capture results equal to base by test and name; summed case time 1,465 s new against 2,402 s base. With the full clear, pair A base 1,234 s against new 565 s, pair B 847 s against 421 s, 232 of 232 equal. With the shell and the shared browser: base 704 s, new 404 s, 232 of 232 equal. Product fault (capture drops all findings) with the shared browser on: 119 failed in 9 of 10 helper files. Weights of the 10 capture files scaled by the pair 2 ratios: a replay on one CI run's per-file times gives a slowest shard of 598 against 650. Shell measured on a 1,244-element page, one session: full Chrome 396 to 398 MB, 15 processes, screenshot 0.30 to 0.40 s; shell 159 to 160 MB, 5 processes, screenshot 0.25 to 0.27 s (load 18 to 23). Linux arm64 container (ubuntu 24.04): the shell downloaded, passed the checksum and rendered a page; the AppArmor profile parsed. linux64 and mac-x64: checksums only. Faults seeded and caught: never in use, no resolved form, no checksum, markers kept, keep ignored, no trailing slash, profile exists-only, engine not in `TAKING_FILES`, `ps` fails, child exit ignored. Final reader run (93 files naming the browser modules, empty browsers folder, `-n 6`): 2,769 passed, 0 failed, 697 s. Static gates pass; Semgrep `p/python` and performance rules 0; hot-paths 0. Import time of `gate_runner`, `browser` and `capture_fresh`, interleaved 2 x 30: 81.7 against 82.8 ms and 73.1 against 72.5 ms; `browser_engine` loads lazily. Not checked: CI timing of the shared test browser on Linux (all runs on this Mac); the Complete gate; the AppArmor profile with the shell sandbox on; the look fault for a new engine (not seeded). The join wired the removal into ship cleanup: 2 tests failed first, then 14 passed.
E2E: N/A — browser tool, test helper and canary behavior, proved by focused tests and real replays.
Real service: Passed — GitHub API: the canary replay read 31 real main pushes and their runs read-only, and new code skips all 31. Chrome for Testing: the pinned shell archive downloaded and matched its checksum in a Linux arm64 container. Chromium release dates: a live `tool-pins` run read the shell pin with no lookup failure, not stale.
AI calls: N/A — no AI or paid-media call.
Retro: The shared Chrome kept page-server threads alive, so the capture thread check failed (assert 3 == 2) → `tests/test_capture_freshness.py` counts threads other than the page server's handlers. The shell has no PDF viewer, so 4 PDF tests failed → `tests/test_browser_documents.py::test_a_session_cannot_open_a_pdf_to_measure`. The first in-process install downloaded in the test process, which the socket guard blocks on a fresh runner (advisor correction) → `tests/test_browser_engine.py::test_a_failed_download_is_refused_with_its_reason_and_leaves_nothing`; the download runs in a child Python. `ps` failing read every copy as unused (advisor correction) → `tests/test_browser_engine.py::test_nothing_goes_when_the_running_processes_cannot_be_listed`. A warm test wrote fake stamps into the real uv cache → `tests/test_tool_setup.py::test_a_new_pin_is_installed_online_once_before_quick_checks` now uses its own cache. A test run used the real home and changed the browser folder there → tests keep their browser copies in their own folder.

Delivery target: Merge
Delivery: Pending — required remote proof.
