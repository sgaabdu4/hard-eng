# A failing tests gate no longer leaves an update's record unable to agree with its check

Status: Ready

## Outcome + scope

When a failing tests gate blocks a coverage reader during an update, the record and the update pull request check derive the same lines for that gate, and the recording step names it; non-goals are any change of a gate's verdict, of the tests rule, of the Fallow report reader, or of an ordinary pull request's record.
Journeys: N/A — no screen changes; a developer runs the update and reads the check in a terminal.

## Sources + coverage

Sources: Issue #1825, read in full
Reviewer: N/A — one short source, read with the request. The builder rules allow no subagent, so no second reader ran.
Deliverables: None

- "Either the record takes the lines of the preview when the gate is blocked, so record and check agree": In scope — an update record with a failing tests gate takes the preview's findings that need no coverage, and the check derives the same
- "or the message names the failing tests gate as the cause and does not advise a command that changes nothing": In scope — where the command would change no line, the check names the failing tests gate and prints no command
- "The recording step says which gates were blocked, so their findings are missing": In scope — the recording step prints one line for each blocked gate, in each case
- "A test for an update with a failing tests gate and old dead-code findings": In scope — an update record with a failing tests gate takes the preview's findings that need no coverage, and the check derives the same
- Task, "Find first why the check runs `dead-code-duplicates-preview` and the recording does not, and write it in the plan": In scope — the plan states why the check runs the preview and the recording does not
- Task, "a later update, with passing tests, replaces those lines by the full gate's lines": In scope — a later update with passing tests replaces the preview's lines with the full gate's lines
- Task, "a person cannot use a failing test to add new findings as old ones: only the findings that exist at the update's base count, as for each other gate": In scope — a failing tests gate records no line that a passing run would not record, and a line added by hand is refused
- Task, "stay out of that file" (the Fallow report reader): In scope — no line of `.hooks/fallow_report.py` changes
- Outside an update, `adopt` with a failing tests gate drops the recorded lines of a blocked gate, found while reading: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)

## Repository context

Owners: `.hooks/debt.py` `settled_run`, `derived` and `record` run the gates and write the record; `.hooks/debt_update.py` `judge_update` derives the record again for the check; `.hooks/fallow_settings.py` `run_preview` runs the preview that `.hooks/gate_schedule.py` `start` asks for.

Cause, measured with a made-up project on `4707ee6db`:

- `run_preview` returns early when no root is named. Only the check names one (`gate_runner.before_gates`), so `adopt` runs no preview.
- Also, a preview's output is kept under the name `<gate>-preview` and no record reads it, so the record of a blocked gate gets no line at all.
- The check's lines are not the preview's. After the check's own run, `debt_update.unrun` leaves out the tests gate that already ran. So the judge's run does not block the reader: it runs the full gate on whatever coverage the failed tests left. Its lines are then "lacking" in the record.
- `adopt --update` runs the tests and the reader in one run, blocks the reader again and writes the same record.

Same cause: the same early return and the same unread preview hold for each Fallow gate, and a `dart-decimate` reader has no preview; all are covered by one record of blocked gates. The older work that added the preview (#1048) printed it only and is unchanged in what it prints.
Single source: which gate is blocked stays with `gate_schedule.blocked_by`; the preview stays with `fallow_settings`; what a blocked gate gives to a record is written once, in the new `.hooks/debt_blocked.py`, for `adopt` and for the judge.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner gave full authority for this backlog on 23 Dec 2026; local commits on this branch, no push.

## Acceptance + steps

What a blocked gate gives to the record. Facts: whether `adopt` records an update; whether the preview ran and its report can be read; whether a line is a complexity finding, whose text holds coverage values that a preview only estimates.

| Records an update | Preview report | Findings that need no coverage | Complexity findings |
| --- | --- | --- | --- |
| Yes | Read | the preview's lines | the record's own lines, kept |
| Yes | None, or not read | the record's own lines, kept | the record's own lines, kept |
| No | Any | as before: none | as before: none |

The check's judge uses the same table, with the base record's lines as the kept ones.

What the check says when the update's record and its own derivation differ:

| Difference | `adopt --update` would change a line of the record | Message |
| --- | --- | --- |
| No blocked gate differs | Yes | as before, with the command |
| A blocked gate differs | Yes | as before, with the command |
| A blocked gate differs | No | names the gate and the failed tests gate; no command |

What the recording step prints, one line for each blocked gate:

| Records an update | Preview report | Line says |
| --- | --- | --- |
| Yes | Read | the gate did not run in full; the file takes its findings that need no coverage and lacks its new complexity findings |
| Yes | None, or not read | the gate did not run; the file lacks its new findings and keeps its recorded lines |
| No | Any | the gate did not run; its findings are missing from the file |

- [ ] Regression: an update record with a failing tests gate takes the preview's findings that need no coverage, and the check derives the same → `tests/test_debt_blocked_gate.py::test_an_update_record_with_a_failing_tests_gate_is_the_one_its_check_derives`
- [ ] Logic: the recording step prints one line for each blocked gate, in each case → `tests/test_debt_blocked_gate.py::test_the_recording_step_names_each_blocked_gate`
- [ ] Logic: where the command would change no line, the check names the failing tests gate and prints no command → `tests/test_debt_blocked_gate.py::test_the_check_names_the_failed_tests_gate_where_adopt_would_change_nothing`
- [ ] Logic: a later update with passing tests replaces the preview's lines with the full gate's lines → `tests/test_debt_blocked_gate.py::test_a_later_update_with_passing_tests_records_the_full_gate`
- [ ] Logic: a failing tests gate records no line that a passing run would not record, and a line added by hand is refused → `tests/test_debt_blocked_gate.py::test_a_failing_tests_gate_adds_no_line_that_a_passing_run_would_not`
- [ ] Logic: a gate with no preview keeps its recorded lines in an update, and the check agrees → `tests/test_debt_blocked_gate.py::test_a_reader_with_no_preview_keeps_its_recorded_lines`
- [ ] Logic: the plan states why the check runs the preview and the recording does not → N/A — Repository context, Cause; no test proves a sentence of a plan.
- [ ] Logic: no line of `.hooks/fallow_report.py` changes → N/A — the diff of the branch shows it.

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --quick --plan-stage Draft` exited 0 on clean `4707ee6db`; with no change it ran the secret scan only. The full repository checks run at the end.
Execution: One builder. One slice: a failing test first, then the record, the message and the printed lines.

## Risks + recovery

- A preview reads no coverage, so it can find no line that the full gate would not find among dead code and copied code. A failing test therefore adds nothing a passing run would not record.
- Complexity findings that a release newly reports are not recorded while tests fail. After the tests pass, the check asks for `adopt --update`, which then records them.
- The judge no longer counts the lines of its full run for a gate that the check's own run blocked. The check still fails, because the tests gate failed.
- A later update that does not change the gate keeps the preview's lines.
- Revert the fix commit to restore the base.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Pending.
E2E: N/A — no user journey changes; the tests run `adopt` and the check on a real git project.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — no model calls.

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the pull request and runs the ship stages.
