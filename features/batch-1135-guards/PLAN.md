# Hotfix stacks, shared checkouts and inflated PR bases

Status: Ready

## Outcome + scope

Three items of issue #1135. Item 7: a Hotfix plan's size cap and step-file rule count only the hotfix's own commits; a feature stacked on top of an unmerged hotfix no longer counts against it, and a hotfix over the cap still fails under a stacked feature. Item 21: opening a PR into a base that lists far more files than the branch changes against its shipping base is refused, with the base to use; a release from the shipping base, a hotfix from the default branch and a PR with its own head pass. Non-goals: the other items of #1135, the hotfix rules themselves.
Journeys: N/A — Hard Eng has no app screens.

## Sources + coverage

Sources: issue #1135 items 7, 20 and 21, read in full
Reviewer: N/A — one source; the independent review runs on the build.
Deliverables: None

- Issue #1135 item 7, a Hotfix plan's size cap measures the whole stack: In scope — A feature stacked on top of an unmerged hotfix does not count against the hotfix's size cap or step files
- Issue #1135 item 21, a PR against the default branch instead of the integration branch showed over 300 files: In scope — Opening a PR into a base that lists far more files than the branch changes against its shipping base is refused

## Repository context

Owners: `.hooks/plan_hotfix.py` (`own_problems`, `hotfix_problem`, the hotfix's span); `.hooks/pr_create_check.py` (PR create refusals), called by `.hooks/command_guard.py`.
Same cause: `plan_hotfix.own_problems` measured every change from the branch point, so commits stacked after the hotfix counted as the hotfix's; the fix ends the hotfix's span before the first later commit that adds another plan, since stacked work starts with its own plan; a later commit with no plan of its own stays the hotfix's. Searched `own_problems` and `_size` in `.hooks` and `tests`; only `hotfix_problem` calls them. `pr_create_check` checked only the body and the draft flag of a new PR, never its base, so a PR into the default branch listed the integration branch's work; the fix compares the files against the chosen base with the files against the shipping base, for `gh pr create` and the host's PR create tool, its only two create paths.
Single source: the hotfix's files → the plan's step lines (`named_files`).

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: The coordinator assigned items 7, 20 and 21 of #1135 with the triage's smallest fixes (13 Dec 2026); the PR is not merged here.
Hosts: the plan check runs in every host.

## Acceptance + steps

- [ ] A feature stacked on top of an unmerged hotfix does not count against the hotfix's size cap or step files → `tests/test_plan_hotfix.py::test_a_feature_stacked_on_a_hotfix_does_not_count_against_it`, in `.hooks/plan_hotfix.py`
- [ ] A hotfix over the cap still fails under a stacked feature → `tests/test_plan_hotfix.py::test_a_hotfix_over_the_cap_still_fails_under_a_stacked_feature`
- [ ] Regression: a 50-line hotfix with a 200-line feature stacked on it fails the cap and the step-file rule → `tests/test_plan_hotfix.py::test_a_feature_stacked_on_a_hotfix_does_not_count_against_it`, fixed in `.hooks/plan_hotfix.py`
- [ ] Opening a PR into a base that lists far more files than the branch changes against its shipping base is refused → `tests/test_pr_create_check.py::test_a_pr_into_a_base_that_inflates_its_files_is_refused`, in `.hooks/pr_create_check.py` and `.hooks/command_guard.py`
- [ ] A PR into its own base, a release head or another owner's head passes → `tests/test_pr_create_check.py::test_a_pr_into_its_own_base_or_from_another_head_passes`
- [ ] A PR from a named local head is measured from that branch, not the checked-out one → `tests/test_pr_create_check.py::test_a_pr_from_a_named_head_is_measured_from_that_branch`
- [ ] A release from the shipping base and a hotfix from the default branch pass → `tests/test_pr_create_check.py::test_a_release_or_hotfix_into_the_default_branch_passes`
- [ ] Regression: a branch on develop opens a PR into main that lists 301 files and is not refused → `tests/test_pr_create_check.py::test_a_pr_into_a_base_that_inflates_its_files_is_refused`, fixed in `.hooks/pr_create_check.py`

## Baseline + execution

Result: Passed
Evidence: on origin/develop aa59b5505 a 50-line hotfix with a stacked 200-line feature failed "touches src/b.py, which no step names" and "249 changed lines in 2 files, more than 200" (1 failed, 17 passed). A branch one file ahead of develop, with develop 300 files ahead of main, opened `gh pr create --base main` with no refusal (3 failed, 3 passed).
Execution: one builder on `fix/batch-1135-guards` from origin/develop in the reused checkout: a failing test, then the fix, for each item; then the reviews; hook work keeps counts head <= base; the PR into develop says `Refs #1135` after `pr-text` passes, and the coordinator merges it.

## Risks + recovery

- Hotfix work committed after a stacked plan falls outside the hotfix's span and counts as the stacked work. Recovery: revert the commits.
- The PR base check reads the local origin refs with no fetch, so stale refs can miss an inflated PR; ship's own checks still run on the PR. Recovery: revert the commits.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — plan and hook rules, proved by the tests above.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI or paid-media call.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
