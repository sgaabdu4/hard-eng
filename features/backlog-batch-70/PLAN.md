# Backlog batch 70: the debt record gives no false block and no false step (#1339 #1778 #1450 #1065)

Status: Complete

## Outcome + scope

A valid hotfix, a stopped scan, a crashed gate and a mixed update each get a true answer from the debt record. Non-goals: renamed files (#1467), a new option, a parser of tool output, a change of the tenth, of the hotfix cap or of the Hard Eng update judge.
Journeys: N/A — no person uses a screen or a message here; agents run a command.

## Sources + coverage

Sources: issue #1065 (`issue-1065.md`), read in full; issue #1339 with its comment (`issue-1339.md`), read in full; issue #1450 with its design note (`issue-1450.md`), read in full; issue #1467 (`issue-1467.md`), read in full; issue #1778 (`issue-1778.md`), read in full; the coordinator's builder brief (`builder-brief.md`), read in full; the batch plan part (`batch-plan-part.md`), read in full; the shared builder rules (`shared-rules.md`), read in full
Reviewer: a second reader read the sources, this plan and the code after the first build. It found four faults in the code, of which three were about renamed files, and three small ones: a gate error for a gate that is never recorded, a moved hotfix plan read as added, and a move printed for a line that is gone. It named missing rows for #1065 and #1778. An independent review of the repaired code then found four more faults, of which three were about renamed files, and two smaller ones there. The fourth: the push run on the default branch counted a hotfix that had landed. A last independent reader then proved that a landed hotfix plan could pass as a new one, and found five smaller points and some unwritten limits. What changed: a landed plan is known by its `Hotfix:` line and not by a rename guess, the push run has a rule, a row and a test, and the rename part is out of this batch. Each other finding has a row or a changed sentence here.
Deliverables: None

- #1339, "A PR whose branch adds a `Hotfix:` plan keeps each schedule and counts no PR, as a dependency bump does.": In scope — a branch that adds a valid `Hotfix:` plan and holds no other work keeps each schedule and counts no pull request
- #1339, "Its `Follow-up:` plan's PR is counted and carries the tenth.": In scope — an invalid, inherited or edited hotfix plan and a follow-up branch count as on the base
- #1339, "The hotfix's own size cap, quote and follow-up rules stay as they are": In scope — the tests of the hotfix rules pass with no change
- Brief, #1339, "An invalid, inherited or edited old hotfix plan changes nothing.": In scope — an invalid, inherited or edited hotfix plan and a follow-up branch count as on the base
- Second read, "A landed hotfix plan that the branch only moves or renames is no added plan": In scope — a landed hotfix plan that the branch moves is no added plan
- Last read, "a landed hotfix plan that the branch moves, copies or grows gets the exemption again": In scope — a landed hotfix plan that the branch moves, copies or grows is no added plan, by any rename setting and before the commit
- Last read, "hold the recorded lines also when the run was not judged": In scope — a gate whose run was not judged keeps its recorded lines
- Last read, "never for a run that has a real finding": In scope — a run with a real finding gets no gate error line
- Last read, "the refusal names the subject it needs": In scope — an update under another subject is refused with the subject that it needs
- Last read, "only when the shipping base is the default branch": In scope — a branch into another shipping base that brings a landed hotfix is counted
- Last read, "Add the test for an unreadable report": In scope — a gate with an unreadable report is a gate error, and its recorded lines stay
- Brief, #1339, "Its new findings are still refused.": In scope — a valid hotfix that adds a line to the record is refused
- Brief, #1339, "how the hotfix verdict can be read without a second walk of the branch": In scope — the debt rule takes the verdict that the plan check of the same run made
- Batch plan, #1339, "One sentence in HE-DEBT-SHRINK-ONLY.": In scope — The rule HE-DEBT-SHRINK-ONLY names the hotfix beside the dependency bump
- #1467, "so a moved or renamed file keeps its recorded findings": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the reason is the Decision on renamed files
- #1778, "The gate fails as stopped, and the record is not compared, as for a scan with no summary. The recorded lines stay as they are.": In scope — a stopped Semgrep gate fails, keeps its record and prints no line about fixed or new findings, in both log forms
- #1778, "A full check from end to end.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1778, "Other scanners with a debt record": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1450, "Print each unrecorded finding with its file, line and rule.", replaced by point 2 of the design note: In scope — `adopt` prints the whole output of each gate beyond its record one time, with both numbers
- #1450 design note, point 3, "When a gate has no more findings than its record, `adopt` prints nothing for it.": In scope — one gate at its record prints nothing
- #1450 design note, tests, "one gate over its record (the whole output and both numbers are printed)": In scope — one gate over its record prints its whole output and both numbers
- #1450 design note, tests, "one gate at its record (nothing is printed)": In scope — one gate at its record prints nothing
- #1450 design note, tests, "one gate under its record": In scope — one gate under its record prints nothing
- #1450 design note, tests, "two gates together": In scope — two gates over their records each print one time
- #1450 design note, point 2, "how many findings the record holds": In scope — a gate with a new line gives the number that the record holds, not the kept lines
- Second read, "A gate that can never be recorded gets no Gate error line": In scope — a gate that is never recorded gets no gate error line
- #1450, "Report a gate that crashed, or that had no input, as a gate error. Never count it as findings.": In scope — a failed gate with no readable finding is a gate error, and its recorded lines stay
- #1450, a finding that only the report file holds: In scope — a finding that only the report holds is printed with its file, line and rule
- #1450 design note, "for fallow and dart-decimate the display read the whole stdout report where only the placed lines are needed": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1450, rule findings that `adopt` did not record: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1065, "a mixed change runs the full checks with no release lookup; only a pure update verifies its release": In scope — a mixed change makes no release lookup in the debt judge, and a pure update still stops on a network error
- #1065, its own reproduction, `update.check_scaffold_update` on a mixed change: In scope — a mixed change asks for no release in `update.check_scaffold_update`, already fixed by `f01b0e825`
- #1065, the release lookup in the check of which gates the release changed, for a mixed change whose gate lines grew: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- Brief, #1065, "tests/test_debt_change.py near 311 stays green": In scope — a mixed change makes no release lookup in the debt judge, and a pure update still stops on a network error
- Independent review, "after a valid hotfix lands, the push run on main fails with HE-DEBT-SHRINK-ONLY": In scope — the push run on the default branch counts no pull request for a valid hotfix that landed
- Second independent review, "a hotfix that counts no PR makes the later release PR red": In scope — a release that carries uncounted hotfixes or bumps of the shipping base counts no pull request
- Decision, work stacked on a hotfix: In scope — work stacked on a hotfix is counted
- Finding 8, "the debt lines name no base commit": In scope — the two debt lines name the base commit by its short ID and the count of its record

## Repository context

Owners: `.hooks/debt.py` (judge, `adopt`); `.hooks/debt_schedule.py` (schedules); `.hooks/debt_change.py` (which change it is); `.hooks/debt_rules.py` (rule lines); `.hooks/plan_hotfix.py` (the hotfix verdict); the new `.hooks/debt_unmatched.py` (what `adopt` prints for findings that match no recorded line). `.hooks/debt.py` has 33 lines of room and `.hooks/debt_change.py` 2, so the display needs a new module.
Same cause: #1195 and #1390 stopped two other reads of a stopped scan; both helped, and the judge was left. #1096 has no relation. Each caller of `scan_unjudged`, `still_found`, `growth` and `dependency_bump` in `.hooks` was read; the ones that stay as on the base are in Risks.
Single source: the verdict on a hotfix stays in `.hooks/plan_hotfix.py`; "counts no pull request" gets one owner, `uncounted` in `.hooks/debt_schedule.py`, for `adopt` and the check; the readable lines of a report stay in `print_findings` of `.hooks/reports.py`. Paths searched: `.hooks`, `.agents`, `docs`, `tests`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the maintainer's instruction of 23 December 2026 to fix all open issues; the coordinator owns review, push and delivery.
Decision: work stacked on a hotfix is counted. The size cap of a hotfix leaves stacked work out, so without this rule a large feature could skip the tenth.
Decision: crash trace. `fingerprints` makes one finding of each output line, so the lines of a crash become findings. A scanner whose findings live in a report and that left no report has no readable finding. A gate whose findings are its output lines cannot be told from a crash without a text match, so its whole output is printed.
Decision: a gate error keeps its recorded lines, because the run says nothing about them. `adopt` keeps its exit code; `check` fails.
Decision: renamed files (#1467) are out of this batch, and the record treats them as on the base. A record can hold a name that no commit ever had: rename, `adopt`, rename again, then one commit. Git cannot map that name, so the rule "a rename alone never changes a verdict after `adopt`" cannot hold for each form. Two reviews also found joins, merges and waiting records that did not map the names. The issue stays open and needs its own plan, with one owner for the names of a record.
Decision: "mixed" has one meaning, `project_setup_edit`, for the scaffold check and the debt judge.
Decision: the repairs of the two reviews have Logic rows. Their files changed on this branch before those tests, so the order rule allows no Regression row. Each test was red before its fix.
Decision: a hotfix plan is landed when a hotfix plan of the branch point has the same `Hotfix:` line, at any path. A branch that removes a hotfix plan of its branch point holds other work, so it is counted; this also closes a move with a new `Hotfix:` line. Git's rename guess depends on the text and on settings, so nothing reads it.
Decision: the design note compares totals. A gate with one new line and other lines fixed has fewer findings than its record, but `check` refuses the new line. So any new line prints the gate.
Decision: `counted_history` and its two helpers move to `.hooks/debt_schedule.py`, which owns schedules, so `.hooks/debt_change.py` has room.

### Closed tables

All else is as on the base, but for the stricter cases that Risks names.

| Branch | Counted |
| --- | --- |
| adds one or more `Hotfix:` plans, each valid, no stacked work and no plan of the branch point gone | no |
| adds a hotfix plan over the cap, with no quote or with another fault | yes |
| adds a valid hotfix plan and has work stacked on it (see the Decision) | yes |
| holds, edits, moves, copies or removes a hotfix plan of its branch point, or is the follow-up | yes |
| brings a hotfix that the default branch already holds | yes |
| the push run on the default branch after one of the branches above landed | as that branch |
| a release: each change is one that `origin/<shipping.base>` holds, with its record, no more lines and the same schedules as the base | no |
| a release with work of its own, a grown line or a raised schedule | yes, or refused |

| Failed gate | `adopt` in a later pull request | judge |
| --- | --- | --- |
| Semgrep stopped at its limit | writes nothing, as on the base | fails, no line |
| no output line, or a scanner with no report or an unreadable one | gate error, recorded lines stay | no output line: fails, no line; else as on the base |
| one or more new lines, also with fewer findings in all | whole output one time: the number in the record and the number of this run | as on the base |
| no new line | prints nothing for it | as on the base |
| a performance run with no suite or with skipped tests | gate error, recorded lines stay | fails, no line, as on the base |
| only findings that are never recorded, or only summary lines | no line and its recorded lines leave, as on the base | as on the base |
| a gate that is never recorded, as `tests` | no line, as on the base | as on the base |

## Acceptance + steps

- [x] Regression: a branch that adds a valid `Hotfix:` plan and holds no other work keeps each schedule and counts no pull request (brief, #1339) → `tests/test_debt_false_stops.py::test_a_valid_hotfix_keeps_each_schedule_and_counts_no_pr`; fixed files `.hooks/debt_schedule.py`, `.hooks/plan_hotfix.py`
- [x] Logic: a valid hotfix that adds a line to the record is refused (brief, #1339) → `tests/test_debt_false_stops.py::test_a_valid_hotfix_keeps_each_schedule_and_counts_no_pr`
- [x] Logic: an invalid, inherited or edited hotfix plan and a follow-up branch count as on the base (brief, #1339) → `tests/test_debt_false_stops.py::test_each_other_hotfix_branch_counts_as_before`
- [x] Logic: work stacked on a hotfix is counted (Decision) → `tests/test_debt_false_stops.py::test_each_other_hotfix_branch_counts_as_before`
- [x] Logic: a landed hotfix plan that the branch moves is no added plan (second read) → `tests/test_debt_false_stops.py::test_each_other_hotfix_branch_counts_as_before`
- [x] Logic: a landed hotfix plan that the branch moves, copies or grows is no added plan, by any rename setting and before the commit (last read) → `tests/test_debt_false_stops.py::test_a_landed_hotfix_plan_is_never_new_again`
- [x] Logic: a branch into another shipping base that brings a landed hotfix is counted (last read) → `tests/test_debt_false_stops.py::test_a_landed_hotfix_brought_into_another_shipping_base_is_counted`
- [x] Logic: the push run on the default branch counts no pull request for a valid hotfix that landed (independent review) → `tests/test_debt_false_stops.py::test_the_push_run_of_a_landed_hotfix_counts_no_pr`
- [x] Logic: the push run of a landed hotfix with a fault, or of the follow-up, counts as on the base (independent review) → `tests/test_debt_false_stops.py::test_the_push_run_of_each_other_change_counts_as_before`
- [x] Logic: a branch that brings a hotfix of the default branch is counted (independent review) → `tests/test_debt_false_stops.py::test_a_branch_that_only_brings_a_landed_hotfix_is_counted`
- [x] Logic: the debt rule takes the verdict that the plan check of the same run made (brief, #1339) → `tests/test_debt_false_stops.py::test_the_debt_rule_reads_the_hotfix_verdict_of_the_plan_check`
- [x] Logic: the tests of the hotfix rules pass with no change (#1339) → `tests/test_plan_hotfix.py::test_a_hotfix_over_the_size_cap_fails`
- [x] The rule HE-DEBT-SHRINK-ONLY names the hotfix beside the dependency bump → N/A — rule text; a Reader found it clean
- [x] Regression: a stopped Semgrep gate fails, keeps its record and prints no line about fixed or new findings, in both log forms (brief, #1778) → `tests/test_debt_false_stops.py::test_a_semgrep_gate_stopped_at_its_limit_is_not_compared_with_the_record`; fixed file `.hooks/debt.py`
- [x] Logic: a finding that quotes the stop line is still compared (#1778) → `tests/test_debt_false_stops.py::test_a_finding_that_quotes_the_stop_line_is_still_judged`
- [x] Regression: `adopt` prints the whole output of each gate beyond its record one time, with both numbers (#1450 design note) → `tests/test_debt_false_stops.py::test_adopt_prints_the_whole_output_of_each_gate_beyond_its_record`; fixed file `.hooks/debt.py`
- [x] Logic: one gate over its record prints its whole output and both numbers (#1450 design note) → `tests/test_debt_false_stops.py::test_adopt_shows_a_gate_by_its_new_lines`
- [x] Logic: one gate at its record prints nothing (#1450 design note) → `tests/test_debt_false_stops.py::test_adopt_shows_a_gate_by_its_new_lines`
- [x] Logic: one gate under its record prints nothing (#1450 design note) → `tests/test_debt_false_stops.py::test_adopt_shows_a_gate_by_its_new_lines`
- [x] Logic: two gates over their records each print one time (#1450 design note) → `tests/test_debt_false_stops.py::test_adopt_shows_a_gate_by_its_new_lines`
- [x] Logic: a gate with a new line gives the number that the record holds, not the kept lines (second read) → `tests/test_debt_false_stops.py::test_adopt_shows_a_gate_by_its_new_lines`
- [x] Logic: a gate that is never recorded gets no gate error line (second read) → `tests/test_debt_false_stops.py::test_a_gate_that_is_never_recorded_gets_no_gate_error`
- [x] Logic: a finding that only the report holds is printed with its file, line and rule (#1450) → `tests/test_debt_false_stops.py::test_adopt_names_the_place_and_rule_of_a_finding_that_only_the_report_holds`
- [x] Regression: a failed gate with no readable finding is a gate error, and its recorded lines stay (brief, #1450) → `tests/test_debt_false_stops.py::test_a_failed_gate_with_no_readable_finding_is_a_gate_error`; fixed file `.hooks/debt.py`
- [x] Logic: a gate whose run was not judged keeps its recorded lines (last read) → `tests/test_debt_false_stops.py::test_a_performance_run_that_was_not_judged_keeps_its_recorded_lines`
- [x] Logic: a run with a real finding gets no gate error line (last read) → `tests/test_debt_false_stops.py::test_a_run_with_a_real_finding_gets_no_gate_error`
- [x] Logic: a gate with an unreadable report is a gate error, and its recorded lines stay (last read) → `tests/test_debt_false_stops.py::test_a_failed_gate_with_no_readable_finding_is_a_gate_error`
- [x] Logic: an update under another subject is refused with the subject that it needs (last read) → `tests/test_debt_false_stops.py::test_an_update_under_another_subject_is_refused_with_the_subject_it_needs`
- [x] Regression: a mixed change makes no release lookup in the debt judge, and a pure update still stops on a network error (brief, #1065) → `tests/test_debt_false_stops.py::test_a_mixed_change_asks_for_no_release_in_the_debt_judge`; fixed file `.hooks/debt_change.py`
- [x] Logic: a mixed change asks for no release in `update.check_scaffold_update`, already fixed by `f01b0e825` (#1065) → `tests/test_update_proof.py::test_a_mixed_change_asks_for_no_release`
- [x] Regression: the two debt lines name the base commit by its short ID and the count of its record (brief, finding 8; #1846) → `tests/test_debt_false_stops.py::test_the_debt_lines_name_the_base_commit_and_its_count`; fixed files `.hooks/debt_schedule.py`, `.hooks/debt.py`
- [x] Regression: a release that carries uncounted hotfixes or bumps of the shipping base counts no pull request (second independent review) → `tests/test_debt_false_stops.py::test_a_release_that_carries_uncounted_changes_counts_no_pr`; fixed files `.hooks/debt_schedule.py`, `.hooks/debt_change.py`
- [x] Regression: the push run of a hotfix that landed on the default branch beside another shipping base counts no pull request (second independent review) → `tests/test_debt_false_stops.py::test_the_push_run_of_a_hotfix_that_landed_beside_develop_counts_no_pr`; fixed file `.hooks/plan_hotfix.py`
- [x] Logic: a release with work of its own is counted (second independent review) → `tests/test_debt_false_stops.py::test_a_release_with_work_of_its_own_is_counted`
- [x] Logic: a run for the shipping base still counts its pull request (second independent review) → `tests/test_debt_false_stops.py::test_a_run_for_the_integration_branch_still_counts_its_pr`
- [x] Logic: a release with a grown line or a raised schedule is refused (second independent review) → `tests/test_debt_false_stops.py::test_a_release_with_more_debt_than_its_base_is_refused`
- [x] Logic: a valid hotfix that raises a schedule is refused (second independent review) → `tests/test_debt_false_stops.py::test_a_valid_hotfix_that_raises_a_schedule_is_refused`

## Baseline + execution

Result: Passed
Evidence: On the code of `trial-join`, the new test file gives 17 failed and 14 passed: each Regression test is red, and the rows that must stay as on the base pass. That file then also held the cases of #1467, which left with the change. The push run of a landed hotfix gave 3 failed on the code before its fix, and the cases that must stay counted passed.
Execution: One builder. Order: this plan, all red tests, the move, then one fix commit for each fault.

## Risks + recovery

- Existing tests: one expected value changes, by the ruling on #1778: `test_the_debt_judge_does_not_count_the_lines_of_a_stopped_scan` in `tests/test_semgrep_rescan.py`. Old: the judge prints "findings beyond hard-eng.debt.json" and the lines of the stopped scan. New: the judge prints nothing. The old value held the reported fault as right. The gate still fails.
- Existing tests: some fixtures change their input, by the ruling on #1065. They put a file that setup writes into a commit that has not the subject of an update commit, and expected a pure update. The commit now has the subject `Update Hard Eng to ...`, as a real update writes it. No expected value changes there, and they pass on the base too. They are `test_only_the_files_the_verified_update_wrote_read_as_the_update_alone` (setup case), `test_a_sole_update_that_changes_a_gate_entry_keeps_its_new_lines_for_ci` and `test_ci_refuses_a_waiting_mark_of_an_update_that_changed_a_gate_until_adopt_update_records_it`, and the update fixtures of `tests/test_debt_layouts.py` (`tests/test_failure_recap.py` uses it too), `tests/test_native_reports.py`, `tests/test_send_limits.py` and `tests/test_update_biome.py`.
- Callers: `judge`, `record`, `recorded_gates`, `require_shrink`, `first_record_kind` and `schedule_problems` have test callers. All 91 test files that name a changed module ran.
- Cost: a hook whose run and record hold no line beyond the compared record starts no process, reads no file and imports no module more than the base. The hotfix verdict is read when the record does not count the pull request. The base sentence is read in each `adopt` and when too many lines stay.
- A first `adopt` now refuses a scanner that failed and left no report. The base recorded the lines of the crash as old findings.
- Stricter by the ruling on #1065: a person's own commit on an update branch that changes a setup file makes the change mixed, also when the text is exactly what setup writes. A first record beside it is then refused. `check_scaffold_update` already judges it so.
- An update that lands under another subject, as a squash title with a prefix, is refused when it adds lines or a first record, because only the subject tells the update from a person's own commit. The refusal names the subject that it needs.
- Limit: one push that lands two hotfixes is judged as one change, so together they must keep the size cap and the named files; else the push run counts a pull request.
- Limit: a branch that removes a landed hotfix plan and adds a valid new one is counted. A new hotfix whose `Hotfix:` line is the same as one at the branch point is counted too; its author names the new place or date in the line.
- Limit: a copy of a landed hotfix plan with a new `Hotfix:` line reads as a new hotfix. The quote is the author's statement, and the check cannot prove that a person said it.
- Limit: a hotfix with `Follow-up: None` counts no pull request, and no later one carries its tenth. #1339 gives the exemption to each valid hotfix.
- Limit: one push that lands a hotfix and a plain pull request together is judged as one change. When the plain work stays in the named files and under the cap, the push run counts nothing; each pull request was judged alone before.
- Limit: a gate that cannot run on this machine keeps its recorded lines, also when the finding is fixed. `adopt` must then run where the gate can run; the "Gate error" line says so.
- Limit: a branch that adds back a landed hotfix plan which the default branch deleted reads as a new hotfix.
- Limit: two valid hotfixes in separate commits of one branch are counted, because the second plan reads as work stacked on the first, as on the base.
- Limit: a release that carries an update with new recorded lines and then only uncounted pull requests is still refused, because its record grew.
- Limit: after a squash or a merge that joined two edits of one file, the push run cannot tell the release from work of its own when the shipping base changed those files again, or when both branches had changed the file. It then counts a pull request. The run of the release pull request itself knows its head.
- Limit: a local check, which names no target branch, takes the default branch as the target. When that is the shipping base, a local check of a release counts a pull request; CI knows the target.
- Limit: in a mixed change whose gate lines grew, the check that asks which gates the release changed still reads the release. Its answer decides the verdict, and a network error there does not stop the check.
- Limit: a hotfix that fixes a recorded finding changes `hard-eng.debt.json`, so its plan must name that file, as on the base.
- Limit: a gate of another tool that stopped at its limit and printed lines is compared as on the base.
- Boundary: nothing outside the project is read or written.
- Recovery: revert the fix commits. The form of the record does not change.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On the final code, against `origin/develop` 5b263c2ec: the static and quick checks pass. The red proof is red for each of the 6 Regression rows, and `check_regressions` in the form that CI runs proves all 6. The changed test files pass. `hook_work.py` finds no more imports, file opens, process starts or regex compiles than the base. On the develop of the night before, 60ac003be, the test files that name a changed module gave 3,579 passed and 15 failed; the same 15 fail on plain develop on this machine: one of `tests/test_gate_speed.py`, one of `tests/test_release_deploys.py` and 13 of `tests/test_update_run_cost.py`. The rest shard passed there but for `source-freshness`, which got HTTP 403 from the registry on this machine.
Repairs: each test of the two reviews was red before its fix. For the second independent review, 18 cases of the two release tests were red before the fix, and the near misses are refused after it. One expected value of this branch's own test was wrong and changed: the heading for a finding that only the report holds gives 1, the number in the record, and not 0.
Judged agent case: Claude, a new Sonnet session that got only the rule text, judged by a new Opus session against a fixed list. The old text gave 1 of 4 points and the new text 4 of 4; the last wording gave 4 of 4 again.
Codex: not tested. The maintainer decided on 24 December 2026 that changed rule text needs the Claude case only.
Owed: the review through `challenge`, and CI with the whole test suite.
E2E: N/A — no user journey; the tests run the judge and `adopt` on real Git repositories.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — none.
Retro: The first caller run found fixtures and one expectation that the plan had not named, because the plan listed callers by name and did not run them. The first end check found the rule file 11 bytes over its size limit, and one type error in the new test file. The existing checks caught all of them, so no new rule is needed. The second read then found four faults that the first tests did not hold: each was a row of a table that the plan had not written. The independent review found the same class again for renamed files, in joins, merges and waiting records, so that part left this batch. The next plan for #1467 first lists each place that compares two records.

Delivery target: Merge
Delivery: Pending — the CI run of the pull request.
