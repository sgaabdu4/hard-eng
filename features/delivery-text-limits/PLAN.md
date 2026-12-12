# Delivered after a failed base run, local PR text checks, and a second test zone

Status: Draft

## Outcome + scope

`ship --stage delivered` stops at a failed required check on the merge commit, unless the merge commit's tree equals the PR head's tree and that head passed the same check; then a later base commit that contains the merge and passed stands in, with the #984 revert check (#1019). The local PR text checks give CI's answer: a local picture path counts in a body file not sent yet, the PR-create hook runs CI's screen check, `glab mr create` and `glab mr update` get the check, an unchanged-screen body refuses a `Before:` or `After:` line only when a picture or link follows it, and each missing-picture fault has its own message (#1000). Changed and added test files run a second time in UTC-12 after the tests gate passes, in `check` and CI, never in a quick check or a hook (#1051). Non-goals: bounded output of every command and the room left for modules (#1040, parked in its comment), a map from CI jobs to files (#1019), the update code (#1224-#1231), the hotfix route of `ship ready` (#1221), the merge guard (#1237).
Journeys: N/A — Hard Eng has no app screens.

## Sources + coverage

Sources: issues #1019, #1000, #1040 and #1051 with their comments, read in full; the coordinator's batch brief in this session (one PR into develop, a failing test first, build only what is open, the owners to stay away from), read in full; `~/hard-eng-wt/builder-brief-common-1212.md`, read in full
Reviewer: Pending
Deliverables: None

- #1019 a failed merge-commit run, where a later base commit passed and deployed, fails delivered: In scope — Regression: a failed required check on the merge commit, whose tree equals the PR head's tree that passed it, gives way to a later base commit that passed
- #1019 keep the failure when the failing job covers files the PR changed: In scope — Logic: a failed check that the PR's content can explain still fails at once
- #1019 map a failing job to the files it covers: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); no data in Hard Eng maps a CI job to files, and the required check is usually the one Hard Eng job; the tree rule reads data that exists
- #1000 fault 1, a local picture path in a body file: In scope — Regression: a body file with local Before and After pictures that exist passes `pr-text`
- #1000 fault 2, the PR-create hook runs CI's screen check: In scope — Logic: the PR-create hook refuses a screen change with no pictures, as CI does
- #1000 fault 3, `glab mr create` and `glab mr update`: In scope — Logic: a `glab mr create` or `glab mr update` with a failing description is refused
- #1000 fault 4, a `Before:` label in an unchanged-screen body: In scope — Logic: an unchanged-screen body refuses a `Before:` or `After:` line only when a picture or link follows it
- #1000 fault 5, one message for three faults: In scope — Logic: each missing-picture fault has its own message, with a hint for a PR that does not exist yet
- #1000 suggestion 6, the added work runs only on a PR-create command: In scope — Logic: other commands load no PR text module, and `hook_work.py` counts are not higher
- #1040 the size limit shows only in tests or CI: In scope — already fixed on develop: `check --quick` refuses a changed skill reference over 36,000 bytes and prints the room left on a pass
- #1040 comment, bounded output from every command and room left for modules: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the issue comment parks both: the first changes every command's output, the second would print a line for each changed file at each turn
- #1051 a second run of changed test files in a far time zone: In scope — Regression: a changed test that reads a fixed instant as a local date fails the second run
- #1051 a pinned clock passes both runs, changed files only, never in a fast hook: In scope — Logic: a test that reads the UTC date passes both runs, and quick checks start no second run

## Repository context

Owners: `.hooks/delivered_wait.py` (`wait_for_delivered_checks`, `_judge`, `later_base_problem`), `.hooks/shipping.py` (`_finished_check`), `.hooks/gitlab_ship.py` (`_verify_job_result`); `.hooks/ship_evidence.py` (`attachment_urls`, `after_attachment_count`), `.hooks/pr_text.py` (`_ui_form_problems`, `_local_pr_text`), `.hooks/pr_create_check.py` (`pr_write_problem`), `.hooks/command_guard.py` (`pr_write_words`, the PR-write gate only); `.hooks/gitleaks_scan.py` (`ROLE_ENVIRONMENT`, `run_gate_command`), `.hooks/gate_runner.py` (`run_gate`), `.hooks/gate_config.py` (`changed_files`).
Same cause: #1019 and #984 share one walk over later base commits; the failed run joins that walk, not a second one. #1000 faults 1, 2 and 5 share one check (`attachment_urls`); the create hook calls the same function CI calls. The three hosts' PR-write words (`gh pr`, the PR tool, `glab mr`) meet in `pr_write_problem`. Each plan edit is followed by `check --quick --plan-stage Ready` before its commit.
Single source: the screen check has one owner, `ship_evidence.attachment_urls`, for `pr-text`, CI and the create hook. The tests zone has one owner, `gitleaks_scan.ROLE_ENVIRONMENT`.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator's batch brief in this session: build #1019, #1000, #1040 and #1051 on one branch from develop c6239c58c, a failing test first, one PR into develop; do not merge or watch.

Decision: #1019 reads a failure as not the PR's own when the merge commit's tree equals the PR head's tree and the head passed the same required check; a later base commit then stands in, as for a cancelled run. A rebased PR (`ship merge` refuses a branch behind its base) meets this; any other failed run still stops at once.
Decision: #1000 counts a local picture path only in a body that is not sent yet (`pr-text --body-file` and the create hook), and the file must exist; CI and `ship` keep refusing a local path, as a sent body cannot show it.
Decision: #1051 runs the second zone `Etc/GMT+12` (UTC-12) on changed and added test files after the tests gate passes; with UTC+14 in the first run, one of the two zones has a local date other than the UTC date at every hour, so the result does not depend on when the run starts, the fault of the reverted hourly zone.
Decision: #1040 needs no change; a probe on c6239c58c proves it (Verification).

## Acceptance + steps

- [ ] Regression: a failed required check on the merge commit, whose tree equals the PR head's tree that passed it, gives way to a later base commit that passed → `.hooks/delivered_wait.py` → `tests/test_delivered_superseded.py::test_delivered_judges_the_later_commit_when_the_merge_commit_check_failed_on_the_head_tree` fails before the change: the failed check stops delivered at once
- [ ] Logic: GitLab does the same for a failed job → `tests/test_delivered_superseded.py::test_gitlab_delivered_judges_the_later_commit_when_the_merge_commit_job_failed_on_the_head_tree`
- [ ] Logic: a failed check that the PR's content can explain still fails at once → `tests/test_delivered_superseded.py::test_delivered_fails_at_once_when_the_head_failed_or_the_trees_differ`
- [ ] Regression: a body file with local Before and After pictures that exist passes `pr-text` → `.hooks/ship_evidence.py` → `tests/test_pr_text.py::test_a_local_picture_path_counts_in_a_body_file_not_sent_yet` fails before the change: only an uploaded link counts
- [ ] Logic: a local picture path that does not exist fails, and the remote check still refuses a local path → `tests/test_pr_text.py::test_a_local_picture_path_counts_in_a_body_file_not_sent_yet`
- [ ] Logic: the PR-create hook refuses a screen change with no pictures, as CI does → `tests/test_pr_create_check.py::test_the_create_hook_refuses_a_screen_change_without_pictures`
- [ ] Logic: a `glab mr create` or `glab mr update` with a failing description is refused → `tests/test_pr_create_check.py::test_a_glab_mr_write_with_a_failing_description_is_refused`
- [ ] Logic: an unchanged-screen body refuses a `Before:` or `After:` line only when a picture or link follows it → `tests/test_shipping_ui_evidence.py::test_bold_diagram_labels_are_no_ui_evidence_labels`
- [ ] Logic: each missing-picture fault has its own message, with a hint for a PR that does not exist yet → `tests/test_shipping_ui_evidence.py::test_each_missing_picture_fault_has_its_own_message`
- [ ] Logic: other commands load no PR text module, and `hook_work.py` counts are not higher → `tests/test_pr_create_check.py::test_other_commands_load_no_pr_text_module`
- [x] Logic: `check --quick` refuses a changed skill reference over 36,000 bytes and prints the room left on a pass → `tests/test_instruction_text.py::test_a_changed_skill_file_over_the_codex_size_fails_and_one_under_it_prints_its_room` (already passes on develop)
- [ ] Regression: a changed test that reads a fixed instant as a local date fails the second run → `.hooks/gate_runner.py` → `tests/test_gitleaks_env.py::test_a_changed_test_runs_again_behind_utc_and_a_local_date_read_fails` fails before the change: the tests gate runs once, in UTC+14
- [ ] Logic: a test that reads the UTC date passes both runs, and quick checks start no second run → `tests/test_gitleaks_env.py::test_a_changed_test_runs_again_behind_utc_and_a_local_date_read_fails`
- [ ] Logic: ruff, ruff format, pyrefly and Semgrep `performance.yaml` pass on the changed hook files, and `hook_work.py --base origin/develop` reads "counts head <= base: yes" for each entry → N/A — static gate runs and a measured run, recorded in Verification

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --quick` on c6239c58c: 8 gates pass, exit 0.
Execution: one builder; #1000, then #1019, then #1051 as its own commits; each fix after its failing test.

## Risks + recovery

- The create hook runs a git diff for a screen check; it runs only after the create or edit words, inside the hook's 5-second limit. Recovery: revert the hook call; `pr-text` and CI keep the check.
- The second test run adds CI time for changed test files only. Recovery: revert the second run; the UTC+14 run stays.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: #1040 probe on c6239c58c: an untracked 36,002-byte `.agents/skills/he/references/size-probe-1040.md` made `check --quick` exit 1 with "A changed skill file is over the size that Codex reads whole"; the file was removed.
E2E: N/A — the checks read local files and recorded forge answers.
Real service: N/A — forge calls are recorded in the tests.
AI calls: N/A — no AI or paid-media call.
Retro: Pending — the build runs it

Delivery target: Merge
Delivery: Pending — required remote proof.
