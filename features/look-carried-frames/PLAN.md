# Name no wrong picture in a carried look Fail line

Status: Complete

## Outcome + scope

A `look` Fail line that a record carried from an earlier run no longer names a picture of this run that it does not describe. `earlier_findings` renamed a frame that no fresh entry of the record maps with the name of the current run, so an old `image-1.png` became the new `image-1.png`. Now the frame field of each parsed Fail item is set to the name of its picture in this run, and a frame that the record has no file for becomes `an earlier picture`. One fault of the same code that the base revision already had is fixed in its own commit: a part was dropped when a file name stood inside its element. Non-goals: the prompt, the rules, the record format, the rule that drops items of images that this run does not hold, and picture identity (how an earlier finding and a closing read match a picture by file name, route and digest). Review rounds 3 to 5 found faults in that identity logic, which the base already had in two forms; the frame fix does not need it, so it left this branch and goes to its own issue.

## Sources + coverage

Sources: issue 860, read in full
Reviewer: N/A — one small source
Deliverables: None

- An earlier Fail item never names another picture of this run: In scope — An earlier Fail item never names another picture of this run: a frame the record has no file for shows `an earlier picture`, also when one item of a line is known and another is not

## Repository context

Owners: `.hooks/look_records.py` (`earlier_findings`, `_reframed`, `shown_line`).
Same cause: `_without_held` reads the same `then` table and keeps a part with an unmapped frame; it now reads the parsed frame field. No other code renames a frame with the current names.
Single source: the table of frame names to files stays in `earlier_findings`; `_reframed` reads the item grammar of `look_answer.py` (`fail_parts`, `part_item`) and keeps no copy of it.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous, set by the coordinator thread; build only, no push.

## Acceptance + steps

- [x] An earlier Fail item never names another picture of this run: a frame the record has no file for shows `an earlier picture`, also when one item of a line is known and another is not → `tests/test_look_carry.py::test_an_earlier_fail_item_with_a_frame_the_record_does_not_know_names_no_picture`.
- [x] An item with a space before the colon (`image-1.png :`) follows its picture after a reorder → `tests/test_look_carry.py::test_an_earlier_fail_item_follows_its_picture_when_the_frames_reorder`.
- [x] Only the frame field of an item is renamed; the element words and the Fix part stay as written → `tests/test_look_carry.py::test_an_earlier_fail_line_keeps_the_fix_part_and_the_element_words`.
- [x] A stored prose part with no colon (`The Save button is clipped on image-1.png.`) follows its picture after a reorder → `tests/test_look_carry.py::test_a_stored_prose_part_follows_its_picture_when_the_frames_reorder`.
- [x] An unknown frame keeps its own item through the checks and shows `an earlier picture` only in the reviewer's text → `tests/test_look_carry.py::test_an_earlier_fail_item_with_a_frame_the_record_does_not_know_names_no_picture`.
- [x] A frame named in the Fix text of an earlier Fail stays as written and the line says that the frame names in its Fix are from the earlier run; a Fix with no frame gets no note → `tests/test_look_carry.py::test_a_frame_in_the_fix_text_of_an_earlier_fail_is_marked_as_the_earlier_runs`, `tests/test_look_carry.py::test_a_fix_text_with_no_frame_is_not_marked`.
- [x] An earlier Fail whose only remaining item has an unknown frame is not listed for a recheck, since the reviewer cannot tie it to a screenshot of this run → `tests/test_look_carry.py::test_an_unknown_frame_item_alone_is_not_listed_for_a_recheck`.
- [x] The frame list of an earlier Fail names only the frames of its remaining items; a part with no frame is for every picture of the record → `tests/test_look_carry.py::test_the_frame_list_of_an_earlier_fail_names_only_the_frames_of_its_items`.
- [x] An item is dropped by its parsed frame field, not by a file name inside its element → `tests/test_look_carry.py::test_an_earlier_item_is_dropped_by_its_frame_field_not_by_a_file_name_in_its_element`.

## Baseline + execution

Result: Passed
Evidence: Before the fix a carried line said `image-1.png: the phone card is cut off`, and `image-1.png` was the desktop picture of the new run. Before round 2 the three tests below failed on the round 1 code; before round 3 the frame-field test failed on the base logic and the unknown-frame and stored-prose tests failed on the round 2 code.
Execution: One builder, this session.

## Risks + recovery

A carried item whose frame the record cannot identify now shows `an earlier picture`, which the reviewer cannot open; before, it showed a wrong frame name. Undo: revert the commit.

## ux_reference

N/A — no visible UI; the text of one recheck line changes.

## Verification

Result: Passed
Evidence: Round 7: the Fix-note test, the lone-unknown-frame test and the frame-list test each failed first on the round 6 code and pass now; 595 look tests passed (every `tests/test_look*.py` file and the test files that name the changed code). Round 6 (picture identity work reverted): `tests/test_look_carry.py` 35 passed, one test for each acceptance row of that round; 591 look tests passed (every `tests/test_look*.py` file and the test files that name `look_records`, `look_ends` or `look.py`). The same file passes in a scratch copy that holds the frame commits and none of the identity commits, and the branch code now equals that copy. Round 3: the frame-field and unknown-frame tests failed on the earlier code and pass now; 386 look tests passed, `all_static.py` 16 of 16, and `hot-paths` and `performance.yaml` on the changed hook files: 0 findings. Round 2: the three new tests failed on the round 1 code (3 failed, 11 passed) and pass now.
Review round 1: the frame rewrite also renamed an element name that looks like a frame; the rewrite took only a frame name followed by `:`.
Review round 2: three faults of one line-wide substitution. `image-1.png :` (a space before the colon, which the answer parser accepts) was missed and sent a finding to the wrong picture; the `Fix:` part was rewritten (`"image-3.png: upload failed"` became `"an earlier picture: upload failed"`); and the carried-name lookup (`_carried_names`) took a frame number of an older review for a line of a fresh review, so an unseen frame went to a held screenshot. The lookup and `FRAME_REF` are removed; `_renamed` set only the frame field of each item parsed by `fail_parts` and `ITEM_START`.
Review round 3: eight points. New in this branch, fixed: an unknown frame was replaced by the placeholder before the line was parsed again, which merged its item into the item before it (now the frame `image-0.png`, which no picture has, keeps the item through measurement and closing-read checks, and `shown_line` renders `an earlier picture` only in the prompt); stored prose with no colon was no longer mapped after a reorder (the frames in opening words and in a part with no item are mapped again, the element and Fix part are not); the preservation test used a `[judgement]` item that the answer parser refuses (it now uses a `[size]` element); the plan claimed that the round 2 record could not be written (claim removed; the answer parser accepts a Fail line with one current frame and an extra frame number) and described the old file name in the recovery note (replaced); the second frame extraction is replaced by `part_item`. Already in the base, fixed in its own commit first: the drop by every frame in a part (now the parsed frame field). No finding declined.
Review rounds 4 to 6: the picture identity work (a match by file name and route, a bare file name as route-less, one capture read) drew new faults at each round: released-writer entries that store the route of the last capture with the same digest, a renamed copy reused for another route, and a route-less clean record that claims a routed finding. A run of the same cases on `origin/develop` and on the branch showed that the branch fixed one case and broke three that the base handled. The frame tests pass without that work, so all of it was reverted, commit by commit, and the cases and a design suggestion are in a separate issue draft.
Review round 7 (batch review of the joined head): two points, both new in this branch and fixed in their own commits. The Fix text stays as written, so after a rename the item named one frame and the Fix another (now a note on the line says that the frame names in its Fix are from the earlier run; mapping them like the item's frame would again rewrite quoted words such as `"image-3.png: upload failed"`, which round 2 fixed, so the note is the smaller correct change). An item with an unknown frame could be the only item left, so the prompt asked for a recheck that the validator could not accept without a current frame, and the frame list named screenshots that no item named (now a line is listed only when a remaining part names a picture of this run or names no frame, and its frame list holds only those pictures). The unknown frame is kept next to a known item (a lone one is not listed) so that the accepted row for an item with an unknown frame still holds. No finding declined.
E2E: N/A — no user journey changes; the tests call `earlier_findings` on records in the real store format.
Real service: N/A — the change calls no outside service.
Retro: (1) the issue had no small repro, so the test writes a record in the real format with two frames and calls `earlier_findings` → `tests/test_look_carry.py::test_an_earlier_fail_item_with_a_frame_the_record_does_not_know_names_no_picture`.
Delivery target: Merge
Delivery: Pending — required remote proof.
