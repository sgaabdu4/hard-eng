# A server edit after a capture passes (#1860)

Status: Complete

## Outcome + scope

The local screen proof no longer refuses a capture for a later edit of a file that is no screen file. Non-goals: the carry of a capture to a commit.
Journeys: N/A — one check prints fewer findings; no app screen or message flow changes.

## Sources + coverage

Sources: issue #1860, read in full
Reviewer: N/A — one small source, the issue, which quotes the three points of a finished review.
Deliverables: None

- #1860, "the first compares screen files only": In scope — an edit of a server file or of an untracked log after the capture passes
- #1860, a screen file that was put back after the capture: In scope — a screen file that was put back after the capture is still named
- #1860, "`{isSaving ? <Spinner /> : <Button>Save</Button>}`, is a finding in a project with a shared skeleton part", and "The same for Flutter": In scope — no spinner is a finding of its own any more

## Repository context

Owners: `.hooks/capture_fresh.py` (`predates_edit`).
Same cause: the rule read more than what it judges. Searched `.hooks` for other readers of `dirty_files`: `capture_carried` compares all files on purpose, since a commit can hold a change of any of them.
Single source: `ui_patterns` names the screen files; it is used, not copied.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's handover prompt of 23 Dec 2026: "Decide design questions yourself."

## Acceptance + steps

- [x] Regression: an edit of a server file or of an untracked log after the capture passes → `tests/test_capture_carry.py::test_an_edit_of_no_screen_file_after_the_capture_passes`; fixed file `.hooks/capture_fresh.py`
- [x] Logic: a screen file that was put back after the capture is still named → `tests/test_capture_carry.py::test_a_screen_file_put_back_after_the_capture_refuses_it`
- [x] Logic: no spinner is a finding of its own any more → `tests/test_ui_spinners.py::test_a_spinner_alone_is_no_loading_finding`

## Baseline + execution

Result: Passed
Evidence: `tests/test_capture_carry.py` and `tests/test_ui_spinners.py` pass on the starting commit.
Execution: One builder: the failing tests, then the fix.

## Risks + recovery

- Limit: a later edit of a file outside `ui_paths` that a screen loads is not seen before the commit. It was not seen before #1516 either.
- Recovery: revert the commits of this branch.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: The Regression tests failed on the code before the fix. After it `tests/test_capture_carry.py`, `tests/test_ui_spinners.py`, `tests/test_ui_loading.py` and `tests/test_local_ui_proof.py` pass.
E2E: N/A — no user journey; the findings are covered by the tests above.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Review: the joined group went through `challenge`.
Retro: A rule that compares more files, or finds more marks, had no test with a file or a form that must stay quiet → the Regression tests above now fail for that gap.

Delivery target: Merge
Delivery: Pending — required remote proof.
