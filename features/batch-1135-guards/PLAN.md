# Hotfix stacks, shared checkouts and inflated PR bases

Status: Complete

## Outcome + scope

Three items of issue #1135. Item 7: a Hotfix plan's size cap and step-file rule count only the hotfix's own commits; a feature stacked on top of an unmerged hotfix no longer counts against it, and a hotfix over the cap still fails under a stacked feature. Item 21: opening a PR into a base that lists far more files than the branch changes against its shipping base is refused, with the base to use; a release from the shipping base, a hotfix from the default branch and a PR with its own head pass. Item 20: a session that starts in a checkout where another session was live in the last 30 minutes is warned at start; when every change at the earlier session's Stop is a new untracked file that the later session did not find at its start, Stop names the files and runs no check, and any other change is checked as before. Non-goals: the other items of #1135, the hotfix rules themselves.
Journeys: N/A — Hard Eng has no app screens.

## Sources + coverage

Sources: issue #1135 items 7, 20 and 21, read in full
Reviewer: N/A — one source; the independent review runs on the build.
Deliverables: None

- Issue #1135 item 7, a Hotfix plan's size cap measures the whole stack: In scope — A feature stacked on top of an unmerged hotfix does not count against the hotfix's size cap or step files
- Issue #1135 item 21, a PR against the default branch instead of the integration branch showed over 300 files: In scope — Opening a PR into a base that lists far more files than the branch changes against its shipping base is refused
- Issue #1135 item 20, a delegated builder whose folder is its coordinator's checkout writes there: In scope — A session that starts beside a live session in the same checkout is warned

## Repository context

Owners: `.hooks/plan_hotfix.py` (`own_problems`, `hotfix_problem`, the hotfix's span); `.hooks/pr_create_check.py` (PR create refusals), called by `.hooks/command_guard.py`; `.hooks/agent_hooks.py` (session start and Stop), with the two-session rule in a new `.hooks/shared_checkout.py` that loads only when a sibling session is live; `pyproject.toml` lists the new module as first-party.
Same cause: `plan_hotfix.own_problems` measured every change from the branch point, so commits stacked after the hotfix counted as the hotfix's; the fix ends the hotfix's span before the first later commit that adds a plan other than the hotfix's and its follow-up, since stacked work starts with its own plan; a later commit with no plan of its own stays the hotfix's, and the span reads non-ASCII paths unquoted. Searched `own_problems` and `_size` in `.hooks` and `tests`; only `hotfix_problem` calls them. `pr_create_check` checked only the body and the draft flag of a new PR, never its base, so a PR into the default branch listed the integration branch's work; the fix compares the files against the chosen base with the files against the shipping base, for `gh pr create` and the host's PR create tool, its only two create paths. `agent_hooks` kept one state file per session in the checkout but never compared them, so a session could not see another one there, and Stop treated every new untracked file as its own; the fix gives each state a start time and a refresh at each Stop, compares live siblings, and skips the check only when every change is a later session's new file.
Single source: the hotfix's files → the plan's step lines (`named_files`).

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: The coordinator assigned items 7, 20 and 21 of #1135 with the triage's smallest fixes (13 Dec 2026); the PR is not merged here.
Hosts: the plan check runs in every host.

## Acceptance + steps

- [x] A feature stacked on top of an unmerged hotfix does not count against the hotfix's size cap or step files → `tests/test_plan_hotfix.py::test_a_feature_stacked_on_a_hotfix_does_not_count_against_it`, in `.hooks/plan_hotfix.py`
- [x] A hotfix over the cap still fails under a stacked feature → `tests/test_plan_hotfix.py::test_a_hotfix_over_the_cap_still_fails_under_a_stacked_feature`
- [x] The hotfix's own follow-up plan, added in a later commit, does not end the hotfix's span → `tests/test_plan_hotfix.py::test_a_follow_up_plan_added_later_does_not_end_the_hotfix`
- [x] A hotfix commit that ticks a parent plan still counts against the hotfix → `tests/test_plan_hotfix.py::test_a_hotfix_commit_that_ticks_a_parent_plan_still_counts`
- [x] A hotfix file with a non-ASCII name is counted under a stack → `tests/test_plan_hotfix.py::test_a_hotfix_file_with_a_non_ascii_name_counts_under_a_stack`
- [x] Regression: a 50-line hotfix with a 200-line feature stacked on it fails the cap and the step-file rule → `tests/test_plan_hotfix.py::test_a_feature_stacked_on_a_hotfix_does_not_count_against_it`, fixed in `.hooks/plan_hotfix.py`
- [x] Opening a PR into a base that lists far more files than the branch changes against its shipping base is refused → `tests/test_pr_create_check.py::test_a_pr_into_a_base_that_inflates_its_files_is_refused`, in `.hooks/pr_create_check.py` and `.hooks/command_guard.py`
- [x] A PR into its own base, a release head or another owner's head passes → `tests/test_pr_create_check.py::test_a_pr_into_its_own_base_or_from_another_head_passes`
- [x] A PR from a named local head is measured from that branch, not the checked-out one → `tests/test_pr_create_check.py::test_a_pr_from_a_named_head_is_measured_from_that_branch`
- [x] A release from the shipping base and a hotfix from the default branch pass → `tests/test_pr_create_check.py::test_a_release_or_hotfix_into_the_default_branch_passes`
- [x] Regression: a branch on develop opens a PR into main that lists 301 files and is not refused → `tests/test_pr_create_check.py::test_a_pr_into_a_base_that_inflates_its_files_is_refused`, fixed in `.hooks/pr_create_check.py`
- [x] A session that starts beside a live session in the same checkout is warned → `tests/test_shared_checkout.py::test_a_session_that_starts_beside_a_live_session_is_warned`, in `.hooks/agent_hooks.py` and `.hooks/shared_checkout.py`
- [x] A session file left from an old session does not warn → `tests/test_shared_checkout.py::test_a_session_file_left_from_an_old_session_does_not_warn`
- [x] The earlier session's Stop names the later session's new files without blocking → `tests/test_shared_checkout.py::test_the_earlier_session_names_a_later_sessions_new_file_without_blocking`
- [x] A lone session, the later session, a mixed change and a file made before the later session started still block on a failed check → `tests/test_shared_checkout.py::test_a_new_file_is_still_checked_outside_that_case`
- [x] Regression: the coordinator's Stop blocks on a file a later session made in its checkout → `tests/test_shared_checkout.py::test_the_earlier_session_names_a_later_sessions_new_file_without_blocking`, fixed in `.hooks/agent_hooks.py`

## Baseline + execution

Result: Passed
Evidence: on origin/develop aa59b5505 a 50-line hotfix with a stacked 200-line feature failed "touches src/b.py, which no step names" and "249 changed lines in 2 files, more than 200" (1 failed, 17 passed). A branch one file ahead of develop, with develop 300 files ahead of main, opened `gh pr create --base main` with no refusal (3 failed, 3 passed). A second session in one checkout got no start warning, and the first session's Stop blocked on the second one's new file (2 failed, 4 passed).
Execution: one builder on `fix/batch-1135-guards` from origin/develop in the reused checkout: a failing test, then the fix, for each item; then the reviews; hook work keeps counts head <= base; the PR into develop says `Refs #1135` after `pr-text` passes, and the coordinator merges it.

## Risks + recovery

- Hotfix work committed after a stacked plan falls outside the hotfix's span and counts as the stacked work. Recovery: revert the commits.
- The PR base check reads the local origin refs with no fetch, so stale refs can miss an inflated PR; ship's own checks still run on the PR. Recovery: revert the commits.
- When every change at the earlier session's Stop is a new untracked file from after a later live session started, the earlier session's own such files are named but not checked at that Stop; they are checked at the next Stop with any other change or no live later session, and by pre-push. Recovery: revert the commits.

Review fixed: round 1, .hooks/agent_hooks.py:873 the check rescanned the checkout, so setting files aside could still block: Stop now skips the check only when every change is a later session's new file; .hooks/shared_checkout.py:26 a file the earlier session made before the later one started was skipped: the later session's start list keeps it in scope; .hooks/plan_hotfix.py:119 Git quoted non-ASCII paths: the span reads them unquoted; .hooks/shared_checkout.py:8 the warning told an ordinary handoff to write nothing; .hooks/shared_checkout.py:32 the notice cut the list at ten files; tests/test_pr_create_check.py:469 the host tool assertion ran three times.

Review fixed: round 2, .hooks/plan_hotfix.py:103 the round 1 rule that a changed plan starts a stack let a hotfix commit that ticks its parent plan end the hotfix's span: the rule is removed, and only an added plan starts a stack.

Review declined: .hooks/plan_hotfix.py:102 .hooks/plan_hotfix.py:115 tests/test_plan_hotfix.py:250 a stacked feature whose plan already exists on the base counts against the hotfix :: its commits carry no plan of their own, so the commits cannot tell it apart from hotfix work, and a changed-plan rule hid hotfix code; a feature stacked on an open hotfix starts its own plan, which the issue's case does.

Review declined: .hooks/agent_hooks.py:426 .hooks/update_runner.py:288 a session that works over 30 minutes without a Stop is not seen as live, and an install repair refreshes old records :: the warning is advice; a coordinator reaches Stop each turn, and a stale or missed warning blocks nothing; a turn-time signal would open every old record at each start, which the hook work budget refuses.

Review declined: .hooks/agent_hooks.py:836 .hooks/settings_merge.py:106 Antigravity drops the Stop notice :: Antigravity drops every Stop notice of a passing Stop today, such as "no code checks run"; the start warning reaches it.

Review declined: .hooks/plan_hotfix.py:141 renaming the hotfix's follow-up plan mid-hotfix ends the span early :: a hotfix and its follow-up are written in one short branch, and the issue asks for the plan's own span; renames of a fresh plan are rare.

Review declined: .hooks/plan_hotfix.py:90 merging the default branch into the hotfix can bring another plan into the span :: a hotfix branch is short and is not updated by merging its base; a test of it needs commit-time control, and the case is outside the issue.

Review declined: .hooks/pr_create_check.py:108 gh's branch-level merge base setting picks a base the guard does not read :: the refusal names `--base`, which passes; the setting is a per-branch opt-in, and reading it adds a git process to every PR create.

Review declined: .hooks/pr_create_check.py:111 a head that exists only on the remote is not measured :: the check then lets the PR open, which is the state before this change; the issue names a local branch opened against the wrong base.

Review declined: .hooks/command_guard.py:160 a session in a submodule names the parent repository :: the check then lets the PR open; a PR from a submodule session into its parent is outside the issue.

Review declined: .hooks/pr_create_check.py:115 .hooks/plan_hotfix.py:89 .hooks/shared_checkout.py:25 the new paths start git processes and open files :: each runs only in the case the issue names: a PR create into a base other than the shipping base, a branch with an unlanded hotfix plan, and a Stop with a live later session; hook work on the session, stop, pre-push and guard paths reads counts head <= base.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: on d67a1dbfc, rebased onto develop 9dc2d11b1, the test files that reach the changed modules passed in groups of 769 and 687, and hook work against origin/develop read "counts head <= base: yes" for pre-push, session and guard, with stop inside its noise; on 6e2889c2b the rest passed, 237 and 145, after the session record test learned the start time; ruff, ruff format and the gate's pyrefly clean on the changed files; Semgrep with the pinned p/python pack, Hard Eng's rules and `performance.yaml` gave 0 findings on the changed hook files; review rounds answered above, the closing rounds clean.
E2E: N/A — plan and hook rules, proved by the tests above.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI or paid-media call.
Retro: Lasting lesson, kept in this plan: a commit history cannot tell a stacked feature from hotfix work unless the feature adds its own plan, so only an added plan ends a hotfix's span; a Stop check rescans the whole checkout, so another session's files can be left out only by skipping the check, never by filtering its names.

Delivery target: Merge
Delivery: Pending — required remote proof.
