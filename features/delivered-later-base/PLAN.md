# Let a PR merged outside ship reach delivered at a later commit of the base branch

Status: Complete

## Outcome + scope

`ship --stage delivered` for a PR merged outside ship judges the UI evidence at the PR head, then at the merge commit, and now also at a later commit of the base branch. Such a commit holds the merge commit and is reachable from the current remote base. The whole screen is judged there with the same `ship_problem` as at the merge commit, and a finding there still refuses. The refusal text names the route: fix the screen on the base branch through a normal PR, then in a clean checkout of the base branch at or after that fix, capture, run `look`, put the After images and the `Look review:` block in the merged PR's body, and run delivered again. A commit that does not hold the merge commit, or is not on the remote base, is refused with its reason. Ready is unchanged. Non-goals: a skip for the UI proof, a new flag, and judging a commit that is older than the merge commit.

## Sources + coverage

Sources: the maintainer's brief of 2026-11-29, read in full. The fault: the merge commit route printed for a merged PR had no way out when the capture at the merge commit was clean and `look` found true Fails in parts of the screen that the PR did not change. A fix of those parts lands after the merge commit and changes screen files, so no capture can carry back to the merge commit.
Reviewer: N/A — one fault with a stated fix and stated near misses.
Deliverables: None

- A merged PR reaches delivered at a later base commit: In scope — Delivered passes at a later base commit when the merge commit has a true finding
- A later commit with findings still refuses: In scope — Findings at the later base commit refuse and name that commit
- A commit without the merge commit is refused: In scope — A clean capture at a commit that lacks the merge commit is refused with its reason
- A commit off the remote base is refused: In scope — A clean capture at a commit that is not on the remote base is refused with its reason
- A gone screen file is handled: In scope — A screen file that is gone at the later commit still needs After images, and passes with clean evidence
- The merge commit route is unchanged: In scope — The merge commit route and its test-only carry still pass
- The refusal names the route: In scope — The refusal names the route
- A failed download keeps the route: In scope — A failed download of an After image still prints the route
- The remote base is the fetched ref, not a name that a local branch can take: In scope — A local branch named like the remote base does not make a commit count
- Records of other images add no noise: In scope — A record of another image adds no judgement and no line to the refusal

## Repository context

Owners: `.hooks/ui_proof.py` owns `ui_evidence` and now `later_base_commits` and `merged_problem`; `.hooks/capture_fresh.py` owns `capture_current`, unchanged; `.hooks/look_records.py` owns the look records and the one ancestor test `on_branch` (made public, no new copy) and `record_heads`.
Same cause: The merge commit route judged one commit that a later fix can never change. The later commit is the same kind of moment as the merge commit, judged by the same function.
Single source: Every commit is judged by the same `judged_at` and `ship_problem`. The later commit is named by the commit of a capture or look record, with no new flag and no new input: the capture the user took is the statement of where the screen is judged. The other choice, the remote base head, would force a capture at a moving commit that can be newer than the fix.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator merges through ship; the builder does not ship or merge.

## Acceptance + steps

- [x] Delivered passes at a later base commit when the merge commit has a true finding → `tests/test_merged_ui_route.py::test_delivered_passes_at_a_later_base_commit_when_the_merge_commit_has_a_true_finding`
- [x] Findings at the later base commit refuse and name that commit → `tests/test_merged_ui_route.py::test_delivered_still_refuses_findings_at_the_later_base_commit`
- [x] A clean capture at a commit that lacks the merge commit is refused with its reason → `tests/test_merged_ui_route.py::test_delivered_refuses_a_clean_capture_at_a_commit_that_lacks_the_merge_commit`
- [x] A clean capture at a commit that is not on the remote base is refused with its reason → `tests/test_merged_ui_route.py::test_delivered_refuses_a_clean_capture_at_a_commit_that_is_not_on_the_remote_base`
- [x] A screen file that is gone at the later commit still needs After images, and passes with clean evidence → `tests/test_merged_ui_route.py::test_delivered_passes_at_a_later_base_commit_when_the_screen_file_is_gone`, `tests/test_merged_ui_route.py::test_delivered_refuses_a_gone_screen_file_with_no_attached_after_image`
- [x] The merge commit route and its test-only carry still pass → `tests/test_merged_ui_route.py::test_delivered_passes_with_a_clean_capture_and_look_at_the_merge_commit`, `tests/test_merged_ui_route.py::test_delivered_still_passes_a_merge_commit_capture_carried_over_a_test_only_commit`
- [x] The refusal names the route → `tests/test_merged_ui_route.py::test_delivered_passes_at_a_later_base_commit_when_the_merge_commit_has_a_true_finding`
- [x] A failed download of an After image still prints the route → `tests/test_merged_ui_route.py::test_a_failed_download_of_an_after_image_still_prints_the_route`
- [x] A local branch named like the remote base does not make a commit count → `tests/test_merged_ui_route.py::test_a_local_branch_named_like_the_remote_base_does_not_make_a_commit_count`
- [x] A record of another image adds no judgement and no line to the refusal → `tests/test_merged_ui_route.py::test_a_record_of_another_image_adds_no_judgement_and_no_line_to_the_refusal`

## Baseline + execution

Result: Passed
Evidence: On the unchanged code, the 8 existing and neutral cases of `tests/test_merged_ui_route.py` passed and the 6 new cases that need the later base commit failed with the real refusal ("was not taken at the head ... files that can change the screen changed since"). The log is kept in the builder's scratch folder.
Execution: One builder, test first. The tests went in the first commit and failed on the unchanged code (6 of 14); the code followed.

## Risks + recovery

The whole screen is judged at the later commit, so a later base commit can have findings that the PR did not cause; those must be fixed on the base branch first, which is the route the refusal now names. Only the commits of capture and look records of the After images (matched by digest) are tried; a record of another image, the PR head, and a commit that is older than the merge commit are skipped without a line, and a commit that fails the merge commit or remote base test gets one line, never a pass. The remote base is tested by its full ref name `refs/remotes/origin/<base>`, so a local branch or tag named `origin/<base>` cannot stand in for it. A screen file that is gone (renamed or deleted) at the later commit stays a changed screen, because the check reads the screen files from the PR's own file list and patch, not from the later checkout: the PR body still needs its Before and After images, and the later capture and look still judge the whole screen. Undo is a revert of the change; no stored record changes form.
Review declined: .hooks/ui_proof.py:ship_problem downloads the After images again for each judged commit :: only commits of records of this PR's own images are judged, the extra calls run only on a refusal, and sharing one download would change the signature of `ship_problem` for no false block.
Not checked: a real merged PR through the delivered stage on GitHub; a native screen at a later commit (only a look record names the commit there).

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Red first (see Baseline). After the last code change: `tests/test_merged_ui_route.py` 16 passed, and 514 tests across the shipping, delivered, UI quality, local UI proof, capture freshness, look and ship files passed; static gates (format, lint, complexity, annotations, types, dead code, duplicates, declarations) clean.
E2E: N/A — the proof is the real ship and look code with a fake GitHub and a fake reviewer, no app journey changes.
Real service: N/A — no outside service is called.
Retro: Escaped bug on the base branch, the merge commit route printed by an earlier change had no way out for a screen with true findings in parts the PR did not touch → `tests/test_merged_ui_route.py::test_delivered_passes_at_a_later_base_commit_when_the_merge_commit_has_a_true_finding`, the delivered stage of ship, red before this change.

Delivery target: Merge
Delivery: Pending — required remote proof.
