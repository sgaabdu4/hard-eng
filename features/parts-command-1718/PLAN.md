# `parts`: from a job in plain words to the templates and parts that exist (#1718, part 6, first point)

Status: Complete

## Outcome + scope

`python3 .hooks/hard-eng.py parts "<job in plain words>"` prints the library parts that fit the job, best first, and the templates, each with its use line and variants. It works with no network and no model. The planning skill names the command. Non-goals: pictures of parts, a plan check that reads the output, and each row marked Later.
Journeys: N/A — an agent runs a command. No screen or message flow.

## Sources + coverage

Sources: issue #1718 with its three comments, read in full; the coordinator's batch note, read in full; the shared builder rules of the coordinator, read in full; the coordinator's task message of 24 Dec 2026, read in full; the plan and the code of slice 2 on its own branch, read in full
Reviewer: On 24 Dec 2026 a second agent, which did not build this branch, read the issue, the batch note and this plan, and then ran inputs of its own against the code. It ran the command with an empty job, a job of small words only, a job in French and in Japanese, a job that starts with a dash, a library with no file, no settings and broken settings. It found no fault.
Deliverables: None

- Part 6, "returns the best templates and parts, with use lines, variants": In scope — The output holds the parts best first and the templates, with the use line, the variants and the file
- Part 6, "It works with no network and no model.": In scope — The command runs with no network and no model
- Acceptance, "`parts "confirm a delete"` returns the dialog part before any other part, offline.": In scope — The words confirm a delete give the dialog part before any other part
- Task message, "one short line in he-plan that names the command": In scope — The planning skill names the command
- Part 6, "and pictures": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 24 Dec 2026: "Each other part of #1718 stays an open row with a reason." Why it is open: part 5 makes the pictures of parts, and it is not built.
- Part 6, the plan records the template, the parts and the states: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 24 Dec 2026: "Each other part of #1718 stays an open row with a reason." Why it is open: a check of the plan text needs the state list of part 3. The `Controls:` line holds the parts today.
- Part 6, the block on the board card and the card with an empty line: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 24 Dec 2026: "Each other part of #1718 stays an open row with a reason." Why it is open: it changes the board skill and is a slice of its own.
- Each other part of #1718: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 24 Dec 2026: "Each other part of #1718 stays an open row with a reason." Why it is open: `features/page-template-1718/PLAN.md` holds one row and one reason for each of them.

## Repository context

Owners: `.hooks/deliver.py` holds the commands that run no gates. New owner: `.hooks/ui_parts.py`, which orders the parts for a job. The direct command `cat UI-LIBRARY.md` gives every part with no order, and a library of 200 parts hides the right one.
Same cause: N/A — a new command, not a fix of a fault in code.
Single source: the parts, layers and variants come from `.hooks/ui_library.py` and `.hooks/ui_atomic.py`, and the names of the fixed parts from `CONTROL_ROLES` and `LAYOUT_ROLES`. The list is read from the code and the use lines from `UI-LIBRARY.md`, so a stale file hides no part.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner gave full authority for this backlog on 23 Dec 2026, as the coordinator's builder rules state. The coordinator owns the push, the pull request and the merge.

### Table 1, the points of a part

The words of the job are compared without small words such as `a` and `the`, and without endings such as `s`, `es`, `ed` and `ing`. A closed table in the code ties job words to part names, for example `confirm`, `delete` and `remove` to the confirm dialog.

| Fact | Points |
| --- | --- |
| the table ties a job word to a part that has the name of a fixed part, such as `ConfirmDialog` | 30 |
| the table ties a job word to the last word of the part name, such as `Dialog` | 20 or a little less: the names of one row of the table have an order |
| a job word is in the part name | 3 for each |
| a job word is in the use line | 2 for each |
| a job word is a variant | 1 for each |

A part with 0 points is not printed. Equal points go by name. At most 8 parts are printed, and one line gives the number that is left out.

### Table 2, the output

| Library | Parts that fit | Output | Exit code |
| --- | --- | --- | --- |
| none in the settings | | one line that names the setting | 1 |
| no part in its files | | one line that says so | 1 |
| parts | some | the parts, best first; then the templates | 0 |
| parts | none | one line that says so; then the templates | 0 |
| no template | any | the parts; then one line that says so | 0 |

The templates are always printed, because each page needs one. The one that fits best comes first. At most 8 are printed, and one line gives the number that is left out.

## Acceptance + steps

- [x] Logic: The words confirm a delete give the dialog part before any other part → `tests/test_ui_parts.py::test_confirm_a_delete_gives_the_dialog_first`
- [x] Logic: Each kind of job gives its fixed part first → `tests/test_ui_parts.py::test_each_job_gives_its_part_first`
- [x] Logic: The output holds the parts best first and the templates, with the use line, the variants and the file → `tests/test_ui_parts.py::test_the_output_holds_each_fact`
- [x] Logic: Each other case of the output table prints its own line → `tests/test_ui_parts.py::test_each_other_case_has_its_line`
- [x] Logic: A part that the list does not hold yet is found → `tests/test_ui_parts.py::test_a_part_that_the_list_does_not_hold_yet_is_found`
- [x] Logic: Small words and endings change nothing → `tests/test_ui_parts.py::test_small_words_and_endings_change_nothing`
- [x] Logic: The command runs with no network and no model → `tests/test_ui_parts.py::test_the_command_runs_from_the_command_line`
- [x] Logic: The planning skill names the command → N/A — rule text in `.agents/skills/he-plan/references/ux.md`, the item Shared part first; read the diff. `SKILL.md` has a size limit and 2 characters left.

## Baseline + execution

Result: Passed
Evidence: On the unchanged base, `hard-eng.py parts "confirm a delete"` ends with the message for a command that does not exist.
Execution: One builder. The tests first, then the command, then the one line of rule text.

## Risks + recovery

- The order is a guess from words. A job in words that no table and no use line holds gives no part. The output then says so and names `UI-LIBRARY.md`.
- The table holds English words only.
- Codex case: not run, so Codex is not tested. The owner decided on 24 Dec 2026: "No, test with Claude only". Judged Claude case, 24 Dec 2026, one run each: a new agent answered from the new text, another from the old text, and a third graded both without knowing which was which: 5 of 5 points with the new text, 4 of 5 with the old. The tasks were answered on paper, not in a project, and this is not the run of `tests/agent_checks.py --judge`.
- Recovery: revert the commit of the command and the line of rule text.

## ux_reference

N/A — no visual interface changes.

## Verification

Result: Passed
Evidence: On 24 Dec 2026, `tests/test_ui_parts.py` gives 28 passed. `check --static` and `check --quick` passed.
Red first: the test file cannot load before the module exists, so every row failed. On this repository, which has no shared library, the command prints that `ui_library` is missing and ends with 1.
E2E: N/A — a local command reads source files, no application journey.
Real service: N/A — no outside service is called.
AI calls: N/A — no model call.
Retro: None — a new command with no escaped bug, and the second reader found no fault in it.

Delivery target: Merge
Delivery: Pending — the pull request run and the merge.
