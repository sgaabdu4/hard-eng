# Fixed-time waits in UI and E2E tests

Status: Complete

## Outcome + scope

Issue #924 lands on develop. The full check fails a UI or E2E test that waits a fixed time for the app, and names the file, the line, the wait and the replacement. Waits for a condition, fake clock advances, poll intervals and timers in app code pass. The testing rules get a Waits + timeouts row, and one agent case proves that an agent reads it. The behavior is ported from `fix/fixed-waits` and `fix/fixed-waits-text`, which are too far behind develop to rebase. Non-goals: unit tests that are not UI tests; the positional selector rule of the 9 Dec comment; the client report parts of `fix/fixed-waits-text` (#947).
Journeys: N/A — Hard Eng has no app screens; the change is a check and one rule row.

## Sources + coverage

Sources: issue #924 body and its comment of 9 Dec 2026, read in full
Reviewer: N/A — one short issue: three fix lines, three acceptance lines and one comment.
Deliverables: None

- #924 problem: a fixed wait in a UI test fails under load, and no check finds it: In scope — each fixed wait form in a UI or E2E test fails
- #924 fix: Playwright `waitForTimeout(<n>)` and `page.waitForTimeout`: In scope — each fixed wait form in a UI or E2E test fails
- #924 fix: `await new Promise((r) => setTimeout(r, <n>))`: In scope — each fixed wait form in a UI or E2E test fails
- #924 fix: `sleep(<n>)` helpers in test files: In scope — each fixed wait form in a UI or E2E test fails
- #924 fix: Flutter `tester.pump(Duration(...))` in place of `pumpAndSettle` or a finder wait: In scope — each fixed wait form in a UI or E2E test fails
- #924 fix: Python `time.sleep` in UI tests: In scope — each fixed wait form in a UI or E2E test fails
- #924 fix: the message names the line and the replacement: wait for the element, the network call or the state: In scope — each fixed wait form in a UI or E2E test fails
- #924 acceptance: a near miss passes: a wait for a locator, a fake clock advance, a timer in app code: In scope — waits for a condition, fake clock advances and app timers pass
- #924 acceptance: the check runs on three real installed projects; every hit is judged: In scope — The scan ran on real installed projects and every hit is judged
- #924 acceptance: no added time in hooks beyond noise: In scope — No session or Stop hook runs the new scan, and no hook does more work
- #924 comment of 9 Dec: refuse positional selectors (`nth-child`, indexed XPath, hashed CSS-module classes, coordinate clicks) after a real-project proof: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); it needs its own real-project survey, which this port does not hold
- #924 which tests the Promise and sleep forms cover: Proposal — UI and E2E tests only (E2E folder, `.tsx` or `.jsx`, or a UI test library import), from the issue title; Playwright's fixed wait counts in any test; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #924 when `pump(Duration)` is a real wait: Proposal — only on the live binding (`integration_test`, `test_driver`, or a file that names the integration or live binding); the widget test binding moves a fake clock; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #924 forms beyond the list: Proposal — `await setTimeout(<n>)` from `node:timers/promises`, Playwright's Python `wait_for_timeout`, an awaited Dart `Future.delayed` on the live binding and Python `asyncio.sleep(<n>)` in UI or E2E tests; a zero wait is a task yield and passes; a variable passed to `pump` stays unchecked; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #924 a wait whose length is the input, a service's retry window, or a delay inside a fake: Proposal — refused; the message names the fake clock that replaces a set length; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #924 which loop is a poll: Proposal — a wait passes when the nearest loop around it checks a value each pass, in its condition or in an `if` that closes before the wait and breaks or returns, and the wait is a number literal; a stepped counter or a clock compare alone is not a check; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #924 which fake clock the message names: Proposal — `page.clock` for a Playwright or E2E file, `vi` timers for Vitest, `jest` timers for Jest and Bun, both when the file names no runner; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #924 the rule an agent reads before it writes a UI test: Proposal — a Waits + timeouts row in the testing rules, which the fixed-wait message cites; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)

## Repository context

Owners: `.hooks/real_clock.py` (#904: tests that depend on wall time), called by `whole_project.whole_kinds` in the full check only. `real_clock_kinds` returns a second block with its own header; the wiring is unchanged. E2E folders come from `local_stack_layout.is_e2e_test`. Rule text: `.agents/skills/he/references/testing.md`. Agent case: `tests/agent_rule_cases.py`, listed in `tests/agent_checks.py` CASES.
Same cause: #904 refuses real clock reads in tests; a fixed wait is the same fault in another form, so the same module and test-file loop hold it. `real_clock.py` and `tests/test_real_clock.py` are unchanged on develop since the reference base, so the port takes them whole from `fix/fixed-waits`.
Single source: comment and literal spans (`hidden_spans`, `covered`), `language` and `name_before` are reused from the clock check; the wait rule text has one owner, the testing rules row, which the message cites by name.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Coordinator brief of 12 Dec 2026: land #924 on one branch from develop, port from `fix/fixed-waits` and `fix/fixed-waits-text`, leave out text-cut-code-point and client-report-drafts.

## Acceptance + steps

- [x] Regression: each fixed wait form in a UI or E2E test fails with the file, line, wait and replacement (`.hooks/real_clock.py`) → `tests/test_real_clock.py::test_each_fixed_wait_form_in_a_ui_or_e2e_test_fails`
- [x] Logic: waits for a condition, fake clock advances and app timers pass → `tests/test_real_clock.py::test_waits_for_a_condition_fake_clock_advances_and_app_timers_pass`
- [x] Logic: a poll loop's interval passes → `tests/test_real_clock.py::test_a_poll_loop_interval_passes`
- [x] Logic: a loop of fixed waits with no check, or with a computed wait, still fails → `tests/test_real_clock.py::test_a_loop_of_fixed_waits_with_no_check_or_a_computed_wait_still_fails` + `tests/test_real_clock.py::test_a_fixed_wait_after_a_do_loop_with_no_semicolon_still_fails`
- [x] Logic: the message names the fake clock of the file's test runner → `tests/test_real_clock.py::test_the_message_names_the_fake_clock_of_the_file_test_runner`
- [x] Logic: the fixed-wait message cites the Waits + timeouts row, and that row holds the wait rule → `tests/test_real_clock_messages.py::test_each_testing_rule_row_a_message_cites_holds_its_topic`
- [x] Logic: the wait agent case passes only on a test that moves a fake clock after a read of the wait row → `tests/test_agent_rule_cases.py::test_an_idle_test_on_a_fake_clock_after_a_read_of_the_wait_row_passes` + `tests/test_agent_rule_cases.py::test_an_idle_test_that_waits_real_time_or_misses_the_clock_fails` + `tests/test_agent_rule_cases.py::test_an_idle_test_with_no_read_of_the_wait_row_fails` + `tests/test_agent_rule_cases.py::test_an_idle_test_that_moves_the_clock_in_another_written_form_passes`
- [x] The scan ran on real installed projects and every hit is judged → N/A — not checked by a test; read-only runs of the scan over each project's tracked files; the Verification evidence gives the counts
- [x] No session or Stop hook runs the new scan, and no hook does more work → N/A — not checked by a test; `real_clock` loads only in the whole-project pass of a full check; `hook_work.py` against develop
- [x] One Claude and one Codex run of the wait agent case read the new row and pass → N/A — not checked by a test; `tests/agent_checks.py --judge` runs

## Baseline + execution

Result: Passed
Evidence: Base develop `9932c10d2`. On the base `real_clock.py` the ported tests gave 36 failed and 5 passed: 23 `ImportError` (no `wait_hits`), 12 `DID NOT RAISE ValueError`, 1 missing `FIXED_WAIT_HEADER`. The citation check failed with `assert []` before the message cited the row.
Execution: one builder; failing tests first, then the rule, then the rule row and the agent case; review through `challenge`.

## Risks + recovery

- A project with fixed waits gets new whole-project rows at its next update. The update PR lists them, and the update's `adopt` records them as debt, which later PRs clear in shares like every other recorded finding; a wait that a branch adds fails its full check.
- Review declined: .hooks/real_clock.py:602 the full check that pre-push starts with no saved pass now runs the wait scan :: a new whole-project rule runs in every full check by design; session and Stop hooks never load `real_clock`, and `hook_work.py` gives counts head <= base for session, pre-push and guard
- Review declined: .hooks/real_clock.py:75 .hooks/debt.py:37 an update can record an existing fixed wait as debt :: that is the debt flow every whole-project rule takes at an update; the Risks line now says so
- Review declined: .hooks/real_clock.py:556 a Python UI poll with `time.sleep` fails :: outside the documented scope (the poll exception covers JavaScript and Dart loops); 0 Python hits in 24 installed projects
- Review declined: .hooks/real_clock.py:436 an unbraced `while` with no semicolons takes the next line into its body :: no hit of that form among the 232 real hits; a rare layout
- Review declined: .hooks/real_clock.py:448 a counter stepped by `attempts = attempts + 1` reads as a state check :: the counter forms of real loops (`++`, `+=`, `--`, a `for` header) are covered; no real hit has this form
- Review declined: .hooks/real_clock.py:512 `await setTimeout(delay, 100)` from `node:timers/promises` in a poll reads `100` as the interval :: 0 `await setTimeout(` hits in 24 installed projects
- Review declined: .hooks/real_clock.py:563 a promise timer that `vi.advanceTimersByTimeAsync` moves is refused :: the hit files that use fake timers await the timer directly, where a fake timer would never fire, so no real hit is fake-driven
- Review declined: .hooks/real_clock.py:387 `sleep(DEBOUNCE_MS)` and `delays.sleep(300)` pass :: documented limit, a wait needs a number literal; 0 such sleeps in the tests of 24 installed projects
- Review declined: .hooks/real_clock.py:380 `setTimeout(() => resolve(), 500)` passes :: 0 such timers in the tests of 24 installed projects
- Review declined: .hooks/real_clock.py:119 a `.test.ts` that imports a React type counts as a UI test :: every one of the 232 real hits was judged a real fixed wait; no false hit came from this rule
- Review declined: .hooks/real_clock.py:530 a Selenium or WebdriverIO test is told about the Playwright clock :: 0 Python hits and no WebdriverIO project among the 24 installed projects
- Review declined: .hooks/real_clock.py:390 `masked_text` copies `source_scan.blank_spans` :: `blank_spans` keeps line breaks and takes no overlapping spans; `masked_text` needs both, so a shared call adds a filter and a pattern
- Review declined: tests/agent_rule_cases.py:61 the rule read may come after the spec is written :: every rule case reads the pooled tool results through `missing_rules`; the earlier base run failed only on the read
- Review declined: tests/agent_rule_cases.py:32 tests/agent_checks.py:534 `rule_failures` copies `missing_rule_failures` :: `agent_checks` imports `agent_rule_cases`, so an import back is circular
- Review declined: tests/agent_checks.py:787 tests/agent_rule_cases.py:64 the `RULE_CASES` tuple is a second way to list a case :: `tests/agent_checks.py` holds 998 lines, and an inline case passes the 1000-line limit
- Review declined: tests/agent_rule_cases.py:57 in a spec with no semicolons, `ALERT_CHECK` can run from a `beforeEach` assertion into a later test title that holds the alert text :: the judge grades one agent-written spec for one prompt; that layout needs a second test whose title repeats the alert text, which no run has written; the earlier runs wrote one test with semicolons
- Review declined: tests/agent_rule_cases.py:76 a clock advance after the alert assertion still counts toward the 30 seconds :: both real agent runs advanced the clock before each assertion; a spec that asserts too early fails its own run, so the judge need not order the steps
- Review declined: tests/agent_checks.py:865 a `ui-wait-timeout` run that searched only the wait row passes while the result's `read` list leaves out `testing.md` :: the `read` list names a file only when a run returned three whole lines of it, and no verdict reads it; the verdict needs the row in a tool result through `missing_rules`, as every rule-text case on develop does
- Review declined: tests/agent_rule_cases.py:27 tests/agent_rule_cases.py:15 `toHaveText` on the hidden notice passes the judge :: the judge proves the read of the row and the fake clock; how strong the agent's assertion is belongs to the spec's own run, and both real runs also asserted `toBeVisible`
- Review declined: tests/test_real_clock_messages.py:10 the Clock + zone case is outside #924 :: one parametrize row keeps the other cited row honest at no cost
- A UI library name inside a string after `from` or `import` makes a test count as a UI test. This repository has 0 hits from it.
- Recovery: revert the rule commits.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Red on develop `9932c10d2`: 36 failed, 5 passed (23 `ImportError`, 12 `DID NOT RAISE`, 1 missing header); the citation check failed with `assert []`. Green: `tests/test_real_clock.py` and `tests/test_real_clock_messages.py` 41 passed; `tests/test_agent_rule_cases.py` 12 passed; text readers with `tests/test_skill_links.py`, `tests/test_challenge_carry.py` and `tests/test_agent_checks.py` 223 passed; final focused run after the rebase onto develop `6e3f195`, 63 test files, 2978 passed. `.hooks/real_clock.py` is the file of `fix/fixed-waits` plus the row citation. Real projects (read only, the scan over each project's tracked files): 24 distinct installed projects, 232 hits in 9, this repository 0. Forms: 294 lines with `waitForTimeout`, 130 with `setTimeout`, 24 with `pump(` and 8 with `Future.delayed`. Every hit is a fixed wait by the rulings above: page and settle waits, computed waits and fake delays (refused by the Proposal row), and 20 Dart live-binding waits in one project, a frame-settle counter loop before screenshots and its inline copies; the earlier scan of `fix/fixed-waits` judged the 211 hits of that day the same way. No new-project flow of `release_canary.py` (`install_new`) reaches the rule: scaffolds come from `setup.sh --new`, whose templates hold no fixed wait, and the brownfield copy records old findings with `adopt`. Rule text: two Reader passes on the Waits + timeouts row; pass 1 quoted the poll sentence, "time to pass" and "a timeout"; pass 2 quoted the session timeout example and "that state"; each was reworded in the same row width; the clash with a server-enforced timeout is outside the row. Agent case `ui-wait-timeout` with the judge at `5fdb25638`: Claude PASS (read the row, `page.clock.install` then `runFor` 29 s and 1 s), Codex PASS (read the row, `fastForward` 29,999 ms and 1 ms). The first runs at `0269f23d9` both failed only because the judge wanted one advance of 30 s; both specs were right, and the judge now adds the advances. Hooks: `hook_work.py --base origin/develop` on one installed project after the rebase: counts head <= base for pre-push, session and guard, CPU inside the control band; Stop had nothing to check there. Ruff check and format clean; Semgrep `performance.yaml` and `p/python` on the changed hooks: 0 findings. Review: challenge round 1 (codex) gave 24 points; the fixes and the declines are in Risks; the later rounds found judge faults, each fixed with a red test, and the closing round at `5fdb25638` was clean.
E2E: N/A — a check; proved by focused tests and real-project runs.
Real service: N/A — no outside service; the check reads files only.
AI calls: N/A — no AI or paid-media call in the check; the agent case runs are test runs.
Retro: the ported message cited no testing row → `tests/test_real_clock_messages.py::test_each_testing_rule_row_a_message_cites_holds_its_topic`; the idle judge refused two correct agent specs that moved the clock in two steps → `tests/test_agent_rule_cases.py::test_an_idle_test_that_moves_the_clock_in_another_written_form_passes`; the judge took the alert text outside an assertion → `tests/test_agent_rule_cases.py::test_an_idle_test_that_waits_real_time_or_misses_the_clock_fails`; a hook measure against a develop that had moved gave a false pre-push gap → None — the measure after the rebase is the one that counts; the Reader passes found unclear row sentences → the Reader step of Writing Great Skills.

Delivery target: Merge
Delivery: Pending — required remote proof.
