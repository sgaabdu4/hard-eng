# Hook work verdicts see steady rises, slower changed functions and the hook's own CPU (#1570 #1424 #1370)

Status: Complete

## Outcome + scope

`hook_work.py` says "no" for a steady rise of calls inside the noise, for a changed function that is slower and for a CPU rise in the hook's own process, and it names written files of an unknown shape on an equal run. Non-goals: a change to a shipped hook, to the present verdict line, to an exit code, or to a new option.
Journeys: N/A — a developer tool of this repository; no screen and no message channel.

## Sources + coverage

Sources: issue #1570, read in full; issue #1424 with its comments of 17 Dec 2026 (verdict rule and timing line), read in full; issue #1370 with its comment of 17 Dec 2026 (ruling for the build), read in full; the builder brief of this batch, read in full.
Reviewer: A second reader, who built nothing here, read the sources, then the plan and the code, and ran the tool seven times. Equal code read yes on every line in each run, also under load, and a slower head read no. It found that the counter stopped every Python older than 3.11 that a hook starts, that calls after the first 100 were left out without a word, that an async function read as fast, that times in milliseconds were too coarse, and that the promise about what a replay refuses was too wide. It also found that one paragraph was not clear. All are repaired below. A third reader read the port onto the newer base: nothing lost or doubled, equal hooks read yes on every line, and a planted slower function of the guard read no. It found that a renamed function whose count grows from round to round read no; that is repaired and has a test.
Deliverables: None

- #1570, "Remove the added root lookup and its plumbing": In scope — no counted run takes the extra folder roots
- #1570, "Keep the three tests of the #1526 fix green": In scope — no counted run takes the extra folder roots
- #1570, "compare the paths of base and control also when their totals are equal, and print the names that differ": In scope — an equal run names each path that the two base copies do not share
- #1570, "Equal trees must still give no head-only name": In scope — an equal run names each path that the two base copies do not share
- #1424, comment 1, "A steady rise of N calls in one function, with no steady fall elsewhere and the total inside the band, reads \"no\" and names the function with its counts": In scope — a steady rise inside the noise reads no
- #1424, comment 1, "A steady rise of N in one function and a steady fall of N in another reads \"yes\" and prints both rows with their counts": In scope — the steady call table
- #1424, comment 1, "A rise offset by a fall that changes sign between pairs reads \"no\"": In scope — the steady call table
- #1424, comment 1, "Noise that changes sign reads \"yes\". Two runs of the same pair give the same verdict": In scope — the steady call table
- #1424, comment 1, "The count for each function adds no more than a stated small bound to a counted run. The plan states the bound and the measured time before and after": In scope — the count for each function has a stated bound
- #1424, "A head whose changed function makes fewer counted calls and takes more time reads \"no\" and prints both times": In scope — a slower changed function reads no
- #1424, "A head that changes no reached function reads \"yes\" with no added run time above a stated small bound": In scope — no reached change costs at most the stated bound
- #1424, comment 2, "A changed function with a differing result is timed, and its row prints \"results differ\"": In scope — a changed function with another result is timed
- #1424, comment 2, "A changed function whose replay would start a process or write a file is listed under \"not timed\" with that reason, and is not replayed": In scope — a replay never starts a process or writes a file
- #1424, "`AGENTS.override.md` names the two new verdict lines in its hook work rule", with comment 2, "names every verdict line the tool prints after this branch": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the rule text is a change of its own, so this code can land before the agent cases of the text have run
- #1370, "A head with a 500 ms CPU loop in the hook's own process reads \"no\" on the hook CPU line for that entry": In scope — a loop in the hook's own process reads no
- #1370, "A head that only makes a gate child use more CPU reads \"yes\" on the hook CPU line, and the whole-tree number shows the rise": In scope — a gate child's CPU stays out of the hook CPU
- #1370, "A counted run loads no start file, and its counts equal a run of the tool before this change": In scope — a counted run loads no start file
- #1370, comment 1, "The present CPU half of each verdict line stays as it is": In scope — the present verdict line keeps its words and its rule
- #1370, comment 1, "on pre-push the counts decide and the whole-tree CPU band is reported as a number; a CPU-only fail with passing counts gets one rerun before any ruling": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the rule text is a change of its own, so this code can land before the agent cases of the text have run
- #1370, "The new hook CPU line is a verdict: a \"no\" on it fails the entry": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the rule text is a change of its own, so this code can land before the agent cases of the text have run

## Repository context

Base: `1c160c923` of `develop` holds newer work on the same tool: stored base counts, linked worktree counts and the counter in `hook_work_case.py`. That work does none of the three issues, so no part is dropped.
Owners: `hook_work.py` (`Clone.once`, `count_form`, `measure`, `count_lines`, `main`); `hook_work_case.py` (`OPEN_GROUPS`, `Record`). `hook_work.py` had 918 lines and stays under 970: the counter moves to `hook_work_probes.py`, the timing tables to `hook_work_rules.py`, and the wait for a hook's processes to `hook_work_case.py`.
Same cause: the #1526 fix grouped written cache names by their shape and added a root lookup for every run; the shapes helped and the lookup had no effect. A written name of an unknown shape stays unseen wherever totals are equal; searched `count_lines`, the only printer of paths.
Single source: the start files live in `hook_work_probes.py`, the new verdict rules in `hook_work_rules.py`, the replay of changed functions in `hook_work_replay.py`. No owner fits them: `hook_work.py` is full and `hook_work_case.py` owns the case and its clones. Each name joins `known-first-party` and the file lists of `hard-eng.gates.json`, so each gate reads it.

## Decisions + authorization

Blockers: None
Authority: Autonomous — the owner's message of 23 Dec 2026, "get all the 220+ issues done", and "giving you full autonomy right now". The coordinator runs the second reader, review, push and delivery.

- The ruling also lists an "equal code" line. This batch holds no issue that adds it, so the tool prints none and the rule names none (Coordinator ruling, 24 Dec 2026).
- The base's verdict line, count tables, CPU lines, stored base counts, linked worktree counts and exit codes stay, and no existing test changes. Three lines are new. An entry with "no verdict" prints none of them.
- Unknown written names: the paths of base and control print when the lowest file-open totals of all three sides are equal and their names differ, and as before when the base and control totals differ. A run where only head differs in total prints what it printed before.
- The folder of each side clone under the run's scratch folder is one name in the report, so it is no difference between base and control.
- A linked worktree still names the plain clone as `clone` for its common git folder; only the source, tool, home and temporary roots leave the counted runs.

### Stored base counts and linked worktrees

| Line | Base counts from a stored record | Linked worktree |
| --- | --- | --- |
| steady calls | the record holds the calls by function of each counted base and control run, so the line is judged; a net above 0 counts base and control again, like each other doubt | judged by itself from its own counted runs; either form with a net above 0 reads "no"; rows that differ from the plain clone print as `<entry>-linked steady`; when only the linked steady net is above 0, it is counted again with 5 runs first |
| changed function time | the recording run is a run of its own, so it needs no stored number | a changed function that only the linked counted runs reach is recorded and timed in a linked worktree |
| hook CPU | timed runs run all three sides in each run of the tool | not judged: the base times the plain clone only, for both CPU lines |

The record now needs the calls by function. Its name holds the text of `hook_work.py`, `hook_work_case.py` and now `hook_work_probes.py`, which holds the counter, so it changes with this change, and a record without the calls is not read.

The recording run uses the control clone. It holds the same hooks as the base clone, and no hook run is added to the base clone.

### Steady calls (`<entry>: steady calls head <= base: yes|no (net N)`)

A function is each Python function that was entered (file and name), and each built-in that a function called (caller and built-in). A pair is the base, head and control run of one counted round.

A record holds these counts for the base and control runs.

| Facts over all pairs | Counts as |
| --- | --- |
| head − base above 0 in each pair, control = base in each pair | a steady rise: head − base in each pair |
| head − base below 0 in each pair, control = base in each pair | a steady fall: head − base in each pair |
| any other | nothing |

The net is the largest sum of one pair over these, so a function that only got another name weighs nothing. Above 0 reads "no"; else "yes". Each steady function is printed with its counts. Fewer than 2 pairs reads "no verdict".

### Changed function time (`<entry>: changed function time head <= base: yes|no`)

A changed function is a function of a `.hooks` module whose syntax tree, without its docstring, differs. One more run of the base hook, not counted and not timed, copies the arguments of each changed function that the counted runs reached (at most 100 calls each), and times base and head on them in that process, each loaded fresh from its tree, sides in turn, 7 rounds of process CPU time, sized by the slower side.

| Facts of one reached changed function | Row | Verdict |
| --- | --- | --- |
| head's best round above the base's worst round | `changed`, both times | no |
| any other timed | `changed`, both times | yes |
| timed, with more than 100 calls | the row also says "first 100 of N calls" | by the time of these 100 |
| the two sides return or raise another thing | the row also says "results differ" | by the time |
| its arguments do not copy | `not timed`, that reason | yes |
| it starts or signals a process, writes a file or opens a connection | `not timed`, that reason; never replayed | yes |
| the base has no function of its name | `not timed`, that reason | yes |
| it is inside another function, is a context manager or is async | `not timed`, that reason | yes |
| each replay on the base raises, or the replay fails | `not timed`, that reason | yes |
| no process that called it ended normally | `not timed`, that reason | yes |

Bound: a head that changes no reached function starts no extra run; it reads the `.hooks` files of both trees and parses the ones that differ: under 1 s for up to 30 differing files.

### Hook CPU (`<entry>: hook CPU without gate children inside the control band: yes|no`)

| Facts of one Python process of a timed run | In the sum |
| --- | --- |
| its script lies in the clone or its temporary folder, and no folder between holds `pyvenv.cfg` | its own user and system time |
| any other | nothing |

The band is the present rule over the sums of the base and control runs. Each pass compares head's best sum with base's best. A timed run without any sum reads "no verdict". A process that is still alive when the hook returns is not in the sum of its run; one that ends during the next run of the same side counts there.

## Acceptance + steps

- [x] Regression: #1570, an equal run names each path that the two base copies do not share, so a written name of an unknown shape shows before a real difference comes; on the base no path prints → `tests/test_hook_work_verdicts.py::test_equal_totals_still_name_the_paths_that_the_base_copies_do_not_share`; fixed files `hook_work.py` and `hook_work_case.py`
- [x] Regression: #1424, a steady rise inside the noise reads no and names the function; on the base the only line says yes → `tests/test_hook_work_verdicts.py::test_a_steady_rise_inside_the_noise_reads_no_and_names_the_function`; fixed files `hook_work.py`
- [x] Regression: #1424, a slower changed function reads no and prints both times, also when it makes fewer counted calls; on the base no line judges its time → `tests/test_hook_work_verdicts.py::test_a_changed_function_with_fewer_calls_and_more_time_reads_no`; fixed files `hook_work.py`
- [x] Regression: #1370, a loop in the hook's own process reads no on the hook CPU line; on the base no such line exists → `tests/test_hook_work_verdicts.py::test_a_loop_in_the_hooks_own_process_reads_no_on_the_hook_cpu_line`; fixed files `hook_work.py`
- [x] Logic: no counted run takes the extra folder roots, and the three #1526 cases stay green → `tests/test_hook_work_names.py::test_pre_push_groups_pytest_writes_and_keeps_the_extra_read`
- [x] Logic: the steady call table, from recorded series → `tests/test_hook_work_rules.py::test_the_steady_call_table`
- [x] Logic: a changed function with another result is timed and its row says so, from recorded series and a real replay → `tests/test_hook_work_rules.py::test_the_changed_function_table`
- [x] Logic: a replay never starts a process or writes a file, as far as Python reports it → `tests/test_hook_work_rules.py::test_a_replay_that_would_start_a_process_or_write_is_not_run`
- [x] Logic: no reached change costs at most the stated bound and starts no extra run → `tests/test_hook_work_rules.py::test_no_reached_change_starts_no_extra_run`
- [x] Logic: a gate child's CPU stays out of the hook CPU, and the whole-tree number holds it → `tests/test_hook_work_verdicts.py::test_a_gate_childs_cpu_stays_out_of_the_hook_cpu`
- [x] Logic: the hook CPU band table, from recorded series → `tests/test_hook_work_rules.py::test_the_hook_cpu_table`
- [x] Logic: a hook that starts an older Python still runs and is counted → `tests/test_hook_work_rules.py::test_an_older_python_that_a_hook_starts_still_runs_and_counts`
- [x] Logic: a row names the calls that it did not time, and an async function is not timed → `tests/test_hook_work_rules.py::test_a_function_with_more_calls_than_are_timed_says_so` and `tests/test_hook_work_rules.py::test_an_async_function_is_not_timed`
- [x] Logic: a counted run loads no start file → `tests/test_hook_work_rules.py::test_a_counted_run_loads_no_start_file`
- [x] Logic: the count for each function has a stated bound: it adds at most 25% to the CPU time of a counted run → N/A — a measure, recorded in Verification
- [x] Logic: a stored base gives the steady line its calls, and a record without them is counted again → `tests/test_hook_work_forms.py::test_a_stored_base_gives_the_steady_line_its_calls` and `tests/test_hook_work_forms.py::test_a_record_without_calls_by_function_is_counted_again`
- [x] Logic: a steady rise over a stored base counts base again → `tests/test_hook_work_forms.py::test_a_steady_rise_over_a_stored_base_counts_base_again_and_reads_no`
- [x] Logic: a steady rise or a reached change in a linked worktree alone is judged → `tests/test_hook_work_forms.py::test_a_steady_rise_that_only_a_linked_worktree_does_reads_no` and `tests/test_hook_work_forms.py::test_a_changed_function_that_only_a_linked_worktree_reaches_is_timed`
- [x] Logic: the present verdict line keeps its words and its rule → `tests/test_hook_work_outcomes.py::test_recorded_identical_cpu_and_planted_rise`

## Baseline + execution

Result: Passed
Evidence: The base is `1c160c923` of `develop`; no commit since `62b69b1d3` touches this tool. Its `tests/test_hook_work_skill_pad.py` fails now and then, because a fake hook reads two pipes; see Verification. It stays unchanged here.
Execution: One builder. The plan; the failing tests; one fix commit for each issue; checks. The rule text is a change of its own.

## Risks + recovery

- Tests that call a changed function: the `tests/test_hook_work*.py` files; they import `count_lines`, `counted_runs`, `verdict`, `measure`, `Clone`, `Once`, `Timings`, `Measured`, `COUNTER` and `prepare_trees`.
- Shared reach: a tool of this repository only; `update.scaffold_files` ships none of these files. Other builders read its lines before a delivery.
- Cost: one more hook run for an entry only when it reaches a changed function.
- Boundary: the replay runs the head's code of this repository inside the clone, with the run's blocked network, and refuses a process start and a file write.
- Limit: only the first 100 calls of a function are timed, and the row says so. A replay refuses what Python reports to its audit hooks; it cannot refuse a named pipe, a change of the environment or a write through an open handle.
- Limit: a linked worktree has two counted pairs, so a function can rise in both by chance and print a `-linked` row. A `no` needs a count again with 5 runs.
- Cost: a stored record holds the calls by function; the session record of the standard case is about 500 KB, and at most 40 records are kept.
- Limit: on a Python older than 3.11 a function is counted by its short name, and a process of a Python older than 3.12 records no call for the replay.
- Limit: a change of a module constant or of module code is not timed. A process that still runs when the hook returns can count in the next run of the same side; no hook leaves one now.
- Recovery: revert the commits; no project holds these files.

## ux_reference

N/A — no screen.

## Verification

Result: Passed
Evidence: On the code of this branch over `62b69b1d3`, the 11 `tests/test_hook_work*.py` files, three of them new, gave 279 passed and 3 failed on the last full run. The 3 are cases of `test_a_rule_file_added_to_a_skill_reads_zero_on_every_count`: the fake hook reads two pipes, so two equal sides can read 7 calls apart. The same file on the base alone failed in 3 of 4 runs. Another run showed the same base fault as `test_reading_a_new_rule_file_still_counts`, which also failed on the base. No existing test changed. Format, lint, complexity, annotations, types, dead-code and declarations passed. The red replay gave `order: None`, `bad: 0`. Real runs on the standard case with `--base 62b69b1d3`: `--entry guard` twice, the second from a stored record, and `--entry session` once, read yes on every line. Counted run, CPU best of 7 before and after the count for each function: guard 24.3 and 27.3 ms, session 477.7 and 507.0 ms, Stop 5182.5 and 5247.1 ms, at most 12.4% more. No reached change: 13 ms for equal trees; 487 ms for 30 hook files that differ and 807 ms for the 30 largest; 6.5 s when all 333 differ. After the port onto `1c160c923`: 280 passed and 2 failed, both the base fault of the skill file. After the last repair the tests of the rules passed. Not run after the port: a real pre-push run.
E2E: N/A — no user journey; the proof is real runs of the tool, recorded here.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: Escaped bug on the base branch: a steady rise inside the noise read yes → `tests/test_hook_work_verdicts.py::test_a_steady_rise_inside_the_noise_reads_no_and_names_the_function`. The new counter stopped an older Python, found before delivery → `tests/test_hook_work_rules.py::test_an_older_python_that_a_hook_starts_still_runs_and_counts`.

Delivery target: Merge
Delivery: Pending — required remote proof.
