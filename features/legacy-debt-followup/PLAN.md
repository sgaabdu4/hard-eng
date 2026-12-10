# Legacy debt follow-up: stable record keys, real-finding totals, integration branches and bump PRs

Status: Ready

## Outcome + scope

The first record a project writes holds only the gate lines the judge compares (F5), and keys a whole-project hit that lists its members by the rest of its text, once per member (F6), and a failed fallow or dart-decimate gate records its report's findings by place (F7). An integration branch that merges the default branch's record keeps its schedules and counts against them (F2), a new record beside other commits is refused (F1), a dependency bump PR keeps each schedule and owes no tenth (F3), and `adopt` and the check hold a mixed update to one rule (F4). The proofs that owner message 35 moved here run once on this tree. Non-goal: answers to the large web project's questions stay in the report.
Journeys: N/A — check and `adopt` messages only; no user-facing journey.

## Sources + coverage

Sources: the task owner's brief `/Users/abid/hard-eng-wt/debt-followup-BRIEF.md`, read in full; the legacy debt brief `/Users/abid/hard-eng-wt/legacy-debt-BRIEF.md`, read in full; the legacy debt handover `/Users/abid/hard-eng-wt/legacy-debt-HANDOVER.md`, read in full; issue #1100, read in full; the task owner's messages 33 to 35 of 9 Dec in `/Users/abid/hard-eng-wt/legacy-debt-logs/owner-messages.txt`, read in full; `features/legacy-debt/PLAN.md`, read in full; the follow-up owner messages 1 and 2 in `/Users/abid/hard-eng-wt/debt-followup-logs/owner-messages.txt`, read in full; the recording run's counts table `/Users/abid/hard-eng-wt/legacy-debt-logs/rprec/counts-table.md`, read in full.
Reviewer: Pending
Deliverables: None

- Owner message 26, items 7 and 8, and owner message 27, item 4, the replacement for owner message 23's item 7 form, which ran the update judge instead of every gate: In scope — develop and head take the same pin-moving proof release through their own `update-pr`
- Owner message 31, items 1 to 4, a main-side lane of the 34-project run at origin/main 9bc98b12c as a third side for the release comparison, the head-side proofs and the suite side by side once a round is clean, and the Stop timing only when a Stop count rose against develop: In scope — the installed updater takes develop and then this branch
- Owner message 27, item 2 (a), the Proposal row with p19's extra gates and CI time on the scaffold-proven path, from the update proof's head side: In scope — develop and head take the same pin-moving proof release through their own `update-pr`
- Owner message 34, F1, a new record beside non-update commits, allowed when the change also moves the installed revision, records the change's own new gate findings as old (`.hooks/debt.py:890` `new_file_problems`, `.hooks/debt.py:548` `recorded_gates`): In scope — a new record beside commits other than the update is refused
- Owner message 34, F5, `fingerprints` records every output line while `by_form` drops code frames and summaries, so `still_found` drops them on the next counted `adopt` with no fix (`.hooks/debt.py:181` `fingerprints`, `.hooks/debt.py:233` `by_form`, `.hooks/debt.py:243` `still_found`): In scope — a record holds only the gate lines the judge compares
- Owner message 2 of the follow-up, items 1 and 2, F7, `recordable()` refuses the fallow and dart-decimate report types (`.hooks/debt.py:97-103`), so an update whose changed dead-code gate fails on old findings cannot record them and its push is refused: In scope — a failed fallow or dart-decimate gate records its report's findings by place
- Owner message 2 of the follow-up, item 3, `sole_update` reads only the committed change, base to HEAD, on the legacy debt branch: Later — user (task owner), owner message 2 of the follow-up, item 3: the fix lands on develop and this branch picks it up at the rebase
- Owner message 2 of the follow-up, item 4, the recording run's counts table for the F5 and F6 sizing: In scope — the counts of recorded lines that `by_form` drops and of rule lines with no path and line
- Owner message 34, F6, rule hits keyed by full text, so a whole-project hit that lists files changes key on any rename or partial fix (`.hooks/debt_rules.py:57` `rule_lines`): In scope — a rename or a partial fix keeps the key and shrinks the count
- Owner message 33, item 2, and owner message 34, item 1, the counts of recorded lines that `by_form` drops and of rule lines with no path and line, from a recording-only run of the 34 projects at b7f0dfabb (`legacy-debt-logs/rprec`, `reccounts.py`), and the rehearsal of the large web project's integration-branch route into main: In scope — the counts of recorded lines that `by_form` drops and of rule lines with no path and line
- Owner message 20, item 8, counts through the real entries on the final tree, no count rising where develop is right, `plancount.py` dropped: In scope — counted through their real entries on the final tree
- Owner message 23, item 1 and owner message 24, item 1, the `debt` import in `shared_for` on a docs-only change; the pre-push and the impact step already load `debt` through `gate_runner` (`.hooks/gate_runner.py:36`; `hard-eng.py impact` runs `gate_runner.impact`), and on p9 at 081120c0f CI's impact step on a docs-only change counts 258 modules, 205 opens, 14 listings, 8 processes and 50 compiles on both sides in all eight runs, and a docs-only push loads 645 modules on both sides: In scope — counted through their real entries on the final tree
- Owner message 20, the p9 proof and the 34-project run on the final tree: In scope — p9 in two stages on the final tree
- Owner messages 1 and 9, the web project's proof copy at its integration branch tip and the release PR row: In scope — the large web project at its integration-branch tip
- Owner messages 1 and 9, `df -h /Users/abid` before each sealed run and the copies removed after: In scope — free disk read before each sealed run and each copy removed after it
- Owner messages 3, 15 and 17, the rulings on the first report, the release-pass rule for all 34 projects and the order of work: In scope — with the final count out of 34 and every gate that fails on an empty PR listed
- Owner message 3, ruling 8, and the brief, hooks no slower, timed with a develop-against-develop control: In scope — the Stop and pre-push hooks are no slower than develop
- Owner message 15, item 3, and owner message 6, item 4, an empty PR on top passes the full check, every gate that fails is listed, and the final count is out of 34: In scope — with the final count out of 34 and every gate that fails on an empty PR listed
- Owner message 6, the per-project table, develop against this branch, harness and real CI command: In scope — the installed updater takes develop and then this branch
- Owner message 7, p9 rulings 1, 3 and 4, the count of p9's plan step and the reruns: In scope — counted through their real entries on the final tree
- Owner message 16, the p9 proof on its main state with the installed updater: In scope — its installed updater takes this branch through `update-pr`
- Owner message 11, the pending-mark rulings 1 to 5 and the order from there (ruling 5's one-line UI change runs in both p9 stages): In scope — p9 in two stages on the final tree
- The brief's order of work, item 1 (a), the large web project's main state through its installed updater, where the update PR must record and pass and the next ordinary PR must owe exactly its tenth: In scope — its installed updater takes this branch through `update-pr`
- The brief's order of work, item 1 (b), the integration branch into main after main is merged into it, and a joined copy of it with the same tree: In scope — merges main and runs `adopt`
- The brief's order of work, item 2, F1 to F6 sorted by whether the fault changes the lines, keys or format the first update writes, with file and line: In scope — sorted by whether the fault changes what the first update writes into the record
- Issue #1100, F2, an integration branch that merges the default branch's record and runs `adopt` starts a fresh schedule and drops the received count, so its later PR into the default branch is refused: In scope — keeps the received schedules
- Issue #1100, F3, a dependency bump PR owes a tenth, and the bump job never runs `adopt`: In scope — keeps each schedule, owes no tenth and cannot grow the record
- Issue #1100, F4, a mixed update is counted by `adopt` but accepted uncounted by the check: In scope — counts as one PR in `adopt` and in the check alike
- Issue #1100, the 34-project proof once on the follow-up tree before the release: In scope — the installed updater takes develop and then this branch
- The brief's order of work, item 4, the large web project's five questions: Later — user (task owner), the brief's order of work, item 4: the answers go in the final report only, not in the repo
- The brief's Rebase and review, one rebase onto develop with `git range-diff`: In scope — the full `check` against develop passes on the final head
- The brief's Rebase and review, the review round after the rebase, with the model that ran it named: In scope — one `challenge --local` round on the final head after the rebase onto develop
- The brief's Proof and gates, the static gates, Semgrep, `hot-paths`, `tests/test_gate_speed.py`, the tests that read every hook file and Python 3.12: In scope — all_static, Semgrep `performance.yaml` on the changed hook files
- The brief's Limits, at most 60 commits, no `--no-verify`, no suppression and no skip marker: In scope — at most 60 commits
- The brief's Limits, each sealed lane builds its release tree under its own lock, and each sealed copy and its tool folders are removed: In scope — free disk read before each sealed run and each copy removed after it

## Repository context

Owners: `.hooks/debt.py` owns the record, the judge's compared lines (`advice`, used by `by_form` and `recorded_gates`) and the schedule checks; `.hooks/debt_rules.py` owns the rule lines, and `members` reads a hit's member list; `.hooks/debt_update.py` owns what an update or a merge brings into a change; `.hooks/gate_runner.py::adopt` runs the gates and calls `debt.record`.
Same cause: a code read of the legacy debt branch for the large web project's merge plan (owner messages 33 and 34, issue #1100); each fault is in a path that branch added, searched in `debt.py`, `debt_rules.py` and `debt_update.py`.
Single source: the judge's compared-line rule lives in `debt.advice` only; the member rule lives in `debt_rules.members` only, used by both the record and the check.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the task owner's brief for the debt follow-up branch; it forbids push, PR and merge.

## Acceptance + steps

- [ ] Logic: a whole-project hit that lists its members, such as copies, is recorded once per member under the rest of its text; a rename or a partial fix keeps the key and shrinks the count, and a new member on an added line or beyond the record fails → `tests/test_debt_schedule.py::test_a_hit_that_lists_its_members_keeps_its_key_when_one_is_renamed_or_fixed`, `tests/test_debt_schedule.py::test_only_a_hit_with_no_place_and_one_bracketed_list_has_members`.
- [ ] Logic: a record holds only the gate lines the judge compares, so its total counts real findings and a counted `adopt` drops none with no fix → `tests/test_debt.py::test_a_record_holds_only_the_lines_the_judge_compares`.
- [ ] Logic: a failed fallow or dart-decimate gate records its report's findings by place in the neutral form, so a moved finding keeps its line and a new one fails → `tests/test_debt.py::test_a_dead_code_report_records_its_findings_by_place`.
- [ ] Logic: an integration branch with no record that merges the default branch keeps the received schedules: `adopt` there only drops fixed lines and counts the PR once, and the branch's later PR into the default branch passes → `tests/test_debt_hop.py::test_an_integration_branch_keeps_the_received_schedules`.
- [ ] Logic: a new record beside commits other than the update is refused, while an install, a sole update and a received record may start or carry one → `tests/test_debt_schedule.py::test_a_new_record_beside_other_commits_is_refused`.
- [ ] Logic: a PR that changes only dependency versions keeps each schedule, owes no tenth and cannot grow the record → `tests/test_debt_schedule.py::test_a_dependency_bump_keeps_each_schedule_and_owes_no_tenth`.
- [ ] Logic: a change that carries an update and other commits counts as one PR in `adopt` and in the check alike → `tests/test_debt_schedule.py::test_a_mixed_update_counts_in_adopt_and_in_the_check`.
- [ ] Order: F1 to F7 are sorted by whether the fault changes what the first update writes into the record, with file and line for each, and the counts of recorded lines that `by_form` drops and of rule lines with no path and line, from the recording run's counts table → N/A — a code read and a count, not a test; the table is in Verification.
- [ ] Real projects: on the large web project's main state, its installed updater takes this branch through `update-pr`: the update PR passes, the next PR records with `adopt` and owes nothing, and the PR after it owes exactly its tenth → N/A — a sealed-copy run, not a test; each step is in Verification.
- [ ] Real projects: the large web project's integration branch merges main and runs `adopt`; its sync PR, its PR into main and a joined copy with the same tree into main fail on no debt line that the fixes remove, at the start and on the final tree → N/A — a sealed-copy run, not a test; each result is in Verification.
- [ ] Real projects: the large web project at its integration-branch tip: the update installs and records, and its release PR into main fails only on two old project plans, on develop and head alike; run before the final design, and p9 carries the final-tree proof → N/A — a sealed-copy run, not a test; each result is in Verification.
- [ ] Real projects: on each of the 34 sealed projects, the installed updater takes develop and then this branch, and the update PR and empty PR checks, in the harness and in the real CI command, fail on no gate on this branch that passes on develop, with the final count out of 34 and every gate that fails on an empty PR listed → N/A — a sealed-copy run, not a test; each result is in Verification.
- [ ] Real projects: p9's plan step, `update-pr`, pre-push and CI's impact step do no more work than develop's where develop is right, counted through their real entries on the final tree → N/A — a sealed-copy run, not a test; each result is in Verification.
- [ ] Real projects: on each of the 34 sealed projects, develop and head take the same pin-moving proof release through their own `update-pr`; the update PR's CI result is equal on both sides or better on head with the reason named, and on head the next ordinary PR fails on nothing but its tenth and shows no finding of a gate the update changed, with any other failing line named per project and the number of projects with a changed gate stated → N/A — a sealed-copy run, not a test; each result is in Verification.
- [ ] Real projects: p9 in two stages on the final tree: the hop (its installed updater and `update-pr` leave the mark; the next PR fails with the `adopt` line, then fails on no Hard Eng line after it); then a second update by head's `update-pr` records in the update PR, an ordinary PR needs no `adopt` and owes only its tenth, and a finding on a changed line fails → N/A — a sealed-copy run, not a test; each result is in Verification.
- [ ] Speed: the Stop and pre-push hooks are no slower than develop, with a develop-against-develop control → N/A — a timing run, not a test; its log is in Verification.
- [ ] Process: each fix lands after a commit that holds its failing test → N/A — git history, not a test; `git log` against develop in Verification.
- [ ] Gates: all_static, Semgrep `performance.yaml` on the changed hook files, `hot-paths`, `tests/test_gate_speed.py`, the tests that read every hook file and Python 3.12 pass on the final tree → N/A — tool runs, not a test; each log, with its commit, is in Verification.
- [ ] Review: one `challenge --local` round on the final head after the rebase onto develop → N/A — a review run, not a test; its log and model are in Verification.
- [ ] Limits: at most 60 commits; free disk read before each sealed run and each copy removed after it; no client name, path, commit or screen text in tracked files → N/A — git and disk commands, not a test; results in Verification.
- [ ] Complete check: the full `check` against develop passes on the final head with this plan at Complete → N/A — the gate itself, not a test; its log is named in Verification.

## Baseline + execution

Result: Passed
Evidence: the legacy debt head 600b06542: the full suite in two halves passes, 6,033 and 6,462 tests (`legacy-debt-logs/suite90-half1.log`, `suite90-half2.log`); on a sealed copy of p9 at that commit (hooks tree `real-projects-1070/he/600b06542`), its installed updater c93b42952 and `update-pr` leave the waiting mark, the update PR's CI check passes in 26 s, the next PR's quick check names `adopt`, `adopt` records 8,606 lines in 85 s, and that PR's CI check fails only on the project's outdated dependencies (`debt-followup-logs/rehearse-A1.log`, `rehearse-A2.log`).
Execution: One builder, this session. Order: the rehearsal on a sealed copy of p9 at 600b06542, the sort, then F6, F5, F2, F1, F3 and F4, each after its failing test; then the rebase onto develop, the review round and the moved proofs on the final tree.

## Risks + recovery

F6 raises a record's total where a hit lists several members (p9: 86 lines become 484 member counts), so the first tenth grows with it. Recovery: revert the commits.

## ux_reference

N/A — check messages only; no visible UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey; the sealed-copy rehearsal covers the route.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI call.
Retro: Pending
