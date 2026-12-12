# Fix update and ship faults that send agents the wrong way

Status: Ready
Journeys: N/A — no product user journey; these are Hard Eng's own update, ship and merge guard commands.

## Outcome + scope

Fixes in the update and ship commands. (1) `update-pr` sets auto-merge while the update PR's checks still run, when it is safe (#1007). (2) The update refusal "already differs" names the base, the project commit that changed the file and the restore step (#1099). (3) `ship` takes a PR number, finds the branch's one plan, names the base branch at delivered and names the merge state (#1009). (4) The merge guards read a local file that a `glab api` or `gh api` call sends, refuse only when it holds a merge word, and allow the GitLab upload that the evidence hint names (#1001). (5) A mixed project and update change does not ask for the upstream release (#1065). Non-goals: the delivered wait and later base commit (#984, #1019), a new merge driver, and a change of what blocks a PR.

## Sources + coverage

Sources: hard-eng issue #1007, read in full; #1099, read in full; #1057, read in full; #1019, read in full; #984, read in full; #1009, read in full; #1001, read in full; #1065, read in full
Reviewer: N/A — the coordinator's brief bars subagents for this builder; each issue states its own fault, reproduction and fix.
Deliverables: None

- #1007 update-pr sets auto-merge while checks run: In scope — Update-pr sets auto-merge while the checks run
- #1099 update refusal names the commit and the restore step: In scope — The already-differs refusal names the base, the commit and the restore step
- #1009 ship takes a PR number: In scope — Ship takes a PR number
- #1009 ship finds the branch's one plan: In scope — Ship uses the one plan in the branch diff
- #1009 delivered names the base branch for the plan: In scope — Delivered names the base branch when the plan is missing
- #1009 ship names the merge state: In scope — Ship names the merge state
- #1001 file arguments are read, not refused: In scope — A glab or gh api call with a local file argument is refused only when the file holds a merge word
- #1001 GitLab uploads are allowed: In scope — The upload command of the evidence hint passes the guard
- #1001 script text holding glab: Proposal — out of scope; the guard cannot tell script text that edits words from code that runs `glab mr merge`, and the issue gives no fix for it
- #1065 a mixed change skips the release lookup: In scope — A mixed change asks for no release
- #984 delivered wait and cancelled run: Proposal — out of scope; finished on its own branch `fix/delivered-wait-984` (plan Complete, not merged), so this branch does not copy it
- #1019 failed run judged at a later base commit: Proposal — out of scope; it builds on the #984 branch, and no owner maps a required check to file paths, so the fix needs a design choice first
- #1057 gates file layout kept on update: Proposal — decided after the repro at the end of this build

## Repository context

Owners: `.hooks/update_pr.py` `settle` and `.hooks/gitlab_tools.py` `gitlab_settle_mr` own the update PR merge; `.hooks/review_bypass.py` `branch_rule_note` says whether the base requires every shipping check; `setup.py` `scaffold_changes` raises the refusal; `.hooks/ship_actions.py` `run` takes `--pr`; `.hooks/ship_scope.py` `plan_target` and `delivery_scope` own the plan messages; `.hooks/shipping.py` names the merge state; `.hooks/gitlab_merge.py` and `.hooks/merge_guard.py` own the guards; `.hooks/ship_evidence.py` owns the upload hint; `.hooks/update.py` `check_scaffold_update` owns the update proof.
Same cause: Each message names a wrong or missing next step. Searched the rerun text (`BODY`, `next_step`, `gitlab_settle_mr`), every "already differs" raise, every `--pr` parser (`pr-text` already takes a number), and both guards.
Single source: The update commit subject moves to one constant in `.hooks/update_runner.py`; the GitHub and GitLab merge settle share their auto-merge rule through `branch_rule_note`; the PR number reader reuses the `pr-text` form.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's brief: "Fix a batch of Hard Eng update and ship faults ... Design choices inside these issues are yours." No push, no PR.

## Acceptance + steps

- [ ] Update-pr sets auto-merge while the checks run → `tests/test_update_pr.py::test_pending_checks_set_auto_merge_when_the_base_requires_them`
- [ ] The already-differs refusal names the base, the commit and the restore step → `tests/test_updates.py::test_already_differs_names_the_commit_and_the_restore_step`
- [ ] Ship takes a PR number → `tests/test_ship_scope.py::test_ship_takes_a_pr_number`
- [ ] Ship uses the one plan in the branch diff → `tests/test_ship_scope.py::test_ship_uses_the_one_plan_in_the_branch_diff`
- [ ] Delivered names the base branch when the plan is missing → `tests/test_ship_scope.py::test_delivered_names_the_base_branch_when_the_plan_is_missing`
- [ ] Ship names the merge state → `tests/test_ship_scope.py::test_ship_names_the_merge_state`
- [ ] A glab or gh api call with a local file argument is refused only when the file holds a merge word → `tests/test_merge_guard_files.py::test_api_file_arguments_are_read`
- [ ] The upload command of the evidence hint passes the guard → `tests/test_merge_guard_files.py::test_the_upload_hint_passes_the_guard`
- [ ] A mixed change asks for no release → `tests/test_update_proof.py::test_a_mixed_change_asks_for_no_release`

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --base origin/develop --plan-stage Draft` on develop be5259211 with this plan: exit 0; 19 gates passed (performance, tests and security are left to CI by `pre_push_checks`).
Execution: one builder, in issue order #1009, #1001, #1007, #1099, #1065, then the #1057 repro; red test commit, then fix commit; each code-defect review runs through `challenge`.

## Risks + recovery

Auto-merge could merge before a Hard Eng check passes when the base does not require that check; it is set only when `branch_rule_note` proves the base requires every shipping check, else the rerun text stays.

## ux_reference

N/A — no screen; command text only.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — command line tools proved by their tests; no user journey.
Real service: N/A — tests fake `gh`, `glab` and git remotes; no real service call is part of this change.
AI calls: N/A — no AI call.
Retro: Pending
