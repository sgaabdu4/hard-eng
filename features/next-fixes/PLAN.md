# Frames, hook skips, test git variables, update reruns, Dart scan left to CI, test disk use and grouped test names

Status: Complete

## Outcome + scope

The measure and the capture treat a cross-origin frame as one opaque box and wait for the load event and a still page, not network idle (#928). An agent command that skips a Git hook, or saves a hook path change, is refused in the forms the coverage rows name, with no added hook time (#929). Tests and the check give no gate or test the caller's repo-locating git variables (#930). A rerun of update-pr opens no empty PR (#922). A local check that leaves the Dart scan to CI starts no dart-decimate (#926). Tests set up costly things once; the pytest tests gate measures its temporary folders once, and task cleanup removes old test folders (#927). A plan may name a JavaScript test by its runner group path, such as `group > test` (#923). The building-flutter-apps skill moves to its current main. Non-goals: the #912 cleanup of local stacks, images and merged worktrees; a temporary folder budget for runners other than pytest.
Journeys: N/A — no product user journey; these are agent tool commands, gates and measure rules.

## Sources + coverage

Sources: hard-eng issue #928, read in full; hard-eng issue #929, read in full; hard-eng issue #930, read in full; hard-eng issue #922, read in full; hard-eng issue #926, read in full; hard-eng issue #927 and its two comments, read in full; the task owner's round 2 request (hook timing, saved hook path, Codex rules, client report wait), read in full; the task owner's round 3 request (rebase, this plan, #930, #922, #926, the skill move, #927), read in full; hard-eng issue #923, read in full; the task owner's round 4 request (take the #923 fix, the base move to `1e4deea9e`), read in full; review round 1 on `fce5ed5f7` (10 points), read in full; the task owner's round 5 request (fix points 1, 2 and 4 to 10, decline 3), read in full.
Reviewer: second reader (a separate agent), 2026-12-07, given only the eight sources and this plan: it found 6 requests with no row, 5 narrowed rows, 8 weak proofs and 4 claims that looked wrong; each now has its own row, a reworded row, a new test (the frame's outer box, the layout-shift wait, the gate folder removal, the check flag) or a corrected line. The #923 row came after that read: the task owner wrote that fix, and this builder read the issue, the row and the test against each other as its second reader. The review round 1 rows each name one review point; each was read against the point's text and a real-tool run.
Deliverables: None

- #928 findings inside a third-party frame (edge gap, height animation, contrast): In scope — Measure reports nothing from a cross-origin frame
- #928 the frame is judged by its outer box: In scope — A cross-origin frame is still judged by its outer box
- #928 the project's own faults are still found: In scope — The same faults on the project's own page are found
- #928 a same-origin frame stays measured: In scope — A same-origin frame keeps its resize and axe findings
- #928 capture never ends on network idle: In scope — Capture finishes while a cross-origin frame holds a connection open
- #928 wait for a stable layout: In scope — Capture waits while the layout still shifts after load
- #928 capture still waits for the page's own late content: In scope — Capture waits for content and scripts the page loads after load
- Round 2, client report pictures wait: In scope — The client report picture steps use the load event and each marked part
- #929 push and commit hook skips, with a reason that names the hook and says to fix the finding: In scope — A command that skips a Git hook is refused
- #929 Antigravity: In scope — Antigravity gets the same refusal
- #929 and round 2, Hard Eng's own calls and near misses pass: In scope — A command that keeps Git hooks passes
- Round 2, saved core.hooksPath change: In scope — A saved core.hooksPath change is refused and a read passes
- Round 2, no added hook time and the git log --grep commit form: In scope — A command with no hook skip sign loads no guard module
- Round 2, Codex prefix rules and the text of what Codex cannot catch: In scope — Codex rules refuse the skip forms a prefix can catch
- #929 direct edit of .git/config or git config --edit: Proposal — not caught: the hook sees no command that names core.hooksPath; the pre-push hook and CI still run; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #929 HUSKY=0 and git aliases: Proposal — not caught: an alias or a Husky switch hides the skip from a word reader; CI still runs the full gate; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #929 skips run through an interpreter: Proposal — not caught: `python -c` or a script that runs git is not read; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #929 Codex forms a prefix cannot catch: Proposal — the Codex rule file names them: a later --no-verify, a -nm group, another core.hooksPath value, GIT_CONFIG_*, git config core.hooksPath and other wrappers; the Claude and Antigravity hook still refuses them; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #930 a test reaches the caller's repository: In scope — A test with an inherited GIT_DIR builds its own repositories
- #930 every repo-locating variable, one owner: In scope — The cleared names cover every repo-locating variable git lists
- #930 gate runner and hook chain: In scope — A check started with an inherited GIT_DIR gives its gates none
- #922 no second empty PR: In scope — An update branch that changes nothing on the base opens no PR
- #922 a merged update PR and a rerun: In scope — A rerun after the update merged opens no second PR
- Review round 1, point 6, a cancelled repair and a moved base: In scope — A cancelled repair gives way to a newer release and is not pushed after the base moves
- Review round 1, points 1, 4 and 5, a command's words read as bash reads them: In scope — A skip reads the same in each bash spelling
- Review round 1, points 2 and 3, git config options read as git reads them: In scope — A git config change is read as git reads it
- Review round 1, point 7, a read-only old test folder: In scope — Cleanup removes a read-only test folder and reports only what went
- Review round 1, point 8, the account name pytest uses: In scope — Cleanup looks where pytest names its folder
- Review round 1, point 9, the ship cleanup tests: In scope — The ship cleanup tests sweep only their own temporary folder
- Review round 1, point 10, rule text read before review: In scope — The changed rule text passed the Reader and a Claude agent case
- #926 types gate starts dart-decimate: In scope — A check that leaves the scan to CI does not start the tool
- #923 a plan names a JavaScript test by its runner group path: In scope — A runner group path names a JavaScript test
- #927 rule, costly setup once, in HE requirements: In scope — The HE-TEST-SETUP-ONCE entry has an enforcing source and a test
- #927 a test that needs its own copy says why in its name: Proposal — guidance in HE-TEST-SETUP-ONCE only: no check can judge whether a name gives a reason; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #927 the gate fails over budget and names the copies: In scope — Tests that each copy a setup fail the gate with the copies named
- #927 lists the 5 largest folders: Proposal — the gate names up to 5 folders, each where its size still sits, so the copy itself is named and not only its parents; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #927 shared setup passes: In scope — Tests that share one setup pass the same budget
- #927 a project may set a lower budget: In scope — A gate may only lower the budget of a tests gate
- #927 a command that names its own --basetemp: Proposal — its folder is the project's and is not measured; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #927 what pytest keeps at the end: Proposal — the one end measure counts what pytest keeps; a project that sets `tmp_path_retention_policy` to `failed` or `none` is measured on less; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #927 the gate deletes its run folder: In scope — The default budget passes a small suite and the gate removes its folder
- #927 task cleanup of old pytest folders: In scope — Task cleanup removes old test folders that no run holds
- #927 runners other than pytest: Proposal — later: a new TMPDIR also moves runner caches such as Jest's, which would add time to every run; each runner needs its own temporary folder setting first; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #927 run on three real installed projects: Proposal — not run in this task: those projects are outside this checkout; each gets the measure on its next Hard Eng update, and a false failure there is a Hard Eng fault to fix at once; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #927 CI shard numbers: Proposal — they come from this PR's own CI run after the push and go in the PR text; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #927 and round 3, no added time on the tests gate or a hook path: In scope — the tests gate and the pre-push entry timing old against new
- Round 3, rebase keeps both sides and the tests that name each conflicted file pass: In scope — The rebase keeps both sides of each conflict
- Round 3, skill move: In scope — The building-flutter-apps skill is at its current main
- Round 3, Complete check: In scope — check --base origin/develop --plan-stage Complete

## Repository context

Owners: `.hooks/browser.py`, `.hooks/ui_axe.py`, `.hooks/ui_motion.py`, `.hooks/ui_requests.py` (frames and capture wait); `.agents/skills/client-report/references/pictures.md`; `.hooks/command_guard.py` (command hook, cheap word scan), `.hooks/hook_skip.py` (hook skip rule), `.hooks/codex_rules.py` (Codex rule text); `.hooks/process_group.py` (`GIT_ENV_STRIP`, `drop_git_location`), `.hooks/gate_runner.py` (pre-push and check entries); `.hooks/update_pr.py` (`publish`); `.hooks/gate_schedule.py` (`CI_LEAVES`, `runs_here`), `.hooks/reports.py` (`quick_groups`), `.hooks/dart_boundaries.py` (`judged_once`); `.hooks/plan_tests.py` (`missing_tests`, #923); `.hooks/temp_budget.py` (measure and cleanup), `.hooks/gitleaks_scan.py` (`run_gate_command`), `.hooks/ship_actions.py` (`cleanup`), `.agents/skills/he/references/requirements.md` (HE-TEST-SETUP-ONCE).
Same cause: #930 — one list of repo-locating names (moved from `performance_reports.py` to `process_group.py`, which the check and pre-push paths already load) and one helper serve conftest, pre-push and check. #929 — the hook reads the git subcommand with one word scan before it loads any rule.
Single source: The Codex rule text lives only in `codex_rules.py`; its file name stays in `agent_hooks.py` beside the other agent files. The request hold and log live only in `ui_requests.py`. The budget limit and key check live only in `temp_budget.py`. The backend setup of the update tests is one helper, `plan_a_backend`.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the task owner's round 3 request: "Add these issues, each with a failing test first, one commit per logical change" (this session, 2026-12-07).

## Acceptance + steps

- [x] Measure reports nothing from a cross-origin frame → `tests/test_ui_frames_browser.py::test_measure_reports_nothing_from_a_cross_origin_frame_or_its_own_resize`: the frame page holds an edge gap, a height animation, a pale hint and a held connection; failed before the fix, passes after.
- [x] A cross-origin frame is still judged by its outer box → `tests/test_ui_frames_browser.py::test_a_cross_origin_frame_is_still_judged_by_its_outer_box`: a bordered frame 4 px off the text edge gives one near-edge finding and nothing else.
- [x] The same faults on the project's own page are found → `tests/test_ui_frames_browser.py::test_the_same_faults_on_the_projects_own_page_are_found`.
- [x] A same-origin frame keeps its resize and axe findings → `tests/test_ui_frames_browser.py::test_a_same_origin_frame_keeps_its_resize_and_axe_findings`.
- [x] Capture finishes while a cross-origin frame holds a connection open → `tests/test_ui_frames_browser.py::test_capture_finishes_while_a_cross_origin_frame_holds_a_connection_open`: timed out before the fix, passes after.
- [x] Capture waits while the layout still shifts after load → `tests/test_ui_frames_browser.py::test_capture_waits_while_the_layout_still_shifts_after_load`: fails with the layout-shift part of the wait taken out, passes with it.
- [x] Capture waits for content and scripts the page loads after load → `tests/test_ui_frames_browser.py::test_capture_waits_for_content_the_page_fetches_after_load` and `test_capture_waits_for_scripts_the_page_loads_after_load`.
- [x] The client report picture steps use the load event and each marked part → N/A — skill text that no test reads: the Writing Great Skills Reader (two passes, the second found nothing), `tests/test_skill_links.py` and the 6 test files that name the client-report skill: 94 passed.
- [x] A command that skips a Git hook is refused → `tests/test_hook_skip.py::test_a_command_that_skips_a_git_hook_is_refused`: each row checks the reason names the hook and holds "fix the finding the hook reports"; failed before the fix, passes after.
- [x] Antigravity gets the same refusal → `tests/test_hook_skip.py::test_antigravity_gets_the_same_refusal`.
- [x] A command that keeps Git hooks passes → `tests/test_hook_skip.py::test_a_command_that_keeps_git_hooks_passes`: Hard Eng's printed setup and update steps, `update-pr`, `git push -n`, `git commit -mn`, `git log --format=$'%h\t%s'` and `grep -n hooksPath .git/config`; `hook_chain` runs git inside Python, which the agent hook never sees.
- [x] A saved core.hooksPath change is refused and a read passes → `tests/test_hook_skip.py::test_a_command_that_skips_a_git_hook_is_refused` (19 git config forms, an empty value, a redirect) and `test_a_command_that_keeps_git_hooks_passes` (`git config --get core.hooksPath`, `git config core.hooksPath`): 7 failed on the earlier guard, pass after.
- [x] A command with no hook skip sign loads no guard module → `tests/test_hook_skip.py::test_a_command_with_no_hook_skip_sign_loads_no_guard_module` (`git log --grep commit -n 5` among 14 forms), and hook timing against `4395d4081`, compiled modules, the two sides in turns, the `git log --grep commit -n 5` form among 7 rows: every row about 1 ms faster per run.
- [x] Codex rules refuse the skip forms a prefix can catch → `tests/test_hook_skip.py::test_setup_installs_codex_rules_for_the_skip_forms_a_prefix_can_catch` (also checks the text "git config core.hooksPath and other wrappers are not caught"): failed before, passes after; `codex execpolicy check` refused 12 of 12 forms and `gh pr merge`.
- [x] A test with an inherited GIT_DIR builds its own repositories → `tests/test_git_env.py::test_a_test_with_an_inherited_git_dir_builds_its_own_repositories`: failed before the fix, passes after.
- [x] The cleared names cover every repo-locating variable git lists → `tests/test_git_env.py::test_the_cleared_names_cover_every_repo_locating_variable_git_lists`: failed on 6 missing names, passes after.
- [x] A check started with an inherited GIT_DIR gives its gates none → `tests/test_git_env.py::test_a_check_started_with_an_inherited_git_dir_gives_its_gates_none` (pre-push and check): both failed before, pass after.
- [x] An update branch that changes nothing on the base opens no PR → `tests/test_update_pr_rerun.py::test_an_update_branch_that_changes_nothing_on_the_base_opens_no_pr`: pushed and opened an empty PR before the fix; after it, update-pr prints "Nothing to publish", exits 0 and pushes nothing.
- [x] A rerun after the update merged opens no second PR → `tests/test_update_pr_rerun.py::test_a_rerun_after_the_update_merged_opens_no_second_pr` (rebase, squash and merge commit): passed before the fix too, so it guards the case and is not the repro.
- [x] A cancelled repair gives way to a newer release and is not pushed after the base moves → `tests/test_update_pr_rerun.py::test_a_cancelled_repair_gives_way_to_a_newer_release` and `test_a_cancelled_open_repair_on_a_moved_base_is_not_pushed`: both failed before the fix and pass after; `landed()` now counts a branch whose commits change nothing as landed, and the tree check in publish is gone.
- [x] A skip reads the same in each bash spelling → `tests/test_hook_skip.py::test_a_skip_reads_the_same_in_each_bash_spelling` (11 commands in 6 spellings: a redirect at the end, `2>&1` at the end and in the middle, a quote and a backslash inside a word, a quoted path with a space), `test_a_command_that_skips_a_git_hook_is_refused` (the review's forms), `test_a_command_that_keeps_git_hooks_passes` (reads with a redirect) and `test_the_reader_drops_a_redirect_with_its_file_number_and_keeps_a_here_string`: 35 failed before the fix, pass after. A quoted `>` or `&>` and a number set apart from its redirect (`git commit -m ">" --no-verify`, `git push "&>" --no-verify`, `git commit -m 1 >/dev/null -n`) passed the first reader, built on shlex; the reader that replaced it tracks quotes and whether a number touches the redirect, and those 3 rows failed before it and pass after. Real bash with a stand-in `git` that records its words: the reader agrees on 28 of 28 forms. The merge, GitLab and PR text guards on 30 forms: 119 of 120 verdicts equal; the one change is the hook guard passing a read with `2>/dev/null`.
- [x] A git config change is read as git reads it → `tests/test_hook_skip.py::test_a_command_that_skips_a_git_hook_is_refused` (`-t`, `--url`, `core.hooksPath --show-origin`, `core.hooksPath --local`, `core.hooksPath -`, `-- core.hooksPath -none`): 7 failed before the fix, pass after. Real git 2.56.1 in a scratch repository with its own HOME and config files: 48 of 50 forms agree; the 2 differences are forms git rejects with an error, which the guard refuses.
- [x] A check that leaves the scan to CI does not start the tool → `tests/test_proven_copy_judged_once.py::test_a_check_that_leaves_the_scan_to_ci_does_not_start_the_tool_to_judge_a_source`: started the tool before the fix, starts none after; `tests/test_gate_runner_ci_owned.py::test_the_run_that_leaves_gates_to_ci_is_marked_for_the_types_gate`: fails without the mark.
- [x] A runner group path names a JavaScript test → `tests/test_plan_acceptance.py::test_a_runner_group_path_names_a_js_test`: the `>` and `›` forms failed before the fix (2 failed, 4 passed) and pass after; another group, the wrong order, a plain name and one quoted string are the near misses.
- [x] The HE-TEST-SETUP-ONCE entry has an enforcing source and a test → the requirement registry tests (11 files that name `requirements.md`) and `tests/test_skill_links.py`: 1144 passed; the Writing Great Skills Reader, two passes.
- [x] Tests that each copy a setup fail the gate with the copies named → `tests/test_temp_budget.py::test_tests_that_each_copy_a_setup_fail_the_gate_with_the_copies_named`: passed the gate before the fix, fails it after with the folders named.
- [x] Tests that share one setup pass the same budget → `tests/test_temp_budget.py::test_tests_that_share_one_setup_pass_the_same_budget`.
- [x] A gate may only lower the budget of a tests gate → `tests/test_temp_budget.py::test_a_gate_may_only_lower_the_budget_of_a_tests_gate` (7 cases) and `test_a_command_that_names_its_own_base_folder_is_left_as_it_is`.
- [x] The default budget passes a small suite and the gate removes its folder → `tests/test_temp_budget.py::test_the_default_budget_passes_a_small_suite_and_the_gate_removes_its_folder`.
- [x] Task cleanup removes old test folders that no run holds → `tests/test_temp_budget.py::test_cleanup_removes_only_test_folders_that_no_run_holds` (no lock, a finished pid, a live pid kept, the `pytest-current` link kept) and `tests/test_ship_actions.py::test_cleanup_removes_old_test_folders_that_no_run_holds`: failed before the fix, passes after.
- [x] Cleanup removes a read-only test folder and reports only what went → `tests/test_temp_budget.py::test_cleanup_removes_a_read_only_test_folder_and_reports_only_what_went`: failed before the fix (reported a folder still on disk), passes after; a folder that cannot go is not reported, and the folder above it keeps its mode.
- [x] Cleanup looks where pytest names its folder → `tests/test_temp_budget.py::test_cleanup_looks_where_pytest_names_its_folder` (LOGNAME only, LOGNAME and a different USER, no name): 3 failed before the fix, pass after. Real pytest runs with their own TMPDIR: the finder agrees on 5 of 5 account cases (2 of 5 before); a running pytest's `.lock` holds its process number and its run is kept, the lock is gone at exit, and cleanup then removes the run with its read-only test folder.
- [x] The ship cleanup tests sweep only their own temporary folder → `tests/test_ship_cleanup.py::test_cleanup_here_sweeps_only_the_tests_own_temporary_folder`: failed before the fixture change, passes after. After the rebase, develop's autouse temporary folder fixture gives this isolation to every test, so the fixture change was dropped; the test now checks that the folder sits inside pytest's own base folder, and that form was not shown red.
- [x] The changed rule text passed the Reader and a Claude agent case → N/A — rule text that the Reader and an agent case read: the Writing Great Skills Reader read both changed texts (client-report `pictures.md`, he `requirements.md`) against the old text and the code: 8 points, then 1, then nothing; each fix went back to the same Reader. `tests/agent_checks.py --client claude --judge --case delivery-promotion`: PASS twice; the second run read `he/references/requirements.md` (`coverage/agent-checks/20261207T060729Z-claude-claude-opus-5-5`), the first read 6 other skill files. Both ran on commit `ed2b84bae`, before the rebase; its two changed rule texts equal those of `af70aa504` after it. No case reads the client-report text: not checked. The Codex case is BLOCKED (Risks).
- [x] the tests gate and the pre-push entry timing old against new → N/A — a measured run, not a test: base `04746196d` against this branch, compiled, the two sides in turns. The tests gate on a 3-test project, 20 runs a side, two rounds: before 141.0 and 147.2 ms min, after 139.3 and 148.3 ms min. `import gate_runner`, 74 runs a side, two rounds: before 45.81 and 44.39 ms min, after 45.57 and 43.14 ms min, with the same modules loaded. `drop_git_location` costs 5.6 µs.
- [x] The rebase keeps both sides of each conflict → N/A — a merge step, not a test: the one conflict was the `known_first_party` list, kept as the union; the 87 test files that name the merged files passed (4270, and the 113 shard tests with pytest-cov).
- [x] The building-flutter-apps skill is at its current main → N/A — a pin, not a test: the submodule holds `8a1417e64`, which `git ls-remote` shows as the remote main; `tests/test_skill_links.py` and the 10 test files that name the skill: 374 passed.
- [x] check --base origin/develop --plan-stage Complete → N/A — the check itself: its result is in the Verification evidence.

## Baseline + execution

Result: Passed
Evidence: Base `eb12abff0` on develop (after PR 936), after rebases onto `04746196d` and `1e4deea9e`. The last rebase had 6 conflicts: the `known_first_party` list in `pyproject.toml` 5 times, kept as the union of both sides, and the end of `cleanup` in `.hooks/ship_actions.py`, where develop's `tidy` step and the old test folder removal are both kept, `tidy` first. develop's autouse temporary folder fixture now isolates every test, so the two explicit isolations this branch added were dropped in their own commit.
Execution: One builder in one checkout, one commit per logical change; fixes from review folded into the commit that owns them.

## Risks + recovery

#922: the reported run was not reproduced. `landed()` counts a branch whose commits change nothing as landed, so a cancelled repair gives way to a newer release and is not pushed to an open PR after the base moves; this replaced a tree check in publish.
Review round 1, point 3 was fixed with point 2, not declined. Real git reads every word after the key as the saved value, so point 1's example read `git config core.hooksPath --show-origin` saves `--show-origin` as the hooks path; one parse fixes both points.
The hook guard refuses two `git config` forms that git rejects with an error (`set --url`, `unset core.hooksPath --all`); refusing a command that does nothing is safe.
Review declined: .agents/skills/he/references/requirements.md:200 no Codex `agent_checks.py --judge` case for the changed rule text :: the Codex account is over its usage limit until 2026-12-10 (BLOCKED, `coverage/agent-checks/20261207T060558Z-codex-gpt-6-astra/results.json`); the Claude case runs instead, and the Codex case runs on the next PR that touches this rule text after the limit resets.
The tests gate measures only a command with the exact word `pytest`; `.venv/bin/pytest` is not measured, as the rule text says.
The #927 budget counts what pytest keeps at the end. Hard Eng's own 290 related test files left 158 MB, far under 2048 MB.
Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; measure rules change only what they report.

## Verification

Result: Passed
Evidence: on base `04746196d`, the 290 test files that name a changed file passed (10497) before the #927 commits, and the 146 files that name the #927 owners passed (6607); the focused files after each review fix passed (test_temp_budget 12, test_gate_runner_ci_owned and test_proven_copy_judged_once 51, the update-pr files 15, the frame tests 8); 16 static gates and the Semgrep performance and python rules on the 24 changed hook files passed before #923, and the two Semgrep rule files on `.hooks/plan_tests.py` after it. On base `1e4deea9e`, which changed full-width and border rules, the frame, alignment and capture files passed (144), and the 4 files that name `plan_tests` passed (274). Review round 1 fixes on base `1e4deea9e`: the 14 guard test files passed (1145), the 29 update files (928), and the 54 files that name a changed guard, budget, ship or rule text file (2889); 16 static gates and the Semgrep performance and python rules on the 6 changed hook files passed. Bash hook timing against `fce5ed5f7`, compiled, the two sides in turns: commands with no skip word take the same time (`git commit -m "fix the label"` 1.67 µs in process against 3.40 µs); commands that name a skip word pay 10 to 45 µs more in process for the first bash reader, within the noise of the 18 to 37 ms process run. With the final reader, on base `eb12abff0`: `ls -la`, `git status` and `git push origin HEAD` take the same time (1.0, 1.2 and 1.5 µs in process each side); `git commit -m "fix the label"` 2.10 µs against 4.51 µs; `git config --get core.hooksPath 2>/dev/null` 15.8 µs against 7.0 µs; `git push --no-verify` 26.9 µs against 50.8 µs; the process run time of each row is within noise. On base `eb12abff0` after the last rebase: the 80 test files that read a conflicted file or use the temporary folder fixtures passed (3939); after the final reader, the 26 guard, update and rule text files passed (2323), 17 static gates passed, and the Semgrep performance and python rules found nothing in the 26 hook files changed against develop. `check --base origin/develop --plan-stage Complete` passed on the final code: 19 gates; it leaves the tests, performance and security gates to CI, which runs them on the PR.
E2E: N/A — agent tool commands with no user journey; the hook, gate and measure tests drive the real hook, a real pytest run and a real browser.
Real service: N/A — no outside service is written.
AI calls: the rule text check runs real agents: two Claude `delivery-promotion` cases with the judge passed; the Codex case was BLOCKED by its usage limit. Hard Eng's code adds no AI call.
Retro: Three lasting points. A test file edit during a running test run gave a false import failure, so no tracked file changes while a run is going. A guard that adds one git call to a publish path broke a call-count test; put a new check only on the path that can reach the fault. A review's example of a normal read (`git config core.hooksPath --show-origin`) was a write in real git; run the real tool on a review's forms before fixing to them.

Delivery target: Merge
Delivery: Pending — required remote proof.
