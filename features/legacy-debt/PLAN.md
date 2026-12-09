# Legacy debt: record old findings at install or update, then fix 10% of them in each PR

Status: Ready

## Outcome + scope

A change that installs Hard Eng, or a Hard Eng update change, records the old findings of the project in `hard-eng.debt.json`: gate findings (by `adopt`) and whole-project rule findings (by `adopt`, and by the update itself with no agent step). Each install or update starts its own schedule for the lines it adds, and each later ordinary PR must remove at least 10% of each schedule's lines, so each batch is gone 10 PRs after it started and the file is then deleted; after that no ordinary change can add it again. The full check also runs the gates when rule findings exist and fails at the end with both lists (#1074). Non-goals: the update cannot run gates, so an update records rule findings only; gate findings that a new release adds still need `adopt` in the update branch. Gate debt keeps its form-only match (no line numbers).
Journeys: N/A — check and update messages only; no user-facing journey.

## Sources + coverage

Sources: the task owner's brief `/Users/abid/hard-eng-wt/legacy-debt-BRIEF.md`, read in full; the user's order (9 Dec 2026), quoted in that brief, read in full; issue #1074, read in full.
Reviewer: N/A — the brief is one short source; the second reader is the `challenge` review of the final head.
Deliverables: None

- Record at install or update: In scope — "an update records the rule findings of the base and its PR passes"
- Rule findings recorded per header, digits as N, paths with digits or brackets: In scope — "recorded rule hits do not raise; a path with digits or brackets matches"
- Never recorded (tests, lockfiles, secrets, secret headers): In scope — "failing tests and secret headers are never recorded"
- 10-PR schedule, one per install or update (`schedules` of `total` and `prs`): In scope — "an ordinary PR under its quota fails; at its quota it passes; PR 10 needs zero"
- After zero no new file: In scope — "an ordinary change cannot add the file"
- One command keeps the file exact: In scope — "`adopt` drops fixed lines and sets prs; check prints it"
- New code strict: In scope — "a new finding on an added line fails; a recorded line that is edited but not fixed fails"
- #1074 gates run with rule findings: In scope — "gates still run when rule findings exist"
- Rule text HE-DEBT-SHRINK-ONLY: In scope — "rule text states the schedule"
- `prs` at least the base's + 1 (not exactly + 1): Proposal — a release PR from develop to main carries several counted PRs, and a higher `prs` only makes the quota stricter; yes — coordinator, brief design point 4 ("change it only with evidence, and say why")
- A release PR that carries an update and counted PRs passes; only a branch whose sole change is the update keeps every `prs`: In scope — "a release PR that carries an update and counted PRs passes"; yes — coordinator, ruling 2 of 9 Dec
- Each update's lines get their own 10-PR schedule: In scope — "an update late in the schedule asks a tenth of its own lines"; yes — coordinator, ruling 3 of 9 Dec
- Two PRs from one base, merged with no rebase between them, count as one PR: Later — coordinator, ruling 4 of 9 Dec: accepted as a known slip, since each PR only compares with its own base
- Plan findings in old plans that a PR does not change: Proposal — no code change, since the check already judges only the plans a PR adds or changes (an unchanged Complete plan is legacy, `plan_runs.py`); the large web project's empty PR stopped on an old plan only because its sealed copy lacked the `origin/<shipping base>` ref, so every plan counted as the branch's own, and with that ref it passes; a change that holds no file is judged by no open plan (`change_size.judged_plans`), since a sealed project's empty PR stopped on its old open root plan; yes — coordinator, plan-findings ruling of 9 Dec ("pick the one that matches the existing design")
- A rule that fails during the update plan stops the update with one line naming the rule: In scope — "a rule that fails during the update stops it with its name"; yes — coordinator, ruling 6 of 9 Dec

## Repository context

Owners: `.hooks/debt.py` owns the debt file (load, record, judge, shrink check). `.hooks/whole_project.py` owns the whole-project rule pass. `.hooks/comments.py::validate_suppressions` owns the changed-line diff (`added`) and calls the whole pass. `.hooks/gate_runner.py::check` and `adopt` own the order of the check. `setup.py::plan_install` is the only new code that runs during an update: `update_runner.update_command` starts the project's installed (old) `hard-eng.py`, and `update.update_plan` commits what the new source's `setup.py --plan` prints in `files`. So the update record lives in the plan output.
Same cause: HE-DEBT-SHRINK-ONLY let only the install record debt (`debt.refuse_new_debt`); every later rule that judges old code (HE-UI-SOURCE, Clock in tests) then stopped every PR of an installed project. This change fixes the cause for gates and rules alike.
Single source: the debt file format, its line count and the schedule quota live in `debt.py` only; `whole_project.py` asks `debt.py` which rule hits are recorded. The update detector is `update.recorded_revisions` (reused, not copied).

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

- [ ] Logic: an update plan records the base's rule findings, keeps gate debt, adds new lines to `total` and keeps `prs` → `tests/test_debt_schedule.py`.
- [ ] Logic: the update change passes the shrink check; an ordinary change cannot add the file → `tests/test_debt_schedule.py`.
- [ ] Logic: an ordinary PR under its quota fails; at quota it passes with `prs` + 1; PR 10 needs zero; a stale `prs` names `adopt` → `tests/test_debt_schedule.py::test_each_pr_cuts_a_tenth_of_the_schedule`.
- [ ] Logic: a release PR that carries an update and counted PRs passes, with or without a record on main → `tests/test_debt_schedule.py::test_a_release_pr_that_carries_an_update_and_counted_prs_passes`, `tests/test_debt_schedule.py::test_a_release_pr_that_brings_the_first_record_to_main_passes`.
- [ ] Logic: an update at prs 2 that adds 1,000 lines asks the next PR for 100 of them plus a tenth of the old schedule → `tests/test_debt_schedule.py::test_an_update_late_in_the_schedule_asks_a_tenth_of_its_own_lines`.
- [ ] Logic: a rule that fails during the update plan stops it with one line naming the rule → `tests/test_debt_schedule.py::test_a_rule_that_fails_during_the_update_stops_it_with_its_name`.
- [ ] Logic: recorded rule hits do not raise; a hit on an added line and an edited recorded line fail; a path with digits or brackets matches; a gone recorded line names `adopt` → `tests/test_debt_schedule.py`.
- [ ] Logic: failing tests and secret headers are never recorded → `tests/test_debt_schedule.py`.
- [ ] Logic: a mise step with no token is recorded as old → `tests/test_debt_schedule.py::test_a_mise_step_with_no_token_is_recorded_as_old`.
- [ ] Logic: the full check runs the gates when rule findings exist and fails at the end with both (#1074) → `tests/test_rules_then_gates.py::test_the_full_check_runs_the_gates_when_rule_findings_exist`.
- [ ] Logic: an update on a branch that already counted itself starts a schedule for all the lines it and a later adopt add → `tests/test_debt_schedule.py::test_an_update_on_a_counted_branch_starts_a_schedule_for_all_its_lines`.
- [ ] Logic: adopt before the first commit of a new branch counts the PR; on a base branch whose tracked files are unchanged it counts none, even with untracked files → `tests/test_debt_schedule.py::test_adopt_drops_fixed_rule_lines_and_counts_the_pr`.
- [ ] Logic: a change that holds no file is judged by no open plan; a change with files still is → `tests/test_change_size.py::test_a_change_with_no_files_judges_no_open_plan`.
- [ ] Logic: adopt with no known base keeps the running schedules → `tests/test_debt_schedule.py::test_adopt_with_no_known_base_keeps_the_running_schedules`.
- [ ] Logic: two PRs from one base both count after a rebase, and adopt rebuilds a debt file with merge conflict marks → `tests/test_debt_schedule.py::test_two_prs_from_one_base_both_count_after_a_rebase`.
- [ ] Rule text: HE-DEBT-SHRINK-ONLY and its copies state the schedule → Reader check.
- [ ] Real projects: the large web project's update records and passes; one new faulty line fails; a PR under quota fails; other sealed projects keep their result.

## Baseline + execution

Result: Pending
Evidence: Pending
Execution: One builder, this session. Order: schedule and record, rule debt and #1074, rule text, real-project proof, static gates and timing, one `challenge --local` round.

## Risks + recovery

The update plan runs the whole rule pass under the old caller's 60-second limit; timed on the large web project before release. The record is made on the base tree before the new scaffold files are written, so a rule hit in a file the update rewrites can be gone after it: the update change does not fail on gone lines, and the next `adopt` drops them. Recovery: revert the commits.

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
