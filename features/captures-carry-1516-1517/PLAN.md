# Captures: a picture stays valid when its page did not change, and does not count when it did (#1517, #1516)

Status: Ready

## Outcome + scope

A capture does not count when the app showed a file that the commit does not hold in that form. A capture still counts when each screen file has the bytes that the capture showed. Non-goals: the places 3 to 5 of #1516, a server that serves an older build, and which branches need captures at all.
Journeys: N/A — no person uses a screen here; an agent runs `browser capture` and reads the check text.

## Sources + coverage

Sources: issue #1517 with its comment, read in full; issue #1516, read in full; the coordinator's brief and the row for batch 73 of its batch plan, read in full
Reviewer: a second reader still reads this plan and the two issues; the coordinator thread does that at the end.
Deliverables: None

- #1517 point 1, a test-named file that draws the screen: In scope — a commit that changes a test-named module or stylesheet that the page imports refuses the carried capture
- #1517 point 2, a failed `git status` reads as clean: In scope — a failed `git status` marks the capture dirty
- #1517 point 2, an untracked or changed file outside `ui_paths`: In scope — a changed file that the app names makes a new capture dirty
- #1517 point 2, a server that still serves an older build: Later — user (the owner's coordinator), the brief for batch 73: the stale-server point stays open unless it is small and safe; only the project can give a build stamp
- #1517 point 3, a Markdown file that a page loads: In scope — a Markdown file that app code names refuses the carried capture
- #1516 place 1, a capture from a dirty tree never carries: In scope — a dirty capture counts at a commit that holds the bytes that it showed
- #1516 place 2, file times make captures stale: In scope — in a dirty checkout, a rewrite with the same bytes keeps the capture and its look record
- #1516 place 3, a base capture after a rebase: Later — user (the owner's coordinator), the brief for batch 73: places 3 to 5 stay open unless they are small and safe
- #1516 place 4, a change to a capture tool file: Later — user (the owner's coordinator), the brief for batch 73
- #1516 place 5, any edit of DESIGN.md or UI-LIBRARY.md: Later — user (the owner's coordinator), the brief for batch 73
- #1516, "Each narrower rule needs a near-miss test": In scope — a dirty capture does not count when the commit holds other bytes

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
Decision: the search covers the whole tree and not only `ui_paths`, because `index.html` and loader modules often lie outside it.
Decision: a dirty capture stores, for each changed screen file, the hash that Git gives its bytes. It also stores each untracked file outside `ui_paths`, because a changed page can import one. It carries only when the commit holds each of these hashes and no other screen change.
Decision: a symlink or a submodule among these files gives no hashes. Such a record is judged as before.
Decision: a record with no hashes is judged as before: a dirty one never carries, and a dirty checkout judges it by file time.
Decision: a dirty capture is still no base capture, except at the base commit itself, as before.
Decision: the look record of a web screen needs no file time when each image that it read has a capture with hashes. The capture check judges those images. A native screen has no capture record, so its look record keeps the file time.

## Acceptance + steps

- [ ] Regression: a commit that changes a test-named module or stylesheet that the page imports refuses the carried capture → `tests/test_capture_carry.py::test_a_test_named_file_that_the_app_names_refuses_the_carried_capture`; fixed file `.hooks/capture_fresh.py`
- [ ] Regression: in a dirty checkout, a rewrite with the same bytes keeps the capture and its look record → `tests/test_capture_carry.py::test_a_rewrite_with_the_same_bytes_keeps_the_dirty_capture`; fixed file `.hooks/local_ui_proof.py`
- [ ] Logic: a test-named stylesheet is a screen file, also when no file names it → `tests/test_capture_carry.py::test_a_test_named_stylesheet_is_a_screen_file`
- [ ] Logic: a test-named file that only tests name keeps the capture → `tests/test_capture_carry.py::test_a_test_named_file_that_no_app_file_names_keeps_the_capture`
- [ ] Logic: a Markdown file that app code names refuses the carried capture → `tests/test_capture_carry.py::test_a_markdown_file_that_the_app_names_refuses_the_carried_capture`
- [ ] Logic: a Markdown file that no app code names keeps the capture → `tests/test_capture_carry.py::test_a_markdown_file_that_no_app_file_names_keeps_the_capture`
- [ ] Logic: a changed file that the app names makes a new capture dirty → `tests/test_capture_carry.py::test_a_changed_file_that_the_app_names_marks_the_capture_dirty`
- [ ] Logic: a failed `git status` marks the capture dirty → `tests/test_capture_carry.py::test_a_failed_git_status_marks_the_capture_dirty`
- [ ] Logic: a dirty capture counts at a commit that holds the bytes that it showed → `tests/test_capture_carry.py::test_a_dirty_capture_carries_to_the_commit_of_its_bytes`
- [ ] Logic: a dirty capture does not count when the commit holds other bytes → `tests/test_capture_carry.py::test_a_dirty_capture_does_not_carry_to_other_bytes`
- [ ] Logic: a dirty capture with a dirty submodule does not carry → `tests/test_capture_carry.py::test_a_dirty_submodule_keeps_the_capture_from_a_carry`
- [ ] Logic: a dirty capture is no base capture at a later commit → `tests/test_capture_carry.py::test_a_dirty_capture_is_no_base_capture`
- [ ] Logic: the After capture of an unchanged pair counts after the commit of its bytes → `tests/test_capture_carry.py::test_an_unchanged_pair_accepts_an_after_capture_that_was_committed`
- [ ] Logic: an edit after the capture refuses it, also when the file time is older → `tests/test_capture_carry.py::test_an_edit_after_the_capture_refuses_it_whatever_the_file_time`
- [ ] Logic: a record with no hashes is judged by file time as before → `tests/test_capture_carry.py::test_a_record_without_hashes_is_judged_as_before`
- [ ] The rule text of HE Ship states the two rules, and an agent case asks an agent to apply them → N/A — only a real agent run proves it, and that run is owed

## Baseline + execution

Result: Passed
Evidence: On `adc93c13c`, `pytest` on the files of capture freshness, the local UI check, base captures, engine pins, the report folder and equal trees gave 265 passed. A scratch test on the same code showed four faults: a test-named stylesheet and a named Markdown file carried a capture, a failed `git status` read as clean, and a dirty capture did not carry to the commit of its bytes.
Execution: One builder. Order: this plan, then for #1517 and then for #1516 a red test and its fix, then the rule text and the record of the results. A new session with no context reviews through `challenge`.

## Risks + recovery

- A server that serves an older build still gives a record that names the new files. This was true for each clean capture; a dirty capture that carries now has the same limit.
- A page can load a file with no name in the code, such as a folder read. List such folders in `ui_paths`, as the rule text says.
- A test-named or Markdown file that a config or script names now needs a new capture. This costs time and hides nothing.
- A stray untracked file outside `ui_paths` at the time of a dirty capture stops its carry. That is the behaviour of today.
- The change edits `.hooks/ui_measure.py`, a capture tool file. An update that brings it makes each older capture stale one time.
- Recovery: revert the commits. An older release ignores the new record field.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Pending — the build has not run.
E2E: N/A — no user journey; the tests run the capture record and the checks in real Git repositories.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — the product calls no model.

Delivery target: Merge
Delivery: Pending — the CI run of the pull request.
