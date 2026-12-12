# Measure nine page faults that code can see

Status: Complete

## Outcome + scope

Several design faults that code can measure on a rendered page had no check, so an agent could ship them and only a person or a model look noticed (#1188). Now `browser measure` reports nine of them as findings, with no model call: a heading nearer the group above than its own content, text covered by another element, content stuck hidden, a clipped menu or popover, a line too long, text touching the page edge, a card inside a card, a broken image, and a header action row nearer the next block than its own heading. DESIGN.md can name the block gap as `spacing.block` and the line measure as `layout.measure`. Non-goals: taste rules such as fonts and palettes, which stay with DESIGN.md; loading and empty states (#1201).
Journeys: N/A — no product user journey; these are agent tool commands and page measures.

## Sources + coverage

Sources: hard-eng issue #1188, read in full; its owner comment of 12 Dec 2026 (the header action row), read in full; coordinator message 4 (the action-row rule), copied word for word into the scratch messages file, read in full; coordinator message 5 (#1184 then #1188 on one branch, then the review, Complete, hook work and one PR), copied word for word into the same file, read in full; the coordinator's shared builder rules of 12 Dec 2026, read in full
Reviewer: a second reader (a separate agent) read only the five sources and this plan, in one round: 6 source items with no row, 7 rows with a wrong status or line, 2 acceptance lines with no source, 5 contradicted claims, 0 private names, 4 Proposal rows that narrowed a source without saying so. Fixed: rows for no model call, the static checks, hook work, the delivery steps and the report; equal gaps now fail, as the issue says; the block gap token is the `spacing.block` key of the spacing scale; the real-project line asks for no false finding; the owner's loading case is the action-row fixture; each narrowing Proposal says what it narrows; the `layout` key check with no source was dropped; the 1000-line limit row names its gate; the Sources line says how the messages were kept. Declined: none.
Deliverables: None

- #1188 Problem, each fix is a yes/no measurement in the browser with no model call: In scope — Logic: no model call, and no font, colour or palette rule is added
- #1188 Mechanism 1, a heading closer to the previous group than to its own content, the gap above not larger than the gap below: In scope — A heading whose gap above is not larger than its gap below fails; a heading after a smaller label, the first heading of its block and a heading followed by a heading pass
- #1188 Mechanism 2, text whose centre `elementFromPoint` does not reach: In scope — Text that another painted element covers fails; a label that takes no pointer and a link overlay with no paint pass
- #1188 Mechanism 3, an element in the main region still at `opacity: 0` or `visibility: hidden` after the page settles, with no control that opens it: In scope — Text in the first screen of the main region that stays at no opacity or hidden fails; a control, a panel that a control names, a row action shown on hover and a slide beside a shown slide pass
- #1188 Mechanism 4, an open menu or popover cut by an ancestor whose overflow is not visible, or by the viewport: In scope — An open menu that a card or the window cuts fails; a menu that scrolls inside its own box passes
- #1188 Mechanism 5, a paragraph line longer than the DESIGN.md measure, or 80 characters when DESIGN.md names none: In scope — A paragraph whose lines hold more characters than `layout.measure`, or 80, fails; a narrow paragraph and a table cell pass
- #1188 Mechanism 6, a text block that starts at the viewport edge with no padding: In scope — Text whose line touches the left or right edge of the window fails; a full-width band with padded text passes
- #1188 Mechanism 7, a bordered or shadowed box with a radius inside another one: In scope — A bordered rounded box that holds a heading or two text parts inside another fails; an input, a button, a chip, a picture and a window frame around a preview inside a card pass
- #1188 Mechanism 8, an `img` whose load failed or whose source is empty: In scope — An image whose load failed or that has no source fails; a lazy image not yet loaded and an SVG with only a view box pass
- #1188 owner comment and coordinator message 4, a header action row between a heading and the next block sits nearer its own heading than the next block, and its gap to the next block is at least the DESIGN.md block gap token: In scope — The owner's loading list page, a title, a 12 px gap, a button row, a 4 px gap and a card of skeleton rows, fails; a row under the block gap token `spacing.block` fails; a row nearer its heading with a gap of at least the token passes
- #1188 Mechanism, each rule with a failing fixture and one near miss: In scope — Logic: each rule has a failing fixture and a near miss in the real browser
- #1188 Proof needed, real projects show no false finding on merged screens: In scope — Real projects: merged screens measured, with the count of findings per rule and no false finding
- #1188 taste rules stay with DESIGN.md: In scope — Logic: no model call, and no font, colour or palette rule is added
- #1188 owner comment, the same rules on loading and empty states (#1201): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); #1201 is its own issue; the owner's loading case itself is the action-row fixture
- Coordinator message 5 and the shared builder rules, one PR with #1184 under 100 commits, review, Complete, hook work, a rebase when develop moves, PR text with a before and after, PR into develop, head to the coordinator, no merge or watch, and a report of fixed and partial issues: In scope — Delivery: one PR with #1184 under 100 commits after the review, the Complete check and hook work, rebased on develop, PR text passed, head sent to the coordinator, not merged or watched
- Shared builder rules, ruff, ruff format, pyrefly and Semgrep `performance.yaml` on changed files, new `.hooks` modules in `known_first_party`, rule text readers, `tests/test_skill_links.py` and `biome ci .agents/skills` after a skill edit, and hook work at counts head <= base: yes: In scope — Logic: the static checks, the rule text readers and hook work at counts head <= base: yes
- Repository gate HE-FILE-LENGTH, `ui_measure.py` is at its 1000-line limit: In scope — Limits: the rules in a new module `.hooks/ui_faults.py` joined through `ui_shape`, and the view rules in `.hooks/ui_view.py`
- DESIGN.md names no block gap token or measure today: Proposal — the owner's block gap token is the `block` key of the `spacing:` scale and the measure is `layout.measure` (characters); this narrows the owner's rule, since a project without `spacing.block` keeps only the nearer-its-heading clause, and the issue's 80 characters apply without `layout.measure`, so an update blocks no project for a missing key; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Hidden content outside the first screen or beside a shown twin: Proposal — this narrows #1188 Mechanism 3 to the first screen, since content below it may wait for a scroll to appear, and skips a hidden element beside a shown one of the same kind (slides, tabs), since a control swaps them; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- A cover with no paint: Proposal — this narrows #1188 Mechanism 2, which counts any other element at the centre: a hit element counts as a cover only when it paints a background, a border or a picture, so a stretched link overlay is no finding, and text that takes no pointer is skipped, since the test cannot reach it; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- What a card is: Proposal — this narrows #1188 Mechanism 7, which counts any bordered or shadowed box with a radius: a card holds a heading or two text parts, and controls, pictures, code blocks and status boxes are not cards, so an input or a chip in a card is no finding; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- A heading after a smaller label: Proposal — this narrows #1188 Mechanism 1: a label in smaller text than the content under the heading (an eyebrow), on one line or more, belongs to the heading, so it is not the previous group; a real project's eyebrow wraps to two lines at 390 px; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Content in a preview: Proposal — this narrows each layout rule of #1188 (heading gap, action row, long line, edge text, nested card): content that takes no pointer, is inert, or is marked hidden or as an image is a picture of a screen, so it is skipped, and its text does not make a box a card; a real project draws its app inside such a preview, and 132 nested-card findings came from it; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)

## Repository context

Owners: `.hooks/ui_faults.py` (new): the page script of seven rules (heading gap, stuck hidden, long line, edge text, nested card, broken image, action row) and their owner names, run in the shared element pass of `ui_shape.geometry_script`. `.hooks/ui_view.py`: the covered-text and clipped-menu rules, which reuse its clipping-box and cover pass. `.hooks/ui_shape.py`: joins the rule names. `.hooks/ui_scale.py`: `design_scale` reads `spacing.block` and `layout.measure`. `.hooks/capture_fresh.py`: `TAKING_FILES` names `ui_faults.py`. `.agents/skills/he/templates/DESIGN.md`: names the two optional keys.
Same cause: every rendered-page rule lives in one of the `ui_shape` families or the view pass; none judges proximity of a heading or an action row, cover of text, stuck hidden text, a cut menu, line length, the page edge, nested cards or a failed image.
Single source: findings and their owner rule names reach `FINDING_RULES` through `GEOMETRY_RULES`; the DESIGN.md front matter is read once by `ui_scale.design_scale`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)

## Acceptance + steps

- [x] A heading whose gap above is not larger than its gap below fails; a heading after a smaller label, the first heading of its block and a heading followed by a heading pass → `tests/test_ui_faults_browser.py::test_a_heading_nearer_the_group_above_than_its_content`
- [x] Text that another painted element covers fails; a label that takes no pointer and a link overlay with no paint pass → `tests/test_ui_faults_browser.py::test_text_covered_by_another_element`
- [x] Text in the first screen of the main region that stays at no opacity or hidden fails; a control, a panel that a control names, a row action shown on hover and a slide beside a shown slide pass → `tests/test_ui_faults_browser.py::test_content_stuck_hidden`
- [x] An open menu that a card or the window cuts fails; a menu that scrolls inside its own box passes → `tests/test_ui_faults_browser.py::test_a_clipped_menu`
- [x] A paragraph whose lines hold more characters than `layout.measure`, or 80, fails; a narrow paragraph and a table cell pass → `tests/test_ui_faults_browser.py::test_a_line_too_long`
- [x] Text whose line touches the left or right edge of the window fails; a full-width band with padded text passes → `tests/test_ui_faults_browser.py::test_text_touching_the_page_edge`
- [x] A bordered rounded box that holds a heading or two text parts inside another fails; an input, a button, a chip, a picture and a window frame around a preview inside a card pass → `tests/test_ui_faults_browser.py::test_a_card_inside_a_card`
- [x] An image whose load failed or that has no source fails; a lazy image not yet loaded and an SVG with only a view box pass → `tests/test_ui_faults_browser.py::test_a_broken_image`
- [x] The owner's loading list page, a title, a 12 px gap, a button row, a 4 px gap and a card of skeleton rows, fails; a row under the block gap token `spacing.block` fails; a row nearer its heading with a gap of at least the token passes → `tests/test_ui_faults_browser.py::test_a_header_action_row`
- [x] Logic: each rule has a failing fixture and a near miss in the real browser → N/A — the test file above, red then green under Verification
- [x] Logic: no model call, and no font, colour or palette rule is added → N/A — code reading of `.hooks/ui_faults.py` and `.hooks/ui_view.py`
- [x] Logic: the static checks, the rule text readers and hook work at counts head <= base: yes → N/A — results under Verification
- [x] Limits: the rules in a new module `.hooks/ui_faults.py` joined through `ui_shape`, and the view rules in `.hooks/ui_view.py` → N/A — line counts under Verification
- [x] Real projects: merged screens measured, with the count of findings per rule and no false finding → N/A — sealed copies, counts under Verification
- [x] Delivery: one PR with #1184 under 100 commits after the review, the Complete check and hook work, rebased on develop, PR text passed, head sent to the coordinator, not merged or watched → N/A — delivery steps, results under Verification

## Baseline + execution

Result: Passed
Evidence: On the rebased #1184 head with the #1188 tests (`a64321929`, over develop `6e3f195a8`), in a clean detached checkout: the 50 test files that name `ui_measure`, `ui_needs`, `capture_fresh`, `ui_view`, `ui_regress`, `look_prepare` or `view_pages`, plus the new test file, gave 1165 passed and 21 failed. The 21: the 15 failing pages of `tests/test_ui_faults_browser.py` and the 5 new rows of `tests/test_look_proof_kinds.py`, which need the #1188 code, and `tests/test_look_craft.py::test_always_loaded_text_keeps_its_size`, which reads a skill submodule that the clean checkout had not set up; it passes in the branch checkout. Every near miss passed.
Execution: one builder, after #1184 on the same branch; the failing tests first, then the module, then the DESIGN.md keys.

## Risks + recovery

Each finding refuses a head capture, so a false finding blocks a project's screen work; the near misses and the real-project run guard this. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Red then green: on the code before #1188, all 15 failing pages and the 5 new look rows failed and every near miss passed; the 4 near misses added after the real-project run (a card in a preview, a window frame around a preview, a small label that wraps above a heading, a list item whose own text sits beside a span) each failed before their fix; all 39 page fault tests pass on the branch. The new rules found true faults on the pages of 7 older test files (text at the window edge, a 90-character note, a board heading 14 px from its buttons); those pages now keep the margins a real page has, so each shows only the fault it tests. Focused tests on the final code: 68 files that name a changed file, 1569 passed; then 65 more `test_ui_*`, browser, look and capture files, 955 passed after the page repairs, and one tool start failure that passed when run again. Real projects: the same sealed clones and merged commits as #1184 (4 projects, 120 route and width pairs at 20 merged commits, measured before two fixes). Findings by rule: long line 241, nested card 132, heading gap 5, the other six rules 0. All 132 nested cards sat inside an app preview drawn with `pointer-events: none`, and the 5 heading gaps sat under a small label that wraps to two lines at 390 px: both false, both fixed with a failing test first. The long-line count was an estimate from line widths, so lines near the limit now get an exact count. One merged commit of each of the 4 projects measured again with the final code, which counts only an element's own line flow: 0 nested cards, 0 heading gaps, and 66 long lines of 81 to 125 characters, each true by the 80-character default (one project's own DESIGN.md asks for 44 to 52 characters); the longest at 1280 px, opened in the capture, is one paragraph line of 108 characters. So no false finding remains on the screens rechecked. The long-line rule fires in all 4 projects; a project can set `layout.measure` or narrow its text. One project's base side did not serve on the recheck, so only its head was measured. The closing review, the Complete check and hook work run on this head; their results are in the PR text.
E2E: N/A — agent tool command with no user journey; the browser tests run the real measure script in a real browser.
Real service: N/A — the change calls no outside service.

Retro: (1) Judgement, the second reader found 24 plan items → fixed in this plan; the reader step is unchanged. (2) Judgement, real projects showed two false findings, cards in an app preview and a heading under a wrapped label → `tests/test_ui_faults_browser.py::test_a_card_inside_a_card`, `tests/test_ui_faults_browser.py::test_a_heading_nearer_the_group_above_than_its_content`. (3) Judgement, the long-line estimate missed by a few characters near the limit → an exact count near the limit, checked on real pages, and `tests/test_ui_faults_browser.py::test_a_line_too_long`. (4) Mechanical, a lazy image 3000 px down still loaded in the capture → `tests/test_ui_faults_browser.py::test_a_broken_image` places it 20000 px down. (5) Judgement, the advisor found that a long line joined text from side-by-side boxes → `tests/test_ui_faults_browser.py::test_a_line_too_long`. (6) Mechanical, a fixture copied one project's page words into this public repo → replaced with neutral words; the branch diff was searched for every page phrase the real-project run printed.

Delivery target: Merge
Delivery: Pending — required remote proof.
