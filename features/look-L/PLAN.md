# Look review faults, batch L

Status: Draft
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
- #960 fix 1, measure text baselines: Proposal — stop and report; the measure lives in `ui_measure.py`, a `capture_fresh.TAKING_FILES` file that batch C owns
- #960 fix 2, refuse a Fail against a measured pass: Proposal — waits on fix 1, since no baseline fact exists to refuse against; the task owner decides
- #960 fix 3, a dispute goes to a different reviewer: In scope — A dispute goes to a reviewer other than the one that wrote the Fail, when one is available
- #971 padding facts name their side: In scope — A same-part finding names the side of each length
- #971 code refuses a Fail whose cited values belong to one element: In scope — A Fail whose cited values belong to one element is refused with that element's values
- #971 comment, `ui_alignment.py` near-edge names one element and `ui_measure.py` accent-colours gives a count: Proposal — stop and report; both are `capture_fresh.TAKING_FILES` files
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
Single source: one set of the commits that the head holds, found with one git read for each run, replaces the git read for each record.
Not touched: every file in `capture_fresh.TAKING_FILES`, and the files of branches in flight.

## Decisions + authorization

Blockers: The second reader has not run; the task owner starts it on this plan (brief, message 1), so `Reviewer: Pending`. The baseline run waits for the task owner's go, because other builders are timing hooks on this Mac. #960 fix 1 and the two pointer gaps of #971 wait for the task owner's decision on the taking files. #951 needs a real agy run, which waits for the task owner's go.
Handoff: Clarification
Authority: Task owner's message 1 names these issues as the batch and the order of work.

## Acceptance + steps

- [ ] Branch membership of a look record costs one git read for each run, not one for each record → red test counts `git merge-base --is-ancestor` starts on a fixture with many records; green after the fix; counts head against base on the profile fixture.
- [ ] Capture records are read once for each run of look → red test counts record file reads on a fixture with many pictures and records; the count does not grow with pictures times records.
- [ ] A cross-page clash sends no picture → fake reviewer counts its calls; 0 when the drift check fails.
- [ ] A look run prints the counts of pictures held back and sent
- [ ] A not done run keeps the pictures that no problem names
- [ ] A form refusal gets one corrected answer with no pictures
- [ ] A not done run records its time
- [ ] A reviewer that opened no pictures is replaced in the same run, once
- [ ] A reviewer with a bad verdict is still not replaced
- [ ] All reviewers open no pictures: no verdict
- [ ] A plan commit during a review does not void it
- [ ] A dispute goes to a reviewer other than the one that wrote the Fail, when one is available
- [ ] A same-part finding names the side of each length
- [ ] A Fail whose cited values belong to one element is refused with that element's values
- [ ] Each counted Fail item prints in the form dispute takes
- [ ] A dispute item that is not found lists the nearest items
- [ ] A cited Decision line outside the ux_reference is refused with that reason
- [ ] The stale refusal names the files
- [ ] A large look keeps agy's input under its limit with the measured values in a file
- [ ] Logic: hooks do no more work → counts of process starts, imports, opens, regex compiles and calls head against base inside the real `check` scopes
- [ ] Limits: the branch stays under 85 commits; hand back the rest at about 60

## Baseline + execution

Result: Pending
Evidence: Base develop `386705e35`. Order: #1052 first, then #1037, #1032 with #1027, #1039, then #960, #971, #1038, #1018, #1006, #951. Failing tests first in their own commit.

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
