# Make the design review end: decisions for the reviewer, one open read, then closing reads

Status: Complete

## Outcome + scope

The design review (`look`) now ends by rule. The plan records the product decisions of the screens that it changes as `Decision:` lines in its ux_reference, and the reviewer gets them as criteria: a point that goes against a recorded decision is not a fault. A dispute can cite such a line, and it then clears a `[judgement]` item. The look record keeps every decision that the reviewer got, and the `Look review:` block lists them. The first read of a picture on a branch is its one open read: the reviewer reports every fault and sorts each `[judgement]` point as real, remote, more than the outcome needs, or against a decision, and reports only the real ones. A later read of that picture is a closing read: a new `[judgement]` item in it does not count. A `[judgement]` item on a picture that the change did not touch does not count. Items of a measured kind count in every read. Each After image now needs one clean read at its current content, not two. Every item that does not count stays in the record and in the printed block, with its reason. Before, every read was a new hunt by taste, the reviewer never saw the product decisions, and a review ended only when a reviewer happened to find nothing. Non-goals: the measured checks, the rules that the reviewer judges, the code review, and `--all`, which still sends every image.

## Sources + coverage

Sources: the maintainer's words in session, read in full: "Dont you think we need to give some context of decisions to the fresh reviewer otherwise design is so personalised". The five points that the maintainer then approved with "yes", each read in full: decisions go to the reviewer, a dispute can cite a decision line, the PR lists every decision that was used, the same end rule as the code review, and judgement points only on pictures that the change touched. The coordinator's report of the look records of two installed projects, read in full: one reviewer program passed 27 pictures twice and another then failed 7 judgement points on the same screens. In the other project the same dialogs failed three runs in a row on judgement items that went against choices that the maintainer had approved, on screens that the change did not touch.
Reviewer: N/A — one source
Deliverables: None

- Give the reviewer the decisions as context: In scope — The reviewer gets the decisions and the block lists them
- Decisions go to the reviewer: In scope — The reviewer gets the decisions and the block lists them
- A dispute can cite a decision line: In scope — A dispute that cites a decision line clears the judgement item
- The PR lists every decision that was used: In scope — The reviewer gets the decisions and the block lists them
- Same end rule as the code review: In scope — A new judgement item in a closing read is not counted and the read is clean
- Judgement points only on pictures the change touched: In scope — A judgement item on a picture that the change did not touch does not count

## Repository context

Owners:
- `.hooks/look_ends.py` (new module) owns the end rule: `decisions_of` reads the Decision lines of a committed plan, `ends_of` finds which pictures of a run are in a closing read and which ones the change did not touch, `without_uncounted` and `drop_parts` move the items that do not count out of the Fail lines, and `block_lines` writes the decision and not counted lines of the block.
- `.hooks/look.py` owns the reviewer task (`PROMPT`, `DECISIONS_SECTION`, `FINDINGS_NOTE`), `plan_decisions`, `review` and `look_command`, and the block (`block_text`, `BLOCK_KEYS`).
- `.hooks/look_dispute.py` owns disputes: `decision_cites` and `by_decision` clear an item by a Decision line, and `settled` saves and prints every dispute.
- `.hooks/look_passes.py` owns the count of clean reads: `NEEDED` is one, `on_this_branch` is the one test of a commit on the branch, and `with_cleared` gives a pass after a dispute by a decision.
- `.hooks/look_records.py` puts the decisions in the key of each image (`image_keys`, `carried_record`). `.hooks/ui_proof.py` asks ship ready for one clean read (`look_problem`, `clean_read_problem`).
- `features/look-two-reads/PLAN.md` is the plan of the rule that this change replaces in part; its acceptance lines now name the tests of the new rule.

Same cause: the design review had no end rule and no product context. Each read was a fresh hunt by a session with no stake in the earlier reads, with only the rules and the pictures. A reviewer that is asked for faults finds some, and taste differs from run to run, so points flipped between runs and programs. A choice that the maintainer had approved looked like a fault to a reviewer that did not know it, and the only dispute was a measured value, the markup or a DESIGN.md line, none of which records a product choice. The code review had the same shape and got its end rule in `features/review-ends/PLAN.md`; this change gives the design review the same end.

Decision: five parts, one for each approved point.

- Decisions. A Decision line is `Decision: <the choice> — <the maintainer's words or the place where it was approved>`, in the ux_reference of the plan, read from the committed plan as the Rules lines are. `look --plan` refuses a Decision line with no part after the dash. The reviewer gets the words of each line, without its place, so a line that moves in the plan does not void the reads. The words are part of the key of each image, so a changed decision reopens the images.
- Dispute by a decision. When a `--cite` range of a plan holds a Decision line that the reviewer of the record got, code clears the group of the item: each item leaves its Fail line as not counted, with the reason `against decision <plan>:<line>`. No reviewer runs, since a decision overrides a premise and does not contradict it, so the old question would always answer `stands`. Only a `[judgement]` item can be cleared this way; a measured item is refused and keeps every existing dispute rule. A Decision line that the reviewer did not get is refused. The picture then gets the pass of its read, because the read has no counted Fail left; a dispute that a reviewer disproves still gives none.
- The block lists the decisions. The record holds `decisions` (each line with its place in the plan) and `not_counted` (rule, item, reason). `block_text` prints one `- decision:` line and one `- not counted:` line for each, so `pr-text` and ship read them as block lines, not rule lines, and ship compares the whole block with the record as before.
- One open read. The identity of a picture is its file name, which the record already keeps and which a capture again after a fix keeps (`browser capture --name`); its bytes change with each fix. A picture is in a closing read when a clean or findings record of a head after the branch point holds an entry with that file name that its own run read. In a closing read, a `[judgement]` item counts only when its rule, its frame and its element are those of an earlier point that the run rechecks; any other one is not counted with the reason `new in a closing read`. With no counted Fail left, the read is clean. Every read gets the four kinds in its task, and a closing read also gets the list of its pictures.
- Touched pictures. A picture is untouched when a capture taken from a clean checkout at the branch point or before it has the same bytes. A `[judgement]` item on it is not counted with the reason `picture not touched by this change`. A picture with no such capture is new or changed, so its items count. When the branch point is not known, no picture is untouched and `look` prints that every judgement item counts.

An item of a measured kind, a code part and every owner line count in every read. The rule of `features/look-two-reads` that asked for two separate clean reads of each After image is replaced: one clean read at the current content is enough, since a second read can no longer add a counted judgement point.
Single source: `ends_of` and `without_uncounted` in `.hooks/look_ends.py` for every read; `decisions_of` for the reviewer task, the record and the dispute.

Escaped bug: the fault is on `main`. The look tests proved what one read finds and that a Fail blocks ship. None asked what makes a series of reads end, because each test ran one or two reads with a stand-in reviewer that answered the same way. The new tests give the stand-in reviewer a new point in a later read and prove that it does not count.

## Decisions + authorization

Blockers: None
Handoff: None
Authority: Explicit: the maintainer gave the five points in session and approved them with "yes", with the words under Sources.

Removed test: tests/test_look_full_read.py :: test_ready_refuses_an_image_that_a_changing_fix_has_read_once :: it proved that one read of a changed image did not satisfy ready; one read is now the rule, and `test_ready_passes_once_a_fix_reads_the_changed_image` proves it
Removed test: tests/test_look_full_read.py :: test_a_rerun_at_the_same_head_reads_only_the_image_with_one_read_and_ready_passes :: it proved the second read of a changed image at the same head; no second read is needed, `test_ready_passes_once_a_fix_reads_the_changed_image` proves the fix path reaches ready, and `tests/test_look.py::test_a_second_run_at_the_same_head_keeps_the_first_verdict` proves that a clean head is not run again
Removed test: tests/test_look_full_read.py :: test_look_all_at_a_clean_head_with_two_reads_sends_every_image :: renamed for one read; `test_look_all_at_a_clean_head_sends_every_image` proves it
Removed test: tests/test_look_full_read.py :: test_look_all_sends_every_image_even_when_each_has_two_reads :: renamed for one read; `test_look_all_sends_every_image_even_when_each_has_a_read` proves it
Removed test: tests/test_look_full_read.py :: test_a_later_head_that_changes_only_a_test_keeps_the_two_reads :: renamed for one read; `test_a_later_head_that_changes_only_a_test_keeps_the_read` proves it
Removed test: tests/test_look_full_read.py :: test_a_first_clean_run_does_not_satisfy_ship_ready :: it proved the two-read rule that this change replaces; `test_a_first_clean_run_satisfies_ship_ready` proves the new rule
Removed test: tests/test_look_full_read.py :: test_a_second_run_at_the_same_head_satisfies_ship_ready :: a first clean run satisfies ready now, which `test_a_first_clean_run_satisfies_ship_ready` proves; `tests/test_look.py::test_a_second_run_at_the_same_head_keeps_the_first_verdict` proves what a second run at the head does
Removed test: tests/test_look_full_read.py :: test_the_printed_step_gives_the_second_read_and_ship_ready_then_passes :: the step is printed now only when a clean record has an image with no read, which happens after a disproved dispute; `tests/test_look_dispute.py::test_a_disproved_dispute_gives_no_pass_and_a_clean_read_then_satisfies_ship_ready` proves the step and that ready then passes
Removed test: tests/test_look_full_read.py :: test_after_a_findings_run_a_fix_sends_the_changed_image_and_each_image_with_one_read :: with one read no image waits for a second one; `test_after_a_findings_run_a_fix_sends_only_the_changed_image` proves that a fix reopens only the changed image
Removed test: tests/test_look_full_read.py :: test_a_picture_that_fails_on_its_second_read_loses_its_passes :: a later read can no longer add a counted judgement Fail on a picture that passed; `test_a_findings_run_that_names_no_image_clears_the_passes_of_each_image_it_sent` proves that a counted Fail clears the reads, and `tests/test_look_ends.py::test_a_new_judgement_item_in_a_closing_read_is_not_counted_and_the_read_is_clean` proves that a new point does not count
Removed test: tests/test_look_full_read.py :: test_ship_ready_refuses_an_old_format_record_with_one_read :: one read is now enough; `test_ship_ready_passes_an_old_format_record_with_one_read` proves that an old record counts as that read
Removed test: tests/test_look_full_read.py :: test_ship_ready_passes_when_two_runs_of_the_branch_read_the_image :: renamed for one read; `test_ship_ready_passes_when_a_run_of_the_branch_read_the_image` proves it
Removed test: tests/test_look_full_read.py :: test_a_second_screen_with_one_read_does_not_reopen_a_screen_with_two_reads :: it proved that a record whose images had two reads was not passed over for one with more images and one read; every read image can be held back now, `test_ready_passes_once_a_fix_reads_the_changed_image` proves that a fix reopens only what it changed, and the tests of `tests/test_look_findings_cover.py` prove which record holds images back
Removed test: tests/test_look_full_read.py :: test_a_newer_record_of_another_branch_does_not_reopen_an_image_with_two_reads :: renamed for one read; `test_a_newer_record_of_another_branch_does_not_reopen_an_image_with_a_read` proves it
Removed test: tests/test_look_full_read.py :: test_a_findings_record_cut_to_the_images_with_two_reads_still_holds_them_back :: the cut to images with two reads is gone, since one read holds an image back; `tests/test_look_findings_cover.py::test_a_findings_record_covers_each_image_that_holds_no_fail` proves that a findings record holds back each image with no Fail
Removed test: tests/test_look_dispute.py :: test_a_disproved_dispute_gives_no_pass_and_two_clean_reads_then_satisfy_ship_ready :: renamed for one read; `test_a_disproved_dispute_gives_no_pass_and_a_clean_read_then_satisfies_ship_ready` proves it
Removed test: tests/test_look_dispute.py :: test_two_reads_of_an_image_stay_valid_when_a_cited_file_changes_after_a_dispute :: renamed for one read; `test_a_read_of_an_image_stays_valid_when_a_cited_file_changes_after_a_dispute` proves it

## Acceptance + steps

- [x] The reviewer gets the decisions and the block lists them → `tests/test_look_ends.py::test_the_reviewer_gets_the_decisions_and_the_block_lists_them`
- [x] A Decision line without its approval is refused → `tests/test_look_ends.py::test_a_decision_line_without_its_approval_is_refused`
- [x] Every read sorts each point and reports only the real ones → `tests/test_look_ends.py::test_every_read_sorts_each_point_and_reports_only_the_real_ones`
- [x] A dispute that cites a decision line clears the judgement item → `tests/test_look_ends.py::test_a_dispute_that_cites_a_decision_line_clears_the_judgement_item`
- [x] A decision cite does not clear a measured item → `tests/test_look_ends.py::test_a_decision_cite_does_not_clear_a_measured_item`
- [x] A Decision line that the reviewer did not get clears nothing → `tests/test_look_ends.py::test_a_decision_line_that_the_reviewer_did_not_get_clears_nothing`
- [x] A new judgement item in a closing read is not counted and the read is clean → `tests/test_look_ends.py::test_a_new_judgement_item_in_a_closing_read_is_not_counted_and_the_read_is_clean`
- [x] An earlier point that is still shown counts in a closing read → `tests/test_look_ends.py::test_an_earlier_point_that_is_still_shown_counts_in_a_closing_read`
- [x] Another reviewer program reads a passed picture as a closing read → `tests/test_look_ends.py::test_another_reviewer_program_reads_a_passed_picture_as_a_closing_read`
- [x] A read on the base branch leaves the first read on the branch open → `tests/test_look_ends.py::test_a_read_on_the_base_branch_leaves_the_first_read_on_the_branch_open`
- [x] A judgement item on a picture that the change did not touch does not count → `tests/test_look_ends.py::test_a_judgement_item_on_a_picture_that_the_change_did_not_touch_does_not_count`
- [x] A measured item counts on a picture in a closing read or not touched → `tests/test_look_ends.py::test_a_measured_item_counts_on_a_picture_in_a_closing_read_or_not_touched`
- [x] One clean read of each After image satisfies ship ready → `tests/test_look_full_read.py::test_a_first_clean_run_satisfies_ship_ready`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`5e3e26838`), the look, ship and pr-text tests that read the Look block passed, 847 of 847.
Execution: One builder session, tests first.

## Risks + recovery

- The first read can miss a real fault, and a later read no longer catches it by taste. That is the price of an end. Measured faults are still found in every read.
- The reviewer is told to keep the rule and the element of an earlier point exactly. A reviewer that writes an open point under a new element text has it marked as not counted, and the point drops out. It stays visible in the record and the block.
- A Decision line clears a judgement item by code, with no reviewer. A session can cite a decision that does not fit the item; the block lists the decision and the item it cleared, so the reader of the PR sees it.
- Two After images with the same file name in two folders count as one picture.
- A picture is untouched only when a clean capture at or before the branch point has the same bytes. A capture of the base that differs by one pixel makes the picture touched, so its judgement items count.
- The reviewer task changed, and the decisions are in the key of each image, so every image is read once again after this change.
- The block names each decision by its line in the plan. An edit that moves a Decision line without a change to its words keeps the reads, but the block of the record changes, so ship asks for the new block. A `look` run then sends no image and prints it.
- When a run reads some images and holds others back, its record keeps the not counted items of its own read only. The items that a decision cleared at an earlier head stay in the record of that head, and the decisions stay in the block.
- On the base branch itself, and in a project with no known base, no picture counts as untouched, and `look` says so.
- No run with a real reviewer program is in the tests. The first real runs are the look reviews of installed projects after this release.

Recovery: revert the commit on `develop`. The old code ignores the `decisions` and `not_counted` fields, and asks again for two reads of each image.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Red first: on `origin/develop` 10 of the 12 new tests failed; the 2 that passed guard an earlier point that is still shown and a first read on a branch, which hold under both rules. Older tests that set up a later read with a new judgement Fail now put that Fail in the open read, or keep the element of the earlier point (`tests/test_look_findings_cover.py`, `tests/test_look_carry.py`, `tests/test_look_dispute.py`, `tests/test_look_proof_kinds.py`); one covering test and one recheck test in `tests/test_look_findings_cover.py` and `tests/test_look_facts.py` write the later Fail into the record, since a reviewer can no longer add it. The tests that asked for two reads now ask for one. With the change, the look tests, the ship and pr-text tests that read the Look block, and the screen proof tests pass, 853 of 853. The type check reports 0 errors.
E2E: N/A — no interactive journey; the tests run `look`, its dispute and ship ready with a stand-in for the reviewer program.
Real service: N/A — the change calls no outside service.
Retro: The code review got an end rule one day before, and the design review had the same loop. When one gate gets an end rule, check every other gate that waits for an empty answer from a model.

Delivery target: Merge
Delivery: Pending — quick, static and Complete checks, `challenge`, PR to `develop`, CI, then a release to `main`.
