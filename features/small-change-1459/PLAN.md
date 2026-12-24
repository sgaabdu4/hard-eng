# Size rule: a rename and a changed label stay small (#1459)

Status: Ready

## Outcome + scope

A change that renames a file with no edit and repoints the import lines of its users, or that changes a label and its test line in the same way, is no longer rated big for that reason. Non-goals: no limit is raised, no picture rule changes, and no move to another folder becomes small.
Journeys: N/A — no person uses a screen here; `check` prints the size line to an agent and a person.

## Sources + coverage

Sources: issue #1459, read in full; the batch plan, section 72, read in full
Reviewer: a second reader still reads this plan and the sources; the coordinator thread does that at the end.
Deliverables: None

- #1459 problem 1, a rename counts as an add and a delete: In scope — a file renamed with no edit, with the import lines of its users repointed, stays small
- #1459 problem 2, a test line replaced in place counts as removed: In scope — a test line replaced in place in the same hunk, which follows a changed text, stays small
- #1459 cost case 1, a one-word label change with its test: In scope — a label change with its test stays small
- #1459 specific care, a lost or weaker assertion stays big: In scope — a removed or weaker test line keeps the change big
- #1459 cost case 2, pictures of a widget that renders the same bytes: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026, batch plan: "The picture question for a renamed widget is #1468."

## Repository context

Owners: `.hooks/change_size.py` (`_verdict`, `_removed_check`: the size verdict); `.hooks/comments.py` (diff form, `import_or_empty`)
Same cause: features of #1211 and #917 let version bumps stay small by reading the content of the change; this change reads content too, for two more forms. No other rule rates size: `challenge`, `push_text`, `ship_scope` and Stop all call `size_verdict`.
Single source: the size verdict has one owner, `change_size.py`. The two new readers live in `.hooks/small_change.py`, which only that owner calls, because `change_size.py` has 32 lines of room. Paths searched for other copies of the rule text: `.hooks`, `.agents`, `docs`, `README.md`; only `README.md` states the criteria.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's handover of 23 Dec 2026 orders the fix of #1459, its review and its merge into `develop`, and says "Decide design questions yourself".
Decision: a rename is small only when an import line of another changed file follows it. A file that no import names is found by its name (a route, a script, a config), so its new name can change what runs.
Decision: the new name is in the same folder with the same suffixes. A move to another folder can change the package, the layer or the route.
Decision: these renames stay big: a test file, a protected path, a generated file, a binary file, a link, a `.config` file, a file below `pages` or `routes`, a name that a tool reads (such as `index`, `page`, `main`, `models`, `conftest`, or a name that starts with `_`, `+` or `.`), and a fourth rename.
Decision: a changed indented import line must stay in its hunk, so it cannot move to another block. An import line with no indent may move in its file, so an import sorter does not make a rename big.
Decision: a Dart `package:` import must keep its package name. Lines are split only where Git splits them, so code after another line break cannot hide in an import line or a test line.
Decision: the batch plan asks that a test line replaced in place does not count, "since the assertion balance guards lost assertions". The balance only counts lines, so `assert total() == 1` to `assert total() >= 0` passes it. So a replaced test line is excused only when nothing but a quoted text differs, and another file of the change, not a test, changes the same text in the same way. A changed number, matcher or title stays big. A text in a comment backs no test line.
Decision: no agent case is added, because no rule text or prompt that an agent reads changes; `README.md` states the criteria for people.

## Acceptance + steps

Cases of the size rule. Each test is in `tests/test_small_change.py`.

| Case | Size | Test |
| --- | --- | --- |
| Pure rename, no import line follows it | big | `test_a_pure_rename_that_no_import_follows_stays_big` |
| Rename with the import lines of its users | small | `test_a_rename_with_the_import_lines_of_its_users_is_small` |
| Rename with an edit | big | `test_a_rename_with_more_than_the_rename_stays_big` |
| Test line replaced in place in the same hunk, following a changed text | small | `test_a_test_line_that_follows_a_changed_text_is_small` |
| Assertion removed or weakened | big | `test_a_removed_or_weaker_assertion_stays_big` |
| Label change with its test | small | `test_a_changed_label_with_its_test_is_small` |
| Binary or generated file renamed | big | `test_a_renamed_binary_or_generated_file_stays_big` |
| New code after a line break on an import line | big | `test_code_after_a_line_break_on_an_import_line_stays_big` |
| Indented import moved to another block | big | `test_an_indented_import_that_moves_to_another_block_stays_big` |
| Text changed only in a comment, with its test line | big | `test_a_text_that_only_a_comment_changes_stays_big` |

- [ ] Regression: a file renamed with no edit, with the import lines of its users repointed, stays small → `tests/test_small_change.py::test_a_rename_with_the_import_lines_of_its_users_is_small`; fixed files `.hooks/change_size.py` and `.hooks/small_change.py`
- [ ] Logic: a pure rename that no import line follows stays big → `tests/test_small_change.py::test_a_pure_rename_that_no_import_follows_stays_big`
- [ ] Logic: a move, or a rename of a file of a kind in the third Decision, stays big → `tests/test_small_change.py::test_a_rename_that_can_change_what_runs_stays_big`
- [ ] Logic: a rename with an edit, a new file, a deleted file, a new mode or a link stays big → `tests/test_small_change.py::test_a_rename_with_more_than_the_rename_stays_big`
- [ ] Logic: a document renamed to code stays big → `tests/test_small_change.py::test_a_document_renamed_to_code_stays_big`
- [ ] Logic: three renames stay small and four stay big → `tests/test_small_change.py::test_more_than_three_renames_stay_big`
- [ ] Logic: an import line that changes more than the module name keeps the change big → `tests/test_small_change.py::test_an_import_line_that_does_more_than_follow_the_rename_counts`
- [ ] Logic: a bare Python import does not follow a module in another folder → `tests/test_small_change.py::test_a_bare_import_of_a_module_in_another_folder_does_not_follow`
- [ ] Logic: an import that changes to another package keeps the change big → `tests/test_small_change.py::test_an_import_of_another_package_does_not_follow`
- [ ] Logic: code after a carriage return or a line separator keeps the change big → `tests/test_small_change.py::test_code_after_a_line_break_on_an_import_line_stays_big`
- [ ] Logic: an indented import that moves to another block keeps the change big → `tests/test_small_change.py::test_an_indented_import_that_moves_to_another_block_stays_big`
- [ ] Logic: an import that stays in its block, or a sorted line with no indent, still follows → `tests/test_small_change.py::test_an_import_that_stays_in_its_block_follows`
- [ ] Logic: a binary or generated file that is renamed stays big → `tests/test_small_change.py::test_a_renamed_binary_or_generated_file_stays_big`
- [ ] Logic: a test line replaced in place in the same hunk, which follows a changed text, stays small → `tests/test_small_change.py::test_a_test_line_that_follows_a_changed_text_is_small`
- [ ] Logic: a label change with its test stays small → `tests/test_small_change.py::test_a_changed_label_with_its_test_is_small`
- [ ] Logic: a removed or weaker test line keeps the change big → `tests/test_small_change.py::test_a_removed_or_weaker_assertion_stays_big`
- [ ] Logic: an empty, blank or placeholder text backs no test line → `tests/test_small_change.py::test_a_text_that_can_match_anything_stays_big`
- [ ] Logic: a text that only test code changes backs no test line → `tests/test_small_change.py::test_a_text_that_only_test_code_changes_stays_big`
- [ ] Logic: a text that only a comment changes backs no test line → `tests/test_small_change.py::test_a_text_that_only_a_comment_changes_stays_big`
- [ ] Logic: the line and file limits still hold for what a rename or a label does not explain → `tests/test_small_change.py::test_the_limits_still_count_every_other_line`
- [ ] Logic: a user of a renamed file with another edit still counts as a file → `tests/test_small_change.py::test_a_user_with_another_edit_counts_as_a_file`
- [ ] The hook cost comparison shows no more work than the base for each hook entry → N/A — `hook_work.py` measures it, outside the suite

## Baseline + execution

Result: Passed
Evidence: On `adc93c13c`, `tests/test_change_size.py` and `tests/test_removed_tests.py` give 296 passed, exit 0.
Execution: One builder. Order: this plan, the red tests, the fix, the record of the results. A new session with no context reviews through `challenge`; the coordinator thread starts it.

## Risks + recovery

- A rule that is too wide lets a change ship with no plan and no review. So each form is exact, and an unknown form stays big.
- The rule cannot tell a label from a value that drives behaviour. A changed quoted value with its test line is small when the limits hold. A change of that size with only added tests was small before too.
- A text in a docstring or in an unused string can also back a test line. The tests must still pass.
- An import line with no indent may move to any place in its file.
- A bare Python import follows a module in the same folder. In a package, that line can name another module.
- Lost forms, which stay big as before: a moved file; a `.js` specifier that names a TypeScript file; a Python import in brackets over several lines; a `mock.patch` text that names the renamed module; a Rust `mod` line; a label on its own line in a YAML file; a snapshot file; a regex matcher; a test hunk that also adds a line.
- Recovery: revert the fix commit. No stored file changes its form.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Pending — the build has not run.
E2E: N/A — no user journey; the tests call the size rule on real Git repositories.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — the product calls no model.

Delivery target: Merge
Delivery: Pending — the CI run of the pull request.
