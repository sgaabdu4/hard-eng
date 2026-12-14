# Refuse positional selectors in UI and E2E tests (#924)

Status: Complete

## Outcome + scope

Extend the UI/E2E test static check in `.hooks/real_clock.py` to refuse positional selectors in UI and E2E test files: `:nth-child(...)` and `:nth-of-type(...)`, indexed XPath expressions (`xpath=...[n]`, `//tag[n]`, `(//tag)[n]`), hashed CSS-module class names (`.Name_part__<hash>` and Vite `._name_<hash>_<line>`), and coordinate clicks (`mouse.click(x, y)` in JS/TS/Python and Flutter `tapAt(Offset(...))`). Non-goals: changing fixed-time wait or real-clock rules, refusing semantic BEM class names (`.block__element`), refusing CSS rule blocks in `<style>` fixtures, or touching production source files.
Journeys: N/A — static test-hygiene check in `real_clock.py`, no user-facing app UI.

## Sources + coverage

Sources: GitHub issue #924 (body and the 9 Dec 2026 comment naming the four positional-selector forms, error wording, and real-project proof requirement), read in full.
Reviewer: N/A — single narrow source (one issue comment extending an existing check in `.hooks/real_clock.py`); independent review checks the full diff.
Deliverables: None

- #924 comment, refuse `nth-child` and `nth-of-type` selectors in UI/E2E tests: In scope — `:nth-child` and `:nth-of-type` in UI/E2E test selector strings fail while CSS `<style>` rule blocks and non-UI tests pass
- #924 comment, refuse indexed XPath selectors in UI/E2E tests: In scope — Indexed XPath fails while URLs and unindexed XPath pass
- #924 comment, refuse hashed CSS-module class names in UI/E2E tests: In scope — Hashed CSS-module selectors fail while BEM class names and dotted property chains pass
- #924 comment, refuse coordinate clicks (`mouse.click(x, y)` and Flutter `tapAt(Offset(...))`): In scope — Coordinate clicks (`mouse.click(x, y)` and Flutter `tapAt(Offset(...))`) fail while comments, strings, and semantic finders pass
- #924 comment, error wording naming stable replacements: In scope — Error wording names the line, kind, and stable replacements and integrates through `whole_blocks` with debt filtering
- #924 comment, prove the check on three real installed projects before refusing: In scope — Real-project verification across three installed projects confirms real hits and zero false positives
- #924, Cypress two-argument calls with imported or unresolved content: Later — coordinator — Authority: "Keep external or unsupported acceptance gaps explicit." (AGENTS.override.md) The remaining forms include bracket access, arithmetic in declarations, loop labels, destructured defaults, and typed parameters.
- #924, Selenium strategy aliases and namespaced WebdriverIO factories: Later — coordinator — Authority: "Keep external or unsupported acceptance gaps explicit." (AGENTS.override.md) These aliases can miss a finding.
- #924, additional missed forms from closing review: Later — coordinator — Authority: "Keep external or unsupported acceptance gaps explicit." (AGENTS.override.md) Relative JavaScript XPath with a string strategy, Cypress arithmetic with two variables, and array or quoted-key destructuring remain outside the matched forms.
- `AGENTS.override.md:17`, hook-entry work budget (`hook_work.py`): In scope — Hook-entry work budget passes `hook_work.py` (`counts head <= base: yes`)

## Repository context

Owners: `.hooks/real_clock.py` (`real_clock_kinds`, `positional_selector_hits`, `ui_test`, `hidden_spans`, `covered`) shares the single test-file pass with `wait_hits` and lazily imports `.hooks/positional_selectors.py` only when a test file matches both a positional-selector value mark (`:nth-`, `xpath=`, `__`, `._`, or `[` with quoted/parenthesized `//`, unquoted `XPATH`, `By.xpath`, `document.evaluate`, or Python `"xpath"`/`'xpath'`) and a selector call hint (or `mouse`+`click` / `tapAt`+`Offset`), already wired into `.hooks/whole_project.py::whole_kinds` and debt-filtered by `.hooks/debt_rules.py::recorded_rules`. JS/TS scope and binding resolution lives in `.hooks/positional_selector_js.py` and loads lazily only for calls that need binding resolution (`$`/`$$` or two-argument `cy.contains` expressions). Adding the lazy modules requires zero changes to `whole_project.py`, zero new module-level regexes in `real_clock.py`, and never imports `positional_selectors.py` on clean locator tests with `[data-xpath]`, `"XPATH"` text, `page.evaluate(...)`, and `//` comments.
Same cause: N/A — new static test-hygiene check extending `#924`; fixed-time waits already live in `.hooks/real_clock.py`.
Single source: All UI/E2E test detection (`ui_test`) and comment/literal span scanning (`hidden_spans`, `covered`) stay in `.hooks/real_clock.py`.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — active `/goal` Phase 1 mandate to fix all open Hard Eng issues before Phase 2.

Decision: Narrow positional-selector string scanning to direct string, template, raw, and f-string arguments of standard browser/DOM/E2E selector calls (`locator`, `frameLocator`, `frame_locator`, `querySelector`, `querySelectorAll`, `query_selector`, `query_selector_all`, `waitForSelector`, `wait_for_selector`, `find_element`/`find_elements`/`findElement`/`findElements` with CSS/XPath/class strategies, `By.css`/`By.xpath`/`By.className`, `cy.get`, value-resolved two-arg content `cy.contains`, `document.evaluate`, single-arg string `click`/`hover`, call-site-classified `$`/`$$` and chained `.$()`/`.$$()` including `for` loop scoping and standalone WebdriverIO sessions, plus `closest`/`matches`/`find` in JS/TS UI tests). Skip `text=`/`role=`/`label=`/`id=`/`data-testid=` engine segments when splitting `>>` chains, blank quoted values before matching `:nth-*`, `XPATH_HEAD`+`NUMERIC_PREDICATE`, and Webpack/Vite hashed CSS-module classes (supporting underscores inside local names and compound selectors). Require two coordinate arguments on `mouse.click(x, y)` (so semantic 0-arg `mouse.click()` passes while fixture `tab.mouse.click(120, 45)` fails) and report each multiline selector and coordinate line with comments blanked via `.hooks/source_scan.py::blank_spans` and line breaks preserved so comment-only edits do not trigger debt while coordinate edits cannot hide behind debt. Tokenize Python files once per matching file and keep regexes in lazily imported `.hooks/positional_selectors.py` and `.hooks/positional_selector_js.py` so `real_clock.py` adds zero import-time regexes and clean locator tests with `[data-xpath]`, `"XPATH"` text, `page.evaluate(...)`, and `//` comments never load them.
Review declined: .hooks/real_clock.py:627 :: `document.evaluate` is itself an explicit DOM XPath call, so loading `.hooks/positional_selectors.py` during full `check` for a file containing `document.evaluate` and `[` is intentional and adds zero work to clean Playwright tests using `page.locator` and `page.evaluate`.
Review declined: .hooks/real_clock.py:625 .hooks/real_clock.py:651 .hooks/ship_actions.py:539 features/positional-selectors/PLAN.md:47 :: `AGENTS.override.md:17` defines the hook work budget by `hook_work.py` (`session`, `guard`, `stop`, and `pre-push` on an installed project, all passing `counts head <= base: yes`). When `pre-push` falls back to a full `check` without a saved pass, `whole_blocks` intentionally runs the `#924` positional-selector check alongside `clock_hits` and `wait_hits`; `.hooks/real_clock.py` keeps zero added module-level regexes, shares one `names` pass, and imports `.hooks/positional_selectors.py` lazily only on trigger substrings.
Review declined: tests/test_ui_chosen_row.py:250 :: `plain_step` is an internal Hard Eng CLI helper in Hard Eng's own test suite, not a browser/DOM/Playwright/Cypress/Selenium/Flutter selector API; scanning arbitrary helper arguments would bring back non-selector false positives. Standard browser/DOM selector calls in fixture-only tests are checked without needing a direct UI import.
Review declined: .hooks/positional_selectors.py:468 tests/test_positional_selectors.py:176 imported Cypress content :: Unknown two-argument Cypress calls can use the first argument as literal content and an imported object as options. The check now covers local labels and arithmetic, and the negative fixture imports its options. Resolving the type of an imported argument is deferred.
Review declined: .hooks/positional_selectors.py:72 .hooks/positional_selector_js.py:27 duplicated member pattern :: Both expressions recognize the same tokens. Moving the pattern changes structure alone.
Review declined: .hooks/real_clock.py:628 .hooks/positional_selectors.py:436 Selenium strategy alias :: The check covers the common forms. This form is rare. The Later row stays.
Review declined: .hooks/positional_selector_js.py:431 .hooks/positional_selector_js.py:424 Cypress arithmetic assigned to a variable :: The check covers the common forms. This form is rare. The Later row stays.
Review declined: .hooks/positional_selectors.py:468 .hooks/positional_selector_js.py:324 Cypress bracket notation for fixture properties :: The check covers the common forms. This form is rare. The Later row stays.
Review declined: .hooks/positional_selector_js.py:261 Cypress labels from loop bindings :: The check covers the common forms. This form is rare. The Later row stays.
Review declined: .hooks/positional_selector_js.py:310 .hooks/positional_selector_js.py:308 Cypress labels from destructured defaults :: The check covers the common forms. This form is rare. The Later row stays.
Review declined: .hooks/positional_selector_js.py:521 .hooks/positional_selector_js.py:507 Cypress labels from typed helper parameters :: The check covers the common forms. This form is rare. The Later row stays.
Review declined: .hooks/positional_selector_js.py:497 .hooks/positional_selector_js.py:490 Namespaced WebdriverIO factories :: The check covers the common forms. This form is rare. The Later row stays.

## Acceptance + steps

- [x] Logic: `:nth-child` and `:nth-of-type` in UI/E2E test selector strings fail while CSS `<style>` rule blocks and non-UI tests pass → `tests/test_positional_selectors.py::test_nth_selectors_fail_in_ui_tests_and_pass_in_css_blocks_or_unit_tests`
- [x] Logic: Indexed XPath fails while URLs and unindexed XPath pass → `tests/test_positional_selectors.py::test_indexed_xpath_fails_and_urls_or_unindexed_xpath_pass`
- [x] Logic: Hashed CSS-module selectors fail while BEM class names and dotted property chains pass → `tests/test_positional_selectors.py::test_hashed_css_module_selectors_fail_and_bem_classes_pass`
- [x] Logic: Coordinate clicks (`mouse.click(x, y)` and Flutter `tapAt(Offset(...))`) fail while comments, strings, and semantic finders pass → `tests/test_positional_selectors.py::test_coordinate_clicks_fail_and_semantic_locators_pass`
- [x] Logic: Error wording names the line, kind, and stable replacements and integrates through `whole_blocks` with debt filtering → `tests/test_positional_selectors.py::test_whole_blocks_formats_positional_selector_findings_and_respects_debt`
- [x] Logic: Real-project verification across three installed projects confirms real hits and zero false positives → N/A — measured on three local installed repositories without naming private projects
- [x] Logic: Hook-entry work budget passes `hook_work.py` (`counts head <= base: yes`) → N/A — measured with `hook_work.py --base origin/develop` on an installed project (`counts head <= base: yes` on all entries); `real_clock.py` shares the single `names` loop, adds zero module-level regexes, and imports `positional_selectors.py` lazily only on matching trigger substrings

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`1aa153235`), `tests/test_real_clock.py` and `tests/test_real_clock_messages.py` pass and `.hooks/real_clock.py` checks only real-clock reads and fixed-time waits with no positional-selector rule.
Execution: Single branch `fix/positional-selectors-924` from `origin/develop` (`1aa153235`), rebased onto `origin/develop` (`774782127`). The rebase retained the new first-party entries on develop and added both selector modules.

## Risks + recovery

A positional selector rule can flag valid BEM classes or inline CSS fixtures. Match the supported CSS module name shapes only in selector arguments, and check the results across three installed projects.

## ux_reference

N/A — no visual or screen changes; static test-file check only.

## Verification

Result: Passed
Evidence: The original five selector tests failed before implementation. Seven review regressions failed at `8eb9697f7`. On `0951854b4`, 133 focused tests passed, including all eleven selector cases and the fixed-wait and whole-project caller tests. Ruff format, lint, complexity and annotations, Pyrefly, Semgrep performance, and hot paths passed. A scan of 550 tracked Hard Eng test files found no positional selectors. A read-only scan of 353 test files in three distinct installed repositories found two genuine `nth-child` selectors. The scaffold and greenfield canary flows contain no matching calls. The brownfield flow already runs `adopt`. The local `check --base origin/develop --plan-stage Complete` passed after the plan authority citation was corrected.
Hook measurement: Against develop `4fd4182bf`, the installed-project case passed the work-count limit for pre-push, session and guard. Pre-push and session passed the CPU comparison. The original Stop case was idle. A temporary clone with the project's latest real change passed both Stop limits. The first Guard run exceeded the CPU band by less than 2 ms. The three-run Guard comparison against the same base passed both limits.
Rebased proof: The 54 direct positional-selector, fixed-wait and real-clock tests passed on `02371a908`. Ruff format, lint, complexity and annotations, Pyrefly, Semgrep performance and hot paths passed. Both false-positive fixtures agree with JavaScript runtime behavior.
Review: The review of `0951854b4` reproduced nine findings. Both false-positive tests failed before the fix at `66cbf1cd7`. The fix preserves unknown Cypress overrides and keeps a local `attach()` result out of WebdriverIO selector bindings. The coordinator declined seven missed forms, which remain in the Later rows.
Closing review: A fresh Codex session reviewed `a66366bc3` after Claude and Antigravity returned early. Four regression tests reproduced false findings from unknown Cypress spreads and shorthand, local WebdriverIO-like helpers, and shadowed session variables. The closing fixes invalidate overwritten Cypress properties and require an imported WebdriverIO factory with the nearest local session binding. The coordinator ended review rounds after these fixes.
Closing-fix proof: On code revision `026cdce68`, 139 focused tests passed, including all 17 selector tests. Ruff format, lint, complexity and annotations, Pyrefly, Semgrep performance, hot paths, and local Complete passed on the rebase onto `774782127`. All four closing fixtures also matched JavaScript runtime behavior.
Closing-fix hook measurement: Against `774782127`, pre-push, session, stop, and guard met the work-count and CPU limits. Stop used a temporary clone with a real project change. The first guard CPU result exceeded the control band, and an isolated three-run comparison passed. Native pre-push separately refused delivery because the closing fixes have no independent review record.
E2E: N/A — static Python check over test source text.
Real service: N/A — no external service called.
AI calls: N/A — no AI calls.
Retro: (1) Real-project calibration before implementation caught BEM `.block__element` classes (325 hits on one installed project) and inline `<style>` fixtures, preventing false positives on the first pass. (2) No escaped bug — new check extending `#924`.

Delivery target: Merge
Delivery: Pending — required remote proof.
