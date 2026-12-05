# Name no wrong picture in a carried look Fail line

Status: Complete

## Outcome + scope

A `look` Fail line that a record carried from an earlier run no longer names a picture of this run that it does not describe. `earlier_findings` renamed a frame that no fresh entry of the record maps with the name of the current run, so an old `image-1.png` became the new `image-1.png`. Now the frame field of each parsed Fail item is set to the name of its picture in this run, and a frame that the record has no file for becomes `an earlier picture`. Non-goals: the prompt, the rules, the record format and the rule that drops items of images that this run does not hold.

## Sources + coverage

Sources: issue 860, read in full
Reviewer: N/A — one small source
Deliverables: None

- An earlier Fail item never names another picture of this run: In scope — An earlier Fail item never names another picture of this run: a frame the record has no file for shows `an earlier picture`, also when one item of a line is known and another is not

## Repository context

Owners: `.hooks/look_records.py` (`earlier_findings`, `_renamed`).
Same cause: `_without_held` reads the same `then` table, but it keeps a part with an unmapped frame, so it names no picture; no other code renames a frame with the current names.
Single source: the table of frame names to files stays in `earlier_findings`; `_renamed` reads the item grammar of `look_answer.py` (`fail_parts`, `ITEM_START`) and keeps no copy of it.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous, set by the coordinator thread; build only, no push.

## Acceptance + steps

- [x] An earlier Fail item never names another picture of this run: a frame the record has no file for shows `an earlier picture`, also when one item of a line is known and another is not → `tests/test_look_carry.py::test_an_earlier_fail_item_with_a_frame_the_record_does_not_know_names_no_picture`.
- [x] An item with a space before the colon (`image-1.png :`) follows its picture after a reorder → `tests/test_look_carry.py::test_an_earlier_fail_item_follows_its_picture_when_the_frames_reorder`.
- [x] Only the frame field of an item is renamed; the element words and the Fix part stay as written → `tests/test_look_carry.py::test_an_earlier_fail_line_keeps_the_fix_part_and_the_element_words`.

## Baseline + execution

Result: Passed
Evidence: Before the fix a carried line said `image-1.png: the phone card is cut off`, and `image-1.png` was the desktop picture of the new run. Before round 2 the three tests below failed on the round 1 code.
Execution: One builder, this session.

## Risks + recovery

A carried line that names a picture outside this run now shows its file name, which the reviewer cannot open; before, it showed a wrong frame name. Undo: revert the commit.

## ux_reference

N/A — no visible UI; the text of one recheck line changes.

## Verification

Result: Passed
Evidence: Round 2: the three new tests failed on the round 1 code (3 failed, 11 passed) and pass now; tests/test_look_carry.py 33 passed. 383 look tests passed (the 20 test files that name `look_records` or `look.py`). `all_static.py`: 16 of 16 static gates pass. `hot-paths .hooks/look_records.py`: 0 findings; `performance.yaml` on `look_records.py`: 0 findings.
Review round 1: the frame rewrite also renamed an element name that looks like a frame; the rewrite took only a frame name followed by `:`.
Review round 2: three faults of one line-wide substitution. `image-1.png :` (a space before the colon, which the answer parser accepts) was missed and sent a finding to the wrong picture; the `Fix:` part was rewritten (`"image-3.png: upload failed"` became `"an earlier picture: upload failed"`); and the carried-name lookup (`_carried_names`) took a frame number of an older review for a line of a fresh review, so an unseen frame went to a held screenshot. A real `look` cannot write the hand-made record that the lookup needed: `combined` keeps the older frame names on carried entries only for images with no Fail, while its Fail lines come from the fresh review (or, with no fresh review, name images that the record no longer holds). The lookup and `FRAME_REF` are removed; `_renamed` sets only the frame field of each item parsed by `fail_parts` and `ITEM_START`.
E2E: N/A — no user journey changes; the tests call `earlier_findings` on records in the real store format.
Real service: N/A — the change calls no outside service.
Retro: (1) the issue had no small repro, so the test writes a record in the real format with two frames and calls `earlier_findings` → `tests/test_look_carry.py::test_an_earlier_fail_item_with_a_frame_the_record_does_not_know_names_no_picture`.
Delivery target: Merge
Delivery: Pending — required remote proof.
