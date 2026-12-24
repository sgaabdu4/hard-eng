# Name the files an update deletes and test Bun patterns

Status: Complete

## Outcome + scope

An update names the project lines that still name a file it deletes, and the public canary runs common Bun test patterns with the pinned Bun. Non-goals: no change that blocks an update, no fixture for another runtime, no change to `release_canary.py`.
Journeys: N/A — one command and a CI job change; no screen or message journey.

## Sources + coverage

Sources: Issue #1396 with its triage note, read in full; issue #1717 with its triage note, read in full; builder brief with the coordinator's shared rules, read in full.
Reviewer: A second reader, who built nothing here, read the sources first and then the plan and the first build. It found that the usual path never showed the note: the background update wrote it only to a file, and `update-pr` did not print it. It also found no time limit, no length limit, no check of the letter before a path, no hit for a skill folder, and a traceback when Bun is missing. All six are repaired below and have a test.
Deliverables: None

- #1396, "the updater searches the project's tracked files, outside Hard Eng's own paths, for each path it removes": In scope — Project lines that name a deleted path are searched outside the shipped files
- #1396, "It prints each match with file and line, so the agent fixes the project file in the same update PR": In scope — each match is printed with file and line by `update-pr` before it pushes
- #1396 brief, "one `git grep -n -F` with the removed paths, only when paths are removed; it warns and blocks nothing": In scope — An update that deletes nothing starts no search and prints no note
- #1717 brief, "One Bun fixture project (hoisted module mock, fake timers, snapshot) that the canary tests with the pinned Bun": In scope — The canary runs the fixture with the pinned Bun
- #1717 brief, "keep the added time below about 10 seconds, no network beyond what the canary already does": In scope — The fixture run adds less than 10 seconds and installs nothing
- #1717 brief, "show that a broken pattern makes it fail with a clear line": In scope — A failing pattern ends the run with one FAIL line that names it
- #1717 triage, "start with Bun only"; issue #1717, "a small fixture project for each supported stack": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 24 Dec 2026: fixtures for other stacks are not part of this change
- #1717, "A pin move that fails a fixture needs a dated hold, or a note in the release": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 24 Dec 2026: the failed canary stops the pin move; holds and release notes keep their present form

## Repository context

Owners: `.hooks/update_drops.py` owns what an update deletes; it gets the search. `.hooks/update.py` calls it after the update commit, and `.hooks/update_pr.py` calls it for the update branch before the push, because the background update writes its result only to a file and the session line names only `update-pr`. `.github/workflows/canary.yml` job `new-project` already installs the pinned Bun; the runner is a new file `tests/canary_bun.py`, because `release_canary.py` has 1,000 lines and `tests/` is already in every static gate and is not installed in projects.
Same cause: #1396: searched `.hooks` for a second place where an update deletes files: `repair_installation` retires files of an old generation at the same release; the issue is about an update to a newer release, so it is not changed.
Single source: Which paths an update deletes → the difference of the two commits; which folders belong to Hard Eng → `OWN_FOLDERS` in `.hooks/update.py`, which `maybe_installed` now reads too; the pinned Bun → `tool_setup.TOOL_VERSIONS`. All are read, none copied.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's message of 23 Dec 2026, "get all the 220+ issues done" and "giving you full autonomy right now"; the coordinator owns review, push and delivery.

Rule A, which lines does an update name (#1396)? All else as on the base.

| State | Result |
| --- | --- |
| The update deletes no file or link | No search, the result text as on the base |
| A tracked line outside Hard Eng's own folders names a deleted path as a whole path | `file:line` and the path, after the first line of the update's result, and from `update-pr` before it pushes |
| No file of a deleted skill is left | The skill's folder and each path in it count as deleted |
| The path is the end of another path or address, or the start of a longer name | Not named |
| The line is in a folder that belongs to Hard Eng, or in the release marker | Not named |
| The line was corrected on the update branch | `update-pr` does not name it |
| More than 20 lines | The first 20 and the count of the rest |
| `git grep` fails, cannot start or takes more than 10 seconds | One line says that the search failed; the update goes on |

Rule B, the fixture run (#1717): the Bun on `PATH` is the pin and each pattern passes → exit 0; another version, no Bun or a failed pattern → one `FAIL` line, exit 1.

## Acceptance + steps

- [x] Logic: Project lines that name a deleted path are searched outside the shipped files; each match is printed with file and line → `tests/test_update_drops_note.py::test_an_update_names_the_project_lines_that_still_name_a_deleted_file`
- [x] Logic: An update that deletes nothing starts no search and prints no note → `tests/test_update_drops_note.py::test_an_update_that_deletes_nothing_searches_nothing`
- [x] Logic: each match is printed with file and line by `update-pr` before it pushes, and not after the line is corrected → `tests/test_update_drops_note.py::test_update_pr_names_the_lines_before_it_pushes` and `tests/test_update_drops_note.py::test_update_pr_names_no_line_that_the_update_branch_no_longer_holds`
- [x] Logic: Only a whole path is named, a skill with no file left counts as a path, and a long list ends in a count → `tests/test_update_drops_note.py::test_only_a_whole_path_is_named`, `tests/test_update_drops_note.py::test_a_skill_folder_that_keeps_a_file_is_not_deleted` and `tests/test_update_drops_note.py::test_a_long_list_ends_in_a_count`
- [x] Logic: A search that fails, cannot start or takes too long is named in one line → `tests/test_update_drops_note.py::test_a_failed_search_is_named_and_the_update_goes_on`
- [x] Regression: an update deletes a file that a project line still names, with no notice → `tests/test_update_drops_note.py::test_an_update_names_the_project_lines_that_still_name_a_deleted_file`; fixed files `.hooks/update.py`, `.hooks/update_drops.py` and `.hooks/update_pr.py`
- [x] Logic: The canary runs the fixture with the pinned Bun → `tests/test_canary_bun.py::test_the_canary_job_runs_the_fixture_after_it_installs_bun`
- [x] Logic: A failing pattern ends the run with one FAIL line that names it; another Bun than the pin and a missing Bun fail too → `tests/test_canary_bun.py::test_a_missing_bun_ends_the_run_with_one_line`, `tests/test_canary_bun.py::test_a_failing_pattern_ends_the_run_with_one_line_that_names_it` and `tests/test_canary_bun.py::test_another_bun_than_the_pin_fails_before_any_test`
- [x] Logic: The fixture run adds less than 10 seconds and installs nothing → N/A — the timed run with the pinned Bun in Verification; the fixture has no `package.json`.

## Baseline + execution

Result: Passed
Evidence: Base 1c160c923. The tests that also fail on this machine without the change are named in Verification.
Execution: One builder: #1396, then #1717, each a failing test commit and a fix commit, so each can be taken out alone.

## Risks + recovery

The note only adds text; a failed search never stops an update. Existing tests that call the changed functions: the update and `update-pr` test files. Shared reach: `maybe_installed` keeps its answer; only its list of folders got a name. Cost: an update or an `update-pr` run that deletes files starts up to three Git processes, one of them limited to 10 seconds; an `update-pr` run whose recorded update result holds no such note reads that one file and starts none; a session start and a Stop change nothing. The fixture adds about a second to one canary job. Boundary: the note prints a file name, a line number and the deleted path, not the line's text. Limits: a path that code builds from parts is not found; a project's own file inside Hard Eng's folders, such as its own skill, is not searched; the background update shows the note only through `update-pr` or its result file; a repair at the same release names no lines; a later update run that writes another result ends the note in `update-pr`.

## ux_reference

N/A — command text and a CI step; no visual design.

## Verification

Result: Passed
Evidence: On the code of this branch over `1c160c923`. The eight test files of the changed modules gave 169 passed and 13 failed; all 13 are rows of `tests/test_update_run_cost.py`. Each compares two numbers. The first, the count of Git calls, showed one extra call in `update-pr`; after its repair every row gives the expected count. The second, the count of all started programs, differs on this cloud machine on the base alone too, because its Python starter differs; GitHub CI judges it. After the repair that file and the two files of the note and of `update-pr` gave 61 passed and the same 13. Red replay as CI runs it: the new test fails on the old code, nothing out of order. `hook_work.py` against the base: session start and the command guard make no more calls, with the CPU inside the control band. The fixture run with the pinned Bun passed and installed nothing. The repair of the extra call had no second reader. Not run here: the whole suite, which GitHub CI runs.
E2E: N/A — command output and a CI step; the update tests run a real update and `update-pr` in temporary repositories.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI or paid-media call.
Retro: Escaped bug on the base branch: an update left project lines that name a deleted file → `tests/test_update_drops_note.py::test_an_update_names_the_project_lines_that_still_name_a_deleted_file`. The note first cost every `update-pr` run one Git call, found before delivery → `tests/test_update_run_cost.py::test_a_run_that_refuses_nothing_costs_what_it_cost_before`.

Delivery target: Merge
Delivery: Pending — required remote proof.
