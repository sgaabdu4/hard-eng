# A spinner is no loading finding of its own (#1201)

Status: Complete

## Outcome + scope

The loading rule no longer reports a spinner only because the project has a shared skeleton part. The rest of the rule stays: Loading text, a loading branch with no skeleton, a frame inside a loading branch, and the name of the shared skeleton part in the refusal. Non-goals: a new way to tell the two kinds of spinner apart.
Journeys: N/A — one check prints fewer findings; no app screen or message flow changes.

## Sources + coverage

Sources: issue #1201, read in full; the list of the 18 findings of the spinner rule on 34 installed projects, read in full
Reviewer: Not needed — one issue and one short list, both read in full.
Deliverables: None

- #1201, "A spinner animation in UI source of a project with a shared skeleton part is a finding": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); it waits for a rule that can tell the two kinds apart
- The count, 11 of 18 findings show a running action or a refresh: In scope — a spinner alone is no loading finding
- #1201, "The loading rule's refusal names the project's shared skeleton part by its file and name.": In scope — the loading refusal still names the shared skeleton part

## Repository context

Owners: `.hooks/ui_loading.py` (`loading_findings`).
Same cause: the rule judged a mark and could not see what it stands for. Searched `.hooks` for other rules that judge a spinner: the drag rule reads it only to decide if a change needs a video, and the loading branches ask for a loading condition, so both stay.
Single source: `in_button` stays the one test for a busy mark in a button.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's handover prompt of 23 Dec 2026: "Decide design questions yourself."
Decision: take the finding out. Two repairs were built and reviewed. The first read the nearest condition, the second a list of words near the spinner. Each review found more forms that were wrong in both directions. Source text does not say if a spinner stands for content or for an action, so each such rule stops correct work.
Decision: the finding was never in a release, so no installed project holds a record of it.

## Acceptance + steps

- [x] Regression: a spinner alone is no loading finding → `tests/test_ui_spinners.py::test_a_spinner_alone_is_no_loading_finding`; fixed file `.hooks/ui_loading.py`
- [x] Logic: the loading refusal still names the shared skeleton part → `tests/test_ui_spinners.py::test_the_loading_refusal_names_the_shared_skeleton_part_and_its_file`
- [x] Logic: a loading branch that shows only a spinner is still a finding → `tests/test_ui_loading.py::test_loading_branch_needs_a_skeleton`

The tests of the removed finding stay with their forms. Each now states that the form is no finding, under a new name, and the plans that named them say so.

## Baseline + execution

Result: Passed
Evidence: `tests/test_ui_spinners.py` and `tests/test_ui_loading.py` pass on the starting commit.
Execution: One builder: the failing test, then the removal.

## Risks + recovery

- Accepted miss: a spinner that stands for content, with no loading condition that the rule reads, is not reported. A form such as `isLoading ? <Spinner /> : <Rows />` still is. The released version works the same way.
- Recovery: revert the commits of this change.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: The Regression test failed on the code before the change. After it `tests/test_ui_spinners.py` and `tests/test_ui_loading.py` pass.
E2E: N/A — no user journey; the findings are covered by the tests above.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Review: the change goes through `challenge`.
Retro: The finding was built against made-up screens only. Counting it on installed projects before the release showed that most findings were wrong → a new finding is counted on installed projects before it lands.

Delivery target: Merge
Delivery: Pending — required remote proof.
