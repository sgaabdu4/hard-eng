# Small fixes: guards that refuse good work (#1715, #924, #1469)

Status: Complete

## Outcome + scope

Three guards change. An account change needs no restore when a plain route of the same test fulfils an address that names that change. More positional selector calls are refused. A Codex MCP entry with two transports is a finding. Non-goals: a new option, a new dependency, the landing guards (#1716), the wait rule, the kill rule, and the merge of the MCP entries of two checkouts.
Journeys: N/A — no person uses a screen or a message here; agents run a command and a check.

## Sources + coverage

Sources: issue #1716 (`issue-1716.md`), read in full; issue #1715 (`issue-1715.md`), read in full; issue #924 with its comments (`issue-924.md`), read in full; issue #1469 (`issue-1469.md`), read in full; the triage of this batch (`triage-82.md`), read in full; the coordinator's brief of 23 Dec 2026 (`brief.md`), read in full; the shared builder rules (`shared.md`), read in full; the coordinator's rulings after the second read (`rulings.md`), read in full
Reviewer: A second reader read only the sources and the plan. It read them after the first build and before the repairs. It found that the plan lacked the row of issue #924 for three real installed projects. It raised the row that puts off Cypress `cy.intercept`. It found sentences that claimed more than the tests show: "the tables are closed", "each script", "each test that can send a real request", the Outcome, and the sentence on the named tests. Each point is repaired in this version. The same reader then read the code and showed faked reads that hid a real change and plain class names that were refused; the repairs have their own test rows. A third reader read the joined branch. It found that the reader for #1716 was still not strict enough, so #1716 left this change. It also found that a faked sign-out hid a real "Revoke all sessions"; the repair has its own test rows.
Deliverables: None

- #1716, "Decide by the program that each simple command starts, not by words in its arguments or in a here-document.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "Leave a stuck issue out instead of holding the others". Two reads of its reader found gaps, so it gets its own change with a narrower rule
- #1715, "tell a request that reaches a real service from one that the test answers itself": In scope — a change through the page of a test whose own plain route fulfils an address that names that change needs no restore, in JavaScript and Python
- #1715, "Add a row for each kind, and a row for a test that fakes one request and sends another.": In scope — the forms of the finding table keep the finding
- Brief, "route.continue/fallback, a request API that routes do not catch, an unreadable handler or a second real request keep the finding": In scope — the forms of the finding table keep the finding
- Triage, #1715, "Python specs in e2e_accounts_py.py not checked": In scope — a change through the page of a test whose own plain route fulfils an address that names that change needs no restore, in JavaScript and Python
- #1715, "or a mock in the same test", for Cypress `cy.intercept`: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "Cypress cleanup is judged by another form and needs its own rows"
- Ruling 2, "a faked read never hides a change": In scope — a faked read of a session, a role, a permission or a membership keeps the finding
- Ruling 2, "JavaScript with no semicolons": In scope — a change through the page of a test whose own plain route fulfils an address that names that change needs no restore, in JavaScript and Python
- Ruling 2, "State the test with a `{ tag: … }` argument": In scope — the forms of the finding table keep the finding
- #924, "dollar selector calls": In scope — a dollar call on a page, frame, browser or `cy` object with a positional selector is refused
- #924, "Cypress `contains()`": In scope — Cypress `contains` with a positional selector and a second content argument is refused
- #924, "dollar selector calls", for the bare `$(…)` of WebdriverIO: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "a bare dollar is also jQuery and shell text, so it needs its own proof"
- Ruling 3, "a class counts as hashed only when its last part holds a digit or a capital letter": In scope — a class with a plain last part passes in the new calls, and a hashed one is refused
- Ruling 3, "the old calls keep the base's verdict": In scope — the calls that the base read keep their result for a class
- #924, "The check runs on three real installed projects; every hit is judged real or fixed.": In scope — The check runs on three real installed projects; every hit is judged real or fixed
- #924, "some XPath strategy aliases": In scope — each XPath alias of the table with an index is refused
- Brief, "Near misses pass": In scope — A dollar call or `contains` with no position, a text argument and a jQuery call pass
- #924, the fixed waits and the other selectors: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026, brief: "the open rest only"; the last comment of the issue says that they are done
- #1469, "It fails when one entry has both `url` and `command`.": In scope — an entry of `.codex/config.toml` with both keys is a finding, also when it is the only MCP file
- #1469, "It also runs the provider's own config load.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026, brief: "No provider loader is run by Hard Eng."
- #1469, "parses `.codex/config.toml` in each checkout", the merge of two checkouts: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026, brief: "The two-checkout merge stays open."
- Brief, "Prove the claim with the real Codex CLI": In scope — The real Codex CLI and the finding agree on each input of the comparison
- Shared rules, "No hook becomes slower": In scope — a test file outside the fixed case loads no new module

## Repository context

Owners: `.hooks/e2e_accounts.py` (`_uncovered_kind_hits`) reports a change with no restore; `.hooks/positional_selectors.py` holds the selector calls and `.hooks/real_clock.py` the cheap test before it loads; `.hooks/mcp_sync.py` (`mcp_drift_hits`) judges the MCP files, with shared parts in `.hooks/agy_plugins.py`.
New module: `.hooks/e2e_answered.py` (does this test answer its own requests?). No owner fits: it is read only in the fixed case, and code in `e2e_accounts.py` (964 lines) would compile its patterns on each run.
Same cause: #1715 — JavaScript and Python specs share `_uncovered_kind_hits`, so one reader serves both. #924 — the cheap word test in `.hooks/real_clock.py` had the same gap as the selector calls. #1469 — no other check reads the transports of an entry.
Single source: the words of an account change stay in `e2e_accounts.py`; the selector calls stay in `SELECTOR_CALL`. Paths searched for other copies: `.hooks`, `.agents`, `docs`, `tests`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "get all the 220+ issues done" and "giving you full autonomy right now" (the owner's message, 23 Dec 2026). Scope: local commits and checks on this branch; the coordinator owns review, push and delivery.
Decision: #924 widens a rule that blocks. #1469 adds a finding that blocks. #1715 makes a rule narrower.

Closed table for an account change in an E2E test (#1715). The finding goes only when each row holds; all else is exactly as on the base.

| Fact | No finding | Finding stays |
| --- | --- | --- |
| The change | a field or button of `page` in this test | a call in the test itself, such as an admin client, SQL, `page.request` or `cy.request` |
| The route | `await page.route` or `context.route` (Python: also with no `await`) as a statement of the test body before the change | in a hook, a helper, a block or after the change |
| The address | one plain string whose last part names the change: `password`, alone or after `change`, `update`, `reset` or `set`; `role`, `permission` or `membership` after one of these words or `revoke`; `role` after `users/<id>/`, `members/<id>/` or `accounts/<id>/`; `signout` or `logout` for a sign-out label, `revoke-sessions` for a label that revokes or ends sessions; or the pattern for every request | a sign-out address for a label that revokes, or the other way round; a bare `session`, `sessions`, `role`, `roles`, `permissions` or `memberships`; another address, a regular expression, a built string |
| The handler | one function in the call, or in Python one plain function of the test, whose only act is `fulfill` | `continue`, `fallback`, `fetch`, `abort`, a condition, a handler from elsewhere, a third argument |
| Each other route of the test | has the same plain form | one that the check cannot read |
| Rest of the test | takes only `page` and `context`, does not hand them on, and names no request API, no new page and no `unroute` | any of these |

XPath aliases (#924): `page.$x`, `page.waitForXPath`, `cy.xpath`, the `xpath/` and `::-p-xpath(` selectors of Puppeteer, `{ xpath: … }`, also with a quoted key, and `{ using: 'xpath', value: … }` in `findElement`, `findElement("xpath", …)` with a relative path, and `find_element_by_xpath` with its plural. Not in scope, and stated in the report: a bare `$(…)` of WebdriverIO, because jQuery and shell text have the same form; a dollar call on an element handle; a `(By.XPATH, …)` pair outside `find_element`. The dollar calls also read `page?.$(…)`. In the new calls a class counts as hashed only when the part after its double underscore holds a digit or a capital letter.

## Acceptance + steps

- [x] Regression: a change that the test answers itself needed a restore → `tests/test_e2e_answered.py::test_a_change_that_the_test_answers_itself_needs_no_restore`. The fix changes `.hooks/e2e_accounts.py`, `.hooks/e2e_answered.py`.
- [x] Regression: a positional selector in a dollar call passed → `tests/test_positional_selector_calls.py::test_a_dollar_call_fails_only_with_a_position`. The fix changes `.hooks/positional_selectors.py`, `.hooks/real_clock.py`.
- [x] Regression: a positional selector in Cypress `contains` passed → `tests/test_positional_selector_calls.py::test_cypress_contains_fails_only_for_a_positional_selector_argument`. The fix changes `.hooks/positional_selectors.py`, `.hooks/real_clock.py`.
- [x] Regression: an indexed XPath through an alias passed → `tests/test_positional_selector_calls.py::test_an_xpath_alias_fails_only_with_an_index`. The fix changes `.hooks/positional_selectors.py`, `.hooks/real_clock.py`.
- [x] Regression: a Codex entry with `url` and `command` had no finding → `tests/test_codex_mcp_config.py::test_an_entry_with_both_transports_is_a_finding`. The fix changes `.hooks/mcp_sync.py`, `.hooks/agy_plugins.py`.
- [x] Logic: a change through the page of a test whose own plain route fulfils an address that names that change needs no restore, in JavaScript and Python → `tests/test_e2e_answered.py::test_a_change_that_the_test_answers_itself_needs_no_restore`
- [x] Logic: the forms of the finding table keep the finding → `tests/test_e2e_answered.py::test_a_change_that_can_reach_the_service_keeps_the_finding`
- [x] Logic: a faked read of a session, a role, a permission or a membership keeps the finding → `tests/test_e2e_answered.py::test_a_faked_read_never_hides_a_change`
- [x] Logic: a faked sign-out answers only a sign-out, and a faked revoke only a revoke → `tests/test_e2e_answered.py::test_a_button_in_a_name_is_answered_only_by_the_address_of_its_label` and `tests/test_e2e_answered.py::test_a_faked_read_never_hides_a_change`
- [x] Logic: a restore that passed on the base still passes beside an answered change → `tests/test_e2e_answered.py::test_a_restore_beside_an_answered_change_still_passes`
- [x] Logic: a dollar call on a page, frame, browser or `cy` object with a positional selector is refused → `tests/test_positional_selector_calls.py::test_a_dollar_call_fails_only_with_a_position`
- [x] Logic: Cypress `contains` with a positional selector and a second content argument is refused → `tests/test_positional_selector_calls.py::test_cypress_contains_fails_only_for_a_positional_selector_argument`
- [x] Logic: each XPath alias of the table with an index is refused → `tests/test_positional_selector_calls.py::test_an_xpath_alias_fails_only_with_an_index`
- [x] Logic: A dollar call or `contains` with no position, a text argument and a jQuery call pass → `tests/test_positional_selector_calls.py::test_a_dollar_call_fails_only_with_a_position` and `tests/test_positional_selector_calls.py::test_cypress_contains_fails_only_for_a_positional_selector_argument`
- [x] Logic: a class with a plain last part passes in the new calls, and a hashed one is refused → `tests/test_positional_selector_calls.py::test_a_plain_class_with_two_underscores_passes_in_the_new_calls` and `tests/test_positional_selector_calls.py::test_a_hashed_class_fails_in_the_new_calls`
- [x] Logic: the calls that the base read keep their result for a class → `tests/test_positional_selector_calls.py::test_the_calls_of_before_keep_their_result_for_each_class`
- [x] The check runs on three real installed projects; every hit is judged real or fixed → N/A — the projects are not in this repository; Verification holds the counts of 34 projects.
- [x] Logic: an entry of `.codex/config.toml` with both keys is a finding, also when it is the only MCP file → `tests/test_codex_mcp_config.py::test_an_entry_with_both_transports_is_a_finding`
- [x] Logic: an entry with one transport is no finding → `tests/test_codex_mcp_config.py::test_an_entry_with_one_transport_is_no_finding`
- [x] Logic: a test file outside the fixed case loads no new module → `tests/test_e2e_answered.py::test_the_reader_loads_only_for_a_test_with_a_route`
- [x] The real Codex CLI and the finding agree on each input of the comparison → N/A — the CLI is no dependency of the tests; Verification gives the inputs and the count.

## Baseline + execution

Result: Passed
Evidence: On the base commit `01826fbf1`, `pytest` on the nine test files of the guards that run most of the changed functions: 785 passed, exit 0. The fault of each issue was shown on that commit: both specs of #1715 gave the finding, each selector form that the first tests of #924 refuse gave no finding, and the config of #1469 gave none.
Execution: One builder, then one repair round by another builder. Order: this plan; then for each issue a commit with its failing tests, and the fix. For #1469 the move of code to `agy_plugins.py` comes after its failing test. The coordinator runs the code review through `challenge` on the joined head.

## Risks + recovery

- False stop that stays: a JavaScript test with a details argument such as `{ tag: '@slow' }`; a route on a new line after a statement that holds `if`, `for` or `while` and has no semicolon; a route on a new line after a line with no semicolon that ends in an operator, such as `next++`, or in a regular expression.
- False pass in the account rule: the check cannot see which address a form sends to. It trusts the address that the test fakes when its last part names the change. A test that fakes a page at `/reset-password`, or that sends a request inside a string for `page.evaluate`, has no finding.
- Existing tests that call the changed functions: `tests/test_e2e_accounts.py`, `tests/test_e2e_cleanup.py`, `tests/test_positional_selectors.py`, `tests/test_real_clock.py`, `tests/test_mcp_sync.py`, `tests/test_mcp_setup.py`, `tests/test_agy_plugins.py`.
- Shared reach: an installed project can get new findings from #924 and #1469 at its next update; no new-project flow of `release_canary.py` writes such a selector or such an entry.
- Cost: the new reader loads only in its fixed case; the test before a selector scan gets plain word tests.
- Boundary: no change of `command_guard.py`, of the wait rule or of a printed instruction block.
- Recovery: revert the fix commit of the issue; no stored state stays behind.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: The three new test files pass after the last repair. The older tests of E2E accounts and cleanup, positional selectors, real clock and the MCP check pass. The red replay found all 5 regression rows red without their first fix, exit 0. Real tools, run on the first build: the Codex CLI and the finding agree on 18 of 18 configs; Playwright with Chromium gave the expected result for 14 of 14 route forms.
Real projects: a scan of 34 installed projects on base and head. Positional selectors: 8,310 test files, 8 findings on both sides, the same 8. These files use no `page.$` form and no Cypress, so the new forms had nothing to judge there. Codex entries: 52 in 20 projects, none with both keys. The other findings of the MCP check are the same on both sides.
Joined run: this part was first checked together with three other parts, then moved onto the newest `develop`. The checks of this branch are in its pull request.
E2E: N/A — no user journey; the checks run whole in the named tests.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: Escaped bugs on the base branch: a faked reply asked for a restore → `tests/test_e2e_answered.py::test_a_change_that_the_test_answers_itself_needs_no_restore`; selector forms and a Codex entry with two transports passed → `tests/test_positional_selector_calls.py::test_a_dollar_call_fails_only_with_a_position` and `tests/test_codex_mcp_config.py::test_an_entry_with_both_transports_is_a_finding`. The third reader showed a faked sign-out that hid a revoke → `tests/test_e2e_answered.py::test_a_button_in_a_name_is_answered_only_by_the_address_of_its_label`. A faked read hid a real change → `tests/test_e2e_answered.py::test_a_faked_read_never_hides_a_change`.

Delivery target: Merge
Delivery: Pending — required remote proof.
