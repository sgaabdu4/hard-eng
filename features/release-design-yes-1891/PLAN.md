# A release request reads the yes of a landed DESIGN.md change (#1891)

Status: Complete

## Outcome + scope

A release from the shipping base into the default branch passes when its `DESIGN.md` change has a recorded yes in a plan of the same range. The push check after the merge passes too. Non-goals: the form of a yes, the rule for a feature request or a local run, and the rules for new library parts and folders.
Journeys: N/A — Hard Eng has no app screens; the change is inside one check.

## Sources + coverage

Sources: issue #1891, read in full
Reviewer: N/A — one short source.
Deliverables: None

- "A release request whose `DESIGN.md` change has its recorded yes in a plan of the same range passes. The push check after the merge passes too.": In scope — a release request and the push after its merge accept the landed yes
- "A `DESIGN.md` change in that range with no recorded yes is still refused.": In scope — a release whose own range holds no yes is refused
- "A feature request with no yes, or with an old yes from an earlier branch, is still refused.": In scope — an edit that the shipping base lacks needs its own yes
- "One test for each forge.": In scope — a release request and the push after its merge accept the landed yes

## Repository context

Owners: `.hooks/design_change.py` (`edit_refusals`: the yes for a `DESIGN.md` edit); `.hooks/comments.py` calls it and knows the range of the request.
Same cause: #1549 was the same fault in the commit order rules. `changed_plans` has one other reader, `agreed_and_entered`, for new library parts and folders. That check compares the files with the shipping base too, so a release has no new part to ask about and is not refused.
Single source: `edit_refusals` stays the one owner of this refusal; `changed_plans` stays the one reader of the plans.

## Decisions + authorization

Blockers: None
Authority: Autonomous — the maintainer asked for this fix and its release as soon as possible, and left design choices to the builder.

- Decision: first read the plans of the branch, as today. Only when the branch leaves `DESIGN.md` as the shipping base holds it, also read the plans of the request's own range. The change then came in through the shipping base.
- Decision: a landed yes does not cover a `DESIGN.md` edit that only the release branch holds. That edit needs a yes in a plan that the shipping base lacks.
- Decision: the rule asks Git and not the forge's settings, so it is the same on GitHub, on GitLab and on a local run.

## Acceptance + steps

- [x] Regression: a release accepts the landed yes that the feature request accepted; `.hooks/design_change.py`, `.hooks/comments.py` → `tests/test_design_release.py::test_a_landed_design_yes_counts_in_the_release`
- [x] Regression: a release request and the push after its merge accept the landed yes, on GitHub and on GitLab; `.hooks/design_change.py`, `.hooks/comments.py` → `tests/test_design_release.py::test_a_release_request_and_the_push_after_it_read_the_landed_design_yes`
- [x] Logic: a release whose own range holds no yes is refused, also when an earlier release had one → `tests/test_design_release.py::test_a_release_with_no_yes_of_its_own_range_is_refused`
- [x] Logic: an edit that the shipping base lacks needs its own yes → `tests/test_design_release.py::test_an_edit_that_the_shipping_base_lacks_needs_its_own_yes_in_a_release`

## Baseline + execution

Result: Passed
Evidence: On the starting code `tests/test_design_edit.py`, `tests/test_design_change.py` and `tests/test_design_yes.py` pass, exit 0.
Execution: One builder. Order: this plan, the failing tests, the fix, the record of the results.

## Risks + recovery

- Limit: a plan that was removed before the release gives no yes, as in a feature request.
- Limit: when the default branch holds another `DESIGN.md` text that the shipping base lacks, the release is judged as before: a plan that the shipping base lacks must hold the yes.
- Cost: one more read of the changed plans, only when `DESIGN.md` changed and the branch's own plans hold no yes.
- Recovery: revert the fix commit; no state is stored.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On the commit with only the tests, 5 cases of `tests/test_design_release.py` failed: the local release range, and the release request and the push after its merge on each forge. After the fix all 12 cases pass, with `tests/test_design_edit.py`, `tests/test_design_change.py` and `tests/test_design_yes.py`: 239 passed, exit 0. Each Regression row fails on the code before the fix. A real release with a hosted CI run was not done.
E2E: N/A — a check with no user journey.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: Escaped bug: the yes was read from the shipping base only, and no test ran this rule on a release range → the four tests above run it as a release request and as the push after the merge, on each forge.

Delivery target: Merge
Delivery: Pending — required remote proof.
