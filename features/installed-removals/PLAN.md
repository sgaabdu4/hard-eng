# An update's removed lines are not symbols that the project removed

Status: Complete

## Outcome + scope

HE-LIVING-DOCS takes a removed CLI flag, exported symbol or config key only from lines that the project removed, not lines that an update took out of files that Hard Eng installed or that the verified update wrote. Non-goals: the removed-name rule for deleted paths, the other doc checks, and which words in a doc count.
Journeys: N/A — Hard Eng has no app screens; the change is inside one check.

## Sources + coverage

Sources: issue #1824, read in full
Reviewer: A second reader, who did not build this, read the sources, this plan and the rule text. Found: the first rule hid a removal by hand in an installed file (with no update, before or after the update commit), in a file that only a newer record lists, on a first install, and after the record was made unreadable. Repaired: the record of the base decides and only the update's own commit is left out. The rule text now says so and gives the facts that the first text dropped.
Deliverables: None

- "Lines removed from files that Hard Eng owns, or that the update wrote, give no removed symbols for the project's docs.": In scope — A skill file that an update drops and a key that an update removes from a generated workflow give no finding
- "A symbol that the project itself removes is still found.": In scope — A symbol that the project removes is found beside an update
- "A test with an update that drops a skill file with a common word as a key, and a README that uses this word in a path.": In scope — A skill file that an update drops and a key that an update removes from a generated workflow give no finding

## Repository context

Owners: `removed_symbol_hits` in `.hooks/doc_symbols.py`; its caller chain `.hooks/whole_project.py` and `.hooks/doc_checks.py`, which must pass the base.
Same cause: the check got all removed lines of the branch. Searched `.hooks/` for readers of removed lines: the other readers judge added lines against removed ones, or comments, and give no doc finding.
Single source: two existing owners, and no new list. The install record, read by `scan_exclusions` in `.hooks/project_files.py`, lists the scaffold files; all are below `.hooks/`, `.agents/` and `.claude/`. It does not list generated files such as workflows. `update_wrote` in `.hooks/update.py` proves which other files a verified update wrote. The `UNOWNED` folders are not used: in Hard Eng's own repository they hold the project's source.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner gave full authority for this backlog on 23 December 2026.

The rule is closed. The facts are about the file that held the removed line; for a renamed file, its old path. An update is a commit that changes the install record, or such a change that waits in the checkout.

| Facts | The removed line |
| --- | --- |
| No install record at the base, or one that cannot be read | counts |
| No update in the branch, and no proven repair | counts |
| The base record lists the file; the update took the line out | does not count |
| The base record lists the file; another commit or edit took the line out | counts |
| Not listed; the update is proven to have written the file exactly and took the line out | does not count |
| Not listed; proven, and another commit took the line out | counts |
| Not listed; a proven repair at the same revision wrote the file | does not count |
| Not listed; not proven, or a file that the project also edited | counts |

- Decision: only the record of the base is read. A removed line stood in a file of the base, so a newer record cannot claim it.
- Decision: the update proof runs only when a finding is left after the record, and only for paths that setup may write.
- Decision: each file is proven by itself, so a project's own file in an installed folder does not void the proof of another file.

## Acceptance + steps

- [x] Regression: an update failed HE-LIVING-DOCS for a key of a skill file that it dropped → `tests/test_doc_symbols_update.py::test_a_skill_file_that_an_update_drops_gives_no_removed_symbol`. The fix changes `.hooks/doc_symbols.py`, `.hooks/project_files.py`, `.hooks/doc_checks.py`, `.hooks/whole_project.py`.
- [x] Logic: A skill file that an update drops and a key that an update removes from a generated workflow give no finding → `tests/test_doc_symbols_update.py::test_a_key_that_a_verified_update_removes_from_a_workflow_is_no_removed_symbol`
- [x] Logic: A symbol that the project removes is found beside an update → `tests/test_doc_symbols_update.py::test_a_symbol_that_the_project_removes_is_found_beside_a_dropped_skill_file`
- [x] Logic: With no install record, a symbol removed from `.hooks/` or `.agents/` is found, as before → `tests/test_doc_symbols_update.py::test_without_an_install_record_the_hook_folders_hold_the_project_source`
- [x] Logic: A key that an unproven update removes from a workflow is found, as before → `tests/test_doc_symbols_update.py::test_a_key_that_a_verified_update_removes_from_a_workflow_is_no_removed_symbol`
- [x] Logic: A record at the base that cannot be read lists nothing → `tests/test_doc_symbols_update.py::test_a_record_at_the_base_that_is_no_json_leaves_the_finding`
- [x] Logic: A removal by hand in an installed file is found with no update, before it and after it, on a first install and beside a changed or broken record → `tests/test_doc_symbols_update.py::test_a_removal_by_hand_is_found_in_an_installed_file`
- [x] Logic: A line that the project took out of a generated workflow before the update is found → `tests/test_doc_symbols_update.py::test_a_line_that_the_project_took_out_of_a_workflow_before_the_update_is_found`
- [x] Logic: Two updates in a branch and a later edit that removes no symbol give no finding → `tests/test_doc_symbols_update.py::test_two_updates_and_a_later_edit_give_no_removed_symbol`
- [x] The rule text says which lines do not count → HE-LIVING-DOCS
- [x] Logic: an agent case reads the update line of the rule text and leaves the answer to the judge (`update-removed-lines`) → `tests/test_agent_doc_cases.py::test_a_look_rule_answer_that_read_its_rule_is_left_to_the_judge`

## Baseline + execution

Result: Passed
Evidence: `pytest tests/test_doc_symbols.py tests/test_doc_checks.py` on `4707ee6db`: 39 passed, 1 failed. The failed test expects the words of another Git version and uses no code of this change.
Execution: One builder. Order: this plan, the failing tests, the fix.

## Risks + recovery

- Risk: a project symbol is lost. Only lines that an update took out of a listed or proven file are left out.
- Limit: a removal by hand in the same commit as the update, or beside an update that waits uncommitted, in a listed file gives no symbol.
- Limit: a hand edit that changes a line of an installed file but keeps its key there gives a finding, as before: the rule does not search listed files for what remains.
- Limit: an old record with no file list counts all of `.hooks/` as installed.
- Limit: a first install has no record at the base, so every removed line counts, as before.
- Limit: without a network the update cannot be proven, and a generated file gives symbols as before.
- Recovery: revert the fix commit; no state is stored.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: Each first test ran on its test commit: five of six failed at first, and all seven cases of the second reader failed before the second fix. After it, the 18 test files that call a changed function and the new file ran: 789 passed, and 1 failed test is the baseline one. `check --static` and `--quick` passed. `check --shard rest` failed only in `source-freshness` (HTTP 403 from this machine), after a rule line of more than 600 characters was split. The order proof shows the regression test red on the test commit. With no named symbol, base and head start the same 9 processes and make no network call.
Hook cost: `hook_work.py` on 24 Dec 2026, all five hook entries: no more imports, file opens, process starts or pattern compiles than `origin/develop`, and the CPU time is inside the control band.
Rule text case, an extra one beside the judged case above or below: on 24 Dec 2026 a new Claude agent got only the reference text and four questions, one agent the old text and another the new text. Another new Claude agent graded the replies with a rubric and was not told which text each one had. Old text 2 of 4 points, new text 4 of 4. The questions ask about the behaviour that this change adds. One run for each text. Codex case: not run, so Codex is not tested. The owner decided on 24 Dec 2026: "No, test with Claude only".
Not run: an installed project.
Judged case, 24 Dec 2026, on a machine with a signed-in Claude: `python tests/agent_checks.py --client claude --judge --judge-agent claude --case update-removed-lines` printed `PASS     update-removed-lines #1    agent and judge are both claude`. 
E2E: N/A — a check with no user journey.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: The doc rule read the removed lines of a Hard Eng update as removals of the project → `tests/test_doc_symbols_update.py::test_a_skill_file_that_an_update_drops_gives_no_removed_symbol`. The changed rule text is part of this change.

Delivery target: Merge
Delivery: Pending — required remote proof.
