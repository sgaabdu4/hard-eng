# Legacy debt: record old findings at install or update, then fix 10% of them in each PR

Status: Ready

## Outcome + scope

A change that installs Hard Eng, or a Hard Eng update change, records the old findings of the project in `hard-eng.debt.json`: gate findings and whole-project rule findings, by `adopt`. The update itself only marks the file as waiting (`"pending": true`, no scan, so its plan step stays inside the old updater's 60-second limit); while the mark holds, old rule hits outside added lines pass, and the first ordinary PR fails in the quick check, pre-push and the full check alike with one line naming `adopt`; `adopt` in that PR scans with no time limit, records the findings, keeps each running schedule and starts one only for the lines it adds, so that PR owes nothing and counts no PR. Each install or update starts its own schedule for the lines it adds, and each later ordinary PR must remove at least 10% of each schedule's lines, so each batch is gone 10 PRs after it started and the file is then deleted; after that no ordinary change can add it again. The full check also runs the gates when rule findings exist and fails at the end with both lists (#1074). Non-goals: the update cannot run gates; gate findings that a new release adds still need `adopt` in the update branch. Gate debt keeps its form-only match (no line numbers).
Journeys: N/A — check and update messages only; no user-facing journey.

## Sources + coverage

Sources: the task owner's brief `/Users/abid/hard-eng-wt/legacy-debt-BRIEF.md`, read in full; the user's order (9 Dec 2026), quoted in that brief, read in full; issue #1074, read in full; the task owner's 19 messages of 9 Dec, kept word for word in `/Users/abid/hard-eng-wt/legacy-debt-logs/owner-messages.txt` and numbered there, read in full; the common builder rules `/Users/abid/hard-eng-wt/COMMON-BUILDER-RULES.md`, read in full.
Reviewer: Pending
Deliverables: None

- Record at install or update, the user's order of 9 Dec: In scope — an update plan writes the waiting mark with no scan and keeps lines and schedules
- The update writes only a waiting mark, and `adopt` scans (task owner, p9 ruling 1 of 9 Dec, "move that work out of the plan step or make it fit"; head's plan step on the largest sealed project took 88 to 204 s against develop's 23 to 48 s, nearly all in the rule scan): In scope — `adopt` then records the rule findings
- The PR that records a waiting mark owes nothing and counts no PR (task owner, pending-mark ruling 1 of 9 Dec, "It must owe nothing; it only records"): In scope — after `adopt` the PR owes nothing
- Local and CI agree, and the check never writes the file (task owner, pending-mark ruling 2 of 9 Dec): In scope — an ordinary PR fails the quick and full checks with one line naming `adopt`
- An update that adds no new old findings starts no schedule and counts no PR (task owner, pending-mark ruling 3 of 9 Dec); the first PR after each update still runs `adopt` once, locally, before its push: In scope — an update that adds no new old findings passes CI, and its recording PR keeps the schedules as they are
- A debt file change selects only the packages whose recorded gate lines changed (task owner, pending-mark ruling 4 of 9 Dec: keep it only with a red row and a near-miss row; every update now writes the file, and the mixed-update row failed with "no package owns hard-eng.debt.json"; the near-miss row is an unchanged gate table that selects no package): In scope — a debt file change selects only the packages whose recorded gate lines changed
- A waiting mark outside an update is refused: In scope — a waiting mark outside an update fails the quick and the full check
- The debt file in an update needs no second setup plan to prove it, since `debt.py` judges its content: In scope — the debt file in an update starts no second setup plan
- Owner messages 1 and 9, order, the web project's proof copy at its integration branch tip, the release PR row and the disk check: In scope — the large web project's update records and passes
- Owner message 2 and the brief, keep setup.py's refusal of an edited shipped file: In scope — setup.py's refusal of an edited shipped file is unchanged
- Owner messages 3, 15 and 17, the rulings on the first report, the release-pass rule for all 34 projects and the order of work: In scope — fail on no gate on this branch that passes on develop
- Owner messages 4, 10 and 19, rebase onto develop once, at the end, before the final suite and Complete check, with the range-diff: In scope — the full `check` against develop passes on the final head
- Owner message 5, the web project's gate list, read only to confirm the design and kept out of tracked text: In scope — no client name, path, commit or screen text in tracked files
- Owner message 6, the per-project table, develop against this branch, harness and real CI command: In scope — in the harness and in the real CI command
- Owner messages 7 and 16, p9 rulings 1 to 4 and the p9 proof: In scope — p9's plan step does no more work than develop's
- Owner message 11, the pending-mark rulings 1 to 5 and the order from there: In scope — a one-line UI change fails with the `adopt` line, passes after `adopt` and a commit, and fails on a finding in that line
- Owner message 12, no change to `capture_fresh.TAKING_FILES`: In scope — no file in `capture_fresh.TAKING_FILES` changed
- Owner message 13, the coverage row forms: In scope — the full `check` against develop passes on the final head with this plan at Complete
- Owner message 18, `validate_plan` and the row rules give 0 errors at Ready, and each log names its commit and hooks tree: In scope — the full `check` against develop passes on the final head with this plan at Complete
- Owner message 14, plan findings in old plans: In scope — a change that holds no file is judged by no open plan
- Brief limits, at most 85 commits: In scope — at most 85 commits
- File length, `.hooks/debt.py` passed 1,000 lines when the shrink and record checks were split for the complexity gate (common rules, 9 Dec: never lower a limit): Proposal — the whole-project rule-record functions move to `.hooks/debt_rules.py`, with no change in behaviour, and `whole_project.py` asks that module which rule hits are recorded; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Rule findings recorded per header, digits as N, paths with digits or brackets: In scope — recorded rule hits do not raise
- Never recorded (tests, lockfiles, secrets, secret headers): In scope — failing tests and secret headers are never recorded
- 10-PR schedule, one per install or update (`schedules` of `total` and `prs`): In scope — an ordinary PR under its quota fails; at quota it passes with `prs` + 1; PR 10 needs zero
- After zero no new file: In scope — an ordinary change cannot add the file
- One command keeps the file exact: In scope — a stale `prs` names `adopt`
- New code strict: In scope — a hit on an added line and an edited recorded line fail
- #1074 gates run with rule findings: In scope — the full check runs the gates when rule findings exist and fails at the end with both (#1074)
- Rule text HE-DEBT-SHRINK-ONLY: In scope — HE-DEBT-SHRINK-ONLY and its copies state the schedule
- `prs` at least the base's + 1, not exactly + 1 (task owner, brief design point 4, "change it only with evidence, and say why"): Proposal — a release PR from develop to main carries several counted PRs, and a higher `prs` only makes the quota stricter; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- A release PR that carries an update and counted PRs passes; only a branch whose sole change is the update keeps every `prs` (task owner, ruling 2 of 9 Dec): In scope — a release PR that carries an update and counted PRs passes, with or without a record on main
- Each update's lines get their own 10-PR schedule (task owner, ruling 3 of 9 Dec): In scope — an update at prs 2 that adds 1,000 lines asks the next PR for 100 of them plus a tenth of the old schedule
- Two PRs from one base, merged with no rebase between them, count as one PR (task owner, ruling 4 of 9 Dec: accepted as a known slip, since each PR only compares with its own base): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Plan findings in old plans that a PR does not change (task owner, plan-findings ruling of 9 Dec, "pick the one that matches the existing design"): Proposal — no code change, since the check already judges only the plans a PR adds or changes (an unchanged Complete plan is legacy, `plan_runs.py`); the large web project's empty PR stopped on an old plan only because its sealed copy lacked the `origin/<shipping base>` ref, so every plan counted as the branch's own, and with that ref it passes; a change that holds no file is judged by no open plan (`change_size.judged_plans`), since a sealed project's empty PR stopped on its old open root plan; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- A rule that fails during the update plan stops the update with one line naming the rule (task owner, ruling 6 of 9 Dec, made moot by p9 ruling 1): Proposal — dropped, since the update no longer scans; a rule that fails in `adopt` stops it with its normal error; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- A plan step past 60 seconds refuses the update with one line and commits nothing (task owner, p9 ruling 2 of 9 Dec): In scope — a plan step past 60 seconds refuses the update and commits nothing

## Repository context

Owners: `.hooks/debt.py` owns the debt file (load, record, judge, shrink check). `.hooks/whole_project.py` owns the whole-project rule pass. `.hooks/comments.py::validate_suppressions` owns the changed-line diff (`added`) and calls the whole pass. `.hooks/gate_runner.py::check` and `adopt` own the order of the check. `setup.py::plan_install` is the only new code that runs during an update: `update_runner.update_command` starts the project's installed (old) `hard-eng.py`, and `update.update_plan` commits what the new source's `setup.py --plan` prints in `files`, under a 60-second limit that installed updaters keep. So the waiting mark lives in the plan output, and the scan lives in `adopt`.
Same cause: HE-DEBT-SHRINK-ONLY let only the install record debt (`debt.refuse_new_debt`); every later rule that judges old code (HE-UI-SOURCE, Clock in tests) then stopped every PR of an installed project. This change fixes the cause for gates and rules alike.
Single source: the debt file format, its line count and the schedule quota live in `debt.py` only; `whole_project.py` asks `debt_rules.py` which rule hits are recorded. The update detector is `update.recorded_revisions` (reused, not copied).

Rule headers of the whole-project pass, recordable or never:

- HE-NO-SWITCH-OFF: never — it holds secret-scan switch-offs (Gitleaks allowlists, security marks) next to other ones.
- CI secret upload: never — about secrets.
- Formal prover gate required, HE-COMMENT-LINES (markers and comment blocks), HE-NAMED-MARKDOWN, HE-LEAN-RULE-FILES, HE-LIVING-DOCS, HE-HOT-PATH (RLS auth calls), SQL schema invariant violation, Dead Python code, HE-ENV-CONFIG, E2E-CLEANUP, AI stacked retries, Backend query name missing from the schema, Silent drop of a failed reply, Clock in tests, Antigravity plugin MCP, HE-UI-SOURCE: recordable — old code findings with no secret.
- CI mise token: recordable — a hit names a workflow step that lacks a token setting, never a token value, and waiting only risks a rate limit; it was on the never list until two sealed projects' empty PRs stopped on it.
- "UI files found at …; add them to ui_paths": never — a setup step, not an old finding.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the user's order of 9 Dec 2026 in the brief ("Let hard eng work by recording and fixing like 10% of issues in each PR"); the brief forbids push and PR.

## Acceptance + steps

- [ ] Logic: an update plan writes the waiting mark with no scan and keeps lines and schedules; `adopt` then records the rule findings → `tests/test_debt_schedule.py::test_an_update_marks_the_record_pending_and_scans_nothing`.
- [ ] Logic: while the mark waits, an ordinary PR fails the quick and full checks with one line naming `adopt`, old hits pass the rule pass, and a hit on an added line or a switch-off fails; after `adopt` the PR owes nothing → `tests/test_debt_schedule.py::test_the_pr_that_records_a_waiting_mark_owes_nothing`, `tests/test_debt_schedule.py::test_secret_and_switch_off_rules_are_never_recorded`.
- [ ] Logic: the recording PR records only findings the base tree already has, so a finding its own change causes on an unchanged line stays new; it cannot grow the gate lines; a release PR that carries only the update and its recording passes → `tests/test_debt_schedule.py::test_the_recording_pr_records_no_finding_it_caused`, `tests/test_debt_schedule.py::test_a_recording_pr_cannot_grow_the_gate_lines`, `tests/test_debt_schedule.py::test_a_release_pr_that_carries_only_the_update_and_its_recording_passes`.
- [ ] Logic: the PR after the recording PR, and a branch made before it and rebased after, each owe a tenth → `tests/test_debt_schedule.py::test_after_the_recording_pr_each_pr_owes_a_tenth`.
- [ ] Logic: an update that adds no new old findings passes CI, and its recording PR keeps the schedules as they are → `tests/test_debt_schedule.py::test_an_update_with_no_new_findings_starts_no_schedule_and_counts_no_pr`.
- [ ] Logic: a waiting mark outside an update fails the quick and the full check → `tests/test_debt_schedule.py::test_a_pending_mark_outside_an_update_is_refused`.
- [ ] Logic: a plan step past 60 seconds refuses the update and commits nothing → `tests/test_update_proof.py::test_a_plan_step_past_its_time_limit_refuses_the_update_and_commits_nothing`.
- [ ] Logic: a debt file change selects only the packages whose recorded gate lines changed, so an update mixed with feature work still checks only the affected package → `tests/test_debt_schedule.py::test_only_packages_whose_gate_lines_changed_are_affected`, `tests/test_updates.py::test_update_mixed_with_feature_work_checks_only_affected_packages`.
- [ ] Logic: the debt file in an update starts no second setup plan → `tests/test_change_size.py::test_the_plan_rule_starts_no_more_processes_than_before_for_an_installed_path`.
- [ ] Logic: the update change passes the shrink check; an ordinary change cannot add the file → `tests/test_debt_schedule.py::test_an_update_marks_the_record_pending_and_scans_nothing`, `tests/test_debt_schedule.py::test_an_ordinary_change_cannot_add_the_debt_file`.
- [ ] Logic: an ordinary PR under its quota fails; at quota it passes with `prs` + 1; PR 10 needs zero; a stale `prs` names `adopt` → `tests/test_debt_schedule.py::test_each_pr_cuts_a_tenth_of_the_schedule`.
- [ ] Logic: a release PR that carries an update and counted PRs passes, with or without a record on main → `tests/test_debt_schedule.py::test_a_release_pr_that_carries_an_update_and_counted_prs_passes`, `tests/test_debt_schedule.py::test_a_release_pr_that_brings_the_first_record_to_main_passes`.
- [ ] Logic: an update at prs 2 that adds 1,000 lines asks the next PR for 100 of them plus a tenth of the old schedule → `tests/test_debt_schedule.py::test_an_update_late_in_the_schedule_asks_a_tenth_of_its_own_lines`.
- [ ] Logic: recorded rule hits do not raise; a hit on an added line and an edited recorded line fail; a path with digits or brackets matches; a gone recorded line names `adopt` → `tests/test_debt_schedule.py::test_recorded_rule_hits_pass_and_new_or_edited_ones_fail`, `tests/test_debt_schedule.py::test_an_edited_ui_or_clock_hit_is_new_even_when_its_form_is_recorded`.
- [ ] Logic: failing tests and secret headers are never recorded → `tests/test_debt_schedule.py::test_a_failing_test_gate_is_never_recorded`, `tests/test_debt_schedule.py::test_secret_and_switch_off_rules_are_never_recorded`.
- [ ] Logic: a mise step with no token is recorded as old → `tests/test_debt_schedule.py::test_a_mise_step_with_no_token_is_recorded_as_old`.
- [ ] Logic: the full check runs the gates when rule findings exist and fails at the end with both (#1074) → `tests/test_rules_then_gates.py::test_the_full_check_runs_the_gates_when_rule_findings_exist`.
- [ ] Logic: an update on a branch that already counted itself starts a schedule for all the lines it and a later adopt add → `tests/test_debt_schedule.py::test_an_update_on_a_counted_branch_starts_a_schedule_for_all_its_lines`.
- [ ] Logic: adopt before the first commit of a new branch counts the PR; on a base branch whose tracked files are unchanged it counts none, even with untracked files → `tests/test_debt_schedule.py::test_adopt_drops_fixed_rule_lines_and_counts_the_pr`.
- [ ] Logic: a change that holds no file is judged by no open plan; a change with files still is → `tests/test_change_size.py::test_a_change_with_no_files_judges_no_open_plan`.
- [ ] Logic: adopt with no known base keeps the running schedules → `tests/test_debt_schedule.py::test_adopt_with_no_known_base_keeps_the_running_schedules`.
- [ ] Logic: two PRs from one base both count after a rebase, and adopt rebuilds a debt file with merge conflict marks → `tests/test_debt_schedule.py::test_two_prs_from_one_base_both_count_after_a_rebase`.
- [ ] Rule text: HE-DEBT-SHRINK-ONLY and its copies state the schedule → Reader check.
- [ ] Real projects: the large web project's update records and passes; one new faulty line fails; a PR under quota fails; other sealed projects keep their result → N/A — a sealed-copy run, not a test; the result is in Verification.
- [ ] Real projects: on each of the 34 sealed projects, the installed updater takes develop and then this branch, and the update PR and empty PR checks, in the harness and in the real CI command, fail on no gate on this branch that passes on develop → N/A — a sealed-copy run, not a test; the per-project table is in Verification.
- [ ] Real projects: p9's plan step does no more work than develop's, counted in files, opens, folder listings and processes over 3 runs each → N/A — a sealed-copy count, not a test; the table is in Verification.
- [ ] Real projects: p9's main, updated by its installed updater, holds the waiting mark; its update PR passes the CI check; a one-line UI change fails with the `adopt` line, passes after `adopt` and a commit, and fails on a finding in that line → N/A — a sealed-copy run, not a test; each step is in Verification.
- [ ] Limits: at most 85 commits; no file in `capture_fresh.TAKING_FILES` changed; setup.py's refusal of an edited shipped file is unchanged; no client name, path, commit or screen text in tracked files → N/A — git commands, not a test: `git rev-list --count`, `git diff --name-only` and `git diff` against develop, results in Verification.
- [ ] Complete check: the full `check` against develop passes on the final head with this plan at Complete → N/A — the gate itself, not a test; its log is named in Verification.

## Baseline + execution

Result: Passed
Evidence: develop 386705e35 (hooks tree `real-projects-1070/he/386705e35`) on the sealed copy of p9, updated by its installed updater c93b42952: the update commits 43 files and its PR check passes (exit 0, 159 s), and the empty PR on top fails (exit 1, 64 s) on old whole-project rule findings, first `Clock in tests`, on lines no PR added (`legacy-debt-logs/rpdev/p9.log`); this is the fault the record removes. On the same copy, develop's setup plan step takes 15 to 26 s over 3 runs and opens 6,886 files (`legacy-debt-logs/planrounds2.log`).
Execution: One builder, this session. Order: schedule and record, rule debt and #1074, rule text, real-project proof, static gates and timing, one `challenge --local` round.

## Risks + recovery

The update plan must stay inside the old caller's 60-second limit; it now does no scan, and its work is counted against develop's on the largest sealed project before release. The first ordinary PR after each update fails locally and in CI until it runs `adopt`; the one line names the command, and pre-push stops it before CI. Recovery: revert the commits.

## ux_reference

N/A — check messages only; no visible UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey; real-project replay covers the check.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI call.
Retro: Pending

Review declined: .hooks/debt.py:548 .hooks/debt.py:535 `settled_run` skips every gate in a counted PR whose record has no gate lines :: `adopt` now runs in every counted PR, and such a PR can add no gate line, so without the skip each PR reruns every gate only to record nothing; on the large web project that is a full gate run per PR, a cost this change would add.
Review declined: .hooks/whole_project.py:638 `validate_whole_project` has no production caller :: it is the raising entry of the whole-project pass that 34 test files and the real-project replay call; removing it copies its three lines into each caller.
