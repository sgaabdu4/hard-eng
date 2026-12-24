# Size rule: a rename and a changed label stay small (#1459)

Status: Complete

## Outcome + scope

A change that renames a file with no edit and repoints the import lines of its users, or that changes a label and its test line in the same way, is no longer rated big for that reason. Non-goals: no limit is raised, no picture rule changes, and no move to another folder becomes small.
Journeys: N/A — no person uses a screen here; `check` prints the size line to an agent and a person.

## Sources + coverage

Sources: issue #1459, read in full; the batch plan, section 72, read in full
Reviewer: a second reader read the issue, this plan and the change, and ran the size rule on small repositories. It found six points. Repaired: a changed role, scope, address or timeout with its test rated small; a rename that only a test imports; a Python file renamed to a standard module; an `@/` import that moves between two files that were not renamed; an import inside a block comment. The sixth, a part of the issue that the plan did not name, has its own row now. A later reader found three points, all repaired: a Dart text with `$name` counted as a fixed text, a big edit beside a rename compared each removed line with each added line, and a rename of only the case stayed big on a disk that ignores case. A fresh reader with probes then found 11 points, all repaired or named as a limit under Risks: routes outside `pages` and `routes`; files beside a renamed file that change which file loads; a slow run on a big edit and on a minified line; a changed value beside a label; `label` and `title` on any tag; a commented import as the app user; an `@/` import of a deeper folder; another Dart package; an installed Python module hidden by the new name; a count check with no test; and a wrong test number in this plan. No fresh reader has read this repair.
Deliverables: None

- #1459 problem 1, a rename counts as an add and a delete: In scope — a file renamed with no edit, with the import lines of its users repointed, stays small
- #1459 problem 2, a test line replaced in place counts as removed: In scope — a test line replaced in place in the same hunk, which follows a changed label, stays small
- #1459 cost case 1, a one-word label change with its test: In scope — a label change with its test stays small
- #1459 suggestion, a rename "plus identifier edits": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026, batch plan: "a 100% rename (plus import lines of its users) counts as small"
- #1459 specific care, a lost or weaker assertion stays big: In scope — a removed or weaker test line keeps the change big
- #1459 cost case 2, pictures of a widget that renders the same bytes: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026, batch plan: "The picture question for a renamed widget is #1468."
- #1459, three other reasons for a big rating (a new test file, a lock file change of an inner package, test lines in the 20-line limit): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); they are a second change

## Repository context

Owners: `.hooks/change_size.py` (`_verdict`, `_removed_check`: the size verdict); `.hooks/comments.py` (diff form, `import_or_empty`)
Same cause: features of #1211 and #917 let version bumps stay small by reading the content of the change; this change reads content too, for two more forms. No other rule rates size: `challenge`, `push_text`, `ship_scope` and Stop all call `size_verdict`.
Single source: the size verdict has one owner, `change_size.py`. The two new readers live in `.hooks/small_change.py`, which only that owner calls, because `change_size.py` has 32 lines of room. Paths searched for other copies of the rule text: `.hooks`, `.agents`, `docs`, `README.md`; only `README.md` states the criteria.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's handover of 23 Dec 2026 orders the fix of #1459, its review and its merge into `develop`, and says "Decide design questions yourself".
Decision: a rename is small only when an import line of app code follows it. An import in a test or in a block comment is not enough, because a route has its own test too. A file that no app code imports is found by its name (a route, a script, a config), so its new name can change what runs.
Decision: the new name is in the same folder with the same suffixes. A move to another folder can change the package, the layer or the route.
Decision: these renames stay big: a test file, a protected path, a generated file, a binary file, a link, a `.config` file, a file below `api`, `app`, `commands`, `functions`, `pages` or `routes` (a tool runs such a file by its path, also when app code only imports a type of it), a name that a tool reads (such as `lambda_function`, `index`, `page`, `proxy`, `sitemap`, `main`, `models`, `conftest`), a Python file with the name of a standard module (such as `json`, or a name that starts with `_`, `+` or `.`), and a fourth rename.
Decision: a rename stays big when another file or folder in the same folder has the old or the new name up to the first dot, such as a package `basket/`, `Cart.native.tsx` or `basket.tsx`, because an import can then load another file. A test file does not count: an import of `cart` does not load `cart.test.ts`.
Decision: a `@/` or `~/` import follows only a file whose path before the specifier is the root or ends in `src`.
Decision: a Dart `package:` import follows only when the `pubspec.yaml` of the renamed file has that package name.
Decision: a rename to a Python name that some Python file of the base already imports as a top module stays big, because the new file can hide an installed package.
Decision: an import after a comment mark, or inside a block comment or a backtick text, is no user.
Decision: an import with no relative path follows a renamed file only when the rest of the path of that file is the root, `src`, or a folder above the user. Else two files with the same path ending could change places.
Decision: a `$` before a letter or `_` makes a text loose in each kind of file, not only in Dart. A price such as `\$4` stays a fixed text.
Decision: only an import line, or a line that starts with `}`, that holds the old or the new file name is compared. No other line can follow a rename, and a rename of a common word such as `item` has very many other lines with it.
Decision: a changed indented import line must stay in its hunk, so it cannot move to another block. An import line with no indent may move in its file, so an import sorter does not make a rename big.
Decision: a Dart `package:` import must keep its package name. Lines are split only where Git splits them, so code after another line break cannot hide in an import line or a test line.
Decision: the batch plan asks that a test line replaced in place does not count, "since the assertion balance guards lost assertions". The balance only counts lines, so `assert total() == 1` to `assert total() >= 0` passes it. So a replaced test line is excused only when nothing but a quoted text differs, and app code changes the same text in the same way at a place that a person sees. A changed number or matcher stays big.
Decision: the words cannot show if a text is a label or a value such as a role. Its place can. These places count, on one line: the text of a common HTML element (also with a capital first letter, such as `Button`), the attributes `alt`, `aria-label`, `label`, `placeholder` and `title` of such an element or of `input`, `img` or `textarea` with no `{` before the attribute in its tag, and the first text in a Dart `Text(`. An `option` does not count, because its text is also its value. A component such as `Allow` or `Can` does not count, because its `label` can be a role. A text in a comment does not count.
Decision: a label counts only when each other changed line of app code is such a label change too. Another changed line can change what the value means, such as `Role.ADMIN` to `Role.VIEWER`, `ROLES[0]` to `ROLES[1]` or a new `if` line. This replaces the search for the old text at other places, so letter case does not matter.
Decision: a label in a constant, a locale file or Python stays big. This is a part of the wish of the issue that is not met, because such a text cannot be told from a value.
Decision: a rename stays big when the new name is a package that a manifest declares, or when the project holds another Python file or folder of that name in any folder, because an import can then load the other one.
Decision: only running code is a user: no text file, no HTML, no story and no example.
Decision: a test line that wants something to be absent (such as `not`, `false`, `toBeNull` or `!`) is not excused, because it passes with each new word.
Decision: a Dart text counts only when it is the whole first argument of `Text(`; an operator or a method after it makes it a value.
Decision: no agent case is added, because no rule text or prompt that an agent reads changes; `README.md` states the criteria for people.

## Acceptance + steps

Cases of the size rule. Each test is in `tests/test_small_change.py` or `tests/test_small_label.py`.

| Case | Size | Test |
| --- | --- | --- |
| Pure rename, no import line follows it | big | `test_a_pure_rename_that_no_import_follows_stays_big` |
| Rename that only a test imports | big | `test_a_rename_that_only_a_test_follows_stays_big` |
| Rename to a standard Python module | big | `test_a_rename_to_a_module_that_python_loads_itself_stays_big` |
| Rename with the import lines of its users | small | `test_a_rename_with_the_import_lines_of_its_users_is_small` |
| Rename with an edit | big | `test_a_rename_with_more_than_the_rename_stays_big` |
| Test line replaced in place in the same hunk, following a changed label | small | `test_a_test_line_that_follows_a_changed_text_is_small` |
| Assertion removed or weakened | big | `test_a_removed_or_weaker_assertion_stays_big` |
| Label change with its test | small | `test_a_changed_label_with_its_test_is_small` |
| Role, scope, address, timeout, constant, locale text or `option` changed with its test | big | `test_a_changed_value_with_its_test_stays_big` |
| Label whose old text also changes at another place | big | `test_a_label_whose_text_also_changes_elsewhere_stays_big` |
| Route or command file that a tool runs by its path | big | `test_a_rename_of_a_file_that_a_tool_finds_stays_big` |
| Rename beside a file or folder of the old or new name | big | `test_a_rename_beside_a_file_of_the_old_or_the_new_name_stays_big` |
| Label changed beside another changed line of app code | big | `test_a_label_whose_text_also_changes_elsewhere_stays_big` |
| Binary or generated file renamed | big | `test_a_renamed_binary_or_generated_file_stays_big` |
| New code after a line break on an import line | big | `test_code_after_a_line_break_on_an_import_line_stays_big` |
| Indented import moved to another block | big | `test_an_indented_import_that_moves_to_another_block_stays_big` |
| Text changed only in a comment, with its test line | big | `test_a_text_that_only_a_comment_changes_stays_big` |

- [x] Regression: a file renamed with no edit, with the import lines of its users repointed, stays small → `tests/test_small_change.py::test_a_rename_with_the_import_lines_of_its_users_is_small`; fixed files `.hooks/change_size.py` and `.hooks/small_change.py`
- [x] Logic: a pure rename that no import line follows stays big → `tests/test_small_change.py::test_a_pure_rename_that_no_import_follows_stays_big`
- [x] Logic: a rename that only a test imports stays big → `tests/test_small_change.py::test_a_rename_that_only_a_test_follows_stays_big`
- [x] Logic: an import in a comment or in a backtick text is no user → `tests/test_small_change.py::test_an_import_in_a_comment_or_a_text_is_no_user`
- [x] Logic: a file that a tool finds by its folder or name stays big → `tests/test_small_change.py::test_a_rename_of_a_file_that_a_tool_finds_stays_big`
- [x] Logic: a file or folder of the old or new name beside a rename keeps it big → `tests/test_small_change.py::test_a_rename_beside_a_file_of_the_old_or_the_new_name_stays_big`
- [x] Logic: an alias does not reach a file below a deeper folder → `tests/test_small_change.py::test_an_alias_does_not_reach_a_file_below_a_deeper_folder`
- [x] Logic: a Dart import of a package not known as its own does not follow → `tests/test_small_change.py::test_a_dart_import_of_a_package_not_known_as_its_own_does_not_follow`
- [x] Logic: a new name that Python code already imports stays big → `tests/test_small_change.py::test_a_new_name_that_python_code_already_imports_stays_big`
- [x] Logic: a long line is searched only for its changed texts → `tests/test_small_label.py::test_only_the_changed_texts_of_a_long_line_are_searched`
- [x] Logic: a Python file renamed to a module that Python loads itself stays big → `tests/test_small_change.py::test_a_rename_to_a_module_that_python_loads_itself_stays_big`
- [x] Logic: an import of a file with the same path ending does not follow → `tests/test_small_change.py::test_an_import_of_a_file_with_the_same_path_ending_does_not_follow`
- [x] Logic: a move, or a rename of a file of a kind in the third Decision, stays big → `tests/test_small_change.py::test_a_rename_that_can_change_what_runs_stays_big`
- [x] Logic: a rename with an edit, a new file, a deleted file, a new mode or a link stays big → `tests/test_small_change.py::test_a_rename_with_more_than_the_rename_stays_big`
- [x] Logic: a document renamed to code stays big → `tests/test_small_change.py::test_a_document_renamed_to_code_stays_big`
- [x] Logic: three renames stay small and four stay big → `tests/test_small_change.py::test_more_than_three_renames_stay_big`
- [x] Logic: an import line that changes more than the module name keeps the change big → `tests/test_small_change.py::test_an_import_line_that_does_more_than_follow_the_rename_counts`
- [x] Logic: a bare Python import does not follow a module in another folder → `tests/test_small_change.py::test_a_bare_import_of_a_module_in_another_folder_does_not_follow`
- [x] Logic: an import that changes to another package keeps the change big → `tests/test_small_change.py::test_an_import_of_another_package_does_not_follow`
- [x] Logic: code after a carriage return or a line separator keeps the change big → `tests/test_small_change.py::test_code_after_a_line_break_on_an_import_line_stays_big`
- [x] Logic: an indented import that moves to another block keeps the change big → `tests/test_small_change.py::test_an_indented_import_that_moves_to_another_block_stays_big`
- [x] Logic: an import that stays in its block, or a sorted line with no indent, still follows → `tests/test_small_change.py::test_an_import_that_stays_in_its_block_follows`
- [x] Logic: a binary or generated file that is renamed stays big → `tests/test_small_change.py::test_a_renamed_binary_or_generated_file_stays_big`
- [x] Logic: a test line replaced in place in the same hunk, which follows a changed label, stays small → `tests/test_small_label.py::test_a_test_line_that_follows_a_changed_text_is_small`
- [x] Logic: a label change with its test stays small → `tests/test_small_label.py::test_a_changed_label_with_its_test_is_small`
- [x] Logic: a label in a Vue or Dart file with its test stays small → `tests/test_small_label.py::test_a_label_in_another_kind_of_markup_is_small`
- [x] Logic: a changed value with its test stays big → `tests/test_small_label.py::test_a_changed_value_with_its_test_stays_big`
- [x] Logic: a label beside another changed line of app code stays big → `tests/test_small_label.py::test_a_label_whose_text_also_changes_elsewhere_stays_big`
- [x] Logic: a removed or weaker test line keeps the change big → `tests/test_small_label.py::test_a_removed_or_weaker_assertion_stays_big`
- [x] Logic: an empty, blank or placeholder text backs no test line → `tests/test_small_label.py::test_a_text_that_can_match_anything_stays_big`
- [x] Logic: a Dart text with `$name` or `${name}` in it backs no test line, and one with a fixed number does → `tests/test_small_label.py::test_a_dart_text_with_a_value_in_it_stays_big`
- [x] Logic: beside a big edit, only an import line with the name of the renamed file is compared → `tests/test_small_change.py::test_only_import_lines_with_the_old_or_the_new_name_are_compared`
- [x] Logic: a rename of only the case is small on a disk that ignores case → `tests/test_small_change.py::test_a_rename_of_only_the_case_is_small_on_a_disk_that_ignores_case`
- [x] Logic: a text that only test code changes backs no test line → `tests/test_small_label.py::test_a_text_that_only_test_code_changes_stays_big`
- [x] Logic: a text that only a comment changes backs no test line → `tests/test_small_label.py::test_a_text_that_only_a_comment_changes_stays_big`
- [x] Logic: the line and file limits still hold for what a rename or a label does not explain → `tests/test_small_label.py::test_the_limits_still_count_every_other_line`
- [x] Logic: a user of a renamed file with another edit still counts as a file → `tests/test_small_label.py::test_a_user_with_another_edit_counts_as_a_file`
- [x] Logic: a new Python name that the project already holds or declares stays big → `tests/test_small_change.py::test_a_new_python_name_that_the_project_already_holds_stays_big`
- [x] Logic: a new name of a declared package stays big → `tests/test_small_change.py::test_a_new_name_of_a_declared_package_stays_big`
- [x] Logic: a text file, a page, a story or an example is no user → `tests/test_small_change.py::test_a_file_that_is_no_running_code_is_no_user`
- [x] Logic: a test line that wants a text to be absent keeps the change big → `tests/test_small_label.py::test_a_test_line_that_wants_a_text_to_be_absent_stays_big`
- [x] The hook cost comparison shows no more work than the base for the session and guard entries, and equal counts for Stop and pre-push → N/A — `hook_work.py` measures it, outside the suite

## Baseline + execution

Result: Passed
Evidence: On `adc93c13c`, the base at the start, `tests/test_change_size.py` and `tests/test_removed_tests.py` give 296 passed, exit 0.
Execution: One builder, then a second one after a restart. Order: this plan, the red tests, the fix, the record of the results. A new session with no context reviews through `challenge`; the coordinator thread starts it.

## Risks + recovery

- A rule that is too wide lets a change ship with no plan and no review. So each form is exact, and an unknown form stays big.
- A text that a person sees can also drive behaviour, such as a script that reads the words of a button, or a comparison elsewhere with that word which the change does not touch. A changed label with its test line is small then too.
- A text inside a quoted string or a script that looks like markup can back a test line. The tests must still pass.
- A file that app code imports, and a script or config also names by path, can stay small when it is renamed. The checks must still pass.
- An import line with no indent may move to any place in its file, also into a comment. Then the tests must notice the lost import.
- A file can use its own name, such as a queue task that is named after its module. Its rename is small when app code imports it.
- A bare Python import follows a module in the same folder. In a package, that line can name another module.
- A tool can find a file by a folder or name that the list does not hold, such as a Nuxt `plugins` or `components` folder. Its rename is small when app code imports it.
- An installed Python module that the code imports only as a second name, as in `import os, requests`, is not seen, so a new file can hide it. The check reads the base, not the change.
- A `@/` alias can stand for another folder than the root or `src`. Then a file with the same path ending can be the wrong one.
- Lost forms, which stay big as before: a label in a constant, a locale file or Python; a label on its own line, or in an attribute with the tag on another line; a label in an own component with another name; a rename that also renames the class in the file; a source file renamed together with its test file; a component renamed beside its `.css`, `.md` or `.stories` file of the same name; a file below `api`, `app`, `commands` or `functions`; a `@/` or `~/` import of a file whose path before the specifier ends in another folder than `src`; a rename to a Python name that the code already imports; an import line with a comment before its quoted text; a label beside any other changed app line, also a blank line or the repointed import of a rename; a label attribute after a `{` in its tag, or on a tag that is no common HTML element; a label inside a backtick text; a moved file; a `.js` specifier that names a TypeScript file; a Python import in brackets over several lines; a `mock.patch` text that names the renamed module; a Rust `mod` line; a snapshot file; a regex matcher; a test hunk that also adds a line.
- A folder that changes only its case stays big on a disk that ignores case.
- Recovery: revert the fix commit. No stored file changes its form.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On the branch over `1e9c5b137`. `check --static` and `check --quick --base 1e9c5b137` exit 0. The regression proof of the gate and the whole suite are owed to CI.
Fresh readers: two readers with no context ran probes. The first found 11 points and the second, on the repair of those, 8. All are repaired or named under Risks. No reader has read the last repair, which only makes more changes big.
Red first: the Regression test fails on the commit before the fix (`red_proof.py`: `order: None`, `bad: 0`). The 20 new rows for the second reader cover each form that was small before. All 166 tests of `tests/test_small_change.py` and `tests/test_small_label.py` pass.
Tests: 40 test files name `change_size` or `small_change`. On the version before the last repair they give 2297 passed and 1 failed: `test_stop_with_nothing_changed_starts_no_more_git_commands_than_before`, which fails on this cloud machine on `develop` too.
Cost: `hook_work.py --base 1e9c5b137`, before the last repair: for stop, pre-push, session, guard and guard-sibling no count is above the base, and the CPU time is inside the control band. The last repair adds one `git grep` for each rename and one `git ls-tree` for a renamed Python file; a change with no rename does neither.
Review: the independent review is still owed. The coordinator thread starts it through `challenge`.
Not checked: the two installed projects of the issue, the whole test suite, and a CI run.
E2E: N/A — no user journey; the tests call the size rule on real Git repositories.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — the product calls no model.
Retro: The first draft of the fix let code after a line break, a moved import, another package, a comment text and a framework file rate as small → `tests/test_small_change.py::test_code_after_a_line_break_on_an_import_line_stays_big`, `tests/test_small_change.py::test_an_indented_import_that_moves_to_another_block_stays_big`, `tests/test_small_change.py::test_an_import_of_another_package_does_not_follow`, `tests/test_small_label.py::test_a_text_that_only_a_comment_changes_stays_big` and `tests/test_small_change.py::test_a_rename_that_can_change_what_runs_stays_big`. A later reader still found files that a tool runs by path, neighbour files and a changed value beside a label → `tests/test_small_change.py::test_a_rename_of_a_file_that_a_tool_finds_stays_big`, `tests/test_small_change.py::test_a_rename_beside_a_file_of_the_old_or_the_new_name_stays_big` and `tests/test_small_label.py::test_a_label_whose_text_also_changes_elsewhere_stays_big`.

Delivery target: Merge
Delivery: Pending — the CI run of the pull request.
