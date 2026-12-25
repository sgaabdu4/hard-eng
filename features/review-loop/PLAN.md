# End a change that goes round and round (#1915, #1917, #1916, #1533)

Status: Complete
Delivery target: Merge

## Outcome + scope

A change can end. A clear press area no longer counts as hidden words. The person's recorded yes keeps two filled buttons, and it can name the start page. A line of the project's `DESIGN.md` wins over a general taste rule. From the third round with findings, `look` and `challenge` say stop and ask the person. A clean result says what one more optional edit costs. #1917, #1916 and #1533 stay open for their other parts.
Non-goals: the approved picture in the reviewer's prompt, a check of the picture against `DESIGN.md` before approval, a limit on the content of one plan, a refusal after a number of rounds, the fill of near-black buttons.
Journeys: N/A — no person uses a screen here.

## Sources + coverage

Sources: issue #1915, read in full; issue #1916, read in full; issue #1917, read in full; issue #1533 with its comments, read in full
Reviewer: a separate session read only the sources and this plan first, then the change; it found two asks with no row, two parts named only as non-goals, and four faults. The rows are added and the faults are repaired.
Deliverables: None

- #1915 "The clear case passes and the painted case is still refused": In scope — Regression: a layer over a text counts only when it paints
- #1915 "A button under a clear layer is still refused": In scope — Logic: a clear layer over a button still counts
- #1915 "An old capture record without the new fact keeps its present verdict": In scope — Logic: a record without the new fact keeps its verdict
- #1917 "Let a `Decision:` line name the route `/`": In scope — Regression: a Decision line can name the start page
- #1917 "Let the same approval answer `competing-buttons`": In scope — Regression: the person's yes keeps two filled buttons
- #1917 "A `DESIGN.md` line about the same thing replaces them": In scope — Logic: the design document wins over a general taste rule
- #1917 "Change the template prompt to": In scope — Logic: the design document wins over a general taste rule
- #1917 "Give the reviewer the approved picture": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md). The result of `look` now says to keep the approved design and to ask one question.
- #1917 "find the conflict before the approval": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1917 "judge near-black fills like other dark fills": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1916 "From the third round with code changes in between, print the count": In scope — Logic: look and challenge say stop at the third round with findings
- #1916 "print that a further optional fix makes the captures and both records old": In scope — Logic: a clean result says what a further edit costs
- #1916 "what each round cost": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1916 "A person decides, and the answer is recorded": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1916 "say when `check --full` has not run on the present code": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1916 "count the separately approved outcomes and the screens": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1533 "`look` counts its starts on a branch": In scope — Logic: look and challenge say stop at the third round with findings

## Repository context

Owners: `clearOver` in `.hooks/ui_view_behind.py` and `view_of` in `.hooks/ui_regress.py`; `names_said` in `.hooks/decision_lines.py`; `.hooks/owner_kept.py` with `old_finder` in `.hooks/ui_regress.py`; `stop_line` in `.hooks/challenge_label.py`
Same cause: each fault keeps a finished change open: a finding that no answer can close, or a round that nothing ends.
Single source: `look_dispute._owner` reads each Decision line for a dispute and for the measured pair; `stop_line` holds the words for both reviews. Paths searched: `.hooks`, `tests`, `.agents`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner asked for this repair on 24 Dec 2026.
Decision (#1915), table. Facts: the element is a text outside a control; each layer over its centre, up to the text itself, has no paint that meets the middle of the text; no layer that takes no press, wherever it stands in the page, has such paint. All hold: not covered. Paint is a fill, a picture, an icon, a border, an outline, a shadow, a blur, words, a frame, a form field, or a drawn part with any of these. An icon or a drawn part in the flow of its element counts where it stands; a drawn part whose place cannot be read and a custom element count everywhere. Any other case counts as before.
Decision (#1917 measured pair), table. Facts: the rule is `competing-buttons`; a dated Decision line of a plan on this branch holds each button, `both filled` or `all filled`, and the exact route in backticks; the person's words or the question they agreed to hold each of these and no word of refusal. All hold: the finding does not count. The Hierarchy prompt of the `DESIGN.md` template now says one per group. Any other rule, a further button or another page: as before.
Decision (#1916): the stop is a line and no refusal, so it cannot itself hold a change. Each open point still blocks.

## Acceptance + steps

- [x] Regression: a layer over a text counts only when it paints → `tests/test_ui_clear_cover_browser.py::test_a_layer_covers_words_only_when_it_paints`; fixed files `.hooks/ui_view.py`, `.hooks/ui_view_behind.py` and `.hooks/ui_regress.py`
- [x] Logic: a clear layer over a button still counts → `tests/test_ui_clear_cover_browser.py::test_a_clear_layer_over_a_button_still_counts`
- [x] Logic: a record without the new fact keeps its verdict → `tests/test_ui_clear_cover_browser.py::test_a_record_without_the_new_fact_keeps_its_verdict`
- [x] Regression: a Decision line can name the start page → `tests/test_review_loop_stop.py::test_a_decision_line_can_name_the_start_page`; fixed files `.hooks/decision_lines.py`
- [x] Regression: the person's yes keeps two filled buttons → `tests/test_review_loop_stop.py::test_the_persons_yes_keeps_two_filled_buttons`; fixed files `.hooks/owner_kept.py`, `.hooks/look_dispute.py`, `.hooks/ui_regress.py` and `.hooks/look_skipped.py`
- [x] Logic: the design document wins over a general taste rule → `tests/test_review_loop_stop.py::test_the_design_document_wins_over_a_general_taste_rule`
- [x] Logic: look and challenge say stop at the third round with findings → `tests/test_review_loop_stop.py::test_look_says_stop_at_the_third_commit_with_findings` and `tests/test_review_loop_stop.py::test_challenge_says_stop_at_the_third_round_with_findings`
- [x] Logic: a clean result says what a further edit costs → `tests/test_review_loop_stop.py::test_a_clean_look_says_what_a_further_edit_costs` and `tests/test_review_loop_stop.py::test_a_worth_fixing_point_says_what_a_repair_costs`

## Baseline + execution

Result: Passed
Evidence: on `96ce3e475` the clear press area, the start page and the measured pair each failed as the issues say.
Execution: One builder. This plan first, then the failing tests, then one fix commit for each group.

## Risks + recovery

- #1915 refuses less: a layer that hides words with a paint that the script cannot see. Near misses, each a row of the test: fill, gradient, blur, inner shadow, words, a drawn part, a painted child that takes no press, a painted layer below a clear one, a layer that takes no press (beside the text, drawn by its row, or elsewhere), an outline, a border picture, marker words, a sheet behind a popover, a wide shadow, a large icon, a frame. Known limit: a closed shadow root cannot be seen by a script, so its paint counts as none.
- #1917 refuses less: only for `competing-buttons`. Near misses, each a row of the test: no line, a no, another page, no word about the fill, only one of them filled, a question that refuses it, a slash that is no page, two buttons of one name, a third button, a contrast fault beside it, another rule about the same buttons.
- The prompt of `look` changes by one sentence. No run with a real reviewer was made here.
- Each group has its own commit; revert it to take it out.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: the two new test files and the test files that name a changed module passed.
E2E: N/A — no user journey; the tests run the capture in a real browser and `look` and `challenge` on temporary repositories.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI or paid call is added.
Retro: None — no check of this repository was missing for a fault found here.

Delivery target: Merge
Delivery: Pending — required remote proof.
