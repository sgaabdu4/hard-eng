# Small fixes: guards that refuse good work (#1716, #1715, #924, #1469)

Status: Draft

## Outcome + scope

Four guards judge the thing that happens, not the words: a script that only holds a landing command as data passes, a change that the test answers itself needs no restore, more positional selector calls are refused, and a Codex MCP entry with two transports is a finding. Non-goals: a new option, a new dependency, the wait rule, the kill rule, and the merge of the MCP entries of two checkouts.
Journeys: N/A — no person uses a screen or a message here; agents run a command and a check.

## Sources + coverage

Sources: issue #1716 (`issue-1716.md`), read in full; issue #1715 (`issue-1715.md`), read in full; issue #924 with its comments (`issue-924.md`), read in full; issue #1469 (`issue-1469.md`), read in full; the triage of this batch (`triage-82.md`), read in full; the coordinator's brief of 23 Dec 2026 (`brief.md`), read in full; the shared builder rules (`shared.md`), read in full
Reviewer: Pending
Deliverables: None

- #1716, "Decide by the program that each simple command starts, not by words in its arguments or in a here-document.": In scope — a Python or Node script text that the guard can read, and that only holds landing words, is no landing
- #1716, case 1, the `grep` of a log file: In scope — a search, a view and a GET read with landing words pass
- #1716, case 2, "A script that only wrote issue texts to files was refused": In scope — a Python or Node script text that the guard can read, and that only holds landing words, is no landing
- #1716, rows "a read of a pull request with `gh pr view`; `gh api` with the GET method on a settings path": In scope — a search, a view and a GET read with landing words pass
- #1716, "each form that must stay refused": In scope — each script that can start a program, that is handed to another program, or that the guard cannot read stays refused
- #1716, "(or `glab`)": In scope — the guard for `glab` gives the same results for the same script forms
- Brief, "Shells and unreadable text stay refused": In scope — each script that can start a program, that is handed to another program, or that the guard cannot read stays refused
- Brief, "python, node and the ones the code already knows", for Ruby, Perl, PHP and Deno: Later — coordinator — Authority: "anything that you cannot read" stays refused (Coordinator ruling, 23 Dec 2026, brief); the guard has no reader for these four, so they stay as on the base
- Brief, `.hooks/program_waits.py` of the other branch, "tell me in the report as a later merge": In scope — The report says if the two readers can be joined
- #1715, "tell a request that reaches a real service from one that the test answers itself": In scope — a change through the page of a test that answers every request of that kind itself needs no restore, in JavaScript and Python
- #1715, "Add a row for each kind, and a row for a test that fakes one request and sends another.": In scope — each test that can send a real request, or whose handler the check cannot read, keeps the finding
- Brief, "route.continue/fallback, a request API that routes do not catch, an unreadable handler or a second real request keep the finding": In scope — each test that can send a real request, or whose handler the check cannot read, keeps the finding
- Triage, #1715, "Python specs in e2e_accounts_py.py not checked": In scope — a change through the page of a test that answers every request of that kind itself needs no restore, in JavaScript and Python
- #1715, "or a mock in the same test", for Cypress `cy.intercept`: Later — coordinator — Authority: "a false pass is worse than a false stop" (Coordinator ruling, 23 Dec 2026, brief); the brief names routes only, so a Cypress test keeps the finding
- #924, "dollar selector calls": In scope — a dollar call on a page, frame, browser or `cy` object with a positional selector is refused
- #924, "Cypress `contains()`": In scope — Cypress `contains` with a positional selector and a second content argument is refused
- #924, "some XPath strategy aliases": In scope — each XPath alias of the table with an index is refused
- Brief, "Near misses pass": In scope — A dollar call or `contains` with no position, a text argument and a jQuery call pass
- #924, the fixed waits and the other selectors: Later — coordinator — Authority: "the open rest only" (Coordinator ruling, 23 Dec 2026, brief); the last comment of the issue says that they are done
- #1469, "It fails when one entry has both `url` and `command`.": In scope — an entry of `.codex/config.toml` with both keys is a finding, also when it is the only MCP file
- #1469, "It also runs the provider's own config load.": Later — coordinator — Authority: "No provider loader is run by Hard Eng." (Coordinator ruling, 23 Dec 2026, brief)
- #1469, "parses `.codex/config.toml` in each checkout", the merge of two checkouts: Later — coordinator — Authority: "The two-checkout merge stays open." (Coordinator ruling, 23 Dec 2026, brief)
- Brief, "Prove the claim with the real Codex CLI": In scope — The real Codex CLI and the finding agree on each input of the comparison
- Shared rules, "No hook becomes slower": In scope — a command, a test file or a config outside the fixed cases loads no new module

## Repository context

Owners: `.hooks/merge_guard.py` (`segment_problem`) and `.hooks/gitlab_merge.py` (`_glab_segment_problem`) judge each simple command; `.hooks/e2e_accounts.py` (`_uncovered_kind_hits`) reports a change with no restore; `.hooks/positional_selectors.py` holds the selector calls and `.hooks/real_clock.py` the cheap test before it loads; `.hooks/mcp_sync.py` (`mcp_drift_hits`) judges the MCP files, with shared parts in `.hooks/agy_plugins.py`.
New modules: `.hooks/program_text.py` (does this script text only hold data?) and `.hooks/e2e_answered.py` (does this test answer its own requests?). No owner fits: both are read only in the fixed case, and code in the guard module or in `e2e_accounts.py` (964 lines) would compile its patterns on each run.
Same cause: the word test was in both landing guards, so both change. `.hooks/hook_skip.py` and `.hooks/pr_create_check.py` read `python` and shell texts for other rules; no source names a false stop there, and they stay. The branch of #1794 and #1796 has the same fault in the wait rule.
Single source: the interpreter names stay in `merge_guard.py` (`INTERPRETERS`); the words of an account change stay in `e2e_accounts.py`; the selector calls stay in `SELECTOR_CALL`. Paths searched for other copies: `.hooks`, `.agents`, `docs`, `tests`. The other branch reads wait texts with its own list of program starts; both lists can be joined after both merge.

## Decisions + authorization

Blockers: The second reader has not run: this builder has no tool that starts an agent, and the agent program of the container has no sign-in. Resume: the coordinator starts a reader with only the sources and this plan, and its findings are repaired here.
Handoff: Clarification
Authority: Autonomous — "get all the 220+ issues done" and "giving you full autonomy right now" (the owner's message, 23 Dec 2026). Scope: local commits and checks on this branch; the coordinator owns review, push and delivery.
Decision: the local commits of this branch go on while the reader is missing, because the coordinator asked for the whole job in one run; no push follows before the reader.
Decision: #924 widens a rule that blocks. #1469 adds a finding that blocks. #1716 and #1715 make a rule narrower.

Closed table for a script with landing words (#1716). The command passes only when each row holds; all else is exactly as on the base.

| Fact | Passes | Stays refused |
| --- | --- | --- |
| Program of the script | the simple command starts with `python`, `python3`, `python3.x` or `node`, also by a path | a shell, Ruby, Perl, PHP, Deno, a wrapper such as `env` or `xargs`, a variable set before it |
| Place of the text | `-c`, or `-e`, `--eval`, `-p`, `--print` for Node, in one plain quote; or the here-document with a quoted end word on the line that the program ends | a double quote with `$`, a backtick or a backslash; a bare end word; a here-string; a script file or `-m` |
| Other programs in the command | `cd`, `ls`, `cat`, `echo`, `printf`, `grep`, `head`, `tail`, `wc`, `mkdir`, `tee`, `test`, `true`, or another script that passes this table | any other word, so each shell, each path and each interpreter with no text |
| Python text | it parses; its imports are the first statements and name only `csv`, `datetime`, `json`, `os`, `pathlib`, `re`, `sys`, `textwrap` | an import elsewhere or of another module; `eval`, `exec`, `compile`, `__import__`, `getattr` and the other built-in names that reach code by a string; a private attribute; an attribute that starts a program (`system`, `popen`, `exec*`, `spawn*`, `posix_spawn*`, `fork*`, `startfile`, `breakpointhook`) or that leads to one (`modules`, `builtins`, a frame, `strptime`); a `match` pattern of a class; an encoding line |
| Node text | outside literals it holds only the names of a closed list, names that it declares with `const`, `let` or `var`, plain object keys, and `require` of `fs` or `path` | each other name, so `child_process`, `Bun`, `$`, `eval`, `Function`, `import`, `process.binding`; a function; a read by `[name]`; a destructuring other than names from `require`; a regular expression |

Closed table for an account change in an E2E test (#1715). The finding goes only when each row holds; all else is exactly as on the base.

| Fact | No finding | Finding stays |
| --- | --- | --- |
| The change | a field or button of `page` in this test | a call in the test itself, such as an admin client, SQL, `page.request` or `cy.request` |
| The route | `await page.route` or `context.route` (Python: also with no `await`) as a statement of the test body before the change | in a hook, a helper, a block or after the change |
| The address | one plain string whose last part is the word of the kind (`password`, `role`, `permission`, `membership`, `session`, `signout`, `logout`), alone or after `change`, `update`, `reset`, `set` or `revoke`, or the pattern for every request | another address, a regular expression, a built string |
| The handler | one function in the call, or in Python one plain function of the test, whose only act is `fulfill` | `continue`, `fallback`, `fetch`, `abort`, a condition, a handler from elsewhere, a third argument |
| Each other route of the test | has the same plain form | one that the check cannot read |
| Rest of the test | takes only `page` and `context`, does not hand them on, and names no request API, no new page and no `unroute` | any of these |

XPath aliases (#924): `page.$x`, `page.waitForXPath`, `cy.xpath`, the `xpath/` and `::-p-xpath(` selectors of Puppeteer, `{ xpath: … }` in `findElement`, `findElement("xpath", …)` with a relative path, and `find_element_by_xpath` with its plural. Not in scope, and stated in the report: a bare `$(…)` of WebdriverIO, because jQuery has the same form; a dollar call on an element handle; a `(By.XPATH, …)` pair outside `find_element`.

## Acceptance + steps

- [x] Regression: a script text with landing words as data was refused → `tests/test_program_text.py::test_a_script_that_only_holds_landing_words_is_no_landing`. The fix changes `.hooks/merge_guard.py`, `.hooks/gitlab_merge.py`, `.hooks/program_text.py`.
- [x] Regression: a change that the test answers itself needed a restore → `tests/test_e2e_answered.py::test_a_change_that_the_test_answers_itself_needs_no_restore`. The fix changes `.hooks/e2e_accounts.py`, `.hooks/e2e_answered.py`.
- [x] Regression: a positional selector in a dollar call passed → `tests/test_positional_selector_calls.py::test_a_dollar_call_fails_only_with_a_position`. The fix changes `.hooks/positional_selectors.py`, `.hooks/real_clock.py`.
- [x] Regression: a positional selector in Cypress `contains` passed → `tests/test_positional_selector_calls.py::test_cypress_contains_fails_only_for_a_positional_selector_argument`. The fix changes `.hooks/positional_selectors.py`, `.hooks/real_clock.py`.
- [x] Regression: an indexed XPath through an alias passed → `tests/test_positional_selector_calls.py::test_an_xpath_alias_fails_only_with_an_index`. The fix changes `.hooks/positional_selectors.py`, `.hooks/real_clock.py`.
- [x] Regression: a Codex entry with `url` and `command` had no finding → `tests/test_codex_mcp_config.py::test_an_entry_with_both_transports_is_a_finding`. The fix changes `.hooks/mcp_sync.py`, `.hooks/agy_plugins.py`.
- [x] Logic: a Python or Node script text that the guard can read, and that only holds landing words, is no landing → `tests/test_program_text.py::test_a_script_that_only_holds_landing_words_is_no_landing`
- [x] Logic: each script that can start a program, that is handed to another program, or that the guard cannot read stays refused → `tests/test_program_text.py::test_a_script_that_can_start_a_program_or_cannot_be_read_stays_refused`
- [x] Logic: the guard for `glab` gives the same results for the same script forms → `tests/test_program_text.py::test_a_script_that_only_holds_landing_words_is_no_landing` and `tests/test_program_text.py::test_a_script_that_can_start_a_program_or_cannot_be_read_stays_refused`
- [x] Logic: a search, a view and a GET read with landing words pass → `tests/test_program_text.py::test_a_read_with_landing_words_passes`
- [x] Logic: a change through the page of a test that answers every request of that kind itself needs no restore, in JavaScript and Python → `tests/test_e2e_answered.py::test_a_change_that_the_test_answers_itself_needs_no_restore`
- [x] Logic: each test that can send a real request, or whose handler the check cannot read, keeps the finding → `tests/test_e2e_answered.py::test_a_change_that_can_reach_the_service_keeps_the_finding`
- [x] Logic: a restore that passed on the base still passes beside an answered change → `tests/test_e2e_answered.py::test_a_restore_beside_an_answered_change_still_passes`
- [x] Logic: a dollar call on a page, frame, browser or `cy` object with a positional selector is refused → `tests/test_positional_selector_calls.py::test_a_dollar_call_fails_only_with_a_position`
- [x] Logic: Cypress `contains` with a positional selector and a second content argument is refused → `tests/test_positional_selector_calls.py::test_cypress_contains_fails_only_for_a_positional_selector_argument`
- [x] Logic: each XPath alias of the table with an index is refused → `tests/test_positional_selector_calls.py::test_an_xpath_alias_fails_only_with_an_index`
- [x] Logic: A dollar call or `contains` with no position, a text argument and a jQuery call pass → `tests/test_positional_selector_calls.py::test_a_dollar_call_fails_only_with_a_position` and `tests/test_positional_selector_calls.py::test_cypress_contains_fails_only_for_a_positional_selector_argument`
- [x] Logic: an entry of `.codex/config.toml` with both keys is a finding, also when it is the only MCP file → `tests/test_codex_mcp_config.py::test_an_entry_with_both_transports_is_a_finding`
- [x] Logic: an entry with one transport is no finding → `tests/test_codex_mcp_config.py::test_an_entry_with_one_transport_is_no_finding`
- [x] Logic: a command, a test file or a config outside the fixed cases loads no new module → `tests/test_program_text.py::test_the_reader_loads_only_for_a_script_with_landing_words` and `tests/test_e2e_answered.py::test_the_reader_loads_only_for_a_test_with_a_route`
- [x] The real Codex CLI and the finding agree on each input of the comparison → N/A — the CLI is no dependency of the tests; Verification gives the inputs and the count.
- [x] The report says if the two readers can be joined → N/A — it is a statement in the report.

## Baseline + execution

Result: Passed
Evidence: On the base commit `01826fbf1`, `pytest` on the nine test files of the four guards that run most of the changed functions: 785 passed, exit 0. The fault of each issue was shown on that commit: the script forms of #1716 were refused, both specs of #1715 gave the finding, each selector form that the new tests of #924 refuse gave no finding, and the config of #1469 gave none.
Execution: One builder. Order: this plan; then for each issue a commit with its failing tests, and the fix. For #1469 the move of code to `agy_plugins.py` comes after its failing test. The coordinator runs the code review through `challenge` on the joined head.

## Risks + recovery

- False pass in the landing guard: the tables above are closed, so a form that no row names stays refused. The tests that prove the old stops are `tests/test_merge_refusal.py::test_direct_merge_needs_a_passed_ship_record` and `tests/test_gitlab_merge_guard.py::test_gitlab_merge_guard_blocks_bypasses_and_allows_recorded_merges`; both must pass with no change.
- Limit of the landing guard: it reads one command. A script file that an earlier command wrote was not read before, and is not read now. A Python text that writes a module file and then makes Python load it by a late import of its own is stopped only for `strptime`.
- False stop that stays: `gh`, `git`, a variable or a wrapper in the same command as such a script; a route line with no semicolon at its end in a JavaScript test.
- False pass in the account rule: the check cannot see which address a form sends to. It trusts the address that the test fakes when its last part is the word of the kind.
- Existing tests that call the changed functions: `tests/test_merge_refusal.py`, `tests/test_merge_guard_files.py`, `tests/test_gitlab_merge_guard.py`, `tests/test_pr_create_check.py`, `tests/test_e2e_accounts.py`, `tests/test_e2e_cleanup.py`, `tests/test_positional_selectors.py`, `tests/test_real_clock.py`, `tests/test_mcp_sync.py`, `tests/test_mcp_setup.py`, `tests/test_agy_plugins.py`.
- Shared reach: an installed project can get new findings from #924 and #1469 at its next update; no new-project flow of `release_canary.py` writes such a selector or such an entry.
- Cost: each new reader loads only in its fixed case; the test before a selector scan gets plain word tests.
- Boundary: no change of `command_guard.py`, of the wait rule or of a printed instruction block.
- Recovery: revert the fix commit of the issue; no stored state stays behind.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: The second reader has not run, so the result stays open. What ran on the built code: the four new test files, 208 passed; the older tests of the MCP check, setup and plugins, positional selectors, real clock, E2E accounts and cleanup, and the callers of the landing guard, all passed. The red replay found all 6 regression rows red without their fix, exit 0. Format, lint, complexity, annotations, types, dead code, duplicates, declarations and hot paths, exit 0. The quick check, exit 0; it does not notice that the reader is missing. `tests/test_gate_speed.py` with `tests/test_gitlab_ci.py`: 95 passed, 1 failed; the failed test counts git starts on a stop (22, limit 6) and fails the same way on the base commit. Real tools: the Codex CLI and the finding agree on 18 of 18 configs; Playwright with Chromium gave the expected result for 14 of 14 route forms; of 12 passed scripts none started a stand-in `gh`. Not run: the whole suite, the static check on the full tree, the hook cost comparison.
E2E: N/A — no user journey; the checks run whole in the named tests.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: Pending — the coordinator runs it after the second reader and the joined run.

Delivery target: Merge
Delivery: Pending — required remote proof.
