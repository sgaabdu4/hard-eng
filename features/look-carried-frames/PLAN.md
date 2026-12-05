# Name no wrong picture in a carried look Fail line

Status: Complete

## Outcome + scope

A `look` Fail line that a record carried from an earlier run no longer names a picture of this run that it does not describe. `earlier_findings` renamed a frame that no fresh entry of the record maps with the name of the current run, so an old `image-1.png` became the new `image-1.png`. Now a frame name that only carried entries use maps to that entry's file, and a name with no entry becomes `an earlier picture`. Non-goals: the prompt, the rules, the record format and the rule that drops items of images that this run does not hold.

## Sources + coverage

Sources: issue 860, read in full
Reviewer: N/A — one small source
Deliverables: None

- A carried Fail line never names another picture of this run: In scope — A carried Fail line names the file of its carried entry and never an `image-N.png` of this run for another picture

## Repository context

Owners: `.hooks/look_records.py` (`earlier_findings`, `_carried_names`).
Same cause: `_without_held` reads the same `then` table, but it keeps a part with an unmapped frame, so it names no picture; no other code renames a frame with the current names.
Single source: the table of frame names to files stays in `earlier_findings`; `_carried_names` adds the carried entries to it and no copy exists elsewhere (searched `.hooks` for `carried_from`).

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous, set by the coordinator thread; build only, no push.

## Acceptance + steps

- [x] A carried Fail line names the file of its carried entry and never an `image-N.png` of this run for another picture → `tests/test_look_carry.py::test_a_carried_fail_line_never_names_another_picture_of_this_run`.
- [x] A frame name that no entry names shows `an earlier picture` → `tests/test_look_carry.py::test_a_carried_fail_line_with_a_frame_that_no_entry_names_names_no_picture`.
- [x] Only a frame name that starts a Fail part (`image-N.png:`) is renamed; an element name that looks like a frame stays as it is → `tests/test_look_carry.py::test_a_carried_fail_line_keeps_an_element_name_that_looks_like_a_frame`.

## Baseline + execution

Result: Passed
Evidence: Before the fix the first new test failed: the line said `image-1.png: the phone card is cut off`, and `image-1.png` was the desktop picture of the new run.
Execution: One builder, this session.

## Risks + recovery

A carried line that names a picture outside this run now shows its file name, which the reviewer cannot open; before, it showed a wrong frame name. Undo: revert the commit.

## ux_reference

N/A — no visible UI; the text of one recheck line changes.

## Verification

Result: Passed
Evidence: 382 look tests passed (every test file that names `look_records` or `look.py`). Static gates pass in `check --quick`. After review round 1: the element name test failed first (`image-3.png` became `an earlier picture`), then passed; `tests/test_look_carry.py`, `tests/test_look.py` and `tests/test_look_full_read.py` passed; every static gate of the gates file passed; `performance.yaml` on `look_records.py`: 0 findings.
Review round 1: the frame rewrite also renamed an element name that looks like a frame; the rewrite now takes only a frame name followed by `:`.
E2E: N/A — no user journey changes; the tests call `earlier_findings` on records in the real store format.
Real service: N/A — the change calls no outside service.
Retro: (1) the issue had no small repro, so the test writes a record in the real format with a carried entry and calls `earlier_findings` → `tests/test_look_carry.py::test_a_carried_fail_line_never_names_another_picture_of_this_run`.
Delivery target: Merge
Delivery: Pending — required remote proof.
