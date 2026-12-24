# An update's removed lines are not symbols that the project removed

Status: Ready

## Outcome + scope

HE-LIVING-DOCS takes a removed CLI flag, exported symbol or config key only from lines that the project removed, not from files that Hard Eng installed or that a verified update wrote. Non-goals: the removed-name rule for deleted paths, the other doc checks, and which words in a doc count.
Journeys: N/A — Hard Eng has no app screens; the change is inside one check.

## Sources + coverage

Sources: issue #1824, read in full
Reviewer: N/A — one short source.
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

The rule is closed. The facts are about the file that held the removed line; for a renamed file, its old path.

| Facts | The removed line |
| --- | --- |
| No install record at the head or at the base | counts |
| A record at the head or at the base lists the file | does not count |
| Not listed; a verified update of this branch wrote the file exactly | does not count |
| Not listed; no update, an update that is not proven, or a file that the project also edited | counts |

- Decision: the record of the base is read too, because a file that the update dropped is in no newer record.
- Decision: the update proof runs only when a finding is left after the records, and only for paths that setup may write.

## Acceptance + steps

- [ ] Regression: an update failed HE-LIVING-DOCS for a key of a skill file that it dropped → `tests/test_doc_symbols_update.py::test_a_skill_file_that_an_update_drops_gives_no_removed_symbol`. The fix changes `.hooks/doc_symbols.py`, `.hooks/project_files.py`, `.hooks/doc_checks.py`, `.hooks/whole_project.py`.
- [ ] Logic: A skill file that an update drops and a key that an update removes from a generated workflow give no finding → `tests/test_doc_symbols_update.py::test_a_key_that_a_verified_update_removes_from_a_workflow_is_no_removed_symbol`
- [ ] Logic: A symbol that the project removes is found beside an update → `tests/test_doc_symbols_update.py::test_a_symbol_that_the_project_removes_is_found_beside_a_dropped_skill_file`
- [ ] Logic: With no install record, a symbol removed from `.hooks/` or `.agents/` is found, as before → `tests/test_doc_symbols_update.py::test_without_an_install_record_the_hook_folders_hold_the_project_source`
- [ ] Logic: A key that an unproven update removes from a workflow is found, as before → `tests/test_doc_symbols_update.py::test_a_key_that_a_verified_update_removes_from_a_workflow_is_no_removed_symbol`
- [ ] The rule text says which lines do not count → HE-LIVING-DOCS

## Baseline + execution

Result: Passed
Evidence: `pytest tests/test_doc_symbols.py tests/test_doc_checks.py` on `4707ee6db`: 39 passed, 1 failed. The failed test expects the words of another Git version and uses no code of this change.
Execution: One builder. Order: this plan, the failing tests, the fix.

## Risks + recovery

- Risk: a project symbol is lost. Only a file that a record lists, or that the proof matches exactly, is left out.
- Limit: a line that the project added to an installed file and then removed gives no symbol.
- Limit: an old record with no file list counts all of `.hooks/` as installed.
- Limit: the first install has no revision at the base, so only the listed files are left out.
- Limit: without a network the update cannot be proven, and a generated file gives symbols as before.
- Recovery: revert the fix commit; no state is stored.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Pending.
E2E: N/A — a check with no user journey.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: Pending.

Delivery target: Merge
Delivery: Pending — required remote proof.
