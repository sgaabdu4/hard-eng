# A server edit after a capture, and a spinner in place of a button, pass (#1860)

Status: Ready

## Outcome + scope

The local screen proof no longer refuses a capture for a later edit of a file that is no screen file, and the loading rule no longer reports a spinner that takes the place of a button. Non-goals: the carry of a capture to a commit, and a spinner in place of a button that an early return shows.
Journeys: N/A — two checks print fewer findings; no app screen or message flow changes.

## Sources + coverage

Sources: issue #1860, read in full
Reviewer: N/A — one small source, the issue, which quotes the three points of a finished review.
Deliverables: None

- #1860, "the first compares screen files only": In scope — an edit of a server file or of an untracked log after the capture passes
- #1860, a screen file that was put back after the capture: In scope — a screen file that was put back after the capture is still named
- #1860, "`{isSaving ? <Spinner /> : <Button>Save</Button>}`, is a finding in a project with a shared skeleton part": In scope — a spinner whose other arm is a button is quiet
- #1860, "The same for Flutter": In scope — the Flutter form is quiet too

## Repository context

Owners: `.hooks/capture_fresh.py` (`predates_edit`); `.hooks/ui_loading.py` (`shown_spinners`, `action_swap`).
Same cause: both rules read more than what they judge. Searched `.hooks` for other readers of `dirty_files` and for other callers of `action_swap`: `capture_carried` compares all files on purpose, since a commit can hold a change of any of them, and the branches of the loading rule already ask `action_swap`.
Single source: `ui_patterns` names the screen files and `action_swap` names the state of an action; both are used, not copied.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's handover prompt of 23 Dec 2026: "Decide design questions yourself."

## Acceptance + steps

- [ ] Regression: an edit of a server file or of an untracked log after the capture passes → `tests/test_capture_carry.py::test_an_edit_of_no_screen_file_after_the_capture_passes`; fixed file `.hooks/capture_fresh.py`
- [ ] Logic: a screen file that was put back after the capture is still named → `tests/test_capture_carry.py::test_a_screen_file_put_back_after_the_capture_refuses_it`
- [ ] Regression: a spinner whose other arm is a button is quiet, and the Flutter form is quiet too → `tests/test_ui_spinners.py::test_a_spinner_that_takes_the_place_of_a_button_is_quiet`; fixed file `.hooks/ui_loading.py`

## Baseline + execution

Result: Passed
Evidence: `tests/test_capture_carry.py` and `tests/test_ui_spinners.py` pass on the starting commit.
Execution: One builder: the failing tests, then the fix.

## Risks + recovery

- Limit: a later edit of a file outside `ui_paths` that a screen loads is not seen before the commit. It was not seen before #1516 either.
- Limit: a spinner that an early return shows in place of a button is still a finding.
- Recovery: revert the commits of this branch.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
