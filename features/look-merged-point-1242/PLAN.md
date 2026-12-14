# Look on a delivered fallback commit takes the merged pull request's point

Status: Complete

## Outcome + scope

When `ship --stage delivered` cannot pass on the PR head, it judges captures at the merge commit or at a later base commit. `look` on such a commit found no branch point, because the commit is on the base branch, so it printed "this head has no branch point" and judged every picture. Old findings on parts the PR never changed then blocked delivered. Now, on a commit of the base's first-parent line, the two untouched checks (`look_ends.ends_of` for judgement items and `look_skipped.old_findings` for measure findings) take the point of the pull request being delivered. That pull request is the one whose look records name this run's `--plan`; delivered already refuses a look record whose plan is not the pull request's. For each such record head, the rule is bounded: when the head is an ancestor of this commit, the point is the first parent of the commit on the first-parent line whose second parent is that head (a merge commit); otherwise, when a commit on the line after the head's merge base has the head's tree (a rebase merge), the point is that merge base. When heads give different points, when none fits, when the run has no plan, or when the commit is not on the first-parent line of the remote base (such as the old pull request head after the merge), the old line stays and no picture counts as untouched. A fast-forward merge keeps no trace of the old base tip, so it gets no point. Every other reader of the branch point, such as the closing reads, keeps today's point. The delivered route for a merged pull request prints `look --plan <plan file> <After images>` and notes that a counted design finding or a new measure finding still refuses only when the PR changed that plan file; otherwise it prints `look <After images>` with the whole-screen wording.
Journeys: N/A — no product user journey; this is a design review check.

## Sources + coverage

Sources: issue #1242, read in full (no comments)
Reviewer: N/A — one issue, read in full
Deliverables: None

- Issue #1242, look on the delivered fallback commit judges every picture: In scope — A merged pull request keeps its untouched split on a later base commit

## Repository context

Owners: `.hooks/look_passes.py` (`branch_point`, and the new `base_point`, `merged_point` and `on_base_line`); `.hooks/look.py` (`look_command` takes the point once and passes it to both checks); `.hooks/look_ends.py` (`ends_of`, the judgement items); `.hooks/look_skipped.py` (`old_findings`, the measure findings, unchanged code that now gets that point); `.hooks/ship_evidence.py` (`MERGE_ROUTE`, `has_pr_plan`, `merge_route`, `merged_problem`); `.hooks/ui_proof.py` (`ui_evidence` passes the PR plan and changed files to `ship_evidence` for route formatting on failure).
Same cause: N/A — one cause in one place: both untouched checks read the branch point, and both now read it through `base_point`; no other check judges untouched pictures.
Review declined: .hooks/look_skipped.py:23 .hooks/ui_proof.py:465 .hooks/ui_proof.py:674 tests/test_look_ends.py:279 the measure exception stops at look, because delivered's capture check refuses every recorded finding :: ready on the pull request head runs the same check (`ui_evidence` calls `ship_problem`, then `evidence_problem` and `capture_set_problem`), so an old measure finding is refused at the head too; this change gives the fallback commit the same split as the head, which is what #1242 asks, and the capture check is outside it
Review declined: .hooks/look_passes.py:46 .hooks/look_passes.py:64 .hooks/gitlab_ship.py:121 tests/test_look_ends.py:293 a GitLab fast-forward merge puts the recorded head itself on the base, so look there gets no point :: git keeps no trace of the old base tip after a fast-forward, so the point would need new stored state; the issue and the task name the merge commit and the rebase merge, and a fast-forward keeps today's result, which judges more pictures and never hides a finding
Review declined: .hooks/look_passes.py:45 .hooks/ship_evidence.py:236 a follow-up branch that runs look with the merged pull request's plan, merged before that pull request's retry, can supply the point when the pull request itself has no look record with its plan :: look cannot know the pull request head without a new option; ship ready refuses a UI pull request without a look block made with its plan, so its head holds such a record, and two heads that give different points give no point
Review declined: .hooks/look.py:802 .hooks/look_records.py:351 .hooks/look.py:860 a kept verdict or a carried read is reused when only the point changed :: the keys of a kept verdict and of a carried read leave out the branch point on pull request heads too; this change does not touch them, and the route now prints `--plan`, so the first run at the fallback commit already has its point
Review declined: .hooks/look_passes.py:47 .hooks/shipping.py:944 a hotfix merged into another branch and joined back into the policy base is not on the base's first-parent line :: #1242 and the task name a pull request merged into its base; such a commit keeps today's result, which judges more pictures and never hides a finding
Review declined: .hooks/ui_proof.py:789 .hooks/gitlab_ship.py:146 .hooks/ui_proof.py:801 delivered uses the MR's diff base while look at the merge commit uses the merge's first parent :: overriding delivered's base_sha to the merge's first parent is outside #1242 (which scopes look on the fallback commit), and breaks GitLab MRs whose Before capture was taken at diff_refs.base_sha when the target advances on another route as well as UI appearance: unchanged equal-capture pairs; delivered keeps develop's pull.base_sha unchanged
Review declined: .hooks/ship_evidence.py:333 .hooks/ui_proof.py:943 .hooks/ui_proof.py:558 .hooks/look_passes.py:51 .hooks/ui_proof.py:804 a follow-up PR that changes the same plan and runs `look --plan` can supply the point for an earlier PR whose own head was looked at without `--plan` :: it needs three things together: the earlier PR passed ready with a plain `look`, a later PR edits that same merged plan and runs `look --plan`, and the earlier PR's delivered retry runs only after that later merge, while ship merge runs delivered at once; binding the point to the PR head needs that head passed into look, a new option, and the earlier decline of the follow-up case stands
Single source: `look_passes.base_point` is the one point both untouched checks use.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's task: "Look should take the PR's own branch point there (the base commit the PR was merged onto: the merge commit's first parent, or the base tip before the replayed commits for a rebase merge)."

## Acceptance + steps

- [x] A merged pull request keeps its untouched split on a later base commit → `tests/test_look_ends.py::test_a_merged_pull_request_keeps_its_untouched_split_on_a_later_base_commit`
- [x] The merged point is only for the base line → `tests/test_look_ends.py::test_the_merged_point_is_only_for_the_base_line`

Estimated commits: 9 (the plan, the red test, its replay and changed-picture rows, the first fix, the plan evidence, the review rows in the plan, the review red test, the review fix, the closing evidence).

## Baseline + execution

Result: Passed
Evidence: Base develop `c6239c58c`. On develop's code, for both a merge commit and a rebase merge, look at a plans-only commit after the merge prints "this head has no branch point" and counts the judgement item on the untouched picture, so the run ends in findings (scratch logs `red-1242c.log`, `red-1242d.log`); the changed-picture rows pass there too, as guards.
Execution: the task owner builds it alone; the plan, a red test commit, then the fix commit; focused tests, static checks, `hook_work.py`, `challenge --local` and the Complete check run at the end.

## Risks + recovery

A point that is too late would hide the pull request's own findings; the point is never later than the merge commit's first parent, and a capture at the merge commit never counts as base. Recovery: revert the fix commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: The new test passes in all four rows: an item on the untouched picture is not counted at the later base commit after a merge commit and after a rebase merge, and a still-shown finding on the picture the pull request changed counts, though the merge commit holds a clean capture of it. Rebased onto develop `fff81f7e6` preserving `#1276`'s `(old, same)` measure-finding flow in `.hooks/look.py` and `.hooks/look_skipped.py`: 862 passed across the 30 focused JS-typing, look, and ship test files. Review rounds 3 and 4 refined the merged-PR route in `.hooks/ship_evidence.py` and `.hooks/ui_proof.py` with red-first tests in `tests/test_merged_ui_route.py`: unplanned or plan-outside-PR merged routes omit `--plan` and keep the whole-screen wording; planned routes keep `--plan` even after a plan-only follow-up commit changes the plan on base (checked via `has_pr_plan` against the PR's changed files only on refusal, with zero git calls), and state that a counted design finding or a new measure finding still refuses. Overriding delivered's `base_sha` to the merge's first parent was removed and declined because it breaks GitLab MRs whose Before capture was taken at `diff_refs.base_sha` and `UI appearance: unchanged` pairs. Focused UI and ship tests after the fix (7 files): 196 passed. ruff, format, complexity checks, Semgrep `performance.yaml` + `python.yaml` (0 findings), and pyrefly 1.5.3 (0 diagnostics) pass on the changed files. The final review, hook work, and Complete check run on the head of this plan; their results are in the PR.
E2E: N/A — a design review check with no user journey; the test runs the real `look` command on real git merges.
Real service: N/A — the change calls no outside service.
AI calls: N/A — the change adds no AI call; the test uses the existing fake reviewer.
Retro: Escaped bug — the look tests ran only on branch heads, never on a base commit after a merge, so the tests gate missed the delivered fallback case. The new test is that case and fails on develop's code.

Delivery target: Merge
Delivery: Pending — required remote proof.
