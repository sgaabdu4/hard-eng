# Delivered after a failed base run, local PR text checks, and a second test zone

Status: Complete

## Outcome + scope

`ship --stage delivered` stops at a failed required check on the merge commit, unless the merge commit's tree equals the PR head's tree and that head passed the same check; then a later base commit that contains the merge and passed stands in, with the #984 revert check (#1019). The local PR text checks give CI's answer: a local picture path that exists counts for `pr-text --body-file`, and in a create command only when that command uploads it with `--attach`; the PR-create hook and the PR tool path run CI's screen check, `glab mr create` and `glab mr update` get the check, an unchanged-screen body refuses a `Before:` or `After:` line only when a picture or link follows it, and each missing-picture fault has its own message (#1000). Changed and added test files run a second time in UTC-12 after the tests gate passes, each once, in the CI shard that holds it, in `check` and CI, never in a quick check, pre-push or a hook (#1051). #1040 needs no change; the PR refers to it and leaves it open for its two parked items. Non-goals: bounded output of every command and the room left for modules (#1040, parked in its comment), a map from CI jobs to files (#1019), the update code (#1224-#1231), the hotfix route of `ship ready` (#1221), the merge guard (#1237).
Journeys: N/A — Hard Eng has no app screens.

## Sources + coverage

Sources: issues #1019, #1000, #1040 and #1051 with their comments, read in full; the coordinator's batch brief in this session (one PR into develop, a failing test first, build only what is open, the owners to stay away from), read in full; `~/hard-eng-wt/builder-brief-common-1212.md`, read in full
Reviewer: a fresh Opus reader (sources and plan only, 2026-12-12) found 16 gaps, each repaired here: the #1019 GitLab failing-first row, the head-never-ran and departure decisions, the revert row; the create hook counts a local path only with `--attach`, the PR tool path, the gate words for `glab`, passing glab forms, Regression marks for faults 2 to 5; #1051 runners, timing, shards, pre-push, pinned clock and unchanged files; #1040 stays open; the `command_guard.py` risk.
Deliverables: None

- #1019 a failed merge-commit run, where a later base commit passed and deployed, fails delivered: In scope — Regression: a GitLab merge commit whose required job failed, whose tree equals the MR head's tree that passed it, gives way to a later base commit that passed
- #1019 the same for GitHub: In scope — Logic: GitHub does the same for a failed required check
- #1019 with the same revert check: In scope — Logic: after a failed merge-commit run, a later commit after a revert of the merge is refused
- #1019 keep the failure when the failing job covers files the PR changed: In scope — Logic: a failed check that the PR's content can explain still fails at once
- #1019 map a failing job to the files it covers: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); no data in Hard Eng maps a CI job to files, and the required check is usually the one Hard Eng job; the tree rule reads data that exists
- #1000 fault 1, a local picture path in a body file: In scope — Regression: a body file with local Before and After pictures that exist passes `pr-text`
- #1000 fault 1, the create command sends the body, so a local path must be uploaded with it: In scope — Logic: a create command counts a local picture only when it names that file with `--attach`
- #1000 fault 2, the PR-create hook runs CI's screen check: In scope — Regression: the PR-create hook and the PR tool path refuse a screen change with no pictures, as CI does
- #1000 fault 3, `glab mr create` and `glab mr update`: In scope — Regression: a `glab mr create` or `glab mr update` with a failing description is refused, and one with a passing description goes on
- #1000 fault 4, a `Before:` label in an unchanged-screen body: In scope — Regression: an unchanged-screen body refuses a `Before:` or `After:` line only when a picture or link follows it
- #1000 fault 5, one message for three faults: In scope — Regression: each missing-picture fault has its own message, with a hint for a PR that does not exist yet
- #1000 suggestion 6, the added work runs only on a PR-create command: In scope — Logic: other commands load no PR text module, and `hook_work.py` counts are not higher
- #1040 the size limit shows only in tests or CI: In scope — already fixed on develop: the quick check refuses a changed skill file over the size Codex reads and prints the room left on a pass
- #1040 comment, bounded output from every command and room left for modules: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the issue comment parks both: the first changes every command's output, the second would print a line for each changed file at each turn
- #1051 a second run of changed test files in a far time zone: In scope — Regression: a changed test that reads a fixed instant as a local date fails the second run
- #1051 a pinned clock passes both runs, changed files only: In scope — Logic: a test with a pinned clock and zone passes both runs, and an unchanged test file does not run again
- #1051 never in a fast hook: In scope — Logic: quick checks and pre-push start no second run and load no zone module, and a change with no changed test file starts none
- #1051 Node, Python and Dart read `TZ`: In scope — Logic: the second run passes the files to pytest, the Node runners and the Dart runners, and skips a command it cannot narrow with one printed line
- #1051 time it inside `check`: In scope — Logic: `check` prints the second run's time under its own name
- #1051 comment, the second run adds CI time: In scope — Logic: each changed test file runs again once, in the CI shard that holds it

## Repository context

Owners: `.hooks/delivered_wait.py` (`wait_for_delivered_checks`, `_judge`, `later_base_problem`), `.hooks/shipping.py` (`_finished_check`), `.hooks/gitlab_ship.py` (`_verify_job_result`); `.hooks/ship_evidence.py` (`attachment_urls`, `after_attachment_count`), `.hooks/pr_text.py` (`_ui_form_problems`, `_local_pr_text`), `.hooks/pr_create_check.py` (`pr_write_problem`), `.hooks/command_guard.py` (`pr_write_words`, the PR-write gate only); `.hooks/gitleaks_scan.py` (`ROLE_ENVIRONMENT`, `run_gate_command`), `.hooks/gate_runner.py` (`run_gate`), `.hooks/gate_config.py` (`changed_files`).
Same cause: #1019 and #984 share one walk over later base commits; the failed run joins that walk, not a second one. #1000 faults 1, 2 and 5 share one check (`attachment_urls`); the create hook and the PR tool path call the same function CI calls. The PR-write words of `gh pr` and `glab mr` meet in `pr_write_problem` behind the cheap gate of `command_guard.pr_write_refusal`; the PR tool path (`pr_tool_problem`) takes the same screen check. Each plan edit is followed by `check --quick --plan-stage Ready` before its commit.
Single source: the screen check has one owner, `ship_evidence.attachment_urls`, for `pr-text`, CI and the create hook. The tests zone has one owner, `gitleaks_scan.ROLE_ENVIRONMENT`.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator's batch brief in this session: build #1019, #1000, #1040 and #1051 on one branch from develop c6239c58c, a failing test first, one PR into develop; do not merge or watch.

Decision: #1019 reads a failure as not the PR's own when the merge commit's tree equals the PR head's tree and the head passed the same required check; a later base commit that contains the merge, passed and does not revert it then stands in, as for a cancelled run. A rebased PR (`ship merge` refuses a branch behind its base) meets this. A required check that never ran on the head, a head that failed it, or a tree that differs still stops at once, as nothing then shows the PR's content passed.
Decision: #1019 departs from the issue's file rule: no data in Hard Eng maps a CI job to files, and the required check is the Hard Eng job that runs every affected gate. Equal trees with a passing head prove more than a file match: the same content passed the same check, so a failure on the merge commit came from outside the content, and the later commit that passed carries that same content.
Decision: #1000 counts a local picture path that exists for `pr-text --body-file`, a body not sent yet. A create or edit command sends the body, so it counts a local path only when the same command uploads that file with `--attach`; else it refuses with the upload hint. `glab` has no upload flag on create, so its local paths count only in `pr-text`. CI and `ship` keep refusing a local path. Edit and `glab mr update` run the screen check too, as they send a body as create does.
Decision: #1000 widens the cheap gate of `command_guard.pr_write_refusal` (today the word `gh` with `create` or `edit`) to `glab` with `mr` and `create` or `update`, in `pr_write_refusal` and `pr_write_words` only; the merge guard in the same file stays as it is.
Decision: #1051 runs the second zone `Etc/GMT+12` (UTC-12) on changed and added test files after the tests gate passes; with UTC+14 in the first run, one of the two zones has a local date other than the UTC date at every hour, so the result does not depend on when the run starts, the fault of the reverted hourly zone. The coordinator's batch brief asks for #1051 now, which replaces the earlier put-off for CI time; the cost is bounded: each changed test file runs again once, in the CI shard that holds it, and `check` prints that time.
Decision: #1051 picks test files with the project's test-path rule and passes them after the gate's own command, for pytest, the Node runners (vitest, jest, bun test) and the Dart runners (`dart test`, `flutter test`); any other command (such as `npm test`) cannot be narrowed safely, so its gate skips the second run and prints one line saying so. The second run writes no report or coverage file of the first and holds no coverage floor.
Decision: #1040 needs no change; a probe on c6239c58c proves it (Verification). Its suggestion 3 times a change to the quick check; this branch makes none. The PR refers to #1040 and leaves it open for its two parked items, which are also in the ideas queue.

## Acceptance + steps

- [x] Regression: a GitLab merge commit whose required job failed, whose tree equals the MR head's tree that passed it, gives way to a later base commit that passed → `.hooks/delivered_wait.py` → `tests/test_delivered_superseded.py::test_gitlab_delivered_judges_the_later_commit_when_the_merge_commit_job_failed_on_the_head_tree` fails before the change: "required check is not successful"
- [x] Logic: GitHub does the same for a failed required check → `tests/test_delivered_superseded.py::test_delivered_judges_the_later_commit_when_the_merge_commit_check_failed_on_the_head_tree`
- [x] Logic: after a failed merge-commit run, a later commit after a revert of the merge is refused → `tests/test_delivered_superseded.py::test_delivered_refuses_a_later_commit_after_a_revert_when_the_merge_commit_check_failed`
- [x] Logic: a failed check that the PR's content can explain still fails at once → `tests/test_delivered_superseded.py::test_delivered_fails_at_once_when_the_head_failed_or_the_trees_differ` (the head failed, the head never ran the check, the trees differ)
- [x] Regression: a body file with local Before and After pictures that exist passes `pr-text` → `.hooks/ship_evidence.py` → `tests/test_pr_text_local.py::test_a_local_picture_path_counts_in_a_body_file_not_sent_yet` fails before the change: only an uploaded link counts; a path that does not exist fails, and the remote check still refuses a local path
- [x] Logic: a create command counts a local picture only when it names that file with `--attach` → `tests/test_pr_create_check.py::test_a_create_command_counts_a_local_picture_only_with_attach`
- [x] Regression: the PR-create hook and the PR tool path refuse a screen change with no pictures, as CI does → `.hooks/pr_create_check.py` → `tests/test_pr_create_check.py::test_the_create_hook_refuses_a_screen_change_without_pictures` fails before the change: the hook runs only the text rules; the hook and `pr-text` give one answer for one body and file set
- [x] Regression: a `glab mr create` or `glab mr update` with a failing description is refused, and one with a passing description goes on → `.hooks/command_guard.py` → `tests/test_pr_create_check.py::test_a_glab_mr_write_with_a_failing_description_is_refused` fails before the change: no `glab` command reaches the PR text check
- [x] Regression: an unchanged-screen body refuses a `Before:` or `After:` line only when a picture or link follows it → `.hooks/ship_evidence.py` → `tests/test_shipping_ui_evidence.py::test_bold_diagram_labels_are_no_ui_evidence_labels` fails before the change: a `Before:` label over a diagram is refused (the old `("{}:", False)` case flips; a label with a picture after it stays refused)
- [x] Regression: each missing-picture fault has its own message, with a hint for a PR that does not exist yet → `.hooks/ship_evidence.py` → `tests/test_shipping_ui_evidence.py::test_each_missing_picture_fault_has_its_own_message` fails before the change: one message covers three faults
- [x] Logic: other commands load no PR text module, and `hook_work.py` counts are not higher → `tests/test_pr_create_check.py::test_other_commands_load_no_pr_text_module` (`git submodule update` and `glab mr list` too)
- [x] already fixed on develop: the quick check refuses a changed skill file over the size Codex reads and prints the room left on a pass (#1040; a project's own skill files too) → `tests/test_instruction_text.py::test_a_changed_skill_file_over_the_codex_size_fails_and_one_under_it_prints_its_room` passes on develop.
- [x] Regression: a changed test that reads a fixed instant as a local date fails the second run → `.hooks/gate_runner.py` → `tests/test_gitleaks_env.py::test_a_changed_test_runs_again_behind_utc_and_a_local_date_read_fails` fails before the change: the tests gate runs once, in UTC+14
- [x] Logic: a test with a pinned clock and zone passes both runs, and an unchanged test file does not run again → `tests/test_gitleaks_env.py::test_a_changed_test_runs_again_behind_utc_and_a_local_date_read_fails`
- [x] Logic: quick checks and pre-push start no second run and load no zone module, and a change with no changed test file starts none → `tests/test_gitleaks_env.py::test_no_second_zone_run_in_quick_checks_pre_push_or_without_changed_tests`
- [x] Logic: the second run passes the files to pytest, the Node runners and the Dart runners, and skips a command it cannot narrow with one printed line → `tests/test_gitleaks_env.py::test_the_second_zone_run_narrows_each_runner_or_says_it_skips`
- [x] Logic: `check` prints the second run's time under its own name → `tests/test_gitleaks_env.py::test_a_changed_test_runs_again_behind_utc_and_a_local_date_read_fails`
- [x] Logic: each changed test file runs again once, in the CI shard that holds it → `tests/test_gitleaks_env.py::test_the_second_zone_run_takes_only_the_shard_s_own_changed_files`
- [x] Logic: ruff, ruff format, pyrefly and Semgrep `performance.yaml` pass on the changed hook files, and `hook_work.py --base origin/develop` reads "counts head <= base: yes" for each entry → N/A — static gate runs and a measured run, recorded in Verification

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --quick` on c6239c58c: 8 gates pass, exit 0.
Execution: one builder; #1000, then #1019, then #1051 as its own commits; each fix after its failing test.

## Risks + recovery

- The create hook's screen check loads the shipping policy, finds the branch point and runs a git diff; it runs only after the create, edit or update words, inside the hook's 5-second limit; its time is measured before and after. Recovery: revert the hook call; `pr-text` and CI keep the check.
- The second test run adds CI time for changed test files only, once each. Recovery: revert the second run; the UTC+14 run stays.
- `command_guard.py` also holds the merge guard that the #1237 builder changes. This branch edits only `pr_write_refusal` and `pr_write_words`, and rebases after #1237 lands.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Each failing-test commit, run alone on its parent's code, failed: #1019 3 fail with "required check is not successful" (the revert test: "Regex pattern did not match"); #1051 4 fail ("assert False is True" from `run_gate`, "No module named 'zone_rerun'"); #1000 7301bbafb "assert 1 == 0" from `pr_text_command`, aa8afe040 2 fail "Unchanged UI requires one comparison note", ec5742990 4 fail on the old single message, 519ef2103 and acfd13279 "assert None is not None", 7c75341aa 6 fail "assert False"; d35cdb1f6 "assert 'True\n' == 'False\n'" (importing the gate runner loaded the zone module). At the head, `tests/test_delivered_superseded.py` 87 pass with the #1019 tests; `tests/test_gitleaks_env.py` 23 pass; the 11 files that read the create hook, PR text and merge guard modules 735 pass; the other 99 reader files pass 1,828, 2,279 and 826 in three parts, and the failures in two parts came from edits made during those runs: the 3 zone tests pass on rerun, and `tests/test_shards.py` with `tests/test_runner.py` pass 228 of 229 on rerun. The one left, `tests/test_shards.py::test_a_worker_count_in_the_pytest_settings_leaves_the_shard_files_exact`, needs pytest-xdist, which only `check` supplies; it fails the same way on c6239c58c under plain pytest. Real runs of the second zone run (AGENTS.override.md, code that copies how a tool behaves), 5 inputs, 5 agree: a project for each of `bun test`, Vitest behind `npm run test`, Jest behind `npm run test`, `dart test` and `flutter test`, each with a changed test that reads the local date, a changed test that pins the zone and an unchanged test that writes a marker. In each, the first run at UTC+14 passed and the narrowed command ran only the changed files; `rerun_behind_utc` refused the date-reading test at UTC-12 and passed the pinned one. Stated limit: `npm test` without `run` is not read by the shared package-script reader, so it gets the one skip line. The create hook, best of 15 with compiled modules: base 55-63 ms, head 57-65 ms, the same modules load. Ruff, ruff format, pyrefly and Semgrep `performance.yaml` (0 findings on 8 changed hook files) pass. `hook_work.py --base origin/develop` on an installed project: session and guard read "counts head <= base: yes" at 3efd34e3b; pre-push first read "no" (2 more imports, 24 more regex compiles) from the zone module loaded at the gate runner's top, and after f9e2284c5 reads "counts head <= base: yes" with imports, file opens and regex compiles equal to base; CPU is inside the control band in each entry; stop found nothing to check. #1040 probe on c6239c58c: an untracked 36,002-byte `.agents/skills/he/references/size-probe-1040.md` made `check --quick` exit 1 with "A changed skill file is over the size that Codex reads whole"; the file was removed.
E2E: N/A — the checks read local files and recorded forge answers.
Real service: N/A — forge calls are recorded in the tests.
AI calls: N/A — no AI or paid-media call.
Retro: Complete
- The first hook work run showed pre-push loading the new zone module from the top of the gate runner; it now loads after a passing full tests run, with a test that failed first. Lazy loading is the existing rule; no new rule.
- Parallel pytest runs that shared the numbered temp folder deleted each other's folders (2,209 setup errors); each run now gets its own `--basetemp`, saved as a lasting lesson.
- The plan form check refused a coverage row marked not applicable and an "already fixed" row without its matching acceptance form; both fixed in the plan.
- The create hook first cost about 70 ms from imports and git calls on every create; it now reads the policy only for a project with screen paths.
- The second zone run was first proved only by its built commands; real runs of the five runners now agree, and `npm test` without `run` is a stated limit.

Delivery target: Merge
Delivery: Pending — required remote proof.
