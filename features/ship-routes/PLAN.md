# Give ship a route for a PR merged outside ship, and one full look read

Status: Complete

## Outcome + scope

`ship --stage delivered` accepts a UI PR that was merged outside ship when a clean capture set and a clean look record exist at its merge commit, or at a later commit of the base branch that changed only test files, plans and Hard Eng files. The refusal for such a PR names that route and the steps to take it. A capture with findings still refuses, and the PR body still holds the After images and the `Look review:` block. `ship --stage ready` refuses a UI PR when no look run on the branch read every After image with no reuse; `look --all` can re-read a clean verdict that reused an earlier read, and a later head with the same images keeps that full read. Non-goals: a skip for the UI proof, a second look reviewer, and a full read at the delivered stage.

## Sources + coverage

Sources: the maintainer's brief of 2026-11-28 with two faults, read in full. Fault 1 was seen on a real merged PR: the delivered stage refused because the capture was not taken at the merged head, and no capture can ever satisfy a head that is already merged. Fault 2 comes from a replay of real look records, where a reviewer miss on a first read stayed missed on every unchanged image.
Reviewer: N/A — two faults with a stated fix and stated near misses.
Deliverables: None

- A merged PR has a route to delivered: In scope — Delivered passes with a clean capture and look at the merge commit
- The refusal names the route: In scope — The delivered refusal names the merge commit, `browser capture` and `look`
- A capture with findings still refuses: In scope — A capture with findings at the merge commit refuses
- Ready is unchanged by the route: In scope — The merge commit is judged only at the delivered stage
- Ready needs one full read: In scope — Ready refuses a branch where an image has fewer than two clean look reads (replaced by `features/look-ends/PLAN.md`: ready refuses a branch where an image has no clean look read, and passes once a fix reads the changed image)
- The full read can be made: In scope — A second run makes the second read, ready then passes, and `look --all` reads every image again (replaced by `features/look-ends/PLAN.md`: one clean read satisfies ready, and `look --all` reads every image again)
- A read on the base branch does not count: In scope — A read from the base branch is not a read on this branch, and the refusal keeps the plan of the rejected review
- A merged PR with no attachments gets the route: In scope — A merged PR with no attachments or a deleted screenshot is told the merge commit route
- The full read is kept: In scope — A later head that changes only a test keeps the two reads; one run that read every image does not satisfy ready (replaced by `features/look-ends/PLAN.md`: a later head that changes only a test keeps the read, and one run that read every image satisfies ready)

## Repository context

Owners: `.hooks/ui_proof.py` owns `ui_evidence` and `look_problem`; `.hooks/capture_fresh.py` owns `capture_current`, which already counts a capture at a later commit; `.hooks/look_records.py` owns the record search; `.hooks/look.py` owns `look --all`; `.hooks/shipping.py` passes the merge commit to the UI check.
Same cause: Both faults are a proof that was bound to one moment. The delivered check judged only the merged head, which cannot change, and the ready check accepted a verdict that reused a read that nothing read again. Each now has one named way to get a second read at a moment that can change.
Single source: The merge commit is judged by the same `ship_problem` as the head, with the commit as an argument. The two reads are checked by one function, `two_reads_problem`, and the entries of a record already say which image was reused (`carried_from`).

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator merges through ship; the builder does not ship or merge.

## Acceptance + steps

- [x] Delivered passes with a clean capture and look at the merge commit → `tests/test_merged_ui_route.py::test_delivered_passes_with_a_clean_capture_and_look_at_the_merge_commit`
- [x] The delivered refusal names the merge commit, `browser capture` and `look` → `tests/test_merged_ui_route.py::test_delivered_refuses_when_the_task_capture_is_gone_and_names_the_merge_commit_route`
- [x] A capture with findings at the merge commit refuses → `tests/test_merged_ui_route.py::test_delivered_still_refuses_a_merge_commit_capture_with_findings`
- [x] The merge commit is judged only at the delivered stage → `tests/test_merged_ui_route.py::test_ready_does_not_take_the_merge_commit_route`
- [x] Ready refuses a branch where an image has fewer than two clean look reads (replaced by `features/look-ends/PLAN.md`: ready refuses a branch where an image has no clean look read, and passes once a fix reads the changed image) → `tests/test_look_full_read.py::test_ready_passes_once_a_fix_reads_the_changed_image`, `tests/test_look_full_read.py::test_ship_ready_refuses_a_record_that_only_reuses_an_earlier_verdict`
- [x] A second run makes the second read, ready then passes, and `look --all` reads every image again (replaced by `features/look-ends/PLAN.md`: one clean read satisfies ready, and `look --all` reads every image again) → `tests/test_look_full_read.py::test_ready_passes_once_a_fix_reads_the_changed_image`, `tests/test_look_full_read.py::test_look_all_at_a_clean_head_sends_every_image`, `tests/test_look_full_read.py::test_ship_ready_passes_when_a_run_of_the_branch_read_the_image`
- [x] A read from the base branch is not a read on this branch, and the refusal keeps the plan of the rejected review → `tests/test_look_full_read.py::test_a_read_from_the_base_branch_is_not_a_read_on_this_branch`, `tests/test_look_full_read.py::test_the_refusal_keeps_the_plan_of_the_rejected_review`
- [x] A merged PR with no attachments or a deleted screenshot is told the merge commit route → `tests/test_merged_ui_route.py::test_a_merged_pr_with_no_attachments_is_told_the_merge_commit_route`, `tests/test_merged_ui_route.py::test_a_merged_pr_with_a_deleted_screenshot_is_told_the_merge_commit_route`
- [x] A later head that changes only a test keeps the two reads; one run that read every image does not satisfy ready (replaced by `features/look-ends/PLAN.md`: a later head that changes only a test keeps the read, and one run that read every image satisfies ready) → `tests/test_look_full_read.py::test_a_later_head_that_changes_only_a_test_keeps_the_read`, `tests/test_look_full_read.py::test_a_first_clean_run_satisfies_ship_ready`

## Baseline + execution

Result: Passed
Evidence: Before any fix, the new tests ran against `origin/develop` code: the delivered case failed with the real refusal ("the After capture ... was not taken at the head ... from a clean tree"), and the ready cases failed because ready passed a record that reused every image. The cases that pass a full read or a single run needed the new arguments, so they failed at once. The log is kept in the builder's scratch folder.
Execution: One builder, test first. Both faults change `ui_evidence`, so the code and tests go in one commit, and the plan in a second.

## Risks + recovery

A PR merged outside ship now needs the steps in the refusal: a clean checkout of the base branch at the merge commit, `browser capture`, `look <After images>`, and a PR body that holds those After images and block. When the screen is byte for byte the same, the old body already matches. A branch that reused a read now needs one `look --all` run before ready. The cost is one reviewer call that reads all images of the set; a branch that read its images in one run pays nothing. For a typical set of 9 images, `look --all` is one call with 9 images, where a normal reuse run is one call with only the changed images. A read at the commit where the branch left the base, or before it, does not count as a read on the branch. A branch that already has a full read at any earlier head with the same image keys pays nothing, also after a commit that changes only a test. A record that predates the `inputs` key still counts when its entries carry no `carried_from`, so no old record is refused for lacking a key. A first read that missed an image on a branch with one run is not read a second time; that case is the existing single read. Undo is a revert of the change; no stored record changes form.
Review declined: .hooks/ui_proof.py:908 the unchanged pair at the merge commit uses the merged tree as its Before :: the retry passes the PR's own base commit (`base_sha`), and `merge_base` tries it first, so the Before stays the commit before the merge; the base commit is an ancestor of the merge commit.
Review declined: .hooks/ui_proof.py:761 a release PR counts a full read from a commit that is already on the base branch when the branch point is unknown :: an unknown branch point must not block a ship, so the check then accepts any earlier head; a release PR carries heads that each passed their own ready check, and Hard Eng's own release PR has no UI paths.
Review declined: .hooks/ui_proof.py:56 the message for a deleted Before screenshot does not name the one exact commit for its replacement :: ship has never checked where a Before image came from, only that the After images match a clean capture; this change adds no such check, and the message already says to use the base branch from before the merge; a rebase merge with many commits has no single exact commit, and the maintainer who edits the body picks the baseline.
Not checked: a real reviewer run of `look --all`; a real merged PR through the delivered stage on GitHub; the unchanged-pair route (`N/A — unchanged`) at a merge commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Red first for both faults (see Baseline). After the last change: the two new test files (15 tests) and 901 tests across the look, ship, shipping, delivered, UI quality, local UI proof, capture freshness and push check files passed; static gates (format, lint, complexity, annotations, types, dead code, semgrep) and hot-paths clean.
E2E: N/A — the proof is the real ship and look code with a fake GitHub and a fake reviewer, no app journey changes.
Real service: N/A — no outside service is called.
Retro: (1) Fault on the base branch, a merged PR could not reach delivered → `tests/test_merged_ui_route.py::test_delivered_passes_with_a_clean_capture_and_look_at_the_merge_commit`. (2) Fault on the base branch, a reused first read was never read again → `tests/test_look_full_read.py::test_ship_ready_refuses_a_record_that_only_reuses_an_earlier_verdict`.

Delivery target: Merge
Delivery: Pending — required remote proof.
