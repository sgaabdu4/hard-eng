# Look review faults, batch L

Status: Ready
Handoff: Approval
Follow-up: None yet; the rows below name what each issue leaves open.

## Outcome + scope

`look` is the slowest and least stable step of every project with screens. This batch fixes eleven look issues: five cost faults (#1052, #1037, #1032, #1039, #1027 part 2) that make a run read or send the same work again, and six faults that throw away good work or uphold a Fail that measured data disproves (#960, #971, #1038, #1018, #1006, #951). Each cost fix shows counted work, head against base, on one fixture; the count must not grow with pictures times records. Non-goals: any file in `capture_fresh.TAKING_FILES` (batch C owns them); any client name, path or screen text.
Journeys: N/A — no product user journey; this is an agent tool command.

## Sources + coverage

Sources: hard-eng issues #951, #960, #971, #1006, #1018, #1027, #1032, #1037, #1038, #1039 and #1052, each read in full with its comments; the task owner's message 1 (the brief), read in full
Reviewer: Pending
Deliverables: None

- #1052 prepare took about 20 minutes in git history: In scope — Branch membership of a look record costs one git read for each run, not one for each record
- #1052 suggestion 1, a profile on a project with many commits and records: In scope — Profile below; the cause is a git process for each record, called by each reader of the records
- #1052 suggestion 2, cache history results by base and head: In scope — Branch membership of a look record costs one git read for each run, not one for each record
- #1052 suggestion 3, counts and forced timing runs, two each side, cache removed: In scope — Branch membership of a look record costs one git read for each run, not one for each record
- #1037 read the records once per run into a map: In scope — Capture records are read once for each run of look
- #1032 suggestion 1, count a pass by content: Proposal — not built; the issue's own comment shows folds already keep the reads through the branch reflog, and PR #1078 added guard tests
- #1032 open part, a `not done` run keeps a pass for each picture that no problem names: In scope — A not done run keeps the pictures that no problem names; built with #1027 part 2 because both need the same record
- #1032 suggestion 3, print how many pictures were held back and how many were sent: In scope — A look run prints the counts of pictures held back and sent
- #1039 run the cross-page same-part check before the review: In scope — A cross-page clash sends no picture
- #960 fix 1, measure text baselines: Later — batch C, by the task owner's message 2; the measure lives in `ui_measure.py`, a `capture_fresh.TAKING_FILES` file that batch C owns
- #960 fix 2, refuse a Fail against a measured pass: Later — batch C, by the task owner's message 2; it waits on fix 1, since no baseline fact exists to refuse against
- #960 fix 3, a dispute goes to a different reviewer: In scope — A dispute goes to a reviewer other than the one that wrote the Fail, when one is available
- #971 padding facts name their side: In scope — A same-part finding names the side of each length
- #971 code refuses a Fail whose cited values belong to one element: In scope — A Fail whose cited values belong to one element is refused with that element's values
- #971 comment, `ui_alignment.py` near-edge names one element and `ui_measure.py` accent-colours gives a count: Later — batch C, by the task owner's message 2; both are `capture_fresh.TAKING_FILES` files
- #1027 suggestion 1, send the reviewer its own answer back once with the refusal text: In scope — A form refusal gets one corrected answer with no pictures
- #1027 suggestion 2, keep the pictures whose items all passed the form: In scope — A not done run keeps the pictures that no problem names; built with #1032
- #1027 suggestion 3, record the time of a not done run: In scope — A not done run records its time
- #1038 a reviewer that opened no picture gives no verdict, and the same run moves to the next reviewer once, and records a delay for the first: In scope — A reviewer that opened no pictures is replaced in the same run, once
- #1038 a reviewer with a verdict is never replaced in the same run: In scope — A reviewer with a bad verdict is still not replaced
- #1038 when every reviewer opens no pictures the run reports no verdict, not a design failure: In scope — All reviewers open no pictures: no verdict
- #1018 read the plan rules once before the review: In scope — A plan commit during a review does not void it
- #1006 item 1, print each counted Fail item in the form `--dispute` takes: In scope — Each counted Fail item prints in the form dispute takes
- #1006 item 2, list the matching items when a dispute item is not found: In scope — A dispute item that is not found lists the nearest items
- #1006 item 3, a Decision line outside `ux_reference` is skipped with no message: In scope — A cited Decision line outside the ux_reference is refused with that reason
- #1006 item 4, the stale-copy refusal names the files that made the capture stale: In scope — The stale refusal names the files
- #951 write the measured values to a file and point the prompt at it: In scope — A large look keeps agy's input under its limit with the measured values in a file
- #951 acceptance, a real agy run writes every Recheck line and opens every image: In scope — Real agy run on the 63-image fixture; waits for the task owner's go, since it uses a real model

Profile (#1052), one run on a fixture of 1,500 base commits, 600 look records of earlier heads, 40 pictures, with the stub reviewer, base `386705e35`: 3,319 process starts, of which 3,116 are `git merge-base --is-ancestor`, started by `look_records.on_branch` through `of_branch` from `branch_records`; `branch_records` runs for `covering_record`, `earlier_findings`, `_verdicts` and `earlier_ends`, each over all 600 files; 85 `git reflog` and 85 `git symbolic-ref` starts come from the same callers (`branch_heads`). Wall time 86 s under a load average of about 127, so CPU time is not judged from it; the count is. File: `/Users/abid/hard-eng-wt/look-L-scratch/profile_1052.base.txt`; script: `profile_1052.py` in the same folder.

## Repository context

Owners: `.hooks/look_records.py` (branch membership of records: `branch_heads`, `of_branch`, `branch_records`, `on_branch`); `.hooks/look_passes.py` (`counted`, `held_back`); `.hooks/look.py` (`look_command`, the run's order); `.hooks/look_answer.py` (answer form checks); `.hooks/look_reviewer.py` (`run_first_reviewer`); `.hooks/look_ends.py`, `.hooks/look_dispute.py`, `.hooks/decision_lines.py` (#1006); `.hooks/ui_drift.py` (#971, #1039); `.hooks/ui_proof.py` and `.hooks/project_files.py` (#1037 record reads).
Size limit: `look.py` has 993 lines and `look_records.py` 992; the file limit is 1000, so each fix that adds code to them first moves code to its owner.
Same cause: each fix names its own cause and searches for the same pattern. #1052 and #1037 share one cause, a read done for each record or each picture where one read for the run answers, and each fix searches the other readers of its helper; #1038, #1027 and #1032 share the not-done record, and are built together.
Single source: one set of the commits that the head holds, found with one git read for each run, replaces the git read for each record.
Not touched: every file in `capture_fresh.TAKING_FILES`, and the files of branches in flight.

## Decisions + authorization

Blockers: None. The second reader has not run; the task owner starts it on this plan (brief, message 1), so `Reviewer: Pending`. The task owner's message 2 gave the go and these rulings: #960 fixes 1 and 2 and the two pointer gaps of #971 go to batch C; #1032 is built with #1027; #951 gets a prompt-size test, and its one real agy run comes last (an out-of-quota error is recorded for the task owner).
Handoff: Approval
Authority: Task owner's message 1 names these issues as the batch and the order of work.

## Acceptance + steps

- [ ] Branch membership of a look record costs one git read for each run, not one for each record → `tests/test_look_branch_reads.py::test_a_look_run_starts_git_a_fixed_number_of_times_however_many_records_there_are`: red at base (211 ancestor starts at 40 records); counts head against base on the profile fixture.
- [ ] Capture records are read once for each run of look → `tests/test_look_record_reads.py::test_a_look_run_reads_each_capture_record_once`: counts record file reads on a fixture with many pictures and records; the count does not grow with pictures times records.
- [ ] A cross-page clash sends no picture → `tests/test_look_drift_first.py::test_a_cross_page_clash_sends_no_picture`: a fake reviewer counts its calls; 0 when the drift check fails.
- [ ] A look run prints the counts of pictures held back and sent → `tests/test_look_not_done.py::test_a_look_run_prints_how_many_pictures_it_held_back_and_sent`
- [ ] A not done run keeps the pictures that no problem names → `tests/test_look_not_done.py::test_a_not_done_run_keeps_the_pictures_that_no_problem_names`
- [ ] A form refusal gets one corrected answer with no pictures → `tests/test_look_not_done.py::test_a_form_refusal_gets_one_corrected_answer_with_no_pictures`
- [ ] A not done run records its time → `tests/test_look_not_done.py::test_a_not_done_run_records_its_time`
- [ ] A reviewer that opened no pictures is replaced in the same run, once → `tests/test_look_no_open.py::test_a_reviewer_that_opened_no_pictures_is_replaced_in_the_same_run_once`
- [ ] A reviewer with a bad verdict is still not replaced → `tests/test_look_no_open.py::test_a_reviewer_with_a_bad_verdict_is_still_not_replaced`
- [ ] All reviewers open no pictures: no verdict → `tests/test_look_no_open.py::test_a_look_run_where_no_reviewer_opens_the_pictures_reports_no_verdict`
- [ ] A plan commit during a review does not void it → `tests/test_look_plan_once.py::test_a_plan_commit_during_a_review_does_not_void_it`
- [ ] A dispute goes to a reviewer other than the one that wrote the Fail, when one is available → `tests/test_look_dispute_reviewer.py::test_a_dispute_goes_to_a_reviewer_other_than_the_one_that_wrote_the_fail`
- [ ] A same-part finding names the side of each length → `tests/test_ui_drift.py::test_a_same_part_finding_names_the_side_of_each_length`
- [ ] A Fail whose cited values belong to one element is refused with that element's values → `tests/test_look_one_element.py::test_a_fail_whose_cited_values_belong_to_one_element_is_refused`
- [ ] Each counted Fail item prints in the form dispute takes → `tests/test_look_pointers.py::test_each_counted_fail_item_prints_in_the_form_dispute_takes`
- [ ] A dispute item that is not found lists the nearest items → `tests/test_look_pointers.py::test_a_dispute_item_that_is_not_found_lists_the_nearest_items`
- [ ] A cited Decision line outside the ux_reference is refused with that reason → `tests/test_look_pointers.py::test_a_cited_decision_line_outside_the_ux_reference_is_refused_with_that_reason`
- [ ] The stale refusal names the files → `tests/test_look_pointers.py::test_the_stale_refusal_names_the_files`
- [ ] A large look keeps agy's input under its limit with the measured values in a file → `tests/test_look_agy.py::test_a_large_look_keeps_agy_input_under_its_limit_with_the_measured_values_in_a_file`
- [ ] Logic: hooks do no more work → N/A — counted, not a test: process starts, imports, opens, regex compiles and calls, head against base, inside the real `check` scopes
- [ ] Limits: the branch stays under 85 commits; hand back the rest at about 60 → N/A — a limit of the batch, checked by counting commits over `origin/develop`

## Baseline + execution

Result: Passed
Evidence: Base develop `386705e35`; the hooks are unchanged from develop at the run. Focused baseline, 71 test files (every `tests/test_look*.py` and each test file that names `look`, `look_records`, `look_passes`, `look_answer`, `look_reviewer`, `look_ends`, `look_dispute`, `look_facts`, `look_critique`, `decision_lines`, `ui_drift` or `ui_proof`; list in `look-L-scratch/baseline-files.txt`): `perl -e 'alarm shift; exec @ARGV or exit 127' 3000 uv run --no-project --with pytest --with pyyaml --with pytest-xdist --with pytest-cov python -m pytest -q -p no:cacheprovider -n 4 <files>` gave `1868 passed in 1051.82s`, exit 0 (log `look-L-scratch/baseline.log`). Order: #1052 first, then #1037, #1032 with #1027, #1039, then #960, #971, #1038, #1018, #1006, #951. Failing tests first in their own commit.

## Risks + recovery

`look.py` and `look_records.py` sit at the file limit, so code moves come first. A not done run that keeps passes can hold back a picture that a skipped code stage would have failed; the fix keeps a pass only for a picture that no problem names and none for a whole-run problem. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — agent tool command with no user journey; the tests drive the real `look` command with fake reviewer binaries.
Real service: Required — agy: one real `look` run on the 63-image fixture for #951, which must write every Recheck line and open every image; it waits for the task owner's go.

Delivery target: Merge
Delivery: Pending — required remote proof.
