# Small fixes: guards that refuse good work (#1716, #1715, #924, #1469)

Status: Ready

## Outcome + scope

Four guards change. A command with one Python script text of a closed form passes the landing guards when it only holds a landing command as data. An account change needs no restore when a plain route of the same test fulfils an address that names that change. More positional selector calls are refused. A Codex MCP entry with two transports is a finding. Non-goals: a new option, a new dependency, the wait rule, the kill rule, a script text in another language than Python, and the merge of the MCP entries of two checkouts.
Journeys: N/A — no person uses a screen or a message here; agents run a command and a check.

## Sources + coverage

Sources: issue #1716 (`issue-1716.md`), read in full; issue #1715 (`issue-1715.md`), read in full; issue #924 with its comments (`issue-924.md`), read in full; issue #1469 (`issue-1469.md`), read in full; the triage of this batch (`triage-82.md`), read in full; the coordinator's brief of 23 Dec 2026 (`brief.md`), read in full; the shared builder rules (`shared.md`), read in full; the coordinator's rulings after the second read (`rulings.md`), read in full
Reviewer: A second reader read only the sources and the plan. It read them after the first build and before the repairs. It found that the plan lacked the row of issue #924 for three real installed projects. It raised the row that puts off Cypress `cy.intercept`. It found sentences that claimed more than the tests show: "the tables are closed", "each script", "each test that can send a real request", the Outcome, and the sentence on the named tests. Each point is repaired in this version. The same reader then read the code and showed six leaks of the first script reader, faked reads that hid a real change, and plain class names that were refused; the repairs have their own test rows.
Deliverables: None

- #1716, "Decide by the program that each simple command starts, not by words in its arguments or in a here-document.": In scope — a command with exactly one Python script text of the closed form, which only holds landing words, is no landing
- #1716, case 1, the `grep` of a log file: In scope — a search, a view and a GET read with landing words pass
- #1716, case 2, "A script that only wrote issue texts to files was refused": In scope — a command with exactly one Python script text of the closed form, which only holds landing words, is no landing
- #1716, rows "a read of a pull request with `gh pr view`; `gh api` with the GET method on a settings path": In scope — a search, a view and a GET read with landing words pass
- #1716, "each form that must stay refused": In scope — the script forms of the refused table keep their refusal
- #1716, "(or `glab`)": In scope — the guard for `glab` gives the same results for the same script forms
- Brief, "Shells and unreadable text stay refused": In scope — the script forms of the refused table keep their refusal
- Brief, "python, node and the ones the code already knows", for Node, Ruby, Perl, PHP and Deno: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "a closed list for each language is a change of its own"
- Ruling 1, "only Python, and only this closed form passes": In scope — a command with exactly one Python script text of the closed form, which only holds landing words, is no landing
- Ruling 1, "Turn each of the reader's leaks [...] and each Node form into a row that stays refused": In scope — the script forms of the refused table keep their refusal
- Ruling 1, "Apply the same to the `glab` guard": In scope — the guard for `glab` gives the same results for the same script forms
- Brief, `.hooks/program_waits.py` of the other branch, "tell me in the report as a later merge": In scope — The report says if the two readers can be joined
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
- Shared rules, "No hook becomes slower": In scope — a command, a test file or a config outside the fixed cases loads no new module

## Repository context

Owners: `.hooks/merge_guard.py` (`segment_problem`) and `.hooks/gitlab_merge.py` (`_glab_segment_problem`) judge each simple command; `.hooks/e2e_accounts.py` (`_uncovered_kind_hits`) reports a change with no restore; `.hooks/positional_selectors.py` holds the selector calls and `.hooks/real_clock.py` the cheap test before it loads; `.hooks/mcp_sync.py` (`mcp_drift_hits`) judges the MCP files, with shared parts in `.hooks/agy_plugins.py`.
New modules: `.hooks/program_text.py` (does this Python script text only work on data?) and `.hooks/e2e_answered.py` (does this test answer its own requests?). No owner fits: both are read only in the fixed case, and code in the guard module or in `e2e_accounts.py` (964 lines) would compile its patterns on each run. `program_text.py` also imports `ast`.
Same cause: the word test was in both landing guards, so both change. `.hooks/hook_skip.py` and `.hooks/pr_create_check.py` read `python` and shell texts for other rules; no source names a false stop there, and they stay. The branch of #1794 and #1796 has the same fault in the wait rule.
Single source: the interpreter names stay in `merge_guard.py` (`INTERPRETERS`); the words of an account change stay in `e2e_accounts.py`; the selector calls stay in `SELECTOR_CALL`. Paths searched for other copies: `.hooks`, `.agents`, `docs`, `tests`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "get all the 220+ issues done" and "giving you full autonomy right now" (the owner's message, 23 Dec 2026). Scope: local commits and checks on this branch; the coordinator owns review, push and delivery.
Decision: #924 widens a rule that blocks. #1469 adds a finding that blocks. #1716 and #1715 make a rule narrower.

Form of a script with landing words that passes (#1716). The command passes only when each row holds; all else is exactly as on the base.

| Fact | Passes | Stays refused |
| --- | --- | --- |
| Number of script texts | exactly one | two or more |
| Program of the script | the simple command starts with `python`, `python3` or `python3.x`, also by a path | a shell, Node, Ruby, Perl, PHP, Deno, a wrapper such as `env` or `xargs`, a variable set before it |
| Place of the text | `-c` in one plain quote; or the here-document with a quoted end word | a double quote with `$`, a backtick or a backslash; a bare end word; a here-string; a script file or `-m` |
| Arguments and output files | names that end in `.md`, `.txt`, `.json`, `.csv`, `.tsv`, `.log` or `.html`; `/dev/null` | any other name |
| Rest of the command | plain words and quotes with no expansion; the programs `cd`, `ls`, `cat`, `echo`, `grep`, `head`, `tail`, `wc`, `mkdir`, `test`, `true` | any other program, `tee` too; `$`, a backtick, a bracket, a second here-document |
| Imports | the first statements: `import` of `json`, `pathlib`, `re`, `sys`, `textwrap`, and `from pathlib import Path` | another module, another form, an import later in the text |
| Statements | assignments to names, `for`, `while`, `if`, `with open(...)`, expressions | a function, a class, `try`, `match`, `lambda`, `del`, an assignment to an attribute or an item |
| Names that are called | `print`, `open`, `Path`, `str`, `int`, `len`, `range`, `enumerate`, `zip`, `sorted`, `list`, `dict`, `set` | every other built-in name, also when it is only named; a name that starts with an underscore |
| Attributes | the closed lists `METHODS` (only when called) and `VALUES` of `program_text.py`; of `sys` only `argv` with a fixed index, `stdin`, `stdout`, `stderr` | every other one, so `encode`, `decode`, `format` and each one that starts with an underscore |
| A file that the text writes | `open` with a fixed mode, or `write_text`; the path ends in one of the data endings above, also through a name or the keys of a table | a built ending, a name that can change to another ending, a rename |
| Codec | none, or `encoding='utf-8'` | every other one |
| String constants | any other text | one that is the name of a `.py`, `.pyc`, `.pth` or `.so` file |

The rows on data endings, on arguments and output files, and on `tee` are the builder's own reading of the ruling "a written module can run later": a constant alone does not stop `'x.p' + 'y'`.

Closed table for an account change in an E2E test (#1715). The finding goes only when each row holds; all else is exactly as on the base.

| Fact | No finding | Finding stays |
| --- | --- | --- |
| The change | a field or button of `page` in this test | a call in the test itself, such as an admin client, SQL, `page.request` or `cy.request` |
| The route | `await page.route` or `context.route` (Python: also with no `await`) as a statement of the test body before the change | in a hook, a helper, a block or after the change |
| The address | one plain string whose last part names the change: `password`, alone or after `change`, `update`, `reset` or `set`; `role`, `permission` or `membership` after one of these words or `revoke`; `role` after `users/<id>/`, `members/<id>/` or `accounts/<id>/`; `signout`, `logout` or `revoke-sessions`; or the pattern for every request | a bare `session`, `sessions`, `role`, `roles`, `permissions` or `memberships`; another address, a regular expression, a built string |
| The handler | one function in the call, or in Python one plain function of the test, whose only act is `fulfill` | `continue`, `fallback`, `fetch`, `abort`, a condition, a handler from elsewhere, a third argument |
| Each other route of the test | has the same plain form | one that the check cannot read |
| Rest of the test | takes only `page` and `context`, does not hand them on, and names no request API, no new page and no `unroute` | any of these |

XPath aliases (#924): `page.$x`, `page.waitForXPath`, `cy.xpath`, the `xpath/` and `::-p-xpath(` selectors of Puppeteer, `{ xpath: … }`, also with a quoted key, and `{ using: 'xpath', value: … }` in `findElement`, `findElement("xpath", …)` with a relative path, and `find_element_by_xpath` with its plural. Not in scope, and stated in the report: a bare `$(…)` of WebdriverIO, because jQuery and shell text have the same form; a dollar call on an element handle; a `(By.XPATH, …)` pair outside `find_element`. The dollar calls also read `page?.$(…)`. In the new calls a class counts as hashed only when the part after its double underscore holds a digit or a capital letter.

## Acceptance + steps

- [x] Regression: a script text with landing words as data was refused → `tests/test_program_text.py::test_a_script_that_only_holds_landing_words_is_no_landing`. The fix changes `.hooks/merge_guard.py`, `.hooks/gitlab_merge.py`, `.hooks/program_text.py`.
- [x] Regression: a change that the test answers itself needed a restore → `tests/test_e2e_answered.py::test_a_change_that_the_test_answers_itself_needs_no_restore`. The fix changes `.hooks/e2e_accounts.py`, `.hooks/e2e_answered.py`.
- [x] Regression: a positional selector in a dollar call passed → `tests/test_positional_selector_calls.py::test_a_dollar_call_fails_only_with_a_position`. The fix changes `.hooks/positional_selectors.py`, `.hooks/real_clock.py`.
- [x] Regression: a positional selector in Cypress `contains` passed → `tests/test_positional_selector_calls.py::test_cypress_contains_fails_only_for_a_positional_selector_argument`. The fix changes `.hooks/positional_selectors.py`, `.hooks/real_clock.py`.
- [x] Regression: an indexed XPath through an alias passed → `tests/test_positional_selector_calls.py::test_an_xpath_alias_fails_only_with_an_index`. The fix changes `.hooks/positional_selectors.py`, `.hooks/real_clock.py`.
- [x] Regression: a Codex entry with `url` and `command` had no finding → `tests/test_codex_mcp_config.py::test_an_entry_with_both_transports_is_a_finding`. The fix changes `.hooks/mcp_sync.py`, `.hooks/agy_plugins.py`.
- [x] Logic: a command with exactly one Python script text of the closed form, which only holds landing words, is no landing → `tests/test_program_text.py::test_a_script_that_only_holds_landing_words_is_no_landing`
- [x] Logic: the script forms of the refused table keep their refusal → `tests/test_program_text.py::test_a_script_that_can_start_a_program_or_cannot_be_read_stays_refused`
- [x] Logic: the guard for `glab` gives the same results for the same script forms → `tests/test_program_text.py::test_a_script_that_only_holds_landing_words_is_no_landing` and `tests/test_program_text.py::test_a_script_that_can_start_a_program_or_cannot_be_read_stays_refused`
- [x] Logic: a search, a view and a GET read with landing words pass → `tests/test_program_text.py::test_a_read_with_landing_words_passes`
- [x] Logic: a change through the page of a test whose own plain route fulfils an address that names that change needs no restore, in JavaScript and Python → `tests/test_e2e_answered.py::test_a_change_that_the_test_answers_itself_needs_no_restore`
- [x] Logic: the forms of the finding table keep the finding → `tests/test_e2e_answered.py::test_a_change_that_can_reach_the_service_keeps_the_finding`
- [x] Logic: a faked read of a session, a role, a permission or a membership keeps the finding → `tests/test_e2e_answered.py::test_a_faked_read_never_hides_a_change`
- [x] Logic: a restore that passed on the base still passes beside an answered change → `tests/test_e2e_answered.py::test_a_restore_beside_an_answered_change_still_passes`
- [x] Logic: a dollar call on a page, frame, browser or `cy` object with a positional selector is refused → `tests/test_positional_selector_calls.py::test_a_dollar_call_fails_only_with_a_position`
- [x] Logic: Cypress `contains` with a positional selector and a second content argument is refused → `tests/test_positional_selector_calls.py::test_cypress_contains_fails_only_for_a_positional_selector_argument`
- [x] Logic: each XPath alias of the table with an index is refused → `tests/test_positional_selector_calls.py::test_an_xpath_alias_fails_only_with_an_index`
- [x] Logic: A dollar call or `contains` with no position, a text argument and a jQuery call pass → `tests/test_positional_selector_calls.py::test_a_dollar_call_fails_only_with_a_position` and `tests/test_positional_selector_calls.py::test_cypress_contains_fails_only_for_a_positional_selector_argument`
- [x] Logic: a class with a plain last part passes in the new calls, and a hashed one is refused → `tests/test_positional_selector_calls.py::test_a_plain_class_with_two_underscores_passes_in_the_new_calls` and `tests/test_positional_selector_calls.py::test_a_hashed_class_fails_in_the_new_calls`
- [x] Logic: the calls that the base read keep their result for a class → `tests/test_positional_selector_calls.py::test_the_calls_of_before_keep_their_result_for_each_class`
- [ ] The check runs on three real installed projects; every hit is judged real or fixed → N/A — the projects are not in this repository; the coordinator runs this step before the landing.
- [x] Logic: an entry of `.codex/config.toml` with both keys is a finding, also when it is the only MCP file → `tests/test_codex_mcp_config.py::test_an_entry_with_both_transports_is_a_finding`
- [x] Logic: an entry with one transport is no finding → `tests/test_codex_mcp_config.py::test_an_entry_with_one_transport_is_no_finding`
- [x] Logic: a command, a test file or a config outside the fixed cases loads no new module → `tests/test_program_text.py::test_the_reader_loads_only_for_a_script_with_landing_words` and `tests/test_e2e_answered.py::test_the_reader_loads_only_for_a_test_with_a_route`
- [x] The real Codex CLI and the finding agree on each input of the comparison → N/A — the CLI is no dependency of the tests; Verification gives the inputs and the count.
- [x] The report says if the two readers can be joined → N/A — it is a statement in the report.

## Baseline + execution

Result: Passed
Evidence: On the base commit `01826fbf1`, `pytest` on the nine test files of the four guards that run most of the changed functions: 785 passed, exit 0. The fault of each issue was shown on that commit: the script forms of #1716 were refused, both specs of #1715 gave the finding, each selector form that the first tests of #924 refuse gave no finding, and the config of #1469 gave none.
Execution: One builder, then one repair round by another builder. Order: this plan; then for each issue a commit with its failing tests, and the fix. For #1469 the move of code to `agy_plugins.py` comes after its failing test. The coordinator runs the code review through `challenge` on the joined head.

## Risks + recovery

- False pass in the landing guard: the reader has one allow-list for the shell text and one for the Python text; a node, a name or an attribute that the list lacks stays refused. The files `tests/test_merge_refusal.py` and `tests/test_gitlab_merge_guard.py` pass with no change in this branch. They hold one row with `subprocess` and one with `child_process`; the other script forms are proved only by the new table.
- Limit of the landing guard: it reads one command. A script file or a module file that an earlier command wrote was not read before, and is not read now.
- False stop that stays: a Node script; a second script, a variable, a wrapper or a bracket in the same command; a Python text with a function, `try`, `format` or `encode`; a JavaScript test with a details argument such as `{ tag: '@slow' }`; a route on a new line after a statement that holds `if`, `for` or `while` and has no semicolon.
- False pass in the account rule: the check cannot see which address a form sends to. It trusts the address that the test fakes when its last part names the change. A test that fakes a page at `/reset-password`, or that sends a request inside a string for `page.evaluate`, has no finding.
- Existing tests that call the changed functions: `tests/test_merge_refusal.py`, `tests/test_merge_guard_files.py`, `tests/test_gitlab_merge_guard.py`, `tests/test_pr_create_check.py`, `tests/test_e2e_accounts.py`, `tests/test_e2e_cleanup.py`, `tests/test_positional_selectors.py`, `tests/test_real_clock.py`, `tests/test_mcp_sync.py`, `tests/test_mcp_setup.py`, `tests/test_agy_plugins.py`.
- Shared reach: an installed project can get new findings from #924 and #1469 at its next update; no new-project flow of `release_canary.py` writes such a selector or such an entry.
- Cost: each new reader, and `ast` with the script reader, loads only in its fixed case; the test before a selector scan gets plain word tests.
- Boundary: no change of `command_guard.py`, of the wait rule or of a printed instruction block.
- Recovery: revert the fix commit of the issue; no stored state stays behind.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: After the repairs, the four new test files: 286 passed. The older tests that call the changed functions: the `gh` guard with its files and the release push trigger, 544 passed; the `glab` guard and the PR creation check, 148 passed; E2E accounts and cleanup, positional selectors, real clock and the MCP check, all passed. On the base, the two landing guards refuse each row of both script tables. The red replay found all 6 regression rows red without their first fix, exit 0. Format, lint, complexity, annotations, types, dead code, duplicates, declarations and hot paths, exit 0. The quick check, exit 0. `tests/test_gate_speed.py` with `tests/test_gitlab_ci.py`: 95 passed, 1 failed; the failed test counts git starts on a stop and fails the same way on the base commit. Real tools, run on the first build: the Codex CLI and the finding agree on 18 of 18 configs; Playwright with Chromium gave the expected result for 14 of 14 route forms. Not run: the three installed projects, the passed scripts in a real shell after the repair, the whole suite, the static check on the full tree, the hook cost comparison.
E2E: N/A — no user journey; the checks run whole in the named tests.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: Pending — the coordinator runs it after the joined run.

Delivery target: Merge
Delivery: Pending — required remote proof.
