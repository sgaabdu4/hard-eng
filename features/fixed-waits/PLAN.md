# Fixed-time waits in UI and E2E tests

Status: Draft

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
- #924 acceptance: no added time in hooks beyond noise: In scope — No session, Stop or pre-push hook does more work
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

- [ ] Regression: each fixed wait form in a UI or E2E test fails with the file, line, wait and replacement (`.hooks/real_clock.py`) → `tests/test_real_clock.py::test_each_fixed_wait_form_in_a_ui_or_e2e_test_fails`
- [ ] Logic: waits for a condition, fake clock advances and app timers pass → `tests/test_real_clock.py::test_waits_for_a_condition_fake_clock_advances_and_app_timers_pass`
- [ ] Logic: a poll loop's interval passes → `tests/test_real_clock.py::test_a_poll_loop_interval_passes`
- [ ] Logic: a loop of fixed waits with no check, or with a computed wait, still fails → `tests/test_real_clock.py::test_a_loop_of_fixed_waits_with_no_check_or_a_computed_wait_still_fails` + `tests/test_real_clock.py::test_a_fixed_wait_after_a_do_loop_with_no_semicolon_still_fails`
- [ ] Logic: the message names the fake clock of the file's test runner → `tests/test_real_clock.py::test_the_message_names_the_fake_clock_of_the_file_test_runner`
- [ ] Logic: the fixed-wait message cites the Waits + timeouts row, and that row holds the wait rule → `tests/test_real_clock_messages.py::test_each_testing_rule_row_a_message_cites_holds_its_topic`
- [ ] Logic: the wait agent case passes only on a test that moves a fake clock after a read of the wait row → `tests/test_agent_rule_cases.py::test_an_idle_test_on_a_fake_clock_after_a_read_of_the_wait_row_passes` + `tests/test_agent_rule_cases.py::test_an_idle_test_that_waits_real_time_or_misses_the_clock_fails` + `tests/test_agent_rule_cases.py::test_an_idle_test_with_no_read_of_the_wait_row_fails`
- [ ] The scan ran on real installed projects and every hit is judged → N/A — not checked by a test; read-only runs of the scan over each project's tracked files; the Verification evidence gives the counts
- [ ] No session, Stop or pre-push hook does more work → N/A — not checked by a test; `hook_work.py` against develop
- [ ] One Claude and one Codex run of the wait agent case read the new row and pass → N/A — not checked by a test; `tests/agent_checks.py --judge` runs

## Baseline + execution

Result: Passed
Evidence: Base develop `9932c10d2`. On the base `real_clock.py` the ported tests gave 36 failed and 5 passed: 23 `ImportError` (no `wait_hits`), 12 `DID NOT RAISE ValueError`, 1 missing `FIXED_WAIT_HEADER`. The citation check failed with `assert []` before the message cited the row.
Execution: one builder; failing tests first, then the rule, then the rule row and the agent case; review through `challenge`.

## Risks + recovery

- A project with fixed waits fails its next full check after the update. Each project fixes its own waits then; the update PR lists the new rows.
- A UI library name inside a string after `from` or `import` makes a test count as a UI test. This repository has 0 hits from it.
- Recovery: revert the rule commits.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — a check; proved by focused tests and real-project runs.
Real service: N/A — no outside service; the check reads files only.
AI calls: N/A — no AI or paid-media call in the check; the agent case runs are test runs.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
