# One Decision line answers challenge and a placement item of look

Status: Complete

## Outcome + scope

An owner's `Decision:` line in the plan's ux_reference section answers two things that loop today:
- a challenge finding that cites the Decision line itself (`<plan>:<line>`);
- a measured look item of a placement kind (`far`, `align`, `gap`, also when code stamped it) through `look --dispute`, when the line names the exact element in backticks or quotes (for `gap`, the measured pair), names the exact route of the image's capture, and holds a real date in the owner's words.

It never answers `size`, `tap`, `colour`, `radius`, `weight`, contrast or accessibility items, a finding at a code place, or a finding of a measure rule. A line that lacks the choice, the dash or the owner's words, or that says the approval is still to come, or that sits in a fenced code block, answers nothing. An item that no cited line covers stays open. The answered item stays in the record as "not counted: answered by owner decision <plan:line>".

Non-goals: any weaker rule, a new command or flag.

## Sources + coverage

Sources: the maintainer's brief for the owner-decision slice, read in full; its addition for placement items, read in full; the independent review of 2026-12-05 and the fix-round brief that answers it, read in full.

Reviewer: A second reader read only the three sources and this plan. It found: no row for the rule-text change, for the dropped data-leak test, for the never-answered kinds beyond tap, for the record that keeps the item, for the uncovered-item and covered-frame rules of a dispute, and for the one shared parser; two rows that claimed more than their Acceptance line proves; and plan text that no source asks for. Repaired: rows and Acceptance lines added or reworded for each, the tap test now covers size, colour, radius and weight, a challenge test covers a line that puts the approval off, the unsourced Execution, Authority and round-count text is removed. Kept on purpose: a name in backticks or quotes is how the exact element name of the brief is read; the maintainer can veto it.
Deliverables: None

- The rule texts state the rule: In scope — The rule texts of challenge.md and checks.md state the Decision rule within the Codex size limit
- One parser reads the Decision lines for challenge and look: In scope — One parser reads the Decision lines for challenge and look
- A finding that cites the Decision line itself is answered: In scope — A finding on the Decision line itself is answered by it
- No finding at a code place is answered: In scope — A Decision line that names code places answers no finding there
- A line without owner's words, or outside ux_reference, answers nothing: In scope — A Decision line without the owner's words, or outside the ux_reference section, answers nothing
- A line that puts the approval off answers nothing: In scope — A Decision line whose owner's words say the approval is still to come answers nothing
- A fenced example is not an approval: In scope — A Decision line inside a fenced code block is not read
- A route is read whole: In scope — A route is read whole with its dots and the home route
- A far item that code stamped can be answered and the record keeps it as an owner decision: In scope — A far item that code stamped is answered by a Decision line that names its route and element, and the look block passes
- An align item can be answered, and code never refuses it as code-decided: In scope — An align item is answered the same way
- A gap item on a real measured pair can be answered: In scope — A gap item on a measured pair that look kept is answered by a Decision line naming both controls
- An item of an owner check (contrast and other accessibility items, a measure-rule finding) is never answered: In scope — An item of an owner check is never answered by a Decision line
- A tap, size, colour, radius or weight item is never answered: In scope — A tap, size, colour, radius or weight item with a matching Decision line still fails
- Route, element and date are all required: In scope — A Decision line that misses the route, the element or the date answers nothing
- A decision clears only what it covers, does not fail the dispute for the rest, and records only the covered frames: In scope — A Decision line clears only the items of the pages it names; the dispute does not fail on an uncovered item and records only the covered frames
- A placement decision leaves a judgement item open: In scope — A placement decision leaves a judgement item of the group open
- The route is the one of the reviewed capture: In scope — The route comes from the capture record of the reviewed image
- No page below the route: In scope — A Decision line covers the page it names and no page below it
- Exact element: In scope — A Decision line names the element or the measured pair exactly
- A Decision line for another measured pair answers nothing: In scope — A Decision line that names another pair does not answer a measured pair
- Two captures of the same pixels keep their own routes: In scope — Two captures of the same pixels keep their own routes
- A real calendar date: In scope — A date that is no day of the calendar answers nothing
- The rule sets, the captures and the image hashes are read once: In scope — A dispute reads the rules, the captures and the images once
- The review prompt carries the decisions: In scope — The review prompt holds the Decision lines of the plans, also in a closing round
- The author guidance names one form: In scope — The author guidance names the Decision form beside the decline form, in the fix rules and in the ship refusal
- look refuses a Decision line that puts the approval off: In scope — look refuses a Decision line whose approval is still to come

## Repository context

Owners: `.hooks/decision_lines.py` owns the `Decision:` line form; `.hooks/look_ends.py` and `.hooks/challenge.py` read it; `.hooks/look_dispute.py` answers a placement item.
Same cause: challenge read only `Review declined:` lines and look let a Decision line clear only judgement items, so one owner approval had no form both checks accept.
Single source: one parser in `decision_lines.py`, used by challenge and look.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: The maintainer asked for the owner-decision fix and for the twelve fixes of the fix-round brief of 2026-12-05.

## Acceptance + steps

- [x] The rule texts of challenge.md and checks.md state the Decision rule within the Codex size limit → `tests/test_skill_links.py::test_distributed_skills_fit_the_codex_skill_limit`
- [x] One parser reads the Decision lines for challenge and look → `tests/test_ship_review_findings.py::test_a_decision_line_that_puts_the_approval_off_answers_nothing`, `tests/test_decision_lines.py::test_look_refuses_a_decision_line_whose_approval_is_still_to_come`
- [x] A finding on the Decision line itself is answered by it → `tests/test_ship_review_findings.py::test_a_finding_on_the_decision_line_itself_is_answered_by_it`
- [x] A Decision line that names code places answers no finding there → `tests/test_ship_review_findings.py::test_a_decision_line_that_names_code_places_answers_no_finding_there`
- [x] A Decision line without the owner's words, or outside the ux_reference section, answers nothing → `tests/test_ship_review_findings.py::test_a_decision_line_without_the_owners_words_answers_nothing`, `tests/test_ship_review_findings.py::test_a_decision_line_outside_the_ux_reference_answers_nothing`
- [x] A Decision line whose owner's words say the approval is still to come answers nothing → `tests/test_decision_lines.py::test_a_decision_line_that_says_the_approval_is_not_given_yet_is_not_valid`
- [x] A Decision line inside a fenced code block is not read → `tests/test_decision_lines.py::test_a_decision_line_inside_a_fenced_example_is_not_read`
- [x] A route is read whole with its dots and the home route → `tests/test_decision_lines.py::test_a_route_is_read_whole_with_dots_and_the_home_route`
- [x] A far item that code stamped is answered by a Decision line that names its route and element, and the look block passes → `tests/test_look_decision_placement.py::test_a_far_item_that_code_stamped_is_answered_by_a_decision_that_names_its_route_and_element`
- [x] An align item is answered the same way → `tests/test_look_decision_placement.py::test_an_align_item_is_answered_the_same_way`
- [x] A gap item on a measured pair that look kept is answered by a Decision line naming both controls → `tests/test_look_decision_placement.py::test_a_gap_item_on_a_measured_pair_that_look_kept_is_answered_by_a_decision_naming_both_controls`
- [x] An item of an owner check is never answered by a Decision line → `tests/test_look_decision_placement.py::test_an_item_of_an_owner_check_is_never_answered_by_a_decision`
- [x] A dispute on a measure-rule line (an owner check such as Widths) is refused → `tests/test_look_dispute.py::test_a_dispute_on_a_code_item_or_an_owner_line_is_refused`
- [x] A Decision cite does not clear a measured rule that the reviewer judges, such as Widths on an image with no capture record → `tests/test_look_ends.py::test_a_decision_cite_does_not_clear_a_measured_rule_that_the_reviewer_judges`
- [x] A Decision line that names another pair does not answer a measured pair → `tests/test_look_decision_reach.py::test_a_decision_that_names_another_pair_does_not_answer_a_measured_pair`
- [x] Two captures of the same pixels keep their own routes → `tests/test_look_decision_reach.py::test_two_captures_of_the_same_pixels_keep_their_own_routes`
- [x] A tap, size, colour, radius or weight item with a matching Decision line still fails → `tests/test_look_decision_placement.py::test_an_item_of_another_measured_kind_with_a_matching_decision_still_fails`
- [x] A Decision line that misses the route, the element or the date answers nothing → `tests/test_look_decision_placement.py::test_a_decision_that_misses_the_route_the_element_or_the_date_answers_nothing`
- [x] A Decision line clears only the items of the pages it names; the dispute does not fail on an uncovered item and records only the covered frames → `tests/test_look_decision_reach.py::test_a_decision_clears_only_the_items_of_the_pages_it_names`
- [x] A placement decision leaves a judgement item of the group open → `tests/test_look_decision_reach.py::test_a_decision_for_a_placement_item_leaves_a_judgement_item_of_the_group_open`
- [x] The route comes from the capture record of the reviewed image → `tests/test_look_decision_reach.py::test_the_route_comes_from_the_capture_record_of_the_reviewed_image`
- [x] A Decision line covers the page it names and no page below it → `tests/test_look_decision_reach.py::test_a_decision_covers_the_page_it_names_and_no_page_below_it`
- [x] A Decision line names the element or the measured pair exactly → `tests/test_look_decision_reach.py::test_a_decision_names_the_element_or_the_measured_pair_exactly`
- [x] A date that is no day of the calendar answers nothing → `tests/test_look_decision_reach.py::test_a_date_that_is_no_day_of_the_calendar_answers_nothing`
- [x] A dispute reads the rules, the captures and the images once → `tests/test_look_decision_reach.py::test_a_dispute_reads_the_rules_the_captures_and_the_images_once`
- [x] The review prompt holds the Decision lines of the plans, also in a closing round → `tests/test_ship_review_findings.py::test_the_review_prompt_holds_the_decision_lines_of_the_plans`, `tests/test_ship_review_findings.py::test_a_closing_round_gets_the_decision_lines_too`
- [x] The author guidance names the Decision form beside the decline form, in the fix rules and in the ship refusal → `tests/test_ship_review_findings.py::test_the_author_guidance_names_the_decision_form_beside_the_decline_form`
- [x] look refuses a Decision line whose approval is still to come → `tests/test_decision_lines.py::test_look_refuses_a_decision_line_whose_approval_is_still_to_come`

## Baseline + execution

Result: Passed
Evidence: Each new test was run before its fix. Failed before the fix (round 2: the two still-required and still-needed cases, the percent-encoded route, two captures of the same pixels; the measured-pair gap tests passed once their record was a real capture, so they are guards): the far item that code stamped (refused as code-decided); the code-places finding; seven of the eight pending-approval cases; both fenced-block cases; three of the six route cases (a dotted route, the home route, the home route in backticks); nine reach cases (pages it names, judgement item left open, route from the reviewed capture, a page below the route, a part of a longer name, no quotes, the measured pair, the calendar date, reads once); the three prompt and guidance cases. The look refusal test was added after its fix and was not run red. Passed before the fix, as guards: a finding on the Decision line itself, a line without owner's words, a line outside ux_reference, a finding with no file and line, the valid line with owner's words, a route that ends a sentence, prose with `and/or` and a URL, the whole name of an element, another pair, the page itself and its query, the tap item, the align and gap items, and the cases of a wrong route, element or date in `tests/test_look_decision_placement.py`.
Execution: One builder wrote the commits on the hotfix branch; nothing is pushed.
Removed tests: `test_a_decision_line_that_names_the_element_answers_the_finding` and `test_a_decision_line_answers_only_the_places_it_names` protected that a code place named in a choice answers a finding; that rule is gone, and `test_a_decision_line_that_names_code_places_answers_no_finding_there` proves the opposite. `test_a_far_item_is_answered_by_a_decision_that_names_its_route_and_element` used a far item that code never writes; the stamped-far test replaces it with the same block checks.

## Risks + recovery

A Decision line could clear a placement item the owner did not mean to keep; it must name the exact route and the exact element in backticks or quotes and hold the owner's words and a real date, and accessibility kinds are never answered. Recovery: revert the commits.

- Review declined: .hooks/look_dispute.py:438 the matcher does not check what the owner approved (centre vs off-centre) :: the decision names the route, the element and the kind, in the owner's words with a date; reading the meaning of the words is model judgement, outside the deterministic scope the maintainer set (2026-12-05: deterministic checks, no guessing).
- Review declined: .hooks/challenge.py:551 .hooks/challenge.py:84 a paragraph inserted above a Decision line moves its line number :: after the fix a Decision answers only a finding that cites its own line; a moved line gets a new review citation in the next round, which is the existing rule for every cited line.
- Review declined: .hooks/challenge.py:893 .agents/skills/code-review/references/challenge.md:15 a finding that says the owner never approved the choice is cleared by the line it disputes :: the reviewer cannot see the owner's session; the line must hold the owner's words and a date, and the owner reads the plan in the PR; a false attribution is a plan fault the owner settles, not a check the reviewer can decide.
- Review declined: .hooks/decision_lines.py:17 a four-backtick fence holding a three-backtick fence :: far-fetched: plans hold no nested fence examples of Decision lines; the fence rule matches CommonMark for the common three-backtick case.
- Review declined: .hooks/look_records.py:89 routes are left out of the image key :: the image key change is a separate slice on another branch; this hotfix keeps the develop key.
- Review declined: .features/owner-decision-placement/PLAN.md:58 features/owner-decision-placement/PLAN.md:58 no judge case shows that Claude and Codex read the changed reference text :: no case in tests/agent_checks.py grades those two reference lines; the routes-to-ship and review-only cases passed with both clients on the changed skill packages, five Reader passes covered the text, and a new judge case for two lines is outside this hotfix; the gap is recorded as Not checked in Verification.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Focused tests per fix passed on this branch (`tests/test_look_decision_placement.py`, `tests/test_look_decision_reach.py`, `tests/test_decision_lines.py`, `tests/test_ship_review_findings.py`, `tests/test_look_dispute.py`, `tests/test_look_ends.py`, `tests/test_challenge.py`, `tests/test_challenge_carry.py`, `tests/test_challenge_rules.py`, `tests/test_repointed_old_plans.py`, `tests/test_skill_links.py`, `tests/test_capture_freshness.py`). Reader check on the changed text of `challenge.md` and `checks.md`: five fresh Reader passes, each followed by a rewording; the last pass found no meaning change and no disagreement with the code. Judge cases on the changed skill packages: `tests/agent_checks.py --judge --case routes-to-ship` passed with Claude (`claude-opus-5-5`) and with Codex (`gpt-6-astra`), and `--case review-only` passed with both; each loads the changed skill package and its rule text. Not checked: a case whose grade depends on the two changed reference lines themselves; no existing case grades them. The full suite runs in CI.
E2E: N/A — the changes are check rules proved by the tests above.
Real service: N/A — no outside service is called.
Retro: Escaped bug: no single owner-approval form existed for both checks, so one client release looped, and the first fix did not reach a code-stamped far item. Fix: one parser read by both checks, exact matching, and a test that uses the line that code writes.

Delivery target: Merge
Delivery: Pending — required remote proof.
