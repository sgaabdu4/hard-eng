# Backlog batch 38: the held page shows its busy regions, its fixed controls and its heading words (#1623 shapes 2, 3 and 4)

Status: Ready

## Outcome + scope

A capture reports an empty busy region, a fixed button or link that comes late, and a heading whose words change, each from the page states that it opens already. Non-goals: shape 1, a blank `main` before the first action, an empty prerendered page, a page with `click` steps, a control that moves, any added page open, and any new option, dependency or module.
Journeys: N/A — no person uses a screen or a message here; an agent reads the findings of `browser capture`.

## Sources + coverage

Sources: issue #1623 (`1623.md`), read in full; the coordinator's builder brief of 21 Dec 2026 for this batch (`builder-brief.md`), read in full.
Reviewer: One second reader read only the issue, the brief and this plan. It found: no row for a heading that is absent and then present, for the forms of shape 1, for the closed table, the report duties, the stop rules, the judge case and the escaped-bug step; the run on installed projects marked In scope; a first-screen row that proved one rule of three; an old-findings row that two old test files prove only in part; the width named by the record only; joined deferrals with one ruling; the hidden email with a wrong source; and two proposals that narrowed the brief. Repaired: the rows and lines below; the proposal that changed the place of a heading in the order is gone, so rule 3 is built as the brief writes it, and the report names its risk; the header proposal now names the old test expectation that needs it; the known limits name their true source.
Deliverables: None

- Issue, shape 2, "A region marked busy with no skeleton inside it": In scope — an empty busy region on the held page is a finding
- Issue, shape 3, "A main button in the first block that is absent while data loads and then present.": In scope — a fixed control that the held page lacks is a finding
- Issue, shape 4, "A heading (`h2`) whose words change between the loading state and the loaded state.": In scope — a heading that shows other words after the load is a finding
- Issue, reproduction, "Expected: a finding for the empty busy region and one for the button that is absent while the data loads.": In scope — the reproduction of the issue gives two findings: the empty busy region and the button
- Issue, suggestion, "Each new rule needs a run on the installed projects first, and the count of new findings, before it blocks.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "The coordinator runs the capture of this branch on real screens of the installed projects on another machine"
- Issue, suggestion 1, "a visible element with `aria-busy="true"` that has no visible child box is a finding", where the brief also lets the element's own paint or text pass: In scope — an empty busy region on the held page is a finding
- Issue, suggestion 2, "a visible button, link or heading in the first screen that is present after the load and absent before it is a finding; a heading whose text differs between the two states is a finding", for a fixed button or link and for the words of a heading: In scope — a fixed control that the held page lacks is a finding
- Issue, suggestion 2, a heading that is absent and then present, and a control that only data brings: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "A control that only the loaded page shows comes from data and is not judged." and "A heading with no words on the held page is a placeholder and passes here."
- Issue, shape 1 and suggestion 4, all three forms (a ternary that gives `null`; an early `null` value with no loading branch; content held back by a timer, then an alert in place of a skeleton): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "the source rule for a value that renders nothing (shape 1)"
- Issue, shapes 5 and 6 and suggestion 3, a blank `main` before the first action and an empty prerendered page: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "a blank `main` before the first action and an empty prerendered page (slice 7b)"
- Brief, not in this batch, a page with `click` steps: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "a page with `click` steps"
- Brief, not in this batch, a control that moves: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "a control that moves"
- Brief, rule 1, "On the held page, a visible element with `aria-busy="true"` paints nothing: no text, no media, and no painted box of its own or of a descendant. A skeleton shape is a painted box, so it passes.": In scope — an empty busy region on the held page is a finding
- Brief, rule 2, "A button or link is *fixed* when both the loaded page and the page with emptied lists show it. A fixed control must be on the held page too: the same control, or a painted box with no words that overlaps its place. A control that only the loaded page shows comes from data and is not judged.": In scope — a fixed control that the held page lacks is a finding
- Brief, rule 3, "An `h1` or `h2` that shows words on the held page and other words at the same place in the order on the loaded page. A heading with no words on the held page is a placeholder and passes here.": In scope — a heading that shows other words after the load is a finding
- Brief, "All three are measured in the first screen (the part in view at the capture height), at each width, with no model.": In scope — a busy region, a control and a heading below the first screen give no finding, and each test reads the records of all widths
- Brief, "Each finding names its rule, the element and the width.": In scope — each finding names its rule, its element and its width
- Brief, "When the emptied page was not reached, rule 2 is not judged, and the record names that, as it does today for a state that was not reached.": In scope — an emptied page that was not reached leaves rule 2 unjudged and the record names that state
- Brief, part 1, "The three measures as pure functions on the states that the capture has already.": In scope — one generated table over the pure functions
- Brief, part 1, "No added page open.": In scope — the capture opens no added page and runs at most one added page script for each state and width
- Brief, part 2, "The rule names in `FINDING_RULES` under `States`, and one sentence in `.agents/skills/e2e/references/browser.md`.": In scope — the three rule names are in `FINDING_RULES` under `States` and one sentence of `browser.md` names them
- Brief, part 3, "Send the exact command for this in your report.": In scope — the report gives the exact command for the comparison on real screens
- Brief, part 3, the run on real screens, "A rule with a wrong finding is changed or left out before the merge. ... No rule blocks before that word.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "The coordinator runs the capture of this branch on real screens of the installed projects on another machine"
- Brief, acceptance, near misses: "a busy region with a painted skeleton; a busy element that is the skeleton itself; a disabled button that is there all the time; a list of links that data brings; a button replaced by a painted shape of its size; a heading replaced by a shape; a page that sends no data request; a control below the first screen.": In scope — each near miss is a row in a real browser test and gives no finding
- Brief, acceptance, "held state (absent, present, shape, other words) crossed with loaded and emptied state (absent, present) and kind (button, link, `h1`, `h2`, busy region). The finding equals the rule text above in every cell.": In scope — one generated table over the pure functions
- Brief, acceptance, "Every finding that the base gives on the same pages stays the same.": In scope — the findings of the base stay the same
- Brief, limits, "In `ui_measure.py` add the names inside the existing text line, so the count stays.": Proposal — the names go into `FAULT_RULES` of `.hooks/ui_faults.py`, which `FINDING_RULES` includes, because the formatter splits the longer line and `ui_measure.py` gets 1,003 lines; the coordinator's note asks for this case "name in the plan the owner module that takes the new code"; yes — user, standing words of 2026-11-11: "This codebase is yours: what it's for and how it's built are your call"
- Brief, limits, "at most one added page script for each state and width. Give the capture time of one page before and after, two runs each.": In scope — the capture opens no added page and runs at most one added page script for each state and width
- Brief, limits, "No hook takes a capture. Prove that no hook count rises with `hook_work.py --base origin/develop`.": In scope — no hook count rises
- Brief, limits, "So this slice and slice 7b go into one release. Tell the coordinator.": In scope — the report tells the coordinator about the release, the judge case and the agent text
- Brief, limits, "the judge-case rule applies. The prompt gives each graded fact; each rubric point has a closed fail condition.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "The coordinator then runs the reader step before the review. Do not run `tests/agent_checks.py` yourself."
- Brief, ends, the time of code that a hook runs: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "The coordinator times them."
- Brief, ends, "When a fix decides between results, write the few facts that decide it and give every combination one stated result, with "all else exactly as on the base". Take the expected values of a test table from the rule, never from the code's own output.": In scope — one generated table over the pure functions
- Brief, ends, "An existing test expectation never changes to fit new code.": In scope — the findings of the base stay the same
- Brief, ends, "The smallest change at the owner of the fault. No new check, no new option, no new dependency."; "no file passes 1,000 lines"; "No check becomes weaker."; "No code comment unless one terse line of "why" is needed."; "No project, client or person name and no local path in a test, the plan, a commit message or a fixture.": In scope — the diff stays at its owners and holds no name of a project, client or person and no local path
- Brief, ends, "Every line that a fix prints has a test of its words.": In scope — each finding names its rule, its element and its width
- Brief, flow 3, "Keep it at the smallest scope: the regression test is the prevention. ... Say on the plan's Retro line what you did.": In scope — the Retro line says what the escaped-bug step did
- Brief, flow 4, "a test commit that is red on the unchanged code (run it, keep the failing output in your log), then a fix commit that makes it green"; "at most 30 commits"; "Use `Refs #1623`"; "Do not push."; "leave `Status: Ready`": In scope — the commits come in the order of the brief
- Brief, flow 6, "once: static, then quick ... Then run the rest shard one time ... Also run each changed test file one time with `CI=true`": In scope — static, quick, rest and the `CI=true` run pass, and the commit order is clean
- Brief, "If no red test can be made for a rule because a check already finds the shape, do not change code for it. Record the proof in your report.": In scope — the commits come in the order of the brief
- Brief, flow 8 and "If a rule of this brief cannot be done as written, stop that part and report it. Do not widen or narrow a rule by yourself.": In scope — the report names each reading of a rule and each limit
- Brief, report, "the branch head, the commit count, and yes or no for each of: changed rule text or a printed instruction block; a new blocking rule; code that a hook runs."; "the red test name with one line of its failing output, the fix commit, the files changed with their line counts, the focused tests run with pass counts."; "which stated faults are now gone and which stay open, in words that I can post on the issue."; "What the second reader found and what you changed for it."; "Anything you dropped, with the reason. What you did not check.": In scope — the report gives each item of the brief's report list
- Brief, "Keep `HANDOVER.md` there current after each part."; "Remove `scratch/b38` at the end": In scope — the handover note is current and the scratch folder is gone at the end
- The meaning of "the same control" in rule 2: Proposal — two controls are the same control when they show the same words, or have the same label when they show none; a button that becomes a link with the same words stays the same control; controls with the same words are counted; yes — user, standing words of 2026-11-11: "This codebase is yours: what it's for and how it's built are your call"
- The meaning of "the same place in the order" in rule 3: Proposal — the place is counted for each tag, as the frame parts `h1 1` and `button 1` are counted today; yes — user, standing words of 2026-11-11: "This codebase is yours: what it's for and how it's built are your call"
- The meaning of "words", "paints" and "painted box": Proposal — only text that a person can see counts, so text for screen readers in a box of 1 px and transparent text are no words; a border and a drawn `::before` or `::after` are paint, and a fill counts in any color, as the blank check of the base reads it; yes — user, standing words of 2026-11-11: "This codebase is yours: what it's for and how it's built are your call"
- Controls of the page header in rule 2: Proposal — rule 2 does not judge a control that is a frame part already, because `test_held_requests_keep_the_frame_in_place` expects exactly the two frame findings for a late header button and no expectation may change; yes — user, standing words of 2026-11-11: "This codebase is yours: what it's for and how it's built are your call"

## Repository context

Owners: `.hooks/ui_load_frames.py` (472 lines) owns the frames of each state and the findings from comparing them, so it takes the new measures. `.hooks/browser.py` (997 lines) gets only the wiring that keeps the held and loaded frames until `add_states`; the limit is 1,000 lines. `.hooks/ui_measure.py` (1,000 lines) does not change: the formatter splits a `FINDING_RULES` row that is longer than 88 characters, and a trial with the three names inside the line gave 1,003 lines. `.hooks/ui_faults.py` (178 lines) has room, holds two `States` rules already and is part of `FINDING_RULES` through `GEOMETRY_RULES`. `.hooks/ui_requests.py` (237 lines) owns `painted`. `tests/test_ui_loading_browser.py` has 974 lines, so the new tests go into `tests/test_ui_load_shapes_browser.py`.
Same cause: #1201 added the held, emptied and failed states, and this change helped with frame parts only. The other places of this cause, a check that reads one part of a page and passes the rest, are the shapes 1, 5 and 6 of #1623, which the brief puts off.
Single source: `painted` stays in `BLANK_JS` of `.hooks/ui_requests.py`; the new code reads its paint test and adds no copy. `HIDE_JS` of `.hooks/browser.py` stays the one owner of the text that hides emails and phones. Searched `.hooks/ui_*.py` and `.hooks/browser*.py`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the brief authorizes local edits, tests and commits on this branch; the coordinator owns review, push and delivery.

## Acceptance + steps

- [ ] An empty busy region: an empty busy region on the held page is a finding (`empty-busy`; brief, rule 1) → `tests/test_ui_load_shapes_browser.py::test_a_busy_region_that_paints_nothing_is_a_finding`
- [ ] A late control: a fixed control that the held page lacks is a finding (`late-control`; brief, rule 2, with the proposals on the same control and on header controls) → `tests/test_ui_load_shapes_browser.py::test_a_fixed_control_that_comes_late_is_a_finding`
- [ ] A changed heading: a heading that shows other words after the load is a finding (`changed-heading`; brief, rule 3, with the proposal on the same place in the order) → `tests/test_ui_load_shapes_browser.py::test_a_heading_whose_words_change_is_a_finding`
- [ ] The issue's page: the reproduction of the issue gives two findings: the empty busy region and the button (brief, acceptance) → `tests/test_ui_load_shapes_browser.py::test_a_fixed_control_that_comes_late_is_a_finding`
- [ ] The first screen: a busy region, a control and a heading below the first screen give no finding, and each test reads the records of all widths (brief, the rules) → `tests/test_ui_load_shapes_browser.py::test_a_busy_region_that_paints_nothing_is_a_finding`, `tests/test_ui_load_shapes_browser.py::test_a_fixed_control_that_comes_late_is_a_finding` and `tests/test_ui_load_shapes_browser.py::test_a_heading_whose_words_change_is_a_finding`
- [ ] Near misses: each near miss is a row in a real browser test and gives no finding (brief, acceptance): a busy region with a painted skeleton, a busy element that is the skeleton itself, a disabled button that is there all the time, a list of links that data brings, a button replaced by a painted shape of its size, a heading replaced by a shape, a page that sends no data request, and a control below the first screen → `tests/test_ui_load_shapes_browser.py::test_a_busy_region_that_paints_nothing_is_a_finding`, `tests/test_ui_load_shapes_browser.py::test_a_fixed_control_that_comes_late_is_a_finding` and `tests/test_ui_load_shapes_browser.py::test_a_heading_whose_words_change_is_a_finding`
- [ ] Logic: one generated table over the pure functions gives the finding of the rule text in every cell of held state, loaded state, emptied state and kind (brief, acceptance) → `tests/test_ui_load_shapes_browser.py::test_every_cell_follows_the_rule_text`
- [ ] Logic: each finding names its rule, its element and its width: the record and the printed line name the width, as for every finding today (brief, the rules), and an email in the element's words is hidden (`browser.md`: "Emails and phone numbers are hidden") → `tests/test_ui_load_shapes_browser.py::test_a_fixed_control_that_comes_late_is_a_finding`
- [ ] Logic: an emptied page that was not reached leaves rule 2 unjudged and the record names that state (brief, the rules) → `tests/test_ui_load_shapes_browser.py::test_an_emptied_page_that_was_not_reached_leaves_the_control_unjudged`
- [ ] Logic: the three rule names are in `FINDING_RULES` under `States` and one sentence of `browser.md` names them (brief, part 2) → `tests/test_ui_load_shapes_browser.py::test_the_rules_are_states_rules_that_the_guide_names`
- [ ] Logic: the findings of the base stay the same (brief, acceptance) → `tests/test_ui_loading_browser.py::test_held_requests_keep_the_frame_in_place`, `tests/test_ui_loading_browser.py::test_page_before_its_code_shows_the_frame` and the rest of that file and of `tests/test_ui_load_waits_browser.py` pass with no edit, and a capture of each new test page on the base and on the branch gives the same findings beside the three new rules
- [ ] Logic: the capture opens no added page and runs at most one added page script for each state and width (brief, part 1 and limits) → N/A — the held and loaded states reuse the frame script that they run today and the emptied state adds one; count the `open` and `eval` calls of one capture on the base and on the branch; the report gives the capture time of one page before and after, two runs each
- [ ] Logic: no hook count rises (brief, limits) → N/A — run `hook_work.py --base origin/develop` and read its verdict lines
- [ ] Logic: the report gives the exact command for the comparison on real screens (brief, part 3) → N/A — text of the report
- [ ] Logic: the report tells the coordinator about the release, the judge case and the agent text (brief, limits) → N/A — text of the report
- [ ] Logic: the report gives each item of the brief's report list → N/A — text of the report
- [ ] Logic: the report names each reading of a rule and each limit (brief, flow 8) → N/A — text of the report
- [ ] Logic: the diff stays at its owners and holds no name of a project, client or person and no local path (brief, ends) → N/A — read the diff and count the lines of each file
- [ ] Logic: the Retro line says what the escaped-bug step did (brief, flow 3) → N/A — read the line
- [ ] Logic: the commits come in the order of the brief (flow 1 to 4) → N/A — read the commit list
- [ ] Logic: static, quick, rest and the `CI=true` run pass, and the commit order is clean (brief, flow 6) → N/A — read each log and exit code
- [ ] Logic: the handover note is current and the scratch folder is gone at the end (brief, notes) → N/A — read the folder

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --quick --plan-stage Draft` exited 0 on clean `aa1445486` (`baseline.log`); no package reads a change there, so it ran the secret scan only.
Execution: One builder; a second reader before the first code commit. For each rule: a red browser test, then the fix. Rule 1 comes first, because it adds the facts to the frame script. Then the table, the guide sentence and the end runs. The coordinator runs the review through `challenge`.

## Risks + recovery

A blocking rule can give a wrong finding on a real screen. The coordinator compares real screens before the merge, and a rule with a wrong finding is changed or left out. Known limits: a wordless painted backdrop that covers the page overlaps every control, so rule 2 finds nothing there (the words of rule 2); a heading that data puts above another heading of its tag moves the order, so rule 3 gives a finding (the words of rule 3); a white box on a white page is a painted box, and a control whose words change is a late control (the proposals above). A change of `ui_load_frames.py` makes older captures stale one time. Revert the fix commits to restore the old findings.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey changes; the tests drive a real browser on local pages.
Real service: N/A — no outside service is called.
AI calls: N/A — no model calls.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
