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
- #924, Cypress `contains()` selector arguments: Later — coordinator — Authority: "Keep external or unsupported acceptance gaps explicit." (AGENTS.override.md) Partially known options objects still gave false findings, so this call family and its tests were removed.
- #924, dollar selector calls: Later — coordinator — Authority: "Keep external or unsupported acceptance gaps explicit." (AGENTS.override.md) Helper parameters can shadow WebdriverIO sessions and gave false findings, so this family and its tests were removed. The removal also defers direct dollar calls on Playwright and Puppeteer pages and on Cypress.
- #924, XPath strategy aliases: Later — coordinator — Authority: "Keep external or unsupported acceptance gaps explicit." (AGENTS.override.md) Python strategy aliases, relative JavaScript XPath with a string strategy, and Selenium strategies followed by an inline comment remain outside the matched forms.
- `AGENTS.override.md:17`, hook-entry work budget (`hook_work.py`): In scope — Hook-entry work budget passes `hook_work.py` (`counts head <= base: yes`)

## Repository context

Owners: `.hooks/real_clock.py` shares the test-file pass with `wait_hits` and loads `.hooks/positional_selectors.py` when a test has a positional marker and a selector call hint, or a coordinate click hint. The rule uses the existing whole-project and debt checks.
Same cause: N/A — new static test-hygiene check extending `#924`; fixed-time waits already live in `.hooks/real_clock.py`.
Single source: All UI/E2E test detection (`ui_test`) and comment/literal span scanning (`hidden_spans`, `covered`) stay in `.hooks/real_clock.py`.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — active `/goal` Phase 1 mandate to fix all open Hard Eng issues before Phase 2.

Decision: Scan selector literals passed to browser and DOM APIs such as `locator`, `querySelector`, `find_element`, `cy.get`, and `document.evaluate`. Skip non-selector engines and quoted attribute values. Report the lines that contain positional selectors or coordinates, excluding comment-only lines so debt does not hide changed coordinates.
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
Review declined: .hooks/positional_selectors.py:464 Cypress signed local amounts :: The Cypress contains family moved to Later because it produced false findings.
Review declined: .hooks/positional_selector_js.py:467 .hooks/positional_selector_js.py:496 Aliased WebdriverIO factory imports :: The dollar selector family moved to Later because it produced false findings.
Review declined: .hooks/positional_selectors.py:72 .hooks/real_clock.py:90 Direct Playwright, Puppeteer, and Cypress dollar calls :: The dollar selector family moved to Later after false findings. This includes direct calls as well as aliases.
Review declined: .hooks/real_clock.py:624 Final Selenium XPath strategy followed by an inline comment :: This is a missed form of the XPath prefilter and remains in the Later row.
Review declined: .hooks/real_clock.py:615 .hooks/positional_selectors.py:419 Imported `XPATH` constant in a JavaScript `findElement` call :: The hit is a real indexed XPath, so the result is correct. The case needs a shared helper constant, which is rare. The Later row stays.
Review declined: tests/test_positional_selectors.py:163 Exact uppercase XPath text in the lazy-import test :: The fixture covers uppercase XPath as displayed prose. Exact quoted text remains a test coverage gap outside the removal.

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
Final-head review: The review of `bf02f5fc8` reproduced two new false findings. A nested Cypress options spread kept obsolete content. A fixture parameter shadowed a WebdriverIO session. Cypress `contains()` and WebdriverIO dollar matching moved to Later, including their dedicated tests. The remaining tests cover Cypress `cy.get()`, CSS position, indexed XPath, hashed CSS modules, coordinate clicks, and debt reporting.
Removal proof: Both reproductions returned no findings on `77a70bbac`. All 46 direct tests and all 127 focused tests passed. Ruff format, lint, complexity and annotations, Pyrefly, Semgrep performance, and hot paths passed. All four hook entries met work-count and CPU limits against `774782127`, with Stop measured separately on a temporary clone with a real change.
Removal review: A fresh Codex session reviewed `ff7d22f39`. It reported no new false findings. The two missed forms and the test coverage gap are recorded above.
Delivery rebase: Develop moved three times during delivery. Each rebase conflicted only in the first-party module list in `pyproject.toml`; it keeps every develop entry and adds `positional_selectors`. The stale entry for the removed JavaScript module went into the commit that removed that module. On develop `ad4623b81`, 143 focused tests passed in tests for selectors, real clock, dead code and greenfield, each run with its own base temp folder. Complete and Semgrep performance rules on the two changed hook files also passed there. The last rebase onto `a0e6c4317` added only develop's own files; the same focused tests and Complete ran again on it.
Delivery hook measurement: Against `ad4623b81`, pre-push, session and guard read "counts head <= base: yes" with CPU inside the control band. Stop read the same on a temporary clone with a real change. Its first CPU reading on an earlier head was noisy, and a four-pass rerun passed.
Delivery review: A fresh Codex review of `26a345460` found one real indexed XPath hit in a rare JavaScript form, declined above. A review of the rebased head `9d47d034e` was clean.
E2E: N/A — static Python check over test source text.
Real service: N/A — no external service called.
AI calls: N/A — no AI calls.
Retro: Real-project calibration caught BEM classes and inline CSS fixtures. Review reproduced false findings that survived the Cypress and WebdriverIO binding fixes. Both unreliable call families were removed, and both reproductions now pass.

Delivery target: Merge
Delivery: Pending — required remote proof.
