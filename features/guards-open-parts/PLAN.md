# Open parts of three guards (#1715, #924, #1469)

Status: Complete

## Outcome + scope

Three guards get the part that `features/small-fixes-guards` put off. A Cypress intercept with a static reply answers a change. A bare `$(…)` with a positional selector is refused in a WebdriverIO test. Two Codex configs that join into an entry with `url` and `command` are a finding. Non-goals: a new option, a new dependency, a provider loader run by Hard Eng.
Journeys: N/A — no person uses a screen or a message here; agents run a command and a check.

## Sources + coverage

Sources: the coordinator's brief of 24 Dec 2026 (`brief.md`), read in full; issue #1715 (`issue-1715.md`), read in full; issue #924 with its comments (`issue-924.md`), read in full; issue #1469 (`issue-1469.md`), read in full; the shared builder rules (`shared2.md`), read in full
Reviewer: a second reader (a separate agent run, 24 Dec 2026) read the change against its base and ran it. It found that the Codex finding could go into the project's debt record, that a machine with no home folder or an odd `.git` file ended the check with a crash, that the `$` of jQuery or cheerio in a file with a WebdriverIO type import was refused, and that a custom command or a helper function could send a request unseen. Each is repaired with a test. It also named the false stops that the list below now holds. A last reader read the joined branch. It found that a helper passed to a Cypress step as a value, a visit with options and a set address hid a real change, that some imports of jQuery beside WebdriverIO and some type imports were still read as WebdriverIO, and a crash for one form of a `.git` file. The first is now one rule: a step with anything but plain values and functions written in place keeps the finding. A reader of the rebuilt branch found that Cypress calls with type arguments, and callbacks, operators or a second page inside a `Promise.all` list, hid a real change, and that a large spec took up to 50 seconds. Each is repaired with a test, and the texts of a file are now read once.
Deliverables: None

- #1715, "`cy.intercept(...)` with a static reply (an object with statusCode or body or fixture; also the form method + address + such an object) that the same test sets before the change, for an address that names the change, answers the change": In scope — a Cypress change that a static reply of the same test answers needs no restore
- #1715, "Keep the finding for: an intercept with no reply (a spy), a handler function, `req.continue`, `cy.request`, a task, an intercept in a hook or after the change.": In scope — a Cypress change that can reach the service keeps the finding
- #1715, "Same address table, same label rule (sign-out against revoke).": In scope — a Cypress reply answers only the change that its address names
- Review of the first part, 24 Dec 2026: a locator in a name such as `password` or `role`, and an act in a `Promise.all` list, keep their finding though the test answers the change: In scope — a locator whose name is a word of its label, and an act in a list, need no restore when the test answers the change
- #1715, "tell a request that reaches a real service from one that the test answers itself", for routes of Playwright: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 24 Dec 2026: built by `features/small-fixes-guards`
- Brief, "A bare `$('li:nth-child(2)')` or `$$(...)` with a positional selector is refused, only in a test file that names WebdriverIO without doubt": In scope — a bare dollar call with a positional selector is refused in a file that imports WebdriverIO
- Brief, "jQuery, a shell text and a file with no such sign keep their result.": In scope — a bare dollar in any other file or text keeps its result
- #924, "Cypress `contains()`", "some XPath strategy aliases", the other dollar calls, the fixed waits and the selectors of the first comment: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 24 Dec 2026: built by `features/small-fixes-guards` and before it
- #924, "The check runs on three real installed projects; every hit is judged real or fixed.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 24 Dec 2026: this builder reads no installed project; the form is refused only after an import of WebdriverIO
- Brief, "First prove with the real Codex CLI [...] how it joins an MCP entry of the user's config with one of the same name in the project's `.codex/config.toml`": In scope — The real Codex CLI and the finding agree on each input of the comparison
- Brief, "If the joined entry fails to load, make the present local MCP check name both files and the entry.": In scope — a `url` in one Codex config and a `command` in the other is a finding that names both files and the entry
- Brief, "Never print a value of a config, because it can hold keys": In scope — the finding holds no value of either config
- Brief, "A machine with no user file gives no finding.": In scope — no user file, an untrusted project and one transport give no finding
- #1469, "It fails when one entry has both `url` and `command`.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 24 Dec 2026: built by `features/small-fixes-guards` for one file
- #1469, "It also runs the provider's own config load.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 24 Dec 2026: no provider loader is run by Hard Eng
- #1469, "parses `.codex/config.toml` in each checkout", the clash of two checkouts: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 24 Dec 2026: the open part is the user's config against the project's
- Shared rules, "No hook becomes slower": In scope — the user's config is opened only for a changed MCP file and a project entry with one transport

## Repository context

Owners: `.hooks/e2e_answered.py` answers "does this test answer its own requests?"; `.hooks/e2e_accounts.py` calls it for a finding only. `.hooks/positional_selectors.py` holds the selector calls and `.hooks/real_clock.py` the cheap test before it loads. `.hooks/mcp_sync.py` (`mcp_drift_hits`) is the local MCP check; `.hooks/agy_plugins.py` holds its shared entry rules and has room, `mcp_sync.py` (988 lines) has none.
Same cause: #1715 — the Playwright reader of `features/small-fixes-guards` helped and is the form for Cypress. #924 — the earlier round left the bare dollar out because jQuery and shell text share its form. #1469 — the one-file finding cannot see a join of two files.
Single source: the address table stays `ADDRESSES`, the selector calls `SELECTOR_CALL`, the project's two-key finding `_double_transport_hits`. Paths searched for other copies: `.hooks`, `.agents`, `docs`, `tests`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "get all the 220+ issues done" and "giving you full autonomy right now" (the owner's message, 23 Dec 2026). Scope: local commits and checks on this branch; the coordinator owns review, push and delivery.
Decision: #1715 makes a rule narrower. #924 widens a rule that blocks. #1469 adds a finding that blocks.

Cypress (#1715). The finding goes only when each row holds; all else is exactly as on the base.

| Fact | No finding | Finding stays |
| --- | --- | --- |
| The file | a spec with `.cy.` in its name, or in a `cypress` folder | another spec name, also with a `cy.intercept` |
| The change | a label in a statement that starts with `cy.`, in an `it` or `specify` body | a `cy.request`, a task, a locator in a name |
| The reply | `cy.intercept(address, object)` or `cy.intercept(method, address, object)` as a statement of the body before the change, alone or with `.as(…)` | in a hook, a block, after the change, or with a chain of another kind |
| The object | a literal whose own keys are only `statusCode`, `body`, `fixture`, `headers`, `delay`, `log`, with one of the first three | a spy, a handler, a route matcher, a spread, another key |
| The method | none, `POST`, `PUT`, `PATCH`, `DELETE` | `GET` or another |
| The address | one plain string that `ADDRESSES` names for the kind and label, or the pattern for every request | each case that the Playwright table keeps |
| Rest of the file and test | each `intercept` of the body has the form above; each call in the body is a step of Cypress from the list `CY_STEPS` on a `cy` chain, a `findBy…` query, or `expect`; each argument of a step is a plain value or a function written in place, and `cy.visit` gets one plain text; no address, handler or other member is set; the file names no `middleware` and no `overwrite` | any other call, a call with type arguments, a function or value by its name in a step, or one of the rest |

Playwright (#1715, review of the first part). A name counts only where it stands in code, not in a text. In a `Promise.all` list the element that holds the label decides: it must be one chain of calls that starts with `page.`, and the label must be an argument of its last call. A callback, an operator or a call inside another call keeps the finding. A statement with a callback before the label keeps it too, and so does a member such as `other.password`.

WebdriverIO (#924). A bare `$(…)` or `$$(…)` is read only when a statement of the file surely brings a value of `webdriverio` or `@wdio/globals` into it: `import … from` with a name that is no type, or `const`, `let` or `var` with `require(…)` or `await import(…)`. An import with no name, `import type` and a type query do not count, and neither does a comment or a text. It is not read when `$` or `$$` stands anywhere else in the file as more than a plain call, because then the file binds or uses it as another thing, nor when the file names jQuery or cheerio. It is not read inside `.execute(…)`, `.executeAsync(…)`, `.addInitScript(…)` or `.evaluate…(…)`, whose script runs in the page; when such a call gets a function by its name, no bare dollar of the file is read. No other sign counts: a file name, a `browser.` call and a type reference do not say it without doubt. The rest of the selector rule is as for `page.$`.

Codex (#1469). The finding appears only when each row holds.

| Fact | Finding | No finding |
| --- | --- | --- |
| Project entry | exactly one of `url` and `command` | both (the one-file finding), or neither |
| User entry of the same name, in `$CODEX_HOME/config.toml`, else `~/.codex/config.toml` | the other key, and not the project's key | no home folder, no file, a file that cannot be read or parsed, the same key, both, another name |
| Trust, as the real CLI reads it | the user file trusts the project folder, or has no entry for it and trusts the main checkout of its worktree | `untrusted`, no entry, a trusted parent folder only |
| The check runs | as before: a changed MCP file or a whole scan | any other change |

## Acceptance + steps

- [x] Regression: a Cypress change that the test answers itself needed a restore → `tests/test_e2e_answered.py::test_a_cypress_change_that_a_static_reply_answers_needs_no_restore`. The fix changes `.hooks/e2e_answered.py`, `.hooks/e2e_accounts.py`.
- [x] Regression: a bare dollar call of WebdriverIO with a positional selector passed → `tests/test_positional_selector_calls.py::test_a_bare_dollar_of_webdriverio_fails_with_a_position`. The fix changes `.hooks/positional_selectors.py`, `.hooks/real_clock.py`.
- [x] Regression: two Codex configs that join into an entry with two transports passed → `tests/test_codex_mcp_config.py::test_a_transport_from_each_config_is_a_finding`. The fix changes `.hooks/agy_plugins.py`, `.hooks/mcp_sync.py`, `.hooks/whole_project.py`.
- [x] Regression: a locator in a name such as `password`, and an act in a `Promise.all` list, needed a restore though the test answers the change → `tests/test_e2e_answered.py::test_a_locator_with_the_word_of_its_label_and_an_act_in_a_list_need_no_restore`. The fix changes `.hooks/e2e_answered.py`.
- [x] Logic: a locator whose name is a word of its label, and an act in a list, need no restore when the test answers the change → `tests/test_e2e_answered.py::test_a_locator_with_the_word_of_its_label_and_an_act_in_a_list_need_no_restore`
- [x] Logic: an act in a list, or on a name, that is not of the page keeps the finding → `tests/test_e2e_answered.py::test_an_act_in_a_list_or_on_a_name_that_is_not_of_the_page_keeps_the_finding`
- [x] Logic: a Cypress change that a static reply of the same test answers needs no restore → `tests/test_e2e_answered.py::test_a_cypress_change_that_a_static_reply_answers_needs_no_restore`
- [x] Logic: a Cypress change that can reach the service keeps the finding → `tests/test_e2e_answered.py::test_a_cypress_change_that_can_reach_the_service_keeps_the_finding`
- [x] Logic: a step with a value that the test does not show, a set address and a replaced step keep the finding (last reader) → `tests/test_e2e_answered.py::test_a_cypress_step_with_a_value_that_the_test_does_not_show_keeps_the_finding` and `tests/test_e2e_answered.py::test_a_step_that_the_file_replaces_keeps_the_finding`
- [x] Logic: a Cypress reply answers only the change that its address names → `tests/test_e2e_answered.py::test_a_cypress_reply_answers_only_the_change_of_its_address`
- [x] Logic: a bare dollar call with a positional selector is refused in a file that imports WebdriverIO → `tests/test_positional_selector_calls.py::test_a_bare_dollar_of_webdriverio_fails_with_a_position`
- [x] Logic: a bare dollar in any other file or text keeps its result → `tests/test_positional_selector_calls.py::test_a_bare_dollar_with_no_webdriverio_import_passes`
- [x] Logic: a `url` in one Codex config and a `command` in the other is a finding that names both files and the entry → `tests/test_codex_mcp_config.py::test_a_transport_from_each_config_is_a_finding`
- [x] Logic: the finding holds no value of either config → `tests/test_codex_mcp_config.py::test_a_transport_from_each_config_is_a_finding`
- [x] Logic: no user file, an untrusted project and one transport give no finding → `tests/test_codex_mcp_config.py::test_configs_that_codex_can_load_give_no_finding`
- [x] Logic: the user's config is opened only for a changed MCP file and a project entry with one transport → `tests/test_codex_mcp_config.py::test_the_user_config_is_read_only_for_a_project_entry_with_one_transport`
- [x] Logic: the clash with the user's config is never old debt (second reader) → `tests/test_codex_mcp_config.py::test_a_clash_with_the_user_config_is_never_old_debt`
- [x] Logic: no home folder and odd files give no finding (second reader) → `tests/test_codex_mcp_config.py::test_a_machine_with_no_home_folder_gives_no_finding` and `tests/test_codex_mcp_config.py::test_an_odd_file_gives_no_finding`
- [x] Logic: a dollar that the file has from elsewhere, or in a script of the page, is not read (second reader) → `tests/test_positional_selector_calls.py::test_a_dollar_that_the_file_binds_itself_is_not_read_as_webdriverio` and `tests/test_positional_selector_calls.py::test_a_dollar_in_a_script_of_the_page_is_not_read_as_webdriverio`
- [x] Logic: a dollar bound beside a WebdriverIO import is not read (last reader) → `tests/test_positional_selector_calls.py::test_a_dollar_bound_beside_a_webdriverio_import_is_not_read`
- [x] The real Codex CLI and the finding agree on each input of the comparison → N/A — the CLI is no dependency of the tests; Verification gives the inputs and the count.

## Baseline + execution

Result: Passed
Evidence: On the base commit `795021cf1`, `pytest` on the ten test files of the guards that run the changed functions: 430 passed, exit 0. Real tools on that commit: Codex CLI 0.180.0 fails with `url is not supported for stdio` for a trusted project whose entry joins the user's, and no check reports it. Cypress 16.7.0 sends no request for a static reply, and the rule asks for a restore.
Execution: One builder. This plan; then for each issue a commit with its failing tests, and the fix. The coordinator runs the second reader and the review.

## Risks + recovery

- Existing tests that call the changed functions: `tests/test_e2e_answered.py`, `tests/test_e2e_accounts.py`, `tests/test_e2e_cleanup.py`, `tests/test_positional_selectors.py`, `tests/test_positional_selector_calls.py`, `tests/test_real_clock.py`, `tests/test_mcp_sync.py`, `tests/test_codex_mcp_config.py`.
- False pass in the account rule: the check trusts the address and a change method; it cannot see what a button sends.
- False stop that stays in the account rule: a Cypress project with its own `specPattern` for other names; a reply in a hook; a `cy.intercept` with a route matcher object or with type arguments; a spy for another address in the same test; an address with a query; a test with options such as `{ retries: 2 }`; a chain on the reply other than `.as(…)`; a custom command, a helper function or a step outside `CY_STEPS`; a step that gets a name, such as `.type(password)`, or a text with `${…}`; `cy.visit` with options; an act in a `Promise.all` list in extra brackets or with `(page as Page)`.
- False pass in the selector rule: a chained `$('a').$('li:nth-child(2)')`, as on the base; a file that hands `$` on, takes it from `browser`, names jQuery, imports WebdriverIO with no name, or hands a named function to `.execute(…)`; the WebdriverIO `$` with no import, which its runner sets as a global.
- False stop in the selector rule: a jQuery `$` that is a global of the page script and stands outside `.execute(…)`.
- Shared reach: an installed project can get new findings from #924 and #1469 at its next update; the #1469 finding depends on the user's config of the machine. No new-project flow of `release_canary.py` writes such a selector or such an entry.
- Cost: the reader of replies loads only for a finding in a file with a route or an intercept, and reads a file of 300 KB in under 1 second in all but one of ten made-up shapes; the last one, a single `Promise.all` list of 4,000 clicks, takes 14 seconds, nearly all in the older search for changes; the user's config is opened only for a changed MCP file.
- Boundary: no change of `command_guard.py` or of a rule text.
- Recovery: revert the fix commit of the issue; no stored state stays behind.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: Each failing test was red before its fix and passes now. On `develop` at `3519891d8`: the 160 test files that name a changed module gave 7,646 passed and 10 failed, and the same 10 fail on plain `develop` on this machine. Red replay: 11 candidates, `order: None`, `bad: 0`. Hook cost for session, Stop and guard: "counts head <= base: yes; CPU difference inside the control band: yes". For pre-push there is no verdict, because the security gate of its sample project fails on this machine on the base too. Static at Complete passes. The `rest` shard passes but for source-freshness, whose registry this machine cannot reach. The types gate also passes for macOS.
Real tools: Codex CLI 0.180.0 and the finding agree on 19 of 21 configs; the two others join `url` with `args` or `env`, which Codex also refuses and this change does not read. Cypress 16.7.0 and the rule agree on 19 of 25 specs. In five the rule keeps a finding that no request needs: a later spy, a reply in a hook, a route matcher, and two specs that Cypress itself failed. In one the rule drops a finding while the request is sent: a `POST` reply for a button that sends `PUT`.
Not checked: the real Cypress and Codex runs were made before the repairs after the second reader; the repairs of that reader only keep more findings in the account rule and give fewer in the two others; the later rows for `Promise.all` and for a name drop findings and were checked with tests alone. No installed project with Cypress or WebdriverIO was scanned.
E2E: N/A — no user journey; the checks run whole in the named tests.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: Escaped bugs on the base branch: a Cypress reply asked for a restore → `tests/test_e2e_answered.py::test_a_cypress_change_that_a_static_reply_answers_needs_no_restore`; a bare dollar call and a join of two Codex configs passed → `tests/test_positional_selector_calls.py::test_a_bare_dollar_of_webdriverio_fails_with_a_position` and `tests/test_codex_mcp_config.py::test_a_transport_from_each_config_is_a_finding`.

Delivery target: Merge
Delivery: Pending — required remote proof.
