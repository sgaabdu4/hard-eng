# Backlog batch 48: action pins move and the daily pin check reads them (#1708)

Status: Complete

## Outcome + scope

Two action pins of Hard Eng move to their newest release, and the daily `tool-pins` check reports each action pin of Hard Eng itself that trails its newest release, with the age rule and the dated holds of the tools. Non-goals: the move of the `mise` pin, which pull request 1723 holds, a finding for the workflow files of an installed project, a move of an action pin by the bump job, a cache or a job order change in a workflow, a commit in a skill repository, the rebuild branch.
Journeys: N/A — no person uses a screen or a message here; a daily job reads pins and prints lines.

## Sources + coverage

Sources: issue #1708 (`issue-1708.md`), read in full; the coordinator's builder brief of 22 Dec 2026 for this batch (`builder-brief.md`), read in full; the coordinator's four messages of 22 Dec 2026 (the `mise` move, the pause, the rulings on the skill and the join, the ruling after review round 1), read in full; the report of review round 1 (`report-review-r1.md`), read in full
Reviewer: One second reader read only the two sources and a copy of this plan. It gave three lists. Lacking: the proof by importers, the rule for existing expectations, a closed table for the join, the list of places where a pin moved, the yes or no answers and the issue words of the report, and three smaller rules. Wrong or loose: the row of the Windows installer workflow quoted words that put nothing off and conflicted with the row of the pin moves, and the rows for the release reader, the closed list, the same words and the join did not match their acceptance lines. No source: the width of the join rule, the bump job, the skill repositories, one pin for many lines, the failed lookup and the action with no releases. Each one is repaired below.
Deliverables: None

- #1708, suggestion 1, "Move the three pins.", the two action pins: In scope — the two action pins are at their new version in each place that holds them
- #1708, suggestion 2, "Let the daily check read each action pin of Hard Eng's own workflow files, of `.hooks/shards.py` and of the shipped workflow templates, with the same age rule and the same dated holds as the tools.": In scope — an action pin gets the result of the closed table
- #1708, suggestion 3, "after a comparison on installed projects: a freshness finding for the action pins of a project's own workflow files.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "a finding for the workflow files of an installed project (it needs a comparison on installed projects first)"
- #1708, "Also seen: the scheduled `tool-pins` run failed on 2026-12-21 and 2026-12-22, because `mise` is pinned one release behind"; suggestion 1, the third pin; brief, part 1, `mise` 2026.12.14 "by the repository's own command for a pin move if one exists": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 22 Dec 2026: "Take the mise move OUT of batch 48." Pull request 1723 holds that move
- #1708, "Reported from an audit of project runs, not reproduced here: workflow files of installed projects hold action pins that are more than one major version behind.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "a finding for the workflow files of an installed project (it needs a comparison on installed projects first)"
- Brief, part 1, `actions/upload-artifact` v7.0.2, `actions/download-artifact` v8.0.2, "If a hash or a second place belongs to the pin, move each one.": In scope — the two action pins are at their new version in each place that holds them
- Brief, part 1, "Each generated copy must stay equal to its source by the repository's own sync test.": In scope — each generated copy stays equal to its source
- Brief, part 1, "Find every other place with `command grep -rn` for the old commit and the old version, also under `.agents/` and in the templates.": In scope — a search finds no old action pin in a file that this repository tracks
- Brief, part 1, the Windows installer workflow of the Flutter skill, found by that search: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: "the Windows installer workflow of the Flutter skill is NOT in this batch. It lives in an owned skill repository with its own pull requests." The report names its four lines and two pins
- Brief, part 2, "One closed list of the files that hold action pins of Hard Eng itself: its workflow files, `.github/hard-eng.yml`, the workflow text that `.hooks/shards.py` writes, and the shipped workflow templates.": In scope — one closed list names each file of Hard Eng that holds an action pin
- Brief, part 2, "Read `WORKFLOW_PINS` in `.hooks/tool_pins.py` first: if it is the owner of this list already, extend it; do not make a second owner.": In scope — `WORKFLOW_PINS` holds no file, so the list is its own name beside it
- Brief, part 2, "A pin behind it is a finding of the daily check, with the same words and the same dated hold table as a tool.": In scope — the finding and the hold line have the words of a tool, from the same hold table
- Brief, part 2, "The newest release comes through the reader that the check uses for a GitHub tool today (`github_newest` and its `fetch`). No new way to call the host. No new dependency.": In scope — `github_newest` and its `fetch` give the newest release of an action
- Brief, part 2, "The check also fails when the comment version and the commit do not belong together, only if the reader already has both facts with no added call. If it needs an added call for each pin, leave this out and say so.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "If it needs an added call for each pin, leave this out and say so." The release list names a tag and no commit of that tag, so it needs an added call; the report says so
- Brief, part 2, the eight rows of the table test; ends, "Take the expected values of a test table from the rule, never from the code's own output.": In scope — an action pin gets the result of the closed table
- Brief, part 2, "Cost: this runs only in the daily job and in `tool-pins` by hand. No hook, no check of a project and no session start may run it. Prove that with the importers of the changed functions.": In scope — only the `tool-pins` command in Hard Eng itself reads action pins
- Brief, part 2, "a cache or a job order change in any workflow, the rebuild branch": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "Not in this batch"
- Brief, notes, "No network call in a test.": In scope — an action pin gets the result of the closed table
- Brief, notes, "every place where a pin moved, and the output of the daily check command on your head with the real host if the machine lets you run it"; report, the yes or no answers and the words for the issue: In scope — the final report holds each place where a pin moved
- Brief, ends, "When a fix decides between results, write the few facts that decide it and give every combination one stated result, with "all else exactly as on the base".": In scope — a split workflow with an earlier artifact pin joins back into one job
- Brief, ends, "No check becomes weaker.": In scope — the old results of the tool pins stay
- Brief, ends, "No hook becomes slower.": In scope — a hook that loads `tool_pins.py` or `shards.py` compiles no added pattern
- Brief, ends, "Every line that a fix prints has a test of its words.": In scope — the finding, the hold line, the failed lookup line, the advice line and the count line have tested words
- Coordinator ruling, 22 Dec 2026, the join of a split workflow with other artifact pins "is accepted as part of this batch: it is a fault that this pin move would cause. It needs its red test first in the history and a plan row.": In scope — a split workflow with an earlier artifact pin joins back into one job
- Coordinator ruling, 22 Dec 2026, "The daily check will report mise until the mise pin moves. That is not a fault of this batch": In scope — the daily check command runs on the head with the real host
- Coordinator ruling after review round 1, rule P, "Every other line of the workflow is compared word for word, as on the base."; "A missing pin, a tag, a branch name, a short commit, another owner, a missing version comment: refused, as on the base.": In scope — the join refuses each other difference
- Coordinator ruling after review round 1, "the head joins and the result is byte-equal to the join of the same workflow with the present pins.": In scope — the result of the join is byte-equal to the join of the same workflow with the present pins
- Coordinator ruling after review round 1, "No pattern runs over the whole workflow text. The owner of the two places is the code that writes them; do not add a second list of step names.": In scope — the writer of the two places takes their pins
- Coordinator ruling after review round 1, "In an installed project it must load nothing new": In scope — the command loads no action pin module in an installed project
- Brief, ends, "An existing test expectation never changes to fit new code.": In scope — no existing test expectation changes
- Brief, ends, "A new blocking rule (a finding that can stop work in an installed project) needs a comparison on real projects before it lands.": In scope — only the `tool-pins` command in Hard Eng itself reads action pins
- Brief, ends, "No project, client or person name and no local path in a test, the plan, a commit message or a fixture."; "Remove dead old code only in the functions you touch": In scope — the diff stays at the owners
- Brief, ends, "The smallest change at the owner of the fault. No new check, no new option, no new dependency."; "no file passes 1,000 lines": In scope — the diff stays at the owners

## Repository context

Owners: `.hooks/tool_pins.py` (274 lines before, 296 after; the pin check and the bump), `.hooks/shards.py` (943 before, 951 after; the workflow text of the shards), `.hooks/action_pins.py` (new, 35 lines; the pin form and the file list), `.hooks/deliver.py` (335 lines; the command), `.github/workflows/tool-pins.yml` (the daily job)
Same cause: The pin of an action in `one_job` of `.hooks/shards.py` is part of an exact text comparison, so each move of the artifact pins stops the join of an older split workflow. Searched: each use of `UPLOAD`, `DOWNLOAD`, `CACHE_ACTION`, `CHECKOUT_ACTION` and `uses:` in `.hooks/`. The other readers match any commit or use the pin only in text that they write. No earlier fix of this cause.
Single source: The files that hold action pins → `ACTION_PIN_FILES` in `.hooks/action_pins.py`, a new module of about 30 lines that also owns the form of a pin. No existing owner fits: the pattern rule wants a constant pattern at module level, and hooks load `tool_pins.py` (for `masked_pins`) and `shards.py`, so a pattern there adds a compile to those hooks. Only the `tool-pins` command and the join of a split workflow load the new module. `WORKFLOW_PINS` is not that owner: it maps three tools to the form of their version in a workflow line. `move_pins` finds workflow files by folder for those tools and stays as it is. The age rule, the holds and the release reader stay at their owners. Searched `.hooks/`, `.github/`, `.agents/` and `tests/` for each old commit and version.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief of 22 Dec 2026 authorizes local commits and checks on this branch; the coordinator owns review, push and delivery.
Decision: the closed table for one pin of a listed file. A pin is a whole line of the form `uses: owner/name[/path]@<40 hex> # vX.Y.Z` or `NAME = "owner/name[/path]@<40 hex> # vX.Y.Z"`; all other text is not a pin. The first row that fits gives the result.

| The line is a pin | The release list can be read | A newer stable release is old enough | A hold names that release | Result |
| --- | --- | --- | --- | --- |
| no | any | any | any | not read |
| yes | no | any | any | a failed lookup line, exit 1 |
| yes | yes | no | any | no line |
| yes | yes | yes | yes | the hold line |
| yes | yes | yes | no | a finding, exit 1 |

The results for a failed lookup, a release that is too young, a hold and an action with no releases are those of a tool today, because the same code gives them.

Decision: the closed table for the join of a split workflow when the project has no shards (rule P of the coordinator's ruling after review round 1, 22 Dec 2026). The two places are the `uses:` line of the generated upload step and the `uses:` line of the generated download step. A pin of a place is the whole value `actions/upload-artifact@<40 hex> # v<number>.<number>.<number>`, or the same with `download-artifact` in the download step, with the indent and the key of the generated line.

| Every line outside the two places is word for word the generated split form | Each of the two places holds the present pin or a pin of that place | Result |
| --- | --- | --- |
| yes | yes, both hold the present pin | one job, as on the base |
| yes | yes, one or both hold another pin | one job, the one named difference from the base |
| yes | no | no change and the note, as on the base |
| no | any | no change and the note, as on the base |

`split_job` writes the two places, so it also takes the pins for them. `one_job` writes the split form again with the pins of the project and compares the whole text word for word. The joined workflow has no shard steps, so no pin of the project is lost.

Decision: one action at one version is one pin, also when several lines or paths hold it; one action at two versions is two pins. A version that has two different commits is one pin, because the commit is not compared (see the left-out row above).
Decision: `ACTION_PIN_FILES` holds `.github/hard-eng.yml`, the four workflow files with a pin (`canary.yml`, `hard-eng.yml`, `pr-text.yml`, `tool-pins.yml`) and the three modules that write workflow text with a pin (`.hooks/shards.py`, `.hooks/local_stack_setup.py`, `.hooks/nightly_e2e_workflow.py`). `release-source.yml` holds no pin.
Decision: the bump job does not move an action pin, because a move needs the commit of the new tag, which the release list does not hold. It works as on the base ("all else exactly as on the base").

## Acceptance + steps

- [x] Regression: a split workflow with an earlier artifact pin joins back into one job when the project removes its shards, as it does on the base before a pin move; every other difference still stops the join (brief, ends, "all else exactly as on the base"; coordinator ruling, 22 Dec 2026; the second closed table; the fix changes `.hooks/shards.py`) → `tests/test_shard_workflow.py::test_removing_shards_joins_a_split_workflow_with_an_earlier_artifact_pin` + `tests/test_shard_workflow.py::test_removing_shards_leaves_a_workflow_that_is_not_the_generated_form`
- [x] Logic: the join refuses each other difference: the four families of review round 1 (a missing pin, another owner, text that is no `uses:` line, another artifact step), a pin that is not of the form of its place, and each other changed line (rule P1 to P3; the second closed table) → `tests/test_shard_join.py::test_a_shared_step_that_differs_in_the_tests_job_stops_the_join` + `tests/test_shard_join.py::test_a_value_that_is_no_pin_of_its_place_stops_the_join` + `tests/test_shard_join.py::test_a_difference_outside_the_two_generated_pins_stops_the_join`
- [x] Logic: the result of the join is byte-equal to the join of the same workflow with the present pins (rule P, the oracle rows) → `tests/test_shard_join.py::test_other_pins_in_the_two_generated_lines_join_to_the_same_workflow`
- [x] Logic: the writer of the two places takes their pins, and no pattern runs over the whole workflow text (rule P4) → N/A — read from the diff of `split_job` and `one_job`; one pattern must match one whole line, and it sees only lines that differ; review round 2 confirms it
- [x] Logic: the command loads no action pin module in an installed project (coordinator ruling after review round 1) → `tests/test_tool_pins.py::test_the_command_loads_no_action_pin_module_in_an_installed_project`
- [x] Logic: an action pin gets the result of the closed table: current; one patch behind; one major behind; a release younger than the age rule; a held pin; a pin with a path; a pin text inside a Python pattern or a test string; two pins of one action at two versions; an unreadable release list. The replies are saved, so no network call is made (#1708, suggestion 2; brief, part 2) → `tests/test_tool_pins.py::test_an_action_pin_gets_the_result_of_the_table`
- [x] Logic: `github_newest` and its `fetch` give the newest release of an action, so there is no new way to call the host (brief, part 2) → `tests/test_tool_pins.py::test_an_action_pin_gets_the_result_of_the_table`
- [x] Logic: the finding and the hold line have the words of a tool, from the same hold table (brief, part 2) → `tests/test_tool_pins.py::test_an_action_pin_prints_the_words_of_a_tool_pin`
- [x] Logic: the finding, the hold line, the failed lookup line, the advice line and the count line have tested words (brief, part 2 and ends) → `tests/test_tool_pins.py::test_an_action_pin_prints_the_words_of_a_tool_pin`
- [x] Logic: one closed list names each file of Hard Eng that holds an action pin, and each `uses:` line of those files is read; `WORKFLOW_PINS` holds no file, so the list is its own name beside it (brief, part 2; the decision on `ACTION_PIN_FILES`) → `tests/test_tool_pins.py::test_the_closed_list_names_each_file_that_holds_an_action_pin`
- [x] Logic: the daily job checks out each file of the closed list (brief, part 2, "the daily pin check reads the action pins of Hard Eng") → `tests/test_tool_pins.py::test_the_daily_job_checks_out_each_file_of_the_closed_list`
- [x] Logic: only the `tool-pins` command in Hard Eng itself reads action pins; the same command in an installed project and the bump job read none (brief, part 2, cost); the importers are `deliver.py` for the command, `dependency_bump.py` for the bump and `dependency_versions.py` for `masked_pins` → `tests/test_tool_pins.py::test_only_the_command_in_hard_eng_reads_action_pins`
- [x] Logic: a hook that loads `tool_pins.py` or `shards.py` compiles no added pattern (brief, ends, "No hook becomes slower.") → N/A — read from the diff: the new patterns are in `.hooks/action_pins.py`, which those two load only inside `tool_pins_command` and `one_job`; an import of both files does not load it; the hook work is in the Verification section
- [x] Logic: the old results of the tool pins stay (brief, ends, "No check becomes weaker.") → `tests/test_tool_pins.py::test_a_trailing_pin_fails_unless_held` + `tests/test_tool_pins.py::test_a_held_pin_moves_nothing_and_a_failed_lookup_is_named`
- [x] Logic: a search finds no old action pin in a file that this repository tracks, except plans of earlier batches (brief, part 1) → N/A — a search, not a test; it found no file
- [x] Logic: the two action pins are at their new version in each place that holds them in this repository (#1708, suggestion 1; brief, part 1) → `tests/test_shard_workflow.py::test_the_workflow_keeps_the_fallow_report_only_when_a_check_fails`
- [x] Logic: each generated copy stays equal to its source (brief, part 1) → `tests/test_shard_workflow.py::test_own_workflow_is_the_generated_shard_form`
- [x] Logic: the daily check command runs on the head with the real host; until pull request 1723 lands it names `mise` and no action (brief, notes; coordinator ruling, 22 Dec 2026) → N/A — a read of outside release lists, not a test; on `478c27998` it ended with exit 1, read every release list and named `mise` as the only finding (`tool-pins-final.log`)
- [x] Logic: no existing test expectation changes; the pin text in `tests/test_local_stack.py` is an input (brief, ends) → N/A — read from the diff of `tests/`: each change of an existing test file adds lines, but for the pin text of that input
- [x] Logic: the final report holds each place where a pin moved, the output of the daily check, the yes or no answers and the words for the issue (brief, notes and report) → N/A — read from the reports of 22 Dec 2026
- [x] Logic: the diff stays at the owners: no new option or dependency, one new module with its reason in the Single source line, no dead code left in the changed functions, no private name or path, and no file passes 1,000 lines (brief, ends) → N/A — read from the diff and `wc -l`; the longest changed file is `.hooks/shards.py` with 951 lines

## Baseline + execution

Result: Passed
Evidence: On the branch point `8ce5a27e0`, the five test files that call the changed functions (`tests/test_tool_pins.py`, `tests/test_shard_workflow.py`, `tests/test_local_stack.py`, `tests/test_dependency_bump.py`, `tests/test_dependency_versions.py`) gave 249 passed, exit 0 (`base-tests.log`). The daily check command ended with exit 1: `mise` trails, and the host refused the release lists for calls without a token (`tool-pins-base.log`).
Execution: One builder. The plan, the second reader, then for each part a test commit that is red and a fix commit. The pin moves come last, so the join repair is there before the artifact pins move. Then static, quick, the commit order, the rest shard once and the `CI=true` run. The coordinator runs the hook timing, the review, push and delivery.

## Risks + recovery

- The daily check still ends with exit 1 for `mise` until pull request 1723 moves that pin. This is not a fault of this batch: this batch adds no action pin finding, and the `mise` finding is on the base too.
- The version form of a pin in the join accepts a leading zero, such as `v07.0.1`. It fits rule P2, so it is no fault (note of review round 2).
- The one-time sweep of the join changes one line at a time, on one template with three shards (note of review round 2). The test rows also change two and three lines together.
- The daily check does not find a version comment that does not belong to its commit, and the bump job does not move an action pin. Each needs an added call for each pin.
- An action that publishes tags and no releases gives no finding, the same as a tool.
- The daily job reads five more release lists from the host. It has a token, so the limit for calls without a token does not apply. A failed read is a line that names the action.
- A workflow that an older release wrote keeps its older artifact pins. Suggestion 3 of the issue owns that.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Runs on `83c57a788`, the last code commit. Static, quick and the rest shard exited 0 with 5, 7 and 22 `PASS` lines (`gate--static.log`, `gate--quick.log`, `gate--shardrest.log`). Ten focused test files: 251 and 151 passed (`r1-a.log`, `r1-b.log`). The four changed or new test files with `CI=true`: 233 passed (`r1-ci.log`). The replay of the `Regression:` test on the tree before its fix: 1 candidate, 1 red, 0 bad, `order: None` (`r1-red-proof.log`). The table of the join was red on the first join code in 31 of 83 cases (`r1-red-join.log`), and the import test was red before its fix (`r1-red-import.log`). A one-time sweep of 8,480 changed workflows against the comparison of the base, with the present pins put back in the two lines: 0 differences (`r1-sweep.log`). Nine rewrites of workflows that the base writes are equal but for the pins (`r1-forms.log`). On `478c27998`, the head before review round 1, the daily check read every release list on the real host and named only `mise` (`tool-pins-final.log`).
Hook work, measured on the final head: on `83c57a788` against its merge-base `946085a6a`, after review round 2 (`hook-timing-b48.log`). For stop, pre-push, session, guard and guard-sibling the tool prints "counts head <= base: yes; CPU difference inside the control band: yes". Imports, process starts and Git starts are equal on both sides: stop 341, 42 and 37; pre-push 2,008, 80 and 63; session 146, 5 and 4; guard 25, 0 and 0.
Review: Two rounds by two different reviewers of another model family than the builder. Round 1 on `478c27998` had 1 must fix (the join accepted more than the base) and 1 worth fixing (the command loaded the pin module in an installed project); both are repaired. Round 2 on `83c57a788` is clean, with 0 must fix (`review-83c5.txt`).
Not checked: the whole test suite on one machine, macOS, the daily job on its host with the new checkout of two folders, and the daily check on the real host after `478c27998`.
E2E: N/A — no user journey; a daily job reads pins and prints lines.
Real service: N/A — no outside service is changed; the daily check only reads public release lists, as on the base.
AI calls: N/A — no model call.
Retro: One fault from develop: a move of the artifact pins stops the join of an older split workflow. The gate that should have caught it is the tests gate, so the escaped-bug step added a case there before the fix → `tests/test_shard_workflow.py::test_removing_shards_joins_a_split_workflow_with_an_earlier_artifact_pin`. Review corrections: the first join rule was wider than the base, because it removed pins from the whole text → `tests/test_shard_join.py::test_a_shared_step_that_differs_in_the_tests_job_stops_the_join`; the command loaded the pin module before it asked if the project is an installed one → `tests/test_tool_pins.py::test_the_command_loads_no_action_pin_module_in_an_installed_project`. Failed checks: static refused a constant pattern inside a function → the patterns have their own module, and the existing rule holds the prevention; a format difference in a new test file, found by the formatter before the first gate → None — the existing gate finds it. No new rule text and no new check.

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the PR, runs the ship stages and lands it.
