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
- `AGENTS.override.md:17`, zero added hook work: In scope — No added hook work

## Repository context

Owners: `.hooks/real_clock.py` (`real_clock_kinds`, `positional_selector_hits`, `ui_test`, `hidden_spans`, `covered`) lazily imports `.hooks/positional_selectors.py` only when a test file matches both a selector trigger and call hint (or coordinate click trigger), already wired into `.hooks/whole_project.py::whole_kinds` and debt-filtered by `.hooks/debt_rules.py::recorded_rules`. Adding the lazy module requires zero changes to `whole_project.py`, zero new module-level regexes in `real_clock.py`, and zero extra work on non-matching test files even when local pre-push reaches `whole_blocks`.
Same cause: N/A — new static test-hygiene check extending `#924`; fixed-time waits already live in `.hooks/real_clock.py`.
Single source: All UI/E2E test detection (`ui_test`) and comment/literal span scanning (`hidden_spans`, `covered`) stay in `.hooks/real_clock.py`.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — active `/goal` Phase 1 mandate to fix all open Hard Eng issues before Phase 2.

Decision: Narrow positional-selector string scanning to direct string, template, raw, and f-string arguments of standard browser/DOM/E2E selector calls (`locator`, `frameLocator`, `frame_locator`, `querySelector`, `querySelectorAll`, `query_selector`, `query_selector_all`, `waitForSelector`, `wait_for_selector`, `find_element`, `find_elements`, `findElement`, `findElements`, `cssSelector`, `xpath`, `cy.get`, `cy.find`, plus `closest`/`matches`/`find`/`$`/`$$` in JS/TS UI tests) so fixture-driven tests without direct imports (such as pytest-playwright `page` fixtures and Dart `web.document.querySelector`) are checked while non-selector calls (`fill`, `goto`), options (`hasText`, `has_text`), and `<style>` fixtures pass. Blank quoted values inside selector arguments before matching multiline indexed XPath and Webpack/Vite hashed CSS-module class tokens (including compound selectors). Match both dotted and destructured `mouse.click(` and Flutter `tapAt(Offset(`, reporting the `.click(` / `Offset(` line so edits on continuation lines cannot hide behind recorded receiver-line debt. Keep positional-selector regexes in lazily imported `.hooks/positional_selectors.py` so `real_clock.py` adds zero import-time regexes when local pre-push reaches `whole_blocks`.
Review declined: `tests/test_ui_chosen_row.py:250` — `plain_step` is an internal Hard Eng CLI helper in Hard Eng's own test suite, not a browser/DOM/Playwright/Cypress/Selenium/Flutter selector API; scanning arbitrary helper arguments would bring back non-selector false positives. Standard browser/DOM selector calls in fixture-only tests are checked without needing a direct UI import.

## Acceptance + steps

- [x] Logic: `:nth-child` and `:nth-of-type` in UI/E2E test selector strings fail while CSS `<style>` rule blocks and non-UI tests pass → `tests/test_positional_selectors.py::test_nth_selectors_fail_in_ui_tests_and_pass_in_css_blocks_or_unit_tests`
- [x] Logic: Indexed XPath fails while URLs and unindexed XPath pass → `tests/test_positional_selectors.py::test_indexed_xpath_fails_and_urls_or_unindexed_xpath_pass`
- [x] Logic: Hashed CSS-module selectors fail while BEM class names and dotted property chains pass → `tests/test_positional_selectors.py::test_hashed_css_module_selectors_fail_and_bem_classes_pass`
- [x] Logic: Coordinate clicks (`mouse.click(x, y)` and Flutter `tapAt(Offset(...))`) fail while comments, strings, and semantic finders pass → `tests/test_positional_selectors.py::test_coordinate_clicks_fail_and_semantic_locators_pass`
- [x] Logic: Error wording names the line, kind, and stable replacements and integrates through `whole_blocks` with debt filtering → `tests/test_positional_selectors.py::test_whole_blocks_formats_positional_selector_findings_and_respects_debt`
- [x] Logic: Real-project verification across three installed projects confirms real hits and zero false positives → N/A — measured on three local installed repositories without naming private projects
- [x] Logic: No added hook work → N/A — measured with `hook_work.py --base origin/develop` on an installed project (`counts head <= base: yes`)

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`1aa153235`), `tests/test_real_clock.py` and `tests/test_real_clock_messages.py` pass and `.hooks/real_clock.py` checks only real-clock reads and fixed-time waits with no positional-selector rule.
Execution: Single branch `fix/positional-selectors-924` from `origin/develop` (`1aa153235`).

## Risks + recovery

A positional selector rule flags valid BEM classes or inline CSS fixtures → require a hash digit at selector boundaries for CSS-module classes, skip `{`/`}` strings, and verify across three real installed projects before completion.

## ux_reference

N/A — no visual or screen changes; static test-file check only.

## Verification

Result: Passed
Evidence: All 5 tests in `tests/test_positional_selectors.py` failed red at `eb3a23503` (and round-1 regression additions failed red at `04b9eb071`) before the fix; 46/46 tests pass across `tests/test_positional_selectors.py`, `tests/test_real_clock.py`, and `tests/test_real_clock_messages.py` after the fix. Proved across Hard Eng (3,888 files: 0 hits) and five real installed repositories (0 false positives across 3,907 files; every reported hit is a real `nth-child` or indexed XPath selector). `.hooks/real_clock.py` adds zero module-level regexes and imports `.hooks/positional_selectors.py` only when a test file contains matching selector or coordinate-click substrings; `hook_work.py --base origin/develop` on an installed project passes (`counts head <= base: yes`).
E2E: N/A — static Python check over test source text.
Real service: N/A — no external service called.
AI calls: N/A — no AI calls.
Retro: (1) Real-project calibration before implementation caught BEM `.block__element` classes (325 hits on one installed project) and inline `<style>` fixtures, preventing false positives on the first pass. (2) No escaped bug — new check extending `#924`.

Delivery target: Merge
Delivery: Pending — required remote proof.
