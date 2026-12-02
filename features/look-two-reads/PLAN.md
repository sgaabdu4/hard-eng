# Ask for two clean look reads of each image, and reopen only changed images

Status: Complete

## Outcome + scope

`ship --stage ready` now asks that each After image has two clean `look` reads on the branch, and a fix reopens only the images that it changed. `look` holds an image back once it has two such reads, sends every image that has fewer, and allows a second run at the same head when the first was clean and some image still lacks its second read. Before, ready asked for one run that read every After image with no reuse. Any fix that changed one image then needed all images read again in one run, the reviewer raised new points on images that it had passed before, and the round started again. Non-goals: the reviewer prompt, the rules that it judges, the measured values, disputes, and `--all`, which still sends every image. The second look that the old rule was added for stays: no image passes on one read.

## Sources + coverage

Sources: the look records of one installed project for one branch, read in full with a script (the head, the images and their input keys, and every Fail line of each record): eleven runs on 27 images, nine of them in two hours. Every run sent all 27 images. In four runs the reviewer put new rule failures on images whose bytes and input keys were the same as in the run before, between 6 and 17 items each time.
Reviewer: N/A — one source
Deliverables: None

- A fix must not reopen images that it did not change: In scope — After a findings run a fix sends the changed image and each image with one read (replaced by `features/look-ends/PLAN.md`: a fix sends only the changed image)
- An image still gets a second read before a merge: In scope — A first clean run does not satisfy ship ready (replaced by `features/look-ends/PLAN.md`: a first clean run satisfies ship ready)
- The second read can be made without a change to the code: In scope — A second run at the same head satisfies ship ready (replaced by `features/look-ends/PLAN.md`: a first clean run satisfies ship ready, and a second run at a clean head keeps its first verdict)
- Two reads for each image where one full run was asked: Proposal — two clean reads of each image on the branch, counted for each image on its own, where one run of all images was asked; yes — user, answer "Only changed ones (Recommended)" in session, 2026-12-01, to the question "After a fix, which pictures should need a fresh read before merge?", whose option text was "A fix reopens only the pictures it changed. To keep the second look that the 28 Nov rule was added for, every picture must pass two separate fresh reads at its current content. Unchanged pictures that already passed twice stay passed."

## Repository context

Owners:
- `.hooks/look_passes.py` (new module) owns the count: `with_passes` writes the `passes` of each image entry when a run saves its record, `counted` says which passes are reads on this branch, `held_back` picks the images that `look` may hold back, and `two_reads_problem` is the check of ship ready.
- `.hooks/look.py` (`look_command`, `held_from`, `rerun_refusal`) decides what a run sends and whether a head may be run again.
- `.hooks/ui_proof.py` (`look_problem`, `evidence_problem`, `ship_problem`) calls the check for ship ready.
- `features/ship-routes/PLAN.md` is the plan of the rule that this change replaces; its acceptance lines now name the tests of the new rule.

Same cause: the old rule tied the proof to one run. One run of many images is one sample of what a reviewer notices, and the rule asked for a new sample of every image after each fix, so the chance that some image drew a new point stayed high in every round. The intent of the old rule was a second look at images that a first read had passed. That intent is a count for each image, not a property of one run.

Decision: each image entry of a look record holds `passes`, the commits of the runs that sent the image to the reviewer under its present input key and put no Fail on it. A run starts each image from the passes of the newest record that holds it under the same key, and a Fail on the image in that record or in this run empties them. A pass counts when its commit is on the branch and after the branch point, which `look` finds the same way as ship ready. `look` holds an image back only with two counted passes. A second run at a head is allowed when the verdict of the head is clean and some image has fewer than two; a findings verdict of a head stays final. Ship ready passes when every After image has two counted passes in the record that backs the head. A record from before this change has no `passes`: an image that its own run read with no Fail has one pass, and an image that it reused has none.
The independent review found six faults in this rule, and each is fixed. A `not done` run at a head that has a clean record no longer overwrites it. A findings run whose Fail lines name no image now clears the passes of every image it sent. A run counts only the records of its own branch, and an image that it held back keeps the passes of the record it was carried from. A disproved dispute gives no pass. The image that the Fail named keeps no pass and needs two clean reads after it, since a dispute removes the Fail from the verdict without making that read clean. A record from before the field that holds a disproved dispute gives no pass for any of its images. After a dispute, the notice of `look` says how many images have fewer than two clean reads. A carried image never rests on a dispute now: it is carried only with two counted reads, and a disproved dispute gives none. So `combined` no longer copies disputes onto a new record, and `covering_record` no longer asks whether the cited lines of a dispute still hold. The records that hold images back, back ship ready or give the earlier Fail lines come from one place in `look_records.py`, the records of the branch, newest first, so a newer record of another branch hides none of them. The branch point is empty when the head is on the base itself, and `look --all` at a clean head always reads every image. When ship ready counts fewer reads than `look` does, since the base of the PR is newer than the base of the policy, its refusal says to run `look --all`, which reads every image again and adds a read. It does so when any short image would be held back by plain `look`, and `covering_record` cuts a record to the images with two counted reads before it applies the rule that a findings record never covers the whole set. `look` ranks the earlier records by the images that have two counted passes, so a record that covers more images with one read does not hide one that covers fewer with two.
Single source: `counted` in `.hooks/look_passes.py`, for `look` and for ship ready.

## Decisions + authorization

Blockers: None
Handoff: None
Authority: Explicit: the maintainer chose the rule in session, with the words under Sources.

## Acceptance + steps

- [x] After a findings run a fix sends the changed image and each image with one read (replaced by `features/look-ends/PLAN.md`: a fix sends only the changed image) → `tests/test_look_full_read.py::test_after_a_findings_run_a_fix_sends_only_the_changed_image`
- [x] A first clean run does not satisfy ship ready (replaced by `features/look-ends/PLAN.md`: a first clean run satisfies ship ready) → `tests/test_look_full_read.py::test_a_first_clean_run_satisfies_ship_ready`
- [x] A second run at the same head satisfies ship ready (replaced by `features/look-ends/PLAN.md`: a first clean run satisfies ship ready, and a second run at a clean head keeps its first verdict) → `tests/test_look.py::test_a_second_run_at_the_same_head_keeps_the_first_verdict`
- [x] The printed step gives the second read and ship ready then passes (replaced by `features/look-ends/PLAN.md`: the step is printed after a disproved dispute, and one clean read then satisfies ship ready) → `tests/test_look_dispute.py::test_a_disproved_dispute_gives_no_pass_and_a_clean_read_then_satisfies_ship_ready`
- [x] A picture that fails on its second read loses its passes (replaced by `features/look-ends/PLAN.md`: a counted Fail clears the reads of each image that the run sent) → `tests/test_look_full_read.py::test_a_findings_run_that_names_no_image_clears_the_passes_of_each_image_it_sent`
- [x] An old-format record counts as one read → `tests/test_look_full_read.py::test_an_old_format_record_counts_as_one_read`, `tests/test_look_full_read.py::test_ship_ready_passes_an_old_format_record_with_one_read`
- [x] A read from the base branch is not a read on this branch → `tests/test_look_full_read.py::test_a_read_from_the_base_branch_is_not_a_read_on_this_branch`, `tests/test_look_full_read.py::test_a_pass_at_the_branch_point_does_not_hold_an_image_back`
- [x] A findings verdict of a head cannot be run again → `tests/test_look_full_read.py::test_a_findings_verdict_of_a_head_cannot_be_run_again`
- [x] `look --all` sends every image even when each has two reads (replaced by `features/look-ends/PLAN.md`: `look --all` sends every image even when each has a read) → `tests/test_look_full_read.py::test_look_all_sends_every_image_even_when_each_has_a_read`, `tests/test_look_full_read.py::test_look_all_at_a_clean_head_sends_every_image`
- [x] The refusal of a clean head names `--all`, and `look --all` then sends every image → `tests/test_look_full_read.py::test_the_refusal_names_all_and_look_all_then_sends_every_image`
- [x] A `findings` verdict of a head stays final, also with `--all` → `tests/test_look_full_read.py::test_a_findings_verdict_of_a_head_cannot_be_run_again`
- [x] A `not done` second run keeps the clean record of the head and its passes → `tests/test_look_full_read.py::test_a_not_done_second_run_keeps_the_clean_record_of_the_head`
- [x] A findings run that names no image clears the passes of each image it sent → `tests/test_look_full_read.py::test_a_findings_run_that_names_no_image_clears_the_passes_of_each_image_it_sent`
- [x] A findings run on another branch does not clear the passes of this branch → `tests/test_look_full_read.py::test_a_findings_run_on_another_branch_does_not_clear_the_passes_of_this_branch`
- [x] A held back image keeps its passes when another branch fails it → `tests/test_look_full_read.py::test_a_held_back_image_keeps_its_passes_when_another_branch_fails_it`
- [x] A disproved dispute gives no pass, the notice is printed, and two clean reads then satisfy ship ready (replaced by `features/look-ends/PLAN.md`: one clean read then satisfies ship ready) → `tests/test_look_dispute.py::test_a_disproved_dispute_gives_no_pass_and_a_clean_read_then_satisfies_ship_ready`
- [x] An image whose Fail was not disputed gets one pass, not two, when the cited file changes → `tests/test_look_dispute.py::test_a_fail_that_was_not_disputed_does_not_get_a_pass_when_the_cited_file_changes`
- [x] After a disproved dispute the next `look` sends the image to the reviewer again → `tests/test_look_dispute.py::test_after_a_disproved_dispute_the_next_look_sends_the_image_to_the_reviewer_again`
- [x] A newer record of another branch does not reopen an image with two reads (replaced by `features/look-ends/PLAN.md`: it does not reopen an image with a read) → `tests/test_look_full_read.py::test_a_newer_record_of_another_branch_does_not_reopen_an_image_with_a_read`
- [x] A newer record of another branch does not make ship ready refuse this branch → `tests/test_look_full_read.py::test_a_newer_record_of_another_branch_does_not_make_ship_ready_refuse_this_branch`
- [x] When ship ready counts fewer reads than `look`, the refusal names `look --all` and two such runs satisfy it (replaced by `features/look-ends/PLAN.md`: one such run satisfies it) → `tests/test_look_full_read.py::test_ship_ready_names_look_all_when_look_counts_the_reads_that_ready_does_not`
- [x] Two reads of an image stay valid when the file that a dispute cited changes later (replaced by `features/look-ends/PLAN.md`: a read of an image stays valid) → `tests/test_look_dispute.py::test_a_read_of_an_image_stays_valid_when_a_cited_file_changes_after_a_dispute`, `tests/test_look_dispute.py::test_a_record_that_carries_an_image_of_a_dispute_record_rests_on_no_dispute`
- [x] A record that a dispute cleaned backs a later head with an image that has two reads, only while the cited bytes hold (replaced by `features/look-ends/PLAN.md`: an image that has a read) → `tests/test_look_dispute.py::test_a_record_that_a_dispute_cleaned_backs_a_later_head_only_while_the_cited_bytes_hold`
- [x] When only one short image would be held back by plain `look`, the refusal still names `look --all` → `tests/test_look_full_read.py::test_ship_ready_names_look_all_when_only_one_of_the_short_images_is_held_back`
- [x] A findings record cut to the images with two reads still holds them back (replaced by `features/look-ends/PLAN.md`: a findings record holds back each image that no Fail names) → `tests/test_look_findings_cover.py::test_a_findings_record_covers_each_image_that_holds_no_fail`
- [x] A second run at the same head keeps a clean verdict and starts a changed design from two reads (replaced by `features/look-ends/PLAN.md`: a changed design sends the image to the reviewer again) → `tests/test_look.py::test_a_second_run_at_the_same_head_keeps_the_first_verdict`
- [x] A head on the base branch counts every read in its history → `tests/test_look_full_read.py::test_a_head_on_the_base_branch_counts_every_read_in_its_history`
- [x] A screen with one read does not reopen a screen with two reads (replaced by `features/look-ends/PLAN.md`: a fix reopens only the image that it changed) → `tests/test_look_full_read.py::test_ready_passes_once_a_fix_reads_the_changed_image`

Removed test: tests/test_look_full_read.py :: test_ready_refuses_a_branch_whose_look_runs_all_reused_an_image :: it proved that ready refuses an image that was only reused; `test_ready_refuses_an_image_that_a_changing_fix_has_read_once` proves it under the new count
Removed test: tests/test_look_full_read.py :: test_look_all_reads_every_image_again_and_ready_then_passes :: it proved that the fix path reaches ready; `test_a_rerun_at_the_same_head_reads_only_the_image_with_one_read_and_ready_passes` proves it, and `test_look_all_sends_every_image_even_when_each_has_two_reads` keeps `--all`
Removed test: tests/test_look_full_read.py :: test_look_all_does_not_reread_a_full_read :: it proved that a satisfied set is not read again by accident; `test_the_refusal_names_all_and_look_all_then_sends_every_image` proves it, since plain `look` is refused there, and an explicit `--all` is a request to read again that can only add findings
Removed test: tests/test_look_full_read.py :: test_a_later_head_that_changes_only_a_test_keeps_the_full_read :: it proved that a commit of tests alone keeps the proof; `test_a_later_head_that_changes_only_a_test_keeps_the_two_reads` proves it
Removed test: tests/test_look_full_read.py :: test_a_single_run_that_read_every_image_needs_no_second_read :: it proved the old rule that one run was enough, which the maintainer replaced; `test_a_first_clean_run_does_not_satisfy_ship_ready` proves the new rule
Removed test: tests/test_look_full_read.py :: test_ship_ready_refuses_a_reused_look_record_without_a_full_read :: it proved the refusal through ship; `test_ship_ready_refuses_a_record_that_only_reuses_an_earlier_verdict` proves it
Removed test: tests/test_look_full_read.py :: test_ship_ready_passes_when_an_earlier_head_of_the_branch_read_every_image :: it proved the pass through ship; `test_ship_ready_passes_when_two_runs_of_the_branch_read_the_image` proves it
Removed test: tests/test_look_full_read.py :: test_a_full_read_from_the_base_branch_is_not_a_read_on_this_branch :: it proved that a read on the base branch does not count; `test_a_read_from_the_base_branch_is_not_a_read_on_this_branch` proves it
Removed test: tests/test_look_dispute.py :: test_a_clean_record_that_rests_on_a_dispute_carries_only_while_the_cited_bytes_hold :: it proved that a disputed clean record stops holding its image back when the cited bytes change; `test_after_a_disproved_dispute_the_next_look_sends_the_image_to_the_reviewer_again` proves the stricter rule that the image is always read again after a dispute
Removed test: tests/test_look_dispute.py :: test_a_record_that_carries_one_image_keeps_the_disputes_it_rests_on :: it proved that a carried image that was clean by dispute lost its hold when the cite changed; `test_a_record_that_a_dispute_cleaned_backs_a_later_head_only_while_the_cited_bytes_hold` proves the part that remains, that a record cleaned by a dispute backs a later head only while the cited bytes hold, and `test_two_reads_of_an_image_stay_valid_when_a_cited_file_changes_after_a_dispute` proves that a carried image rests on no dispute now
Removed test: tests/test_look_findings_cover.py :: test_a_disproved_dispute_covers_only_while_its_cited_bytes_hold :: it proved that a record covers an image only while the cites of its dispute hold; no image is covered because of a dispute now, and `test_a_record_that_carries_an_image_of_a_dispute_record_rests_on_no_dispute` proves that a record carried from a dispute record holds no dispute
Review declined: .hooks/look_passes.py:134 .hooks/look_dispute.py:430 .hooks/look.py:800 a disproved dispute does not restore the passes from before the failed read :: the rule that the maintainer chose asks for two fresh clean reads of each image; a read that raised a Fail is not one, and a dispute removes the Fail from the verdict without making that read clean. Restoring earlier passes would need a stored copy of them or the dispute record carried with each pass.

## Baseline + execution

Result: Passed
Evidence: On `origin/develop`, the `Hard Eng` and `Canary` workflows passed.
Execution: One builder session, tests first; the coordinator read the change and wrote this plan.

## Risks + recovery

- A branch that passed ready under the old rule needs one more `look` run after it takes this change: each image of its full read has one pass. The refusal says so and gives the command. An image that an old record only reused has no pass and needs two runs.
- The best case costs more than before: a branch whose first run is clean now needs a second run. The loop case costs less: a fix no longer reopens the images that it did not change.
- Two reads do not read all images in one view. A fault that shows only when two screens are compared is found only when a run happens to send both.
- A second read can still raise a new point on an image. It then reopens that image alone.
- After a disproved dispute the image is read again, and the reviewer can raise the same point again; it is then disputed again. The old rule had the same risk in its last full read.
- The replay that would show fewer rounds on the records of the installed project was not run: the images of its earlier rounds are not kept.

Recovery: revert the commit on `develop`. Records with `passes` are read by the old code as before, since it ignores the field.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Red first: the new test file ran against the old `look.py`, `look_records.py` and `ui_proof.py`, and 11 of its 27 tests failed; the 16 that passed are the unit tests of the new module and cases that hold under both rules. With the new code the 27 pass. The look tests, the ship tests and the screen proof tests pass with them, 681 of 681, and the other files that import the changed helpers pass. Six test files that set up one clean run and then expected an image to be held back now run `look` twice in their setup.
E2E: N/A — no interactive journey; the tests run `look` and ship ready with a stand-in for the reviewer program.
Real service: N/A — the change calls no outside service.
Retro: The rule asked for one more full run to catch what a first read missed, and every full run was a new draw that could miss or add something. A proof that must hold for many items should be counted for each item, so that a fix reopens only what it touched. When a rule asks to do all of it again, ask what it costs when the answer changes between two runs.

Delivery target: Merge
Delivery: Pending — quick, static and Complete checks, `challenge`, PR to `develop`, CI, then a release to `main`.
