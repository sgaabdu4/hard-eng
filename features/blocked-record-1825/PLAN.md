# A failing tests gate no longer leaves an update's record unable to agree with its check

Status: Complete

## Outcome + scope

When a failing tests gate blocks a coverage reader during an update, the record and the update pull request check derive the same lines for that gate, and the recording step names it; non-goals are any change of a gate's verdict, of the tests rule, of the Fallow report reader, or of an ordinary pull request's record.
Journeys: N/A — no screen changes; a developer runs the update and reads the check in a terminal.

## Sources + coverage

Sources: Issue #1825, read in full
Reviewer: Read by one fresh reader, an agent that did not build it, after the build; it ran probes on the base and on this branch, found three faults and one untrue sentence, and repaired them. No person has read it.
Deliverables: None

- "Either the record takes the lines of the preview when the gate is blocked, so record and check agree": In scope — an update record with a failing tests gate takes the preview's findings that need no coverage, and the check derives the same
- "or the message names the failing tests gate as the cause and does not advise a command that changes nothing": In scope — where the command would change no line, the check names the failing tests gate and prints no command
- Fresh reader, an update with no record file gets a command that `adopt` refuses while the tests fail: In scope — with no record file and a failing tests gate, the check names the gate to fix before the command
- Fresh reader, a blocked gate that the release did not change brings the useless command back: In scope — a blocked gate that the release did not change does not change the message
- Fresh reader, the failing tests gate belongs to a package that the check leaves out: In scope — a check that does not run the failing tests gate derives the same lines as the record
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

A verified update narrows the check to the affected packages, so the check can run a reader without the tests gate that `adopt` ran before it. The judge runs that tests gate itself. When it fails, the judge counts the reader as blocked, by the scheduler's own rule. The full run's lines that need no coverage stand in for the preview; a reader with no preview keeps its recorded lines.

What the check says when the update's record and its own derivation differ:

| Record file | A gate that the update runs is blocked | The command would change a line of a blocked gate, or another line differs | Message |
| --- | --- | --- | --- |
| Any | No | Any | as before, with the command |
| Present | Yes | Yes | as before, with the command |
| Present | Yes | No | names the gate and the failed tests gate; no command |
| None | Yes | Any | says that the command records nothing while the tests gate fails, and to fix it first |

What the recording step prints, one line for each blocked gate:

| Records an update | Preview report | Line says, after "<gate> was blocked because <tests gate> failed." |
| --- | --- | --- |
| Yes | Read | only its findings that need no coverage count; its new complexity findings are missing |
| Yes | None, or not read | its new findings are missing; its recorded lines stay |
| No | Any | its findings are missing |

- [x] Regression: an update record with a failing tests gate takes the preview's findings that need no coverage, and the check derives the same → `tests/test_debt_blocked_gate.py::test_an_update_record_with_a_failing_tests_gate_is_the_one_its_check_derives` and `tests/test_debt_blocked_gate.py::test_a_record_that_lacks_the_preview_lines_gets_them_from_the_printed_command`; the fix changes `.hooks/debt_blocked.py`, `.hooks/debt.py`, `.hooks/debt_update.py`, `.hooks/fallow_settings.py`, `.hooks/gate_schedule.py` and `pyproject.toml`.
- [x] Logic: a check that the release already proved derives the same lines as the record → `tests/test_debt_blocked_gate.py::test_a_check_that_the_release_already_proved_derives_the_same_lines`
- [x] Logic: the recording step prints one line for each blocked gate, in each case → `tests/test_debt_blocked_gate.py::test_the_recording_step_names_each_blocked_gate`
- [x] Logic: where the command would change no line, the check names the failing tests gate and prints no command → `tests/test_debt_blocked_gate.py::test_the_check_names_the_failed_tests_gate_where_adopt_would_change_nothing`
- [x] Logic: with no record file and a failing tests gate, the check names the gate to fix before the command → `tests/test_debt_blocked_gate.py::test_the_check_names_no_command_where_an_update_with_no_record_cannot_adopt`
- [x] Logic: a blocked gate that the release did not change does not change the message → `tests/test_debt_blocked_gate.py::test_a_blocked_gate_that_the_release_did_not_change_brings_no_command_back`
- [x] Logic: a check that does not run the failing tests gate derives the same lines as the record → `tests/test_debt_blocked_gate.py::test_a_check_that_does_not_run_the_failing_tests_gate_derives_the_same_lines`
- [x] Logic: a later update with passing tests replaces the preview's lines with the full gate's lines → `tests/test_debt_blocked_gate.py::test_a_later_update_with_passing_tests_records_the_full_gate`
- [x] Logic: a failing tests gate records no line that a passing run would not record, and a line added by hand is refused → `tests/test_debt_blocked_gate.py::test_a_failing_tests_gate_adds_no_line_that_a_passing_run_would_not`
- [x] Logic: a gate with no preview keeps its recorded lines in an update, and the check agrees → `tests/test_debt_blocked_gate.py::test_a_reader_with_no_preview_keeps_its_recorded_lines`
- [x] Logic: the plan states why the check runs the preview and the recording does not → N/A — Repository context, Cause; no test proves a sentence of a plan.
- [x] Logic: no line of `.hooks/fallow_report.py` changes → N/A — the diff of the branch shows it.

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --quick --plan-stage Draft` exited 0 on clean `4707ee6db`; with no change it ran the secret scan only. The full repository checks run at the end.
Execution: One builder. One slice: a failing test first, then the record, the message and the printed lines.

## Risks + recovery

- A preview reads no coverage, so it can find no line that the full gate would not find among dead code and copied code. A failing test therefore adds nothing a passing run would not record.
- Complexity findings that a release newly reports are not recorded while tests fail. After the tests pass, the check asks for `adopt --update`, which then records them.
- The judge no longer counts the lines of its full run for a gate that the check's own run blocked. The check still fails, because the tests gate failed.
- A CI job that runs one language, or the `rest` job of sharded tests, does not run a failing tests gate that another job owns. When that gate feeds a reader of this job, the check can still ask for `adopt --update` for complexity findings. The recording step names the blocked gate.
- The check still says that the failing tests gate "changed in this release", as before, also when only the gate that reads its coverage changed.
- A later update that does not change the gate keeps the preview's lines.
- Revert the fix commit to restore the base.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: The 15 cases of the new test file fail on the base `6f4e47b32` and pass here. The reader's six cases were red at their test commit, before the fix commit. Then 80 test files that name a changed module or its command, in three runs: 3,485 passed and 4 failed. The same 4 fail on the base: `tests/test_release_deploys.py::test_a_reftable_clone_still_names_its_default_branch` needs a newer Git, `tests/test_swift.py::test_xccov_coverage_fails_for_a_production_file_missing_from_the_report` needs a Swift compiler, and `tests/test_temp_budget.py::test_cleanup_removes_a_read_only_test_folder_and_reports_only_what_went` and `tests/test_gate_speed.py::test_stop_with_nothing_changed_starts_no_more_git_commands_than_before` fail on this machine. `check --base origin/develop` with `--static` and `--quick` passed; in `--shard rest` only `source-freshness` failed, with HTTP 403 from the access limit of the cloud. The red replay of the two regression tests gave `order: None` and `bad: 0`.
Hook cost: `hook_work.py` on 24 Dec 2026, all five hook entries: no more imports, file opens, process starts or pattern compiles than `origin/develop`, and the CPU time is inside the control band.
Not run: an installed project.
E2E: N/A — no user journey changes; the tests run `adopt` and the check on a real git project.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — no model calls.
Retro: The record and the check ran a blocked gate in different ways, and no test had an update with a failing tests gate → `tests/test_debt_blocked_gate.py::test_an_update_record_with_a_failing_tests_gate_is_the_one_its_check_derives`. No rule text.

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the pull request and runs the ship stages.
