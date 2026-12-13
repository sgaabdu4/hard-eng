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

Owners: `.hooks/real_clock.py` (`real_clock_kinds`, `ui_test`, `hidden_spans`, `covered`), already wired into `.hooks/whole_project.py::whole_kinds` and debt-filtered by `.hooks/debt_rules.py::recorded_rules`. Adding `positional_selector_hits` directly inside `real_clock.py` requires zero changes to `whole_project.py` and zero imports in Stop, pre-push, session, or guard hooks.
Same cause: N/A — new static test-hygiene check extending `#924`; fixed-time waits already live in `.hooks/real_clock.py`.
Single source: All UI/E2E test detection (`ui_test`) and comment/literal span scanning (`hidden_spans`, `covered`) stay in `.hooks/real_clock.py`.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — active `/goal` Phase 1 mandate to fix all open Hard Eng issues before Phase 2.

Decision: Gate positional-selector checks on `ui_test(kind, name, text)` (plus `is_e2e_test(name)`), matching `wait_hits`. Ignore string literals containing `{` or `}` so inline CSS stylesheet fixtures (such as `<style>td:nth-child(2){padding:2px}</style>`) pass. Require a digit in the hash suffix of CSS-module class selectors anchored at selector boundaries (`^|[\s>+~,(]`) so BEM class names (`.block__element`) and dotted property chains (`a.b__c_1`) pass. Require `(?<!:)` before `//` in XPath detection so `https://...` URLs with brackets pass.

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
Evidence: All 5 tests in `tests/test_positional_selectors.py` failed red at `eb3a23503` before the fix and 46/46 tests pass across `tests/test_positional_selectors.py`, `tests/test_real_clock.py`, and `tests/test_real_clock_messages.py` after the fix. Proved across Hard Eng (834 files: 0 hits) and three real installed projects spanning Python/JS/TS and Flutter/Dart (194 files: 0 hits; 739 files: 5 real hits — 2 `nth-child`, 3 indexed XPath, 0 false positives across 325 BEM class names; 1,025 Flutter/Dart files: 0 hits). `real_clock.py` is lazily imported only in `whole_project.py` (never in Stop, pre-push, session, or guard hooks), confirmed by `hook_work.py --base origin/develop` on an installed project (`counts head <= base: yes`).
E2E: N/A — static Python check over test source text.
Real service: N/A — no external service called.
AI calls: N/A — no AI calls.
Retro: (1) Real-project calibration before implementation caught BEM `.block__element` classes (325 hits on one installed project) and inline `<style>` fixtures, preventing false positives on the first pass. (2) No escaped bug — new check extending `#924`.

Delivery target: Merge
Delivery: Pending — required remote proof.
