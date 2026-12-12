# Measure nine page faults that code can see

Status: Draft

## Outcome + scope

Several design faults that code can measure on a rendered page had no check, so an agent could ship them and only a person or a model look noticed (#1188). Now `browser measure` reports nine of them as findings, with no model call: a heading nearer the group above than its own content, text covered by another element, content stuck hidden, a clipped menu or popover, a line too long, text touching the page edge, a card inside a card, a broken image, and a header action row nearer the next block than its own heading. DESIGN.md can name the block gap and the line measure in its `layout:` group. Non-goals: taste rules such as fonts and palettes, which stay with DESIGN.md; loading and empty states (#1201).
Journeys: N/A — no product user journey; these are agent tool commands and page measures.

## Sources + coverage

Sources: hard-eng issue #1188, read in full; its owner comment of 12 Dec 2026 (the header action row), read in full; coordinator message 4 (the action-row rule, word for word in the scratch `owner-messages.txt`), read in full; coordinator message 5 (#1184 then #1188 on one branch, then the review, Complete, hook work and one PR), read in full; the shared builder rules `builder-brief-common-1212.md`, read in full
Reviewer: Pending
Deliverables: None

- #1188 Mechanism 1, a heading closer to the previous group than to its own content: In scope — A heading whose gap above is smaller than its gap below fails; equal gaps, the first heading of its block and a heading followed by a heading pass
- #1188 Mechanism 2, text whose centre `elementFromPoint` does not reach: In scope — Text that another painted element covers fails; a label that takes no pointer and a link overlay with no paint pass
- #1188 Mechanism 3, an element in the main region still at `opacity: 0` or `visibility: hidden` after the page settles, with no control that opens it: In scope — Text in the first screen of the main region that stays at no opacity or hidden fails; a control, a panel that a control names and a closed details pass
- #1188 Mechanism 4, an open menu or popover cut by an ancestor whose overflow is not visible, or by the viewport: In scope — An open menu that a card or the window cuts fails; a menu that scrolls inside its own box passes
- #1188 Mechanism 5, a paragraph line longer than the DESIGN.md measure, or 80 characters when DESIGN.md names none: In scope — A paragraph whose lines hold more characters than `layout.measure`, or 80, fails; a narrow paragraph and a table cell pass
- #1188 Mechanism 6, a text block that starts at the viewport edge with no padding: In scope — Text whose line touches the left or right edge of the window fails; a full-width band with padded text passes
- #1188 Mechanism 7, a bordered or shadowed box with a radius inside another one: In scope — A bordered rounded box that holds a heading or two text parts inside another fails; an input, a button, a chip and a picture inside a card pass
- #1188 Mechanism 8, an `img` whose load failed or whose source is empty: In scope — An image whose load failed or that has no source fails; a lazy image not yet loaded and an SVG with only a view box pass
- #1188 owner comment and coordinator message 4, a header action row between a heading and the next block sits nearer its own heading than the next block, and its gap to the next block is at least the DESIGN.md block gap token: In scope — A control row under a heading that sits nearer the next block than the heading fails; with `layout.block_gap` set, a gap to the next block under it fails; a row nearer its heading passes
- #1188 Mechanism, each rule with a failing fixture and one near miss: In scope — Logic: each rule has a failing fixture and a near miss in the real browser
- #1188 Proof needed, real projects show no false finding on merged screens: In scope — Real projects: merged screens measured, with the count of findings per rule and each one judged true or false
- #1188 taste rules stay with DESIGN.md: In scope — Logic: no font, colour or palette rule is added
- #1188 owner comment, the same rules on loading and empty states (#1201): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); #1201 is its own issue
- Coordinator message 5, one PR with #1184, review, Complete, hook work, PR into develop, head to the coordinator, no merge or watch: In scope — Delivery: one PR with #1184 after the review, the Complete check and hook work
- Shared builder rules, new `.hooks` modules join `known_first_party`, Semgrep on changed hook files, rule text readers run: In scope — Limits: the rules in a new module `.hooks/ui_faults.py` joined through `ui_shape`, no new line in `ui_measure.py`
- DESIGN.md names no block gap or measure today: Proposal — the `layout:` group takes an optional `block_gap` (px) and `measure` (characters); a project with none skips the block gap clause and uses 80 characters, so an update blocks no project for a missing key; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Equal gaps above and below a heading: Proposal — they pass, since equal gaps group the heading with neither side and a rule on them would fail many even layouts; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- A cover with no paint: Proposal — a hit element counts as a cover only when it paints a background, a border or a picture at that point, so a stretched link overlay is no finding; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- What a card is: Proposal — a rounded box with a border or shadow that holds a heading or two text parts; controls, pictures, code blocks and status boxes are not cards; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)

## Repository context

Owners: `.hooks/ui_faults.py` (new): the page script of the nine rules and their owner names, run in the shared element pass of `ui_shape.geometry_script`. `.hooks/ui_shape.py`: joins the rules. `.hooks/ui_scale.py`: `design_scale` reads `layout.block_gap` and `layout.measure`. `.hooks/ui_tokens.py`: `layout_findings` refuses a malformed value of either. `.hooks/capture_fresh.py`: `TAKING_FILES` names `ui_faults.py`. `.agents/skills/he/templates/DESIGN.md`: names the two optional keys.
Same cause: every rendered-page rule lives in one of the `ui_shape` families; none judges proximity of a heading or an action row, cover of text, stuck hidden text, a cut menu, line length, the page edge, nested cards or a failed image.
Single source: findings and their owner rule names reach `FINDING_RULES` through `GEOMETRY_RULES`; the DESIGN.md front matter is read once by `ui_scale.design_scale`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)

## Acceptance + steps

- [ ] A heading whose gap above is smaller than its gap below fails; equal gaps, the first heading of its block and a heading followed by a heading pass → `tests/test_ui_faults_browser.py`
- [ ] Text that another painted element covers fails; a label that takes no pointer and a link overlay with no paint pass → `tests/test_ui_faults_browser.py`
- [ ] Text in the first screen of the main region that stays at no opacity or hidden fails; a control, a panel that a control names and a closed details pass → `tests/test_ui_faults_browser.py`
- [ ] An open menu that a card or the window cuts fails; a menu that scrolls inside its own box passes → `tests/test_ui_faults_browser.py`
- [ ] A paragraph whose lines hold more characters than `layout.measure`, or 80, fails; a narrow paragraph and a table cell pass → `tests/test_ui_faults_browser.py`
- [ ] Text whose line touches the left or right edge of the window fails; a full-width band with padded text passes → `tests/test_ui_faults_browser.py`
- [ ] A bordered rounded box that holds a heading or two text parts inside another fails; an input, a button, a chip and a picture inside a card pass → `tests/test_ui_faults_browser.py`
- [ ] An image whose load failed or that has no source fails; a lazy image not yet loaded and an SVG with only a view box pass → `tests/test_ui_faults_browser.py`
- [ ] A control row under a heading that sits nearer the next block than the heading fails; with `layout.block_gap` set, a gap to the next block under it fails; a row nearer its heading passes → `tests/test_ui_faults_browser.py`
- [ ] Logic: each rule has a failing fixture and a near miss in the real browser → N/A — the test file above, red then green under Verification
- [ ] Logic: no font, colour or palette rule is added → N/A — code reading of `.hooks/ui_faults.py`
- [ ] Limits: the rules in a new module `.hooks/ui_faults.py` joined through `ui_shape`, no new line in `ui_measure.py` → N/A — line counts under Verification
- [ ] Real projects: merged screens measured, with the count of findings per rule and each one judged true or false → N/A — sealed copies, counts under Verification
- [ ] Delivery: one PR with #1184 after the review, the Complete check and hook work → N/A — delivery steps, results under Verification

## Baseline + execution

Result: Pending
Evidence: Pending
Execution: one builder, after #1184 on the same branch; the failing tests first, then the module, then the DESIGN.md keys.

## Risks + recovery

Each finding refuses a head capture, so a false finding blocks a project's screen work; the near misses and the real-project run guard this. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — agent tool command with no user journey; the browser tests run the real measure script in a real browser.
Real service: N/A — the change calls no outside service.

Delivery target: Merge
Delivery: Pending — required remote proof.
