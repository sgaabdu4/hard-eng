# Name no wrong picture in a carried look Fail line

Status: Complete

## Outcome + scope

A `look` Fail line that a record carried from an earlier run no longer names a picture of this run that it does not describe. `earlier_findings` renamed a frame that no fresh entry of the record maps with the name of the current run, so an old `image-1.png` became the new `image-1.png`. Now the frame field of each parsed Fail item is set to the name of its picture in this run, and a frame that the record has no file for becomes `an earlier picture`. Two faults of the same code that the base revision already had are fixed in their own commits: the earlier finding matched a picture by file name alone, not by file name and route, and a part was dropped when a file name stood inside its element. Non-goals: the prompt, the rules, the record format and the rule that drops items of images that this run does not hold.

## Sources + coverage

Sources: issue 860, read in full
Reviewer: N/A — one small source
Deliverables: None

- An earlier Fail item never names another picture of this run: In scope — An earlier Fail item never names another picture of this run: a frame the record has no file for shows `an earlier picture`, also when one item of a line is known and another is not

## Repository context

Owners: `.hooks/look_records.py` (`earlier_findings`, `_reframed`, `shown_line`, `picture_ids`).
Same cause: `_without_held` reads the same `then` table and keeps a part with an unmapped frame; it now reads the parsed frame field. No other code renames a frame with the current names.
Single source: the table of frame names to files stays in `earlier_findings`; `_reframed` reads the item grammar of `look_answer.py` (`fail_parts`, `part_item`) and keeps no copy of it; the picture identity (file name and route) comes from `picture_ids`, which `ends_of` now shares.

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
- [x] An earlier finding of one route is not carried to another route of the same file name → `tests/test_look_carry.py::test_an_earlier_finding_of_one_route_is_not_carried_to_another_route_of_the_same_name`.
- [x] An item is dropped by its parsed frame field, not by a file name inside its element → `tests/test_look_carry.py::test_an_earlier_item_is_dropped_by_its_frame_field_not_by_a_file_name_in_its_element`.
- [x] An old record with no stored route follows its file name when the pictures reorder → `tests/test_look_carry.py::test_an_old_record_with_no_route_follows_its_file_name_when_the_pictures_reorder`.
- [x] Two routes whose captures have the same bytes, saved under two file names, each keep their own earlier finding: the route comes from the capture of that file name and digest together → `tests/test_look_carry.py::test_two_routes_with_the_same_picture_bytes_keep_their_own_earlier_finding`.
- [x] A stored entry whose picture is a bare file name (saved for a screenshot with no measure record) is route-less: a browser capture of the same name keeps its earlier finding → `tests/test_look_carry.py::test_a_bare_stored_picture_follows_its_file_name_when_the_capture_has_a_route`.
- [x] One review step reads the capture records once, and `earlier_findings`, `picture_ids` and `ends_of` take the parsed records instead of opening the files again → `tests/test_look_carry.py::test_one_review_step_reads_the_capture_records_once_for_the_earlier_findings_and_the_ends`.

## Baseline + execution

Result: Passed
Evidence: Before the fix a carried line said `image-1.png: the phone card is cut off`, and `image-1.png` was the desktop picture of the new run. Before round 2 the three tests below failed on the round 1 code.
Execution: One builder, this session.

## Risks + recovery

A carried item whose frame the record cannot identify now shows `an earlier picture`, which the reviewer cannot open; before, it showed a wrong frame name. Undo: revert the commit.

## ux_reference

N/A — no visible UI; the text of one recheck line changes.

## Verification

Result: Passed
Evidence: Round 5: the route test and the bare-picture test each failed first (the earlier finding was dropped), and the read-count test failed first (3 reads of the capture records in one review step, 1 now); all pass now. Round 5 gates: 596 look tests passed (every `tests/test_look*.py` file and the test files that name `look_records`, `look_ends` or `look.py`). Round 4: the old-record test failed first (the finding was dropped) and passes now. Round 4 gates: 406 look tests passed (every test file that names `look_records`, `look.py` or `look_ends`); `all_static.py` 16 of 16; `hot-paths` and `performance.yaml` on `look_records.py`: 0 findings. Round 3: the route and frame-field tests failed on the base logic (1 failed each), the unknown-frame and stored-prose tests failed on the round 2 code (2 failed), and all pass now; 386 look tests passed (the 20 test files that name `look_records` or `look.py`), and 23 more in `test_look_ends.py` and `test_look_free_space.py`, which name `look_ends`. `all_static.py`: 16 of 16 static gates pass. `hot-paths` and `performance.yaml` on `look_records.py`, `look_ends.py` and `look.py`: 0 findings. Round 2: the three new tests failed on the round 1 code (3 failed, 11 passed) and pass now; tests/test_look_carry.py 33 passed. 383 look tests passed (the 20 test files that name `look_records` or `look.py`). `all_static.py`: 16 of 16 static gates pass. `hot-paths .hooks/look_records.py`: 0 findings; `performance.yaml` on `look_records.py`: 0 findings.
Review round 1: the frame rewrite also renamed an element name that looks like a frame; the rewrite took only a frame name followed by `:`.
Review round 2: three faults of one line-wide substitution. `image-1.png :` (a space before the colon, which the answer parser accepts) was missed and sent a finding to the wrong picture; the `Fix:` part was rewritten (`"image-3.png: upload failed"` became `"an earlier picture: upload failed"`); and the carried-name lookup (`_carried_names`) took a frame number of an older review for a line of a fresh review, so an unseen frame went to a held screenshot. The lookup and `FRAME_REF` are removed; `_renamed` set only the frame field of each item parsed by `fail_parts` and `ITEM_START`.
Review round 3: eight points. New in this branch, fixed: an unknown frame was replaced by the placeholder before the line was parsed again, which merged its item into the item before it (now the frame `image-0.png`, which no picture has, keeps the item through measurement and closing-read checks, and `shown_line` renders `an earlier picture` only in the prompt); stored prose with no colon was no longer mapped after a reorder (the frames in opening words and in a part with no item are mapped again, the element and Fix part are not); the preservation test used a `[judgement]` item that the answer parser refuses (it now uses a `[size]` element); the plan claimed that the round 2 record could not be written (claim removed; the answer parser accepts a Fail line with one current frame and an extra frame number) and described the old file name in the recovery note (replaced); the second frame extraction is replaced by `part_item`. Already in the base, fixed in their own commits first: the match by file name alone (now file name and route, shared with the closing read), and the drop by every frame in a part (now the parsed frame field). No finding declined.
Review round 4: an entry from before routes were stored holds a file name only, so the file-plus-route match dropped its finding after a recapture of the same route in reverse order (new in this branch, fixed): an entry with no stored picture is matched by file name alone, as the base did, and an entry with a stored picture is matched by file name and route.
Review round 5: three points, all in this branch's code and fixed in their own commits. The route came from the screenshot digest alone, so two routes with the same bytes under two file names took the route of the last record (now the file name and digest together). A stored picture that was a bare file name (kept by `Ends.mark` for a screenshot with no measure record) blocked the file name match after a browser capture of the same name (now a bare picture counts as route-less). `ends_of` and `earlier_findings` each opened and parsed the capture records in one run (now `review` reads them once and passes them to both). No finding declined.
E2E: N/A — no user journey changes; the tests call `earlier_findings` on records in the real store format.
Real service: N/A — the change calls no outside service.
Retro: (1) the issue had no small repro, so the test writes a record in the real format with two frames and calls `earlier_findings` → `tests/test_look_carry.py::test_an_earlier_fail_item_with_a_frame_the_record_does_not_know_names_no_picture`.
Delivery target: Merge
Delivery: Pending — required remote proof.
