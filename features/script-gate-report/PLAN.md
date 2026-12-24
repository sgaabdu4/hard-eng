# A gate behind a package script records from Fallow's report

Status: Ready

## Outcome + scope

A gate whose package script runs Fallow gets the native report that a direct Fallow gate gets, so its old findings come from the report, and the debt record is no longer read for switch-offs. Non-goals: no change to a project's scripts, no new accepted command form, no change to how old findings are counted.
Journeys: N/A — Hard Eng has no app screens; the change is inside setup and two checks.

## Sources + coverage

Sources: issue #1826, read in full
Reviewer: N/A — one short source.
Deliverables: None

- A gate that reaches Fallow through a package script records from the report: In scope — A gate behind a package script gets the report of a direct gate
- npm, pnpm, yarn, bun, `run` or not, a script that calls another script, a script with `&&`: In scope — Each form of gate command and package script has one result
- What cannot be resolved safely keeps today's way: In scope — Each form of gate command and package script has one result
- A suppression in `hard-eng.debt.json` is not read, since that file only repeats tool output: In scope — A hint that the debt record quotes passes
- No real switch-off can hide in that file: In scope — A file at that path that holds more than the record is read
- Every other rule that protects that file stays: In scope — Every other rule still reads the debt record
- The next update replaces the recorded text lines: In scope — An update replaces the recorded text lines with report lines
- A test with a gate behind a package script and one unused type: In scope — An update replaces the recorded text lines with report lines

## Repository context

Owners: `.hooks/project_setup.py` (`strict_scanner_flags` gave only a direct gate its report, #1332), `.hooks/fallow_report.py` (`add_fallow_report`), `.hooks/command_words.py` (`direct`, the resolver of each gate that runs a judged tool), `.hooks/fallow_settings.py` (`without_coverage`), `.hooks/whole_project.py` and `.hooks/comments.py` (the two readers of switch-off marks).
Same cause: #1332 gave a direct Fallow gate its report and left out a gate behind a package script; it helped the direct gates only. Searched `.hooks/` and `setup.py` for `add_fallow_report`, `native_scanner_command(` and `["bun", "run"]`: the gate run already resolves the script (`managed_scanner_command`), so only setup and update and the coverage-free run of `--static` miss it. Searched for readers of switch-off marks: the changed-line scan and the whole-project scan, both fixed here.
Single source: "which script runs one Fallow command" is decided by `direct` in `.hooks/command_words.py`, and "which flags a report needs" by `add_fallow_report`; both are reused and not copied. "Which files HE-NO-SWITCH-OFF reads" gets one owner, `switch_off_names`, for both scans. The shape of the record stays owned by `parse` in `.hooks/debt.py`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "the owner gave full authority for this backlog on 23 Dec 2026" (the coordinator's builder brief).

Gate command and script, one result for each (the first row that fits decides):

| Gate command | Script or its flags | Result |
| --- | --- | --- |
| direct Fallow | any | as before (#1332) |
| any that has a report | any | unchanged |
| `npm`, `pnpm` or `yarn`, `run` or not | runs Fallow | unchanged; the check already asks for `bun run` |
| `bun run <script>` or `bun <script>` | calls another script, holds `&&`, `;` or a pipe, or has a `pre` or `post` script | unchanged; the check already refuses it |
| same | starts Fallow another way (`uv run`, `uvx`, a wrapper program) or runs no Fallow | unchanged |
| same | Fallow with a subcommand or a path | unchanged |
| same | `--format` other than `json` | unchanged: a second `--format` makes Fallow stop |
| same | report path outside the package, or the report file of another gate | unchanged |
| same | one `fallow`, `bunx fallow@<pin>` or `bun x fallow@<pin>` command | the gate gets the report |

A gate that gets the report keeps its script. It gets `--format json` unless the script has it, and `--output-file` unless the script names one, after its own words.

- Decision: the debt record is left out only while it is a regular file that holds the record's own fields and values and no key twice. A file with anything more is read as before. No tool setting can be written in the record's fields.
- Decision: the other rules (secrets, size, debt shrink) keep reading the file.

## Acceptance + steps

- [ ] Regression: A gate behind a package script gets the report of a direct gate, and An update replaces the recorded text lines with report lines: one unused type is recorded once, with no hint line, and the CI judge accepts the record → `tests/test_script_gate_report.py::test_an_update_moves_a_script_gate_text_record_to_the_report_lines`. The fix changes `.hooks/script_reports.py`, `.hooks/project_setup.py` and `setup.py`.
- [ ] Logic: Each form of gate command and package script has one result → `tests/test_script_gate_report.py::test_each_gate_command_and_script_has_one_result`
- [ ] Logic: `--static` and the preview still run a scripted gate with a report, as one Fallow command → `tests/test_script_gate_report.py::test_static_runs_a_scripted_gate_as_one_fallow_command`
- [ ] Regression: A hint that the debt record quotes passes, in the changed-line scan and in the whole-project scan → `tests/test_script_gate_report.py::test_the_debt_record_may_quote_a_suppression_hint`. The fix changes `.hooks/generated_marks.py`, `.hooks/debt.py`, `.hooks/comments.py` and `.hooks/whole_project.py`.
- [ ] Logic: A file at that path that holds more than the record is read, and Every other rule still reads the debt record → `tests/test_script_gate_report.py::test_a_debt_file_that_holds_more_than_the_record_is_read`

## Baseline + execution

Result: Passed
Evidence: on `4707ee6db`, `pytest tests/test_native_reports.py tests/test_boundary_gate.py tests/test_fallow_preview.py` passed, 40 tests.
Execution: One builder. Order: this plan, then for each fault its failing test and its fix, then the rule text. Code review runs through `challenge`, started by the coordinator.

## Risks + recovery

- Risk: a scripted gate now is judged from its report, as a direct gate is, so a scan note or a raised health limit that exit status hid can fail it. The next check names it.
- Risk: the gate now reads coverage, so it waits for the tests gate, as a direct gate does.
- Limit: a script with its own `--format` that is not `json`, or a wrapper that starts Fallow itself, keeps its text record.
- Recovery: revert the fix commits; the next update writes the old gate entry back only by hand.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: not run yet.
E2E: N/A — a check and a setup step with no user journey.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: Pending.

Delivery target: Merge
Delivery: Pending — required remote proof.
