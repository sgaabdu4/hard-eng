# One Decision line answers challenge and a placement item of look

Status: Complete

## Outcome + scope

An owner's `Decision:` line in the plan's ux_reference section answers two things that loop today:
- a challenge finding that cites the line or names the element it decides;
- a measured look item of a placement kind (`far`, `align`, `gap`) when the line names the route and the element and holds a date, through `look --dispute`.

It never answers `size`, `tap`, contrast or any other measured kind. The answered item stays in the record as "not counted: answered by owner decision <plan:line>".

Non-goals: any weaker rule, a new command or flag.

## Sources + coverage

Sources: N/A — the request is the only source: the maintainer's brief for the owner-decision slice and its addition for placement items, read in full.

## Repository context

Owners: `.hooks/decision_lines.py` owns the `Decision:` line form; `.hooks/look_ends.py` and `.hooks/challenge.py` read it; `.hooks/look_dispute.py` answers a placement item.
Same cause: challenge read only `Review declined:` lines and look let a Decision line clear only judgement items, so one owner approval had no form both checks accept.
Single source: one parser in `decision_lines.py`, used by challenge and look.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: The maintainer approved the owner-decision fix as its own release, so a client merge that waits on it can go ahead.

## Acceptance + steps

- [x] One valid `Decision:` line answers a challenge finding that names its element → `tests/test_ship_review_findings.py::test_a_decision_line_that_names_the_element_answers_the_finding`
- [x] A finding on the Decision line itself is answered by it → `tests/test_ship_review_findings.py::test_a_finding_on_the_decision_line_itself_is_answered_by_it`
- [x] A Decision line answers only the places it names → `tests/test_ship_review_findings.py::test_a_decision_line_answers_only_the_places_it_names`
- [x] A Decision line with no owner words, or outside the ux_reference section, answers nothing → `tests/test_ship_review_findings.py::test_a_decision_line_without_the_owners_words_answers_nothing`
- [x] A far item is answered by a Decision line that names its route and element, and the look block passes → `tests/test_look_decision_placement.py::test_a_far_item_is_answered_by_a_decision_that_names_its_route_and_element`
- [x] A tap item with a matching Decision line still fails → `tests/test_look_decision_placement.py::test_a_tap_item_with_a_matching_decision_still_fails`
- [x] A Decision line that misses the route, the element or the date answers nothing → `tests/test_look_decision_placement.py::test_a_decision_that_misses_the_route_the_element_or_the_date_answers_nothing`

## Baseline + execution

Result: Passed
Evidence: The new tests failed before the fix and passed after it, on the builder's branch.
Execution: One builder wrote the commit; the maintainer moved it onto `develop` as its own release.

## Risks + recovery

A Decision line could clear a placement item the owner did not mean to keep; it must name the route and the element and hold the owner's words and a date, and accessibility kinds are never answered. Recovery: revert the commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: On this branch, from `develop`: `tests/test_look_decision_placement.py`, `tests/test_ship_review_findings.py`, `tests/test_look_ends.py` and `tests/test_look_dispute.py` passed (87 tests); `tests/test_skill_links.py`, `tests/test_challenge_carry.py` and `tests/test_capture_freshness.py`, which read the changed skill files, passed (80 tests); all 16 static gates passed. The full suite runs in CI.
E2E: N/A — the changes are check rules proved by the tests above.
Real service: N/A — no outside service is called.
Retro: Escaped bug: no single owner-approval form existed for both checks, so one client release looped about 10 rounds. Fix: one parser read by both checks, with accessibility items never answered.

Delivery target: Merge
Delivery: Pending — required remote proof.
