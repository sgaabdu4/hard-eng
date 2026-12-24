# Size rule: new tests, test lines and inner lock lines stay small (#1459)

Status: Complete

## Outcome + scope

A new test file, lines added to a test and a lock file that only moves inner packages no longer rate a change as big. Non-goals: no limit is raised, the `package.json` rule does not change, and product code is rated as before.
Journeys: N/A — no person uses a screen here; `check` prints the size line to an agent and a person.

## Sources + coverage

Sources: issue #1459, read in full; the coordinator's task for the second part of #1459, read in full
Reviewer: a second reader still reads the issue, this plan and the change; the coordinator thread does that at the end.
Deliverables: None

- #1459, a new test file rates a change as big: In scope — a new test file that no other file loads stays small
- #1459, test lines in the 20-line limit: In scope — lines added to a test do not count
- #1459, a lock file change of an inner package: In scope — a `bun.lock` that only moves inner packages stays small

## Repository context

Owners: `.hooks/change_size.py` (`_verdict`, `_counted_lines`: the size verdict); `.hooks/plans.py` (`is_test_name`); `.hooks/untrusted_input.py` (the JSONC form)
Same cause: features of #1211 and #917, and the first part of #1459, read the content of a change so that a harmless one stays small. This change does the same for three more forms. No other rule rates size.
Single source: the size verdict has one owner, `change_size.py`. The new reader lives in `.hooks/small_change.py`, which only that owner calls, because `change_size.py` has 19 lines of room. `README.md` is the only other copy of the criteria.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's handover of 23 Dec 2026 orders the fix of #1459, its review and its merge into `develop`, and says "Decide design questions yourself".
Decision: a test is known by its file name only, never by its folder: `test_*.py`, `*_test.py`, `*.test.*` and `*.spec.*` scripts, `_test` scripts, Dart and Go files. A Swift test is not one, because its runner collects by target.
Decision: a test-named file below, in any letter case, `alembic`, `cogs`, `composables`, `dags`, `entrypoints`, `initializers`, `layouts`, `subscribers`, `fixtures`, `helpers`, `testdata`, `__mocks__`, `__fixtures__`, `__snapshots__`, `api`, `commands`, `cron`, `edge-functions`, `functions`, `jobs`, `management`, `middleware`, `migrations`, `netlify`, `pages`, `plugins`, `routes`, `seeds`, `supabase` or `templatetags` is not one, and a script below `app` is not one, because a tool can read such a file. `server`, `scripts` and `bin` are not in the list: tests often stand there, and the deploying folders below them are in the list.
Decision: a test-named file is a normal test only when no other file, apart from documents, uses its name without the ending as a whole word, other than in `def name` or `class name`. A setting, a command line or an import list names a module in too many forms to list. So a product file with a test name that other code loads stays big, and its lines count. A Go file needs no such search, because a build leaves a `_test.go` file out.
Decision: it must also be a plain text file with mode 100644.
Decision: an added line that can switch a test off or loosen a run (such as a skip, `only`, an ignore, a timeout, a retry, a tolerance, `TestMain` or an exit) makes the file count as before. The gates refuse most skips, but not a Go skip or a raised timeout.
Decision: a new test file counts as one of the 3 files. A deleted or renamed test stays big.
Decision: `test_removed_import_lines_of_a_test_file_count_toward_the_line_limit` now removes 21 import lines, not 11: its added lines no longer count, and it still proves that removed import lines count.
Decision: removed test lines keep their guard. A Go test whose added lines do not count gets that guard too.
Decision: the lock rule reads only a file named `bun.lock`, outside a protected folder, that the base and the change both hold with mode 100644. Everything outside `workspaces` must be equal. A `packages` entry may differ only when both forms are a workspace entry of a folder whose `package.json` has the name of the entry. A key that stands two times stays big. A comma inside a string is kept, and a file that is nested too deeply to read stays big.
Decision: the lock file stays one of the 3 files; only its lines and its reason go. This case is real: a workspace version in `bun.lock` that lags its `package.json` moves at a later install, and `package.json` does not change.
Decision: no agent case is added, because no rule text or prompt that an agent reads changes.

## Acceptance + steps

- [x] Regression: a new test file that no other file loads stays small → `tests/test_small_files.py::test_a_new_test_file_is_small`; fixed files `.hooks/change_size.py` and `.hooks/small_change.py`
- [x] Logic: a new file that is no test by its name, or that a tool can read, stays big → `tests/test_small_files.py::test_a_new_file_that_can_change_what_runs_stays_big`
- [x] Logic: a new test-named file that another file loads stays big → `tests/test_small_files.py::test_a_new_test_file_that_another_file_loads_stays_big`
- [x] Logic: a deleted or renamed test stays big → `tests/test_small_files.py::test_a_deleted_or_renamed_test_stays_big`
- [x] Logic: a new test file counts as a file → `tests/test_small_files.py::test_a_new_test_file_counts_as_a_file`
- [x] Logic: lines added to a test do not count → `tests/test_small_files.py::test_added_test_lines_do_not_count`
- [x] Logic: the limit still counts each other line → `tests/test_small_files.py::test_the_limit_still_counts_every_other_line`
- [x] Logic: a line that can switch off or loosen a test makes the file count → `tests/test_small_files.py::test_a_line_that_can_switch_off_or_loosen_a_test_counts`
- [x] Logic: removed test lines keep their guard → `tests/test_small_files.py::test_removed_test_lines_keep_their_guard`
- [x] Logic: a `bun.lock` that only moves inner packages stays small → `tests/test_small_files.py::test_a_lock_file_that_only_moves_inner_packages_is_small`
- [x] Logic: a `bun.lock` with any other change stays big → `tests/test_small_files.py::test_a_lock_file_with_any_other_change_stays_big`
- [x] Logic: a load that the same change adds counts → `tests/test_small_files.py::test_a_load_added_by_the_same_change_counts`
- [x] Logic: a definition of the name or a document is no load → `tests/test_small_files.py::test_a_function_of_the_same_name_or_a_document_is_no_load`
- [x] Logic: a comma inside a string of a lock file is a change → `tests/test_small_files.py::test_a_comma_inside_a_string_of_a_lock_file_is_a_change`
- [x] Logic: a deeply nested lock file stays big → `tests/test_small_files.py::test_a_deeply_nested_lock_file_stays_big`
- [x] Logic: the names are compared one time, not for each file → `tests/test_small_files.py::test_the_names_are_not_compared_again_for_each_file`
- [x] `README.md` states the new criteria → N/A — text for people

## Baseline + execution

Result: Passed
Evidence: On the base of this change, the base, `tests/test_change_size.py`, `tests/test_small_change.py` and `tests/test_small_label.py` give 259 passed, exit 0.
Execution: One builder. Order: this plan, the red tests, the fix, the record of the results. The coordinator thread starts the review through `challenge`.

## Risks + recovery

- A rule that is too wide lets a change ship with no plan and no review. So each form is exact, and an unknown form stays big.
- A tool can collect or load a test file by a pattern, such as `import.meta.glob` or a scan of a package. A new test file in such a folder can then run in the product.
- A test can switch off or weaken another test without a word that the rule knows, such as an early `return` or a changed shared value.
- Recovery: revert the fix commit. No stored file changes its form.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: `tests/test_small_files.py` and `tests/test_change_size.py`: 224 passed. The 42 test files that name the size rule, with the new file: 2,296 passed, 2 failed. One failure, `test_stop_with_nothing_changed_starts_no_more_git_commands_than_before`, also fails on the base of this change. The other is the test of the Decision above; it passes after its change. Ruff and Pyrefly are clean, and `check --static` passed at Ready. The whole suite, the hook timing run and the CI run were not run here. The independent review is still owed.
Reader: one reader probed the change and named eight points: names loaded by a setting or a command, platform folders, a deeply nested lock file, repeated work, missed switch-off words, a comma inside a lock file string, untested parts and the `README.md` limit. Each is fixed. A last reader with no context attacked the four joined changes: each earlier hole is closed, and what it found new is repaired with a test row or named under Risks. `hook_work.py` on the joined branch: for stop, pre-push, session, guard and guard-sibling the counts are not above the base.
E2E: N/A — no user journey; the tests call the size rule on real Git repositories.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — the product calls no model.
Retro: No escaped bug: the reader found the gaps before the merge, and each has a test row. A list of the forms that load a module was too narrow → the whole-word rule.

Delivery target: Merge
Delivery: Pending — the CI run of the pull request.
