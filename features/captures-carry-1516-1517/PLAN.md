# Captures: a picture stays valid when its page did not change, and does not count when it did (#1517, #1516)

Status: Complete

## Outcome + scope

A capture does not count when the app showed a file that the commit does not hold in that form. A capture still counts when each screen file has the bytes that the capture showed. Non-goals: the places 3 to 5 of #1516, a server that serves an older build, and which branches need captures at all. This change holds code only: the rule text of HE Ship and its agent case are in the branch `rules/1516-1517-1485-1448`.
Journeys: N/A — no person uses a screen here; an agent runs `browser capture` and reads the check text.

## Sources + coverage

Sources: issue #1517 with its comment, read in full; issue #1516, read in full; the coordinator's brief and the row for batch 73 of its batch plan, read in full; the coordinator's order that this pull request holds code only, read in full
Reviewer: before the split, a second reader read the two issues, the plan and the whole change, and gave seven points, all repaired: a dirty capture carried over an uncommitted Markdown or test-named file that a page loads with no name; one search for each test file that imports a helper; two crashes, for very many changed names and for a file name that is not UTF-8; Markdown patterns with braces; an untracked file that the app loads; and a refusal that asked for a new capture where a commit is enough. No new reader read the split form; its code and tests are the same lines.
Deliverables: None

- #1517 point 1, a test-named file that draws the screen: In scope — a commit that changes a test-named module or stylesheet that the page imports refuses the carried capture
- #1517 point 2, a failed `git status` reads as clean: In scope — a failed `git status` marks the capture dirty
- #1517 point 2, a changed file outside `ui_paths`: In scope — a changed file that the app names makes a new capture dirty
- #1517 point 2, an untracked file outside `ui_paths`: In scope — an untracked Markdown or test-named file that the app loads makes a new capture dirty
- #1517 point 2, a server that still serves an older build: Later — user (the owner's coordinator), the brief for batch 73: the stale-server point stays open unless it is small and safe; only the project can give a build stamp
- #1517 point 3, a Markdown file that a page loads: In scope — a Markdown file that app code names refuses the carried capture
- #1516 place 1, a capture from a dirty tree never carries: In scope — a dirty capture counts at a commit that holds the bytes that it showed
- #1516 place 2, file times make captures stale: In scope — in a dirty checkout, a rewrite with the same bytes keeps the capture and its look record
- #1516 place 3, a base capture after a rebase: Later — user (the owner's coordinator), the brief for batch 73: places 3 to 5 stay open unless they are small and safe
- #1516 place 4, a change to a capture tool file: Later — user (the owner's coordinator), the brief for batch 73
- #1516 place 5, any edit of DESIGN.md or UI-LIBRARY.md: Later — user (the owner's coordinator), the brief for batch 73
- #1516, "Each narrower rule needs a near-miss test": In scope — a dirty capture does not count when the commit holds other bytes
- The rule text of HE Ship for the two rules, and its agent case (in the rule-text branch): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)

## Repository context

Owners: `.hooks/capture_fresh.py` (which files can change a screen, whether a record counts at a commit); `.hooks/local_ui_proof.py`, `.hooks/ui_proof.py`, `.hooks/ui_unchanged.py`, `.hooks/ui_needs.py` (the local check of a dirty checkout); `.hooks/ui_measure.py` (`checkout_state`, which writes the record)
Same cause: #1442 narrowed which tool files make a capture stale; it did not touch these rules. Each place that names a file "cannot change the screen" goes through `screen_neutral`: the dirty flag of a record and the carry across commits. Both now ask the same function, `screen_changes`. The test-file rules of `local_ui_proof` (which changes need a capture at all) are another question and stay.
Single source: "can this file change the screen" has one owner, `capture_fresh.screen_changes`. "Does this record show these files" has one owner, `capture_fresh` (`carry_changes`, `predates_edit`). Searched `.hooks` for `screen_neutral`, `dirty` and `st_mtime_ns`. The base capture readers that ask for a clean record stay as they are.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's handover of 23 Dec 2026 orders the fix of #1517 and #1516, their review and their merge into `develop`, and says "Decide design questions yourself".
Decision: "app code names a file" means that a code or page file outside each test folder holds its name as a whole word. The name is the file name for Markdown, and the name without its last ending for a test-named file. Hard Eng's own files and test-named files are not app code. A test-named file that names it counts only when app code names that file in turn. A wrong match costs one new capture.
Decision: a test-named stylesheet is always a screen file. No test runner runs a stylesheet, and a pattern import loads it with no name.
Decision: one search serves all changed files, and one more serves each level of test-named files that name them. A pattern such as `*.md`, `*.{md,mdx}` or `*.@(md|txt)` in a `ui_paths` file loads each Markdown file.
Decision: the search covers the whole tree and not only `ui_paths`, because `index.html` and loader modules often lie outside it.
Decision: a dirty capture stores, for each changed screen file, the hash that Git gives its bytes. It also stores each untracked file outside `ui_paths`, because a changed page can import one. It carries only when the commit holds each of these hashes and no other screen change.
Decision: a dirty capture also stores, in a field of its own, the hash of each changed test-named or Markdown file that no app code names. A page can load such a file with no name, and before this change every dirty capture was refused. So the commit must hold these bytes too. The local check of a dirty checkout does not compare them, so a later edit of a test refuses nothing there.
Decision: a symlink or a submodule among these files gives no hashes. Such a record is judged as before.
Decision: a record with no hashes is judged as before: a dirty one never carries, and a dirty checkout judges it by file time.
Decision: a dirty capture is still no base capture, except at the base commit itself, as before.
Decision: the look record of a web screen needs no file time when each image that it read has a capture with hashes. The capture check judges those images. A native screen has no capture record, so its look record keeps the file time.
Decision: the read of a commit's hashes takes the whole tree. So no file name reaches Git as a pattern, and no long list reaches its command line.
Decision: one step of an older local-check test said that a new file time alone refuses a capture. #1516 place 2 asks for the opposite, so that step now changes the bytes of the file.

## Acceptance + steps

- [x] Regression: a commit that changes a test-named module or stylesheet that the page imports refuses the carried capture → `tests/test_capture_carry.py::test_a_test_named_file_that_the_app_names_refuses_the_carried_capture`; fixed file `.hooks/capture_fresh.py`
- [x] Regression: in a dirty checkout, a rewrite with the same bytes keeps the capture and its look record → `tests/test_capture_carry.py::test_a_rewrite_with_the_same_bytes_keeps_the_dirty_capture`; fixed file `.hooks/local_ui_proof.py`
- [x] Logic: a test-named stylesheet is a screen file, also when no file names it → `tests/test_capture_carry.py::test_a_test_named_stylesheet_is_a_screen_file`
- [x] Logic: a test-named file that only tests name keeps the capture → `tests/test_capture_carry.py::test_a_test_named_file_that_no_app_file_names_keeps_the_capture`
- [x] Logic: a Markdown file that app code names refuses the carried capture → `tests/test_capture_carry.py::test_a_markdown_file_that_the_app_names_refuses_the_carried_capture`
- [x] Logic: a Markdown file that no app code names keeps the capture → `tests/test_capture_carry.py::test_a_markdown_file_that_no_app_file_names_keeps_the_capture`
- [x] Logic: a changed file that the app names makes a new capture dirty → `tests/test_capture_carry.py::test_a_changed_file_that_the_app_names_marks_the_capture_dirty`
- [x] Logic: an untracked Markdown or test-named file that the app loads makes a new capture dirty → `tests/test_capture_carry.py::test_an_untracked_file_that_the_app_loads_marks_the_capture_dirty`
- [x] Logic: many tests that import one helper need one search for each level → `tests/test_capture_carry.py::test_many_tests_that_import_one_helper_need_one_search_for_each_level`
- [x] Logic: a change of very many Markdown files is judged → `tests/test_capture_carry.py::test_a_change_of_very_many_markdown_files_is_judged`
- [x] Logic: a failed `git status` marks the capture dirty → `tests/test_capture_carry.py::test_a_failed_git_status_marks_the_capture_dirty`
- [x] Logic: a dirty capture counts at a commit that holds the bytes that it showed → `tests/test_capture_carry.py::test_a_dirty_capture_carries_to_the_commit_of_its_bytes`
- [x] Logic: a dirty capture does not count when the commit holds other bytes → `tests/test_capture_carry.py::test_a_dirty_capture_does_not_carry_to_other_bytes`
- [x] Logic: a dirty capture refused at its own commit says that a commit of what it showed is enough → `tests/test_capture_carry.py::test_a_dirty_capture_at_the_head_says_that_a_commit_is_enough`
- [x] Logic: a later edit of a test that no app code names keeps the capture of a dirty checkout → `tests/test_capture_carry.py::test_a_later_edit_of_an_unnamed_test_keeps_the_capture_of_a_dirty_checkout`
- [x] Logic: a file name that is not UTF-8 breaks no carry → `tests/test_capture_carry.py::test_a_file_name_that_is_no_utf8_text_breaks_no_carry`
- [x] Logic: a dirty capture with a dirty submodule does not carry → `tests/test_capture_carry.py::test_a_dirty_submodule_keeps_the_capture_from_a_carry`
- [x] Logic: a dirty capture is no base capture at a later commit → `tests/test_capture_carry.py::test_a_dirty_capture_is_no_base_capture`
- [x] Logic: the After capture of an unchanged pair counts after the commit of its bytes → `tests/test_capture_carry.py::test_an_unchanged_pair_accepts_an_after_capture_that_was_committed`
- [x] Logic: an edit after the capture refuses it, also when the file time is older → `tests/test_capture_carry.py::test_an_edit_after_the_capture_refuses_it_whatever_the_file_time`
- [x] Logic: a record with no hashes is judged by file time as before → `tests/test_capture_carry.py::test_a_record_without_hashes_is_judged_as_before`
- [x] Logic: a dirty capture with a dirty symlink does not carry → `tests/test_capture_carry.py::test_a_dirty_symlink_keeps_the_capture_from_a_carry`
- [x] Logic: a look record counts after a new capture of the same picture → `tests/test_capture_carry.py::test_a_look_counts_after_a_new_capture_of_the_same_picture`
- [x] Logic: a look record keeps the file time when the new captures have no hashes → `tests/test_capture_carry.py::test_a_look_needs_a_new_run_when_the_new_capture_has_no_hashes`

## Baseline + execution

Result: Passed
Evidence: On `adc93c13c`, `pytest` on the files of capture freshness, the local UI check, base captures, engine pins, the report folder and equal trees gave 265 passed. A scratch test on the same code showed four faults: a test-named stylesheet and a named Markdown file carried a capture, a failed `git status` read as clean, and a dirty capture did not carry to the commit of its bytes.
Execution: One builder. Order: this plan, then for #1517 and then for #1516 a red test and its fix, then the rule text and the record of the results. After the build, the change was split: this branch holds the code, on `60ac003be`. A new session with no context reviews through `challenge`.

## Risks + recovery

- A page can show an older build at the time of a capture, such as a server that did not reload yet. The record then names the new bytes. Before, the commit forced a new capture of a dirty one; now it carries. A clean capture already had this limit. A build stamp from the project is the way out, and it stays open.
- Git can hide a local change: an ignored file, or one marked `assume-unchanged` or `skip-worktree`. No record sees it, as before for a clean capture.
- A dirty capture reads each changed screen file one time for each width. A large folder of untracked files that Git does not ignore makes this slow.
- A dirty capture from before this change has no hashes. It never carries, and a dirty checkout judges it by file time.
- A page can load a file with no name in the code, such as a folder read. A clean capture does not see a change of such a test-named or Markdown file, as before. An untracked file of another kind that a pattern loads is not seen either. List such folders in `ui_paths`, as the rule text of the later branch says.
- A dirty capture stops its carry when a test or Markdown file that was changed at the capture is edited again before the commit. Before, each dirty capture was refused.
- A commit that changes thousands of Markdown files takes seconds to judge: 7 s for 6000 files. A changed helper that 400 tests import takes 0.4 s.
- A test-named or Markdown file that a config or script names now needs a new capture. This costs time and hides nothing.
- A stray untracked file outside `ui_paths` at the time of a dirty capture stops its carry. That is the behaviour of today.
- The change edits `.hooks/ui_measure.py`, a capture tool file. An update that brings it makes each older capture stale one time.
- The rule text is not in this change. Until the rule-text branch lands, `checks.md` is wrong in two ways. It says that a capture comes from a clean tree; a dirty capture now counts at a commit of the bytes that it showed. It says that test files, and Markdown outside each `ui_paths` folder, can change after a capture; a test-named stylesheet, and a test-named or Markdown file that app code names, now needs a new capture. The first error costs one extra capture. The second ends in a refusal by `ship`, and a new capture repairs it.
- Recovery: revert the commits. An older release ignores the new record field.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On this branch over `60ac003be`, on a loaded cloud machine of 4 cores. `red_proof.py` against `60ac003be` gave `order: None` and `bad: 0`: each Regression test fails on the tree before its fix. The 88 test files that name a changed module gave 2944 passed and 1 failed: `tests/test_pr_text_local.py::test_a_guarded_retry_starts_no_smudge_filter_program`, which fails the same way on `60ac003be`. `check --static`, `check --quick --base origin/develop`, `ruff` and `pyrefly` passed. `check --shard rest` failed only on `source-freshness` (this machine may not read other repositories) and `secrets-history` (four hits in a commit of another branch in the same Git folder). `hook_work.py --base 60ac003be`, one sample each: no entry does more work than on the base, within the noise of the control; the CPU time of `stop`, `pre-push` and `guard-sibling` was outside the control band on this loaded machine. The branch then moved to `1e9c5b137` with no conflict; there `check --static`, `check --quick` and the changed test files pass.
Not checked: the whole test suite, a real app with a dev server, and the independent review through `challenge`, which is still owed.
Rule text: not in this change.
E2E: N/A — no user journey; the tests run the capture record and the checks in real Git repositories.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — the product calls no model.
Retro: an older local-check test still expected that a new file time refuses a capture → None — #1516 changes that rule, and the test now changes the bytes. A first form of the fix failed the hook text rule, late → `tests/test_updates.py::test_installed_hooks_pass_react_doctor_command_input_rule`. It also failed `pyrefly` in the gate, two tests repeated lines, and the rule text passed the size limit of a skill file → `python3 .hooks/hard-eng.py check --static` and `check --shard rest`, which were run again until they passed. After the second reading, the `lint` gate refused one function with too many branches, and the `annotations` gate a loose type in a test → the gates themselves. A test helper did not take a new argument of the Git call → `tests/test_ui_drift.py`, in the run of the related files. A commit held a checkout of an old file, so a rebase met a conflict → None — redone before any push.

Delivery target: Merge
Delivery: Pending — the CI run of the pull request.
