# Backlog batch 55: a wrong Regression row is found at the fix, and a push stays fast (#1634)

Status: Complete

## Outcome + scope

This change is slice 1: a `Regression:` row that CI will fail is shown to the agent at the fix, by the first quick run after the row and its fix commit exist. The other slices are planned here and built later: slice 2 (a push reads kept results and starts no proof), slice R6 (no row without a line) and slice 3 (proofs first in CI). Non-goals: any change of the push or of the CI job order in this change, a kept Python proof in the default check, a static reader that guesses from imports, and any new option.
Journeys: N/A — no person uses a screen here; an agent reads printed lines.

## Sources + coverage

Sources: Issue #1634 with its notes, read in full; Issue #1634, note of 22 Dec 2026 with the new order of work, read in full; builder brief for batch 55 with its coordinator notes, read in full; coordinator message of 22 Dec 2026 with rule R6, read in full; coordinator rulings of 22 Dec 2026 on the ten choices, read in full; coordinator rulings of 22 Dec 2026 on the record key and the open fix, read in full; coordinator rulings of 22 Dec 2026 on the head part and the move, read in full; coordinator message of 22 Dec 2026 with five points before review round 1, read in full; coordinator ruling of 22 Dec 2026 on the Python calls of a repeat, read in full; record of review round 1 and the coordinator rulings on it, with their addendum, read in full; coordinator rulings of 22 Dec 2026 on the two open points of rule H, read in full; record of review round 2 and the coordinator rulings on it, with their addendum, read in full; record of review round 3 and the coordinator rulings on it, read in full; record of the closed check and the coordinator rulings on it, read in full.
Reviewer: A second reader read only the sources and the draft plan and listed 30 points. Repaired: the closed table has an order and its missing states; only a proved row is recorded, so no kept result can turn off ruling 4; the record is one for each row and found by content, so a plan commit loses nothing; the push run and the other narrow runs are in the table; item 7 has a true authority; the open gaps of the issue and E7 and E8 have rows; the static and push parts of the open gap are split; the owed lines have tests; the old Python step is gone. The largest point, a turn that only commits its fix, is closed by the ruling on the open fix. Not taken: the reach of the push cost and the P6 and P7 records, which are slice 2.
Deliverables: None

- Brief, "One invariant": In scope — the first quick run after the fix commit fails with the proof's own line
- Brief, R1, "A quick run proves each candidate row that has no kept result for its present inputs.": In scope — A quick run proves each candidate row that has no kept result for its present inputs.
- Brief, R1, "A row with a kept result costs one read.": In scope — a repeat quick run with every row kept starts no process and reads one record
- Brief, R1, "A quick run with no candidate row starts no added process and reads no added file": In scope — A quick run with no candidate row starts no added process and reads no added file
- Brief, R2, "If Python proofs have no kept result, part 1 needs one": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026, ruling 6: "Python keep: NOT in slice 1"
- Rulings, 6, "without a Python keep, does a repeat quick run on an unchanged commit with an unchanged tree start a Python proof again?": In scope — a repeat quick run of the same state starts no process, also for Python
- Brief, R3, "The push hook starts no test and no test tool.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: "Slice 2 waits for one more answer from you."
- Brief, R3, "Closed table, one result for each state of a candidate row": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: "Slice 2 waits for one more answer from you."
- Rulings, "Walk your push table through these three sequences", answered in Repository context, part 4a: In scope — a row is found by content
- Rulings on the record key, "build key A in slice 1": In scope — a row is found by content
- Rulings on the open fix, "three quick runs with three different edits of the open fix start one proof": In scope — three quick runs with three different edits of the open fix
- Rulings on the open fix, "in slice 1 a test proves that the quick run after the commit starts no proof": In scope — the quick run after the commit
- Ruling on the head part, "yes, with the row's fix files only, but judged by commit and not by edit": In scope — a committed edit of a fix file that breaks the test fails the next quick run
- Ruling on the head part, "So three edits of an open fix start one proof before the fix and one head run, as now.": In scope — an open edit of a fix file, and its commit
- Ruling on the head part, "A commit of the same content that was proved starts nothing.": In scope — the commit of the proved content
- Ruling on the move, "Move the choice of one named gate to `check_scope.py`": In scope — the choice of one named gate moves to `check_scope.py` with no change of behaviour
- Rulings on the open fix, "A row whose test is not committed yet is not judged and prints no line and no stop.": In scope — A row whose test is not committed yet is not judged and prints no line and no stop.
- Rulings on the open fix, "your sequence 2": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: "A test proves that in slice 2"
- Rulings, 4, "With `--plan-stage Ready` a test that fails at the head prints its line and does not fail the quick run. In each other quick run it fails.": In scope — With `--plan-stage Ready` a test that fails at the head prints its line and does not fail the quick run. In each other quick run it fails.
- Rulings, 7, "one search for each new commit": In scope — one search for each new commit
- Rulings, 7, "The run with none must be equal to the base.": In scope — A quick run with no candidate row starts no added process and reads no added file
- Rulings, 8, "one sentence of `plan-checks.md` in each slice": In scope — the text of `plan-checks.md` says what the quick check proves
- Message with five points, 1, "Reword in one commit if a reader takes it wrongly.": In scope — the text of `plan-checks.md` says what the quick check proves
- Ruling on a repeat, "the repeat run (b) imports none of the proof modules": In scope — a repeat quick run with every row kept loads no proof module
- Message with five points, 5, "A new module-level pattern that only a failure path needs becomes plain string code.": In scope — the lines of the failed proofs are found with plain string code
- Rulings on round 1, H1b, "The closed set has FIVE results: `passed`, `failed`, `error`, `skipped`, `not run`.": In scope — one owner maps each report of each runner to one of the five results
- Rulings on round 1, H2, "proved if and only if `failed` before the fix and `passed` at the head": In scope — one owner maps each report of each runner to one of the five results
- Rulings on round 1, H3b, "The quick run blocks on proof of a wrong row only": In scope — an error before the fix still blocks
- Rulings on round 1, "`error` at the head is not `failed`: the quick run owes it with its own true words.": In scope — a run with no result is owed
- Rulings on round 1, "The default check with suites left to CI refused it on the base, so it still refuses it": In scope — a set-up error at the head is refused where CI owns the suites
- Rulings on round 1, "`skipped`, and each other `not run`": In scope — a skipped test is owed and not run again
- Rulings on the two open points, 1, "a set-up error at the head gets its own true words": In scope — a set-up error at the head is refused where CI owns the suites
- Rulings on the two open points, 2, "an expected failure at the head is proof of a wrong row": In scope — an expected failure at the head blocks the quick run
- Rulings on the two open points, X3, "An expected failure BEFORE the fix stays as you built it": In scope — an expected failure before the fix is owed
- Rulings on round 2, rule E, "The report and the exit code agree, or the result proves nothing": In scope — a report that its exit code contradicts proves nothing
- Rulings on round 2, "At the head (E2, E4, E8) | Owed, not a block, with own true words": In scope — a report that its exit code contradicts is owed and not run again
- Rulings on round 2, item 1, "Add the stop for an expected failure at the head, and the owed state of E2": In scope — the text of `plan-checks.md` says what the quick check proves
- Rulings on round 2, item 2, "State this in the plan in one sentence": In scope — an expected failure at the head blocks the quick run
- Rulings on round 2, item 5, "the printed line names the state and does not print raw report events as its tail": In scope — a skip before the fix is refused by its name where CI owns the suites
- Rulings on round 2, addendum, G1 to G4, the comparison with the base: In scope — Every row that fails on the base still fails, in the same run or an earlier one.
- Rulings after round 2, "The 36 cells (a plain skip at the head, default check where CI owns the suites) are REFUSED again": In scope — a skip at the head is refused where CI owns the suites
- Rulings after round 2, a check that runs the suites passes an owed row whose test is skipped, when the two names differ: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: "Not in this branch: choices 1 and 2. I file the fault of `develop` as its own issue"
- Rulings on round 3, rule C, "the class of each row is the class of `develop`": In scope — a row whose test gets no verdict has the class of the base where CI owns the suites
- Rulings on round 3, C4, "the line names the real cause": In scope — a row whose test gets no verdict has the class of the base where CI owns the suites
- Rulings on round 3, cause 2, "The line says what the runner reports": In scope — an expected failure before the fix is owed in the quick run with its own words
- Rulings on round 3, rule D, "in this slice the quick run starts no proof for a Dart row": In scope — a Dart row is owed in the quick run and starts no proof
- Rulings on round 3, a proof of a Dart row at the fix (#1784): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: "I file the issue for Dart rows at the fix"
- Rulings on round 3, D4, D5 and cause 4, the words of the rule text: In scope — the text of `plan-checks.md` says what the quick check proves
- Rulings on the closed check, rule W, "a printed step holds only what is true for every input of its row": In scope — a row whose test gets no verdict has the class of the base where CI owns the suites
- Rulings on the closed check, rule Y, "the rule text says only which changes start a run": In scope — the text of `plan-checks.md` says what the quick check proves
- Rulings on round 1, H5, "a repeat starts no test": In scope — a skipped test is owed and not run again
- Rulings on round 1, H6, "Never weaker than the base": In scope — Every row that fails on the base still fails, in the same run or an earlier one.
- Rulings on round 1, finding 4, "accepted as a stated limit, with three conditions": In scope — the text of `plan-checks.md` says what the quick check proves
- Rulings, 10, "Static and single-gate runs start no proof and print no new line.": In scope — Static and single-gate runs start no proof and print no new line.
- Rulings, "Its quick row takes the new expected value openly": In scope — a quick run starts the proofs through the new path
- Brief, R4, "Do NOT build a static reader": In scope — no code reads the imports of a test to judge a row
- Brief, R5, and the note, part 3, "The proofs run before the long gates, and proofs that do not depend on each other run together.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "It waits for batch 53. Plan it; do not build it."
- Coordinator message, R6, "a row that the machine does not judge prints one line with its reason": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026, ruling 9: "in slice R6, after batch 44 lands and after the comparison on real projects. Not now."
- Coordinator message, "Where the form can be judged with small work (a parameter in the name, a part file), say the cost; I rule after the plan.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026, ruling 9: "Yes, judge the D1 rows, in slice R6"
- #1634, item 1, "Every candidate ends in one of three states that the run prints": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026, ruling 9: "in slice R6, after batch 44 lands"
- #1634, open gap, "A quick, static, single-gate or push-hook run does not yet name each outstanding proof and where it runs.", the quick run: In scope — A quick run proves each candidate row that has no kept result for its present inputs.
- The same gap, static and single-gate runs, refused by ruling 10: In scope — Static and single-gate runs start no proof and print no new line.
- The same gap, the push: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: "Build slice 1 only now, after two small plan answers."
- #1634, "The default local command does not yet produce fresh coverage by itself.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: "Build slice 1 only now, after two small plan answers."
- #1634, "a failed lockfile gate still owes every proof": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: "Build slice 1 only now, after two small plan answers."
- #1634, items 2, 3, 5 and 8, landed before this base (#1645, #1656, #1674, #1699); their tests stay: In scope — Every row that fails on the base still fails, in the same run or an earlier one.
- Brief, first clause, "never weaker than the base": In scope — Every row that fails on the base still fails, in the same run or an earlier one.
- Brief, first clause, "No option, flag or environment value turns a proof off.": In scope — No option, flag or environment value turns a proof off.
- Brief, E1: In scope — the first quick run after the fix commit fails with the proof's own line
- Brief, E2 and E3, the push table and its printed commands: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: "Slice 2 waits for one more answer from you."
- Brief, E4, "start no more processes than on the base", the quick run; the push part is slice 2: In scope — A quick run with no candidate row starts no added process and reads no added file
- Brief, E5, "name the tests that prove each old stop still stops": In scope — Every row that fails on the base still fails, in the same run or an earlier one.
- Brief, E6, "No file passes 1,000 lines. No test is removed to make room.": In scope — No file passes 1,000 lines. No test is removed to make room.
- Brief, E7 and E8, the reader step and the last runs: In scope — static 5, quick 7, rest 22, and the changed test files with `CI=true`
- Note, "a hook run with nothing to judge does not get slower": In scope — A quick run with no candidate row starts no added process and reads no added file
- #1634, item 4, "or the push names it as missing": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: "Slice 2 waits for one more answer from you."
- #1634, item 6, "Row faults that need no test run are reported at the first run after the row or its fix commit exists": In scope — An order fault that the search finds fails the quick run.
- The last review of this branch, 23 Dec 2026, a false stop: an open row beside a committed fix failed the quick run with an order fault: In scope — a quick run gives no order fault for a row whose test no commit of the branch adds
- The coordinator's note on the same review, two smaller points (proved rows counted where they are found; a branch of code that no run reaches): In scope — two rows of one Dart test are one owed proof
- #1817, "Each text says when the quick check judges the commit order and when it proves a row.": In scope — five texts say when the quick check judges the commit order and when it proves a row
- #1634, item 7, "A duplicate-code finding does not wait for CI": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: "Build slice 1 only now, after two small plan answers."
- #1634, "The rebuild branch has no regression proof yet; its plan needs a row for it.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "You work on today's Hard Eng in your own worktree."

## Repository context

Owners: `.hooks/proof_owner.py` (which proofs a run starts, and their kept results), `.hooks/run_recap.py` (`Tally`, the words and counts of the proofs), `.hooks/plan_tests.py` (`unchanged_plan_test_problem` gets each changed plan of the branch in every run), `.hooks/process_group.py` (`finish_check`, the one door of a check), `.hooks/failed_gates.py` (what the Stop hook shows of a failed check), `.hooks/proof_packages.py` (what a kept proof depends on, and the rows of a quick run that their records still prove). Slice 2: `.hooks/push_text.py`.
Same cause: one cause, a proof result that no earlier run asked for. Earlier work: #1645 and #1674 (each proof prints its state), #1656 (the default check proves rows when CI owns the suites), #1699 (three faults in one run), #1702 (a proof runs one time for its inputs). They helped for the default check. They did not reach the quick run and the push.
Single source: the state of each row lives in one record, written by the run that judged it and read by the quick run and the push; the words of a proved, failed or owed proof stay in `.hooks/run_recap.py` and `.hooks/regression_reports.py`.

### 1. The flow today

"Here" means that the project runs its suites on the machine. "CI" means that `shipping.pre_push_checks` is `"ci"` on the remote base. The last column names the rows that end with no proof and no line; D1 to D8 are in the next table.

| Run | Suites run here | Suites left to CI | Rows with no line |
|---|---|---|---|
| Static (`check --static`) | No proof, no line. `finish_check`, `process_group.py:538` | The same | All |
| Quick (`check --quick`) | No proof, no line. The same line. The branch history is not read: `judged_stage`, `change_size.py:831` | The same | All |
| Stop hook | Runs `check --quick --base <session base>`, with `--plan-stage Ready` in a build: `check_words`, `agent_hooks.py:665`. No proof, no line | The same | All |
| Default (`check`) | Proofs after every gate: `check_regressions`, `proof_owner.py:592`. Prints `FAIL …`, `regression proof owed: …` and the count line (`Tally.report`, `run_recap.py:60`) | Proofs after every gate that is left: `_ci_proofs`, `proof_owner.py:590`. It runs each named test at the head first. The same lines, and the recap | D1 to D7 |
| One gate (`check --gate`) | No proof, no line. `process_group.py:538` | The same | All |
| Default with `--related-tests`, `--without-dependents` or a language filter | No proof, no line. `proof_owner.py:573` | The same | All |
| Push hook | `check --base <base> --without-dependents --related-tests` in a copy: `push_check`, `push_text.py:443`. The gates run, also the tests gates. No proof, no line. After a full pass on this commit it runs nothing or `--quick`: `spared`, `push_text.py:114` | `check --commit-secrets`: `push_checks`, `ship_actions.py:610`. Plan checks, text rules and the secret scan (`push_text_checks`, `push_text.py:484`). No gate, no proof, no line | All |
| CI, one job | Proofs after every gate, `proof_owner.py:592` | The same | D1 to D8 |
| CI, `--shard rest` | After its gates. It has no sharded tests gate, so each row prints `owed` with its reason or its shard | The same | D1 to D8 |
| CI, `--shard <n>` | After its part of the tests gate. It proves the rows whose test ran in this part | The same | D1 to D8 |
| CI, `--shard merge` | No proof. `proof_owner.py:570` | The same | All |

So in the reported project two runs can find a wrong row: a default check by hand, and the end of the CI job.

**Each way a row drops with no line in a run that does start proofs.** D1 to D3 were seen with a script that builds a small Git repository for each of 25 row forms and runs the row search of the base. D4 to D8 are read from the code and not run. No test tool was started.

| # | The row | Where it drops |
|---|---|---|
| D1 | No commit of the branch adds the test by the name in the row. Forms seen: a filled title of `test.each` (`tax 1` for `tax %i`); a filled title of a JS or Dart loop (`tax one` for `tax ${n.id}`); a test in a Dart part file, when the row names the library that `dart test` starts; an edited test that the base already had (Python and JS); a test file that is not at the head | `_late_ordered`, `plan_order_full.py:205`: `unresolved_param_problem` finds no fault, so the row gives neither a fault nor a candidate |
| D2 | No commit of the branch changes a file that the row names, and the row is not ticked | `plan_order_full.py:203` |
| D3 | The `Same cause:` line says N/A, and the plan holds a `Regression:` row | `_full_judged`, `plan_order_full.py:372` |
| D4 | The fix commit is older than the installed Hard Eng release, and the test came with or after it | `plan_order_full.py:209` |
| D5 | The plan is an old one that needs no row, and its row has a bad form | `full_regression_first`, `plan_order_full.py:328` |
| D6 | No base point, or the point is `HEAD` | `_full_order_candidates`, `proof_owner.py:127` |
| D7 | The search did not run in this check, and no earlier pass is stored for this state | `proof_owner.py:153` |
| D8 | An earlier pull request already judged the commits of the row | `plan_order_full.py:304` and `:435` |

- Both reported forms are true on this base. The parameter form drops for filled JS and Dart titles. A Python parameter with fixed values is a candidate, and one with computed values prints a fault. A Dart part file drops when the row names the library, and is a candidate when the row names the part.
- Two rows with the same test and the same fix make one proof and one line (`regression_red.py:310`). That is no drop.
- Not checked: which Hard Eng release the report used, and its 36 and 65.

### 2. Which run comes after a fix

- By `he-build`, "Focused checks": the tests of the touched files, `check --static`, lint and `hot-paths`. None starts a proof. The default check comes one time, at the end, and the same file says to run no extra full check just before a push.
- With no agent choice: the Stop hook, at the end of each turn with a changed file. It runs the quick check.
- The one place: `finish_check` in the quick run. Each agent host reaches it by the Stop hook, and a quick check by hand reaches it too. A turn can also end with no quick run (a plan-only turn, or a commit and a push in one turn). In slice 2 the push then finds no record and stops.
- The base point: the Stop hook passes the session base, which can be later than the test commit or a push. A search from there finds no candidate. So the quick run always searches and records from the branch point (`judged_point`), whatever `--base` says.
- What the agent sees: `run_check` shows only `failure_summary` (`failed_gates.py`). Two samples through that function: a proof failure alone is shown in full; beside a failed gate its line is lost. So slice 1 adds the failed proof lines to that summary.

### 3. The cost

Measured on this repository at the base, two runs each, with a script that counts process starts and file opens. No test was run.

| Fact | Process starts | Time |
|---|---|---|
| The row search (`order_problem`), 12 commits, 0 candidates | 59 | 0.47 s and 1.45 s |
| The row search, 40 commits, 2 candidates | 204 | 1.15 s and 1.50 s |
| The plan checks of a quick run, which run today | 6 to 11 | 0.08 to 0.82 s |
| The commit of `HEAD`, from Git's own files | 0 | under 0.08 s, with imports |
| The record folder, from Git's own files | 0 | under 0.001 s |
| The branch point, already held by a quick run | 0 | 0 |
| The changed files, asked beside `plan_skips` in one `listings` scope | 0 | 0 |
| The digest of the hook code, 320 file opens | 0 | 0.01 s |

The search costs more than the issue says (96 starts, 0.4 s), as it starts one `git cat-file` for each test and commit. So a push and a repeat quick run must not search.

| Case | Added to a quick run | Added to a push |
|---|---|---|
| No candidate row: no plan of the branch holds a `Regression:` row | 0 starts, 0 imports, 0 more opens: `unchanged_plan_test_problem` reads the text through `plan_text`, which keeps it for the read that comes next today | The same |
| No candidate row: a row stands, but no file that it names differs from the branch point | 0 starts, as the plan check already holds the list of changed files. The proof module is imported | The same |
| Every row kept, same commit | 0 starts. Reads: 1 search record, 1 record for each row, the changed test and settings files, the fix files of the rows, and the package facts of batch 37 | Slice 2: 0 or 1 start |
| Every row kept, later commits change no fix file of a row | The search one time for the new commit, with one more `git ls-tree` than before the head part, and no proof, then 0 | Slice 2: 1 start |
| One row with no kept result | The search (59 to 204 starts), 3 starts for each kept group, and the proof: 6 starts, or 7 with the run at the head | Slice 2: 0 or 1 start, then the stop. No search and no test |

The starts of one row, after its first proof. The table is for Python and Bun. A Dart row starts nothing in a quick run: it is owed. The first two lines and the last one are counted in small Python and Bun projects; the tests hold the others for Python.

| Case | Starts |
|---|---|
| First proof | 2 tests, 1 worktree |
| Repeat with no change | 0 |
| Later edit of the test | 2 tests, 1 worktree |
| The test still fails at the head | 1 test in each quick run |
| The test is skipped, repeat | 0 |
| The run gave an error or no report, repeat with no change | 0 |
| The run gave an error or no report, then an edit of a file | 1 test at the head, or 2 tests and 1 worktree when the head passed |
| Each case, a Dart row | 0 |
| The tests gate has no form that runs one test | 0 |

An Xcode test needs 2 starts at the head, as its result bundle is read too.

Counts by the real Stop entry, in the project of `hook_work.py` with one Python row, two rounds with equal starts. The base has the hooks of `develop` at `1750d7d35`; the head is this branch on it, with rule H.

| Run | Starts, base | Starts, head | Python calls, base | Python calls, head |
|---|---|---|---|---|
| First quick run after the fix | 40 | 58, with 2 tests and 1 worktree | 1,101,200 | 1,264,400 |
| Repeat with no change | 40 | 40 | 1,098,700 | 1,132,100 |
| After a commit that changes no fix file | 40 | 51, no test | 1,100,700 | 1,190,700 |
| After a commit that changes a fix file | 40 | 53, with 1 test | 1,100,800 | 1,232,100 |

A repeat adds no start. The first build added about 120,000 calls to it: the import of the proof modules, and the digest of the hook files. Now it adds 31,000 to 36,000. A repeat with a skipped test, or with an error at the head, has 40 starts too and starts no test. The calls of the test tool are not in the table.

- A repeat reads one more record, `rows-<key>.json`: the rows that the search found, named by the hook code, the commit, the branch point, the changed files and the text of the plans. When each row in it is still proved, `rows_hold` ends the work, and no proof module loads. Each other case goes to `.hooks/proof_owner.py`, as before.
- The inputs of a proof are the same. Two small values come from the proof modules: the settings files that the gate names and the folder of `bun test`. The row record holds them, and a repeat uses them only at the same checkout path, `PATH` and `HOME`. They follow from the gate, its variables and the settings files, which are all in the inputs. A project whose `bun test` runs in another folder than its package loads the proof modules at each run.
- The digest of the hook files stops a result of one Hard Eng state from use by another, also after a local edit of a hook. No value that the run already holds covers such an edit. So the value stays, and it is made with fewer calls for each file.

The comparison on installed projects, by the coordinator: 26 task ranges, no new fault. The search took 19 to 261 process starts and 0.29 to 1.15 s, in one timed run on a loaded machine, and 0 starts when no changed file is named by a row.

Two small records remove the repeats. Both use the store of batch 37 and its functions `read_entry` and `write_entry`, and each name is a digest.

- The search record, one for each commit: named by the hook code, the commit, the branch point and the rows. It holds, for each row, the first commit of its fix or that the fix is open, and the content before the fix. A search with a fault is not kept. So an edit on the same commit starts no search.
- The row record, one for each proved row: named by the content of the row (part 4a), so it does not depend on the commit. It holds the inputs of the quick run: the hook code, the tests gate with its settings and variables, and the installed packages. A quick run uses it only when they are the same. It also holds the head part: the blob id of each fix file of the row, as the file was on disk when the test passed at the head.

A proved row is recorded, and also an owed row whose test gave no result. The record of an owed row holds the reason. After `skipped` at the head it stays for the same content and inputs of the row, as a proved row does. After an error, after a run with no report, and after each result before the fix that proves nothing, it stays only while the whole checkout is the same. A run that could not start its tool is not kept, as it starts no test. A failed row is judged again in each quick run. An owed row with a fixed reason starts nothing.

**Answer to ruling 6.** The row record stops the repeat. `_quick_proofs` reads the records before the search and before each proof, for each language. So slice 1 builds no Python keep, no new module, no move and no `pyproject.toml` line. For Python the record takes the `uv` program, `VIRTUAL_ENV` and the name and install time of each package in the `.venv` folders from the package up to the checkout.

### 3a. The result of a named test (rule H)

`named_result` in `.hooks/regression_reports.py` is the one owner, for the run at the head and for the run before the fix. It reads only the report of a run that started this one test. `ended_run` then compares that result with the exit code of the run (rule E, below). The exit code alone cannot prove a result, but it can disprove one. The default check of a project that runs its suites here still reads the report of its tests gate, as on the base.

| Runner | `passed` | `failed` | `error` | `skipped` | `not run` |
|---|---|---|---|---|---|
| pytest, JUnit file | The case has no mark | The case holds `<failure>` | The case holds `<error>` (set-up or tear-down), or no case of the test and another case with a failure or an error, such as `collection failure` | The case holds `<skipped>` | No case of the test, no file, a file that cannot be read, more than one class for the name |
| Bun, JUnit file | The case has no mark | The case holds `<failure>` | No case of the test and another case with `<failure>`, such as `(unnamed)`; or no file and the printed line `# Unhandled error between tests` | The case holds `<skipped>`, also for `todo` | The same as for pytest |
| Dart and Flutter, JSON events | `testDone` with `success` | `testDone` with `failure` or `error` | No `testDone` of the test and another one with `failure` or `error`, such as `loading …` or `<group> (setUpAll)` | `testDone` with `skipped` | No `testDone` of the test, or no `done` event |
| SwiftPM, JUnit file | The case has no mark | The case holds `<failure>` | No case of the test and another case with a failure; a build that fails writes no file | The case holds `<skipped>` | The same as for pytest |
| Xcode, result bundle | `Passed` | `Failed` | No result of the test and another test or suite that `Failed` | `Skipped` | `Expected Failure`, `unknown`, no bundle |
| Each other command | | | | | Always: the tests gate has no form that runs one test. Known from the command, with no start |

Also `not run`: the time limit, a tool that does not start, a tree before the fix that cannot be prepared. A row with more than one case takes the first of `failed`, `error`, `skipped`, `passed` that one case has. In Dart a throw in `setUp` counts as `failed`, as the report gives it to the test.

| Result | At the head, quick run | Before the fix, quick run | Default check, suites left to CI |
|---|---|---|---|
| `passed` | Go on to the code before the fix | Fail, the present line | At the head: go on. Before the fix: fail |
| `failed` | Fail, or owed with `--plan-stage Ready` | Proved | Fail at the head; proved before the fix |
| `error` | Owed: `the runner reports an error for this test or its file` | Fail, the present line | As on the base: an error of the test fails; a file that does not load is owed |
| Expected failure | Fail, or owed with `--plan-stage Ready` | Owed: `the runner reports an expected failure of this test, not a failure; remove the expected-failure mark or call, so that the test fails before the fix` | At the head it fails, but for Xcode it is owed, as on the base; before the fix pytest fails with the same words, and Xcode is owed |
| `skipped` | Owed: `the runner reports this test as skipped; only a check in which it runs can prove it` | Owed, the same words | At the head as on the base: pytest, Bun and SwiftPM fail with true words, Dart and Xcode owe; before the fix the same: pytest, Bun and SwiftPM fail, Dart and Xcode owe. The failed line ends with `the runner reports this test as skipped` |
| `not run` | Owed with the cause | Owed with the cause | The class of the base for each cause, with the true cause in words (rule C, below) |

An expected failure at the head is proof of a wrong row, in each check but the default check of an Xcode project, which owes it as the base does: by the word of the runner the test does not pass, and it cannot while the mark stands. It is a named reason beside the result (`expected` in `Ended`) and not a sixth result. Only a field of the report decides it, never its message text:

| Runner | How its report states an expected failure | Reading |
|---|---|---|
| pytest | `<skipped type="pytest.xfail">`, for a test that ran and failed and for one that the mark kept from running (seen in a real run) | `skipped`, expected |
| Xcode | The result `Expected Failure`, a value of `TestResult` in the schema that `xcresulttool` prints | `not run`, expected |
| Bun | `test.failing` gives a case with no mark when the test fails, and `<failure>` when it passes (seen in a real run of 1.4.5). No field tells it from a pass | Stays `passed` or `failed` |
| Dart and Flutter | No such mark | None |
| SwiftPM | Not known; no Swift tool on this machine | Stays as the file says |

One marked case of a parametrized test makes the row an expected failure at the head, and before the fix a marked case beside a failed case is `failed`.

Before the fix an expected failure proves nothing: the mark can keep a test from running. A strict mark makes a pass a `<failure>`, so it is `failed`.

A test name that more than one class defines has no run of its own, so it is `not run`.

The table is for the languages that the quick run proves. A Dart row is owed there before each of these states, with `Hard Eng proves a Dart row in the full check, not at the fix`: its inputs hold each Dart file of the project, so each edit would start two test runs and a worktree again. The base starts no proof there either. #1784 is for Dart rows at the fix.

**Rule C: where CI owns the suites, the class of each row in the default check is the class of the base, with no exception.** Only the words differ, and they name the true cause. The quick run owes each of these causes.

| Cause, no verdict for the named test | Base and head | Words of the head |
|---|---|---|
| Two classes define the name | Refused | `… is defined by more than one class (<both names>), so it cannot prove the fix; write the class in the row: <path>::<Class>::<test>.` |
| The tests gate has no form that runs one test: `vitest`, `jest`, `node --test`, `python -m unittest`, `make test`, `pytest` in a variable, `bun test` in another folder than the test, `swift build`, `xcodebuild build` | Refused | `… has no run of its own, as its tests gate <gate> has no form that runs this one test, so it cannot prove the fix; make that gate run this file with <tool>.` |
| The run writes its report and does not stop within the time limit | Refused | `… wrote its report at the head, but its run did not stop within the time limit, so it cannot prove the fix; make the run of this one test stop by itself first.` |
| The machine refuses the run, such as with no disk space | Refused | `… has no run at the head (<error>), so it cannot prove the fix; repair that error and run this check again.` |
| The program of the gate is absent, no report, a report that cannot be read, no entry of the test, a file that does not load, a time limit with no report, Xcode needed | Owed | The words of the base |

A comparison ran 48 inputs through the default check of the base `56a211d87` and of this branch, with real pytest and Bun: 0 have another class. Before this rule 13 of them were owed here and refused on the base. No input was found for a time limit of the Xcode summary, as it needs macOS.

**Rule E: the report and the exit code agree, or the result proves nothing.** `ended_run` applies it one time, for each runner and each side, with `clash_of` beside it.

| Row | Report on the named test | Exit code of its run | Result |
|---|---|---|---|
| E1 | `passed`, and the last word of the report does not say that the run failed | 0 | `passed` |
| E2 | `passed` | Not 0, or the last word of the report says that the run failed | `error`: the two disagree |
| E3 | `failed` | JUnit file: not 0, and for pytest exactly 1. Dart and Xcode: any | `failed` |
| E4 | `failed`, JUnit file only | Each other one | `error`: the two disagree |
| E5 | `error` for the test | Any | `error` |
| E6 | `skipped` | Any | `skipped` |
| E7 | Expected failure | Any | As above |
| E8 | No entry of the test, and an entry with a failure or an error | Any | `error` |
| E9 | No entry of the test, and no such entry | Any | `not run` |

- The last word of a report is the `success` of the last Dart event, and for Xcode a test or a suite that `Failed`. An earlier try of a test that a retry passed does not count. A JUnit file has no such word.
- The base reads no exit code before the fix for Dart and Xcode: a formatter behind the runner can end with 0 after a failed test. So E4 does not exist there, and a pass before the fix with another exit code keeps the line of the base.
- In the default check the class of each row is the class of the base, in each cause (rule C). E8 is owed on both sides, with the words of the base. E2 is refused where the base refused it, and owed where the last word of the report denies the pass.
- In the quick run E2, E4 and E8 are owed at the head. Before the fix they fail, as the test passed at the head on the same machine.

A comparison ran the same grid through the functions of the base and of this branch: 630 cells of the default check, from five runners, each report, five kinds of other entry, exit codes 0, 1 and 2, and both sides. No cell is proved only here, and none is proved only on the base. No cell has another class than on the base. The quick run blocks no cell that the base proves.

An owed row does not fail a check that runs the suites, also at the Complete stage, as on the base. When its test is skipped, the skip rule (`plan_skips`) fails that check. It compares the name in the plan with the name in the report, as equal text. So a skipped row still passes there when the two names differ: a Bun row with a group path such as `g > tax`, a Swift Testing name, a Dart test in a group that the row names alone. For Xcode the report gives only a number of skips, so the rule finds no name. This is a fault of the base (#1779). For this reason a skip at the head stays a refusal for pytest, Bun and SwiftPM in the default check of a project that leaves its suites to CI: no other check stops such a row. For Dart and Xcode that check owes it, as on the base, so there no check stops a row whose two names differ, until #1779 is repaired.

The lines of a refusal at the head, from one function (`head_refusal` in `.hooks/run_recap.py`):

- `failed`: `<row> fails at the head, so it cannot prove the fix; make it pass at the head first.` These are the words of the base.
- `error`, only in the default check with suites left to CI: `<row> ends with an error at the head, so it cannot prove the fix; make it pass at the head first.` One landed expectation changes by the ruling: the `<error/>` row at the head of `test_wrong_result` in `tests/test_proof_owner.py`. Old: "fails at the head". New: "ends with an error at the head". A new row with `<failure/>` holds the old words.
- `skipped`, only in the default check with suites left to CI: `<row> is skipped at the head, so it cannot prove the fix; remove the skip, or run this check where the test runs.` The base said "fails at the head", which was not true. The quick run owes it with its own words.
- E2, only in the default check: `<row> passed at the head by its report, but its run ended with exit code 1, so it cannot prove the fix; make the run of this one test end with exit code 0 first.` The quick run owes it: `the report says that this test passed, but its run ended with exit code 1`. When the last word of the report denies the pass: `… but its run failed (exit code 1)`.
- E4, only in the default check: `<row> failed at the head by its report, but its run ended with exit code 0, so it cannot prove the fix; make it pass at the head first.` The quick run owes it with the same facts.
- Expected failure: `<row> is marked as an expected failure at the head, so it cannot prove the fix; remove the mark and make it pass at the head first.`

### 4. The closed table of the push (slice 2)

One function reads the record. It has two doors, one for each kind of push. CI owns the suites: `push_text_checks`, beside the plan checks. The suites run here: `finish_check` under `HARD_ENG_PUSH_REF`, in the full push check and in the `--quick` one of a spared push. A push that runs nothing, as a full check passed on this commit and base, already had its proofs in that check.

The push judges a row by the first line of this table that fits. `<row>` is `` `<test path>::<test>` ``. `<sha>` has 12 characters. P4 and P9 of the first design are gone, as the record is found by content.

| # | State | Result | Printed line |
|---|---|---|---|
| P1 | No plan that the branch changed holds a `Regression:` row, or its `Same cause:` line says N/A | Pass | None |
| P2 | No file that the row names differs from the branch point, so the row has no fix yet | Pass | None |
| P3 | No record for the content of this row | Stop | L1 |
| P5 | Proved | Pass | `Hard Eng: regression proofs: 2 proved (2 from an earlier check), 0 failed, 0 owed.` |
| P6 | Failed: the test passes before the fix, or ends there with an error | Stop | The proof's own line, word for word |
| P7 | The test fails at the head | Stop | The proof's own line, word for word: `<row> fails at the head, so it cannot prove the fix; make it pass at the head first.` |
| P8 | Owed, because this machine cannot prove it | Pass, CI judges | `Hard Eng: regression proof owed: <reason>: <row>.` |
| P10 | The check judged the row as one that it cannot prove from the history (D2 to D8) | Pass, CI prints the same line | The R6 line of the row |

- L1: `Hard Eng: regression proof missing: no check has judged <row> on commit <sha>. Run python3 .hooks/hard-eng.py check --quick --base <branch point> in a checkout of that commit, then push again.`
- The reasons of P8 are a closed list, all in the code today: no tests gate at its path, a language with no run before the fix, `Podfile.lock` or `Package.resolved` in the fix, Xcode needed on macOS, no parent commit, no report from the run (also a time limit), a test that the report does not name, and more than one tests gate with no report that names it.
- The R6 lines use the form that the code has: `Hard Eng: regression proof owed: <reason>: <row>.` The reasons, one for each drop that slice R6 does not judge (it judges D1): D2 `no commit of this branch changes a file that the row names, so no proof ran`; D3 `the Same cause line of its plan says N/A, so no proof ran`; D4 `its fix is older than the installed Hard Eng release, so no proof ran`; D5 `the row has a form that Hard Eng cannot read, so no proof ran`; D8 `an earlier pull request judged its commits`. D6 and D7 have no row list: one line says that no row was judged, and why.
- Slice 2 also records a failed row and an owed row, for P6, P7 and P8. A quick run does not use such a record. A failed install is owed in the quick run, so the push passes it as P8.
- What the push must catch and a quick run does not: a row whose committed fix differs from the record (3d), and a kept proof after a rebase that changed a file which the test reads and the row does not name.
- The stop adds a failure and hides none: the plan checks, the text rules and the secret scan of the push still run and print.
- The test that follows L1 runs the printed words in a real checkout, then pushes again and expects P5.

### 4a. The record key

By the coordinator's ruling a row is found by content. The first design found it by the commit, and each of sequences 2 to 4 then ended in a stop.

The key of a row:

1. The row: its test and its files.
2. The tests: the content of each test file that the branch changed and that the tree before the fix takes from the checkout. This holds the test of the row.
3. The code before the fix: the blob id of each other file as it was before the first commit that changes a file of the row, for each file that the branch had changed by then and for each changed file of the row.
4. The order: the test stood in the branch before that commit. The search proves it, and only then the row is recorded. In slice 2 the push reads it from the log.

Beside the key, the record holds the head part: the blob ids of the row's fix files on disk when the test passed at the head. It is judged by commit and not by edit. A quick run reads the ids of the last commit from the search record.

Plans are no input. For an open fix, part 3 is the last commit. So an edit of the open fix changes no part of the key, and the commit of exactly that fix gives the same key.

| # | Sequence | Result with this key | Starts at the push (slice 2) |
|---|---|---|---|
| 1 | Quick run on a clean commit, push | Pass | 0 |
| 2 | Quick run with an open fix or other open changes, commit exactly those, push | Pass | 1 |
| 3 | Quick run, plan commit, rebase onto a moved base that changes no file of the branch, push | Pass | 1 |
| 3b | The same, but the base changes a file that the branch changed too | Stop if it is a fix file, a test file or a file changed before the fix; else pass | 1 |
| 3c | Quick run, then a commit that edits the fix again, quick run, push | Pass when the test passes at the head; else the quick run fails and the push stops | 1 |
| 3d | Quick run, then a commit that edits the fix again, push in the same turn | Stop, as the committed content differs from the head part | 1 |
| 4 | Quick run, fixup folded into the test commit or the fix commit, same end tree, push | Pass | 1 |
| 4b | The same, but the fixup moves a code change to before the fix, or puts the test in the fix commit | Stop | 1 |

The one start is `git log --raw` from the branch point. A script on made-up repositories gave the results of 1, 2, 3, 4 and of three changes that must not find the record: a new test helper, a base commit that edits a fix file, and a test joined with its fix in one commit. Rows 3b and 4b are read from the key.

The rule of the key, by the ruling on round 1: a kept result is used only for the same test files, the same fix files before the fix, the same installed packages and the same Hard Eng hook files.

What the key can miss, each a stated limit. CI still judges those rows.

- A file that only the new base changed and that the test reads. The reproduction of the reviewer: the test is `assert total(2) >= 2 * RATE`, and `RATE` stands in a file of the base. The quick run proves the row. Then the base sets `RATE = 1`, and the branch rebases. The quick run still says `1 proved (1 from an earlier check)`. With no record, the same tree gives `passes on the code before the fix`. To close it, the key needs the whole tree before the fix, and each rebase then proves each row again.
- A hand edit in a merge commit.
- An edit of a code file that the row does not name, when that edit breaks the test at the head.
- A broken fix that is committed and pushed in one turn (3d). Slice 1 does not see it. Slice 2 reads the record at the push and must not pass a row whose committed fix content differs from the record.
- An open edit that breaks the test, until its commit. A turn that only commits an edit which the last Stop check saw starts no quick run, as the files are the same (`kept_reply`, `agent_hooks.py`). So that edit is judged at the next quick run with a changed file, at a quick check by hand, in the full check, or at the push of slice 2.
- At a push also the installed packages, the variables and the settings outside the branch (ruling 3).
- A test input that Git ignores: the key does not hold it, and the tree before the fix does not get it.

A fix file that Git stores with other bytes than the checkout holds (other line ends, LFS) gets no record: `git hash-object` compares the two, also before a record from the time before the conversion is used, so each quick run proves such a row again.

An untracked test input goes into the tree before the fix, so it is part of the proof. Two results follow, in the full check too. Files that tests write into a test folder start the proof again until Git ignores them. An untracked `conftest.py` that needs the fix refuses a right row, as it does once it is committed; the printed line names that file.

### 5. The slices

The limit is 1,000 lines for each file. "Now" is the base.

| Slice | File | Now | After (estimate) |
|---|---|---|---|
| 1, at the fix | `.hooks/proof_owner.py` | 605 | 852 |
| | `.hooks/branch_cache.py` | 84 | 108 |
| | `.hooks/proof_packages.py` | 371 | 801 |
| | `.hooks/run_recap.py` | 178 | 327 |
| | `.hooks/regression_reports.py`, gets the one owner of a result | 921 | 983 |
| | `.hooks/dart_test_report.py`, gets the Dart reader and the lines of a Dart run before the fix | 148 | 245 |
| | `.hooks/plan_tests.py` | 443 | 456 |
| | `.hooks/failed_gates.py` | 84 | 87 |
| | `.hooks/process_group.py` | 997 | 900 |
| | `.hooks/regression_red.py`, `.hooks/retry_forms.py`, `.hooks/shard_discovery.py`, `.hooks/project_files.py`, `.hooks/gate_cache.py`: small moves and the digest | | under 1,000 |
| | `.hooks/check_scope.py`, gets the choice of one named gate | 45 | 174 |
| | `.agents/skills/he/references/plan-checks.md`, the text on the quick check | | |
| | `tests/test_proof_quick.py` (new) | 0 | 808 |
| | `tests/test_proof_repeat.py` (new) | 0 | 79 |
| | `tests/test_proof_results.py` (new) | 0 | 602 |
| | `tests/test_proof_states.py` (new) | 0 | 410 |
| | `tests/test_regression_red.py`, the quick row of one test | 860 | 871 |
| 2, at the push | `.hooks/push_text.py` | 595 | 615 |
| | `.hooks/proof_owner.py` | 852 | 886 |
| | `.agents/skills/he/references/plan-checks.md`, one sentence | | |
| | `.hooks/process_group.py` | 900 | 905 |
| | `tests/test_proof_push.py` (new) | 0 | 450 |
| R6, no row without a line | `.hooks/plan_order_full.py` | 495 | 540 |
| | `.hooks/run_recap.py` | 327 | 350 |
| | `.hooks/proof_owner.py` | 886 | 906 |
| | `tests/test_row_lines.py` (new) | 0 | 300 |
| 3, in CI | `.hooks/gate_runner.py` | 977 | 990 |
| | `.hooks/proof_owner.py`, `.hooks/regression_red.py`, `.hooks/run_recap.py` | | under 1,000 |

- Slice 1 and slice 2 change none of the held files and wait for no branch. Batch 39 also changes `plan-checks.md`, in the same long line, so the branch that lands second repairs a small text conflict. Slice 2 builds on slice 1. Both land after the comparison on real projects, as both add a stop.
- Slice R6 waits for batch 44, which changes `.hooks/plan_order_full.py`. The reason of a drop is known only there. Until it lands, a dropped row prints no line, as on the base, and P10 has no line. Batch 44 also changes `.hooks/plan_parent.py`, so no slice here edits that file.
- Slice 3 waits for batch 53, which holds `.hooks/gate_runner.py`.
- No new module. `.hooks/process_group.py` had room for 3 lines on the base. The choice of one named gate moves from it to `.hooks/check_scope.py`, which already decides what `--gate` may run and which only a `--gate` run loads. `select_gate`, `_is_shared`, `_package_prereq` and `NESTED_DART_ROLES` stay.

### 6. Slice 3, the plan only

- Today a numbered shard job starts the proofs after its part of the tests gate, and a project with one job starts them after every gate (`finish_check`, called at `gate_runner.py:740`). In this repository the slowest shard takes about 530 s.
- The proof needs the installed packages and the run of its test at the head. It does not need the tests gate: `_ci_proofs` already makes the run at the head.
- Smallest change: `check` in `.hooks/gate_runner.py` runs the install gates, then `check_regressions`, then the other gates. In a sharded project the `rest` job proves each row by `_ci_proofs`. A numbered shard then proves only a row that `rest` cannot prove, so no row loses its proof.
- Independent proofs together: `run_targets` in `.hooks/regression_red.py` already makes one group for each tree. The groups go through `parallel_map`, and `Tally` gets a lock. Each group has its own worktree and its own report folder.
- Not known, to be measured first: whether the `rest` job installs the test tools of each stack, and the memory of two Flutter proofs together.

## Decisions + authorization

Blockers: None
Handoff: None
Authority: Autonomous — the coordinator's brief gives this task to one builder, and the rulings of 22 Dec 2026 approve slice 1. No push and no pull request by the builder.

The rulings of the coordinator on the ten choices:

1. A push keeps its tests gates when the suites run here; R3 covers the proofs only.
2. The record is found by content (part 4a), so P4, P9 and line L2 are gone.
3. The push compares no installed packages. Stated limit.
4. With `--plan-stage Ready` a test that fails at the head prints its line and does not fail the quick run. In each other quick run it fails. The push stops (P7).
5. An order fault that the search finds fails the quick run. The search gives all its faults in one list, so a branch with a fixed row also fails for a plan-first, pin, mock or feature fault. The default check fails each of them already.
6. No Python keep in slice 1, as the row record stops the repeat (part 3).
7. One search for each new commit while a plan of the branch holds a `Regression:` row with a fix. The coordinator times the hooks with and without such a row.
8. One sentence of `plan-checks.md` in each slice; the coordinator runs the reader step.
9. The D1 rows are judged in slice R6, after batch 44 lands and after the comparison on real projects.

The ruling on the open fix: a quick run also proves a row whose fix is in the work tree and not committed, with the last commit as the code before the fix. A row whose test is not committed yet is not judged and prints no line and no stop. Order faults are judged only from commits, as today.

10. Static and single-gate runs start no proof and print no new line.

New stops of slice 1: (a) a quick run, and so the Stop hook, fails for a row whose test passes before its fix, or ends there with an error; (b) it fails for a test that fails at the head, but not with `--plan-stage Ready`; (c) it fails for an order fault. Later slices add: the push stops for P3, P6 and P7, and a D1 row can fail.

The closed table of the quick run. It is for `check --quick` outside a push. A static run, a run of one gate, a run of the push hook and each other narrow run start no proof and print no new line, as on the base. A row is looked at when the branch changed its plan, the `Same cause:` line names a fix, and a file that the row names differs from the branch point. The first line that fits gives the result.

| # | State | Result | Printed line |
|---|---|---|---|
| Q1 | An order fault in the commits | Fail | `FAIL <fault>`, as in the default check |
| Q2 | The search drops the row (D1, D2, D4, D5, D8), or its test is not committed | Pass | None, as on the base; R6 is a later slice |
| Q3 | A record for this content and these inputs exists, and no fix file has a committed content that differs from its head part | Pass | The count line with the kept number |
| Q3b | The same record, but the committed content of a fix file differs from its head part, and the file has no open edit | One run at the head. It passes: as Q3, and the record takes the present ids. It fails: Q5 or Q6 | As Q3, Q5 or Q6 |
| Q4 | No tests gate at its path, more than one tests gate, a language with no run before the fix, a tests gate that has no form for one test, a failed install, a lockfile in a Swift fix, no parent commit, Xcode needed, or a Dart row | Pass | The owed line with that reason. A Dart row starts no test and no worktree |
| Q4b | `error`, `skipped` or `not run` at the head; `skipped` or `not run` before the fix (part 3a) | Pass, recorded with the reason | The owed line with that reason |
| Q5 | The test fails at the head, or is an expected failure there, `--plan-stage Ready` | Pass | The owed line with the reason `the test fails at the head, so it cannot prove the fix; make it pass at the head first` |
| Q6 | The same, each other quick run | Fail | `FAIL` with the proof's own line |
| Q7 | The test passes at the head, and before the fix it gives `passed` or `error` | Fail | `FAIL` with the proof's own line |
| Q8 | The test fails before the fix | Pass, recorded | The count line |

With an open fix the head is the work tree, and the same table holds. A ticked row with an open fix gives the fault "names no file that a commit of this branch changes" in the default check. In a quick run that fault waits for the commit, as the ruling judges an open fix by its proof.

Decision, how a quick run judges the code before the fix: by the five results of part 3a. The path for a project that leaves its suites to CI (`_ci_proofs`) gives the run at the head, as a quick run has no report of a tests gate. That path only owes a test file that does not load before its fix. The reported rows were of this kind. In a quick run the same test passed at the head on the same machine, so the tree is the cause, and the row fails.
Decision, the Bun program of a quick run: the one on `PATH`, as in a default check that runs its suites here.
Decision, a row with no tests gate at its path, or with a failed install: owed in a quick run, not failed. The full check in CI owes it too (`_no_owner` in `regression_red.py`); only the local default check of a project that leaves its suites to CI fails it, and that stays.
Decision, the records use the store of batch 37, which honours `HARD_ENG_GATE_STORE`. The variable can only hide a record, and a missing record means one more proof, never one less.

## Acceptance + steps

- [x] Regression: the reported case, a row whose test uses a name that the fix adds, in a project that leaves its suites to CI: the first quick run after the fix commit fails with the proof's own line (brief, E1). The test starts the real Stop entry with a session base after the test commit, and reads the line in the reason of the block → `tests/test_proof_quick.py::test_the_first_quick_run_after_the_fix_shows_a_test_that_cannot_start_before_it`; fixed files `.hooks/proof_owner.py` and `.hooks/process_group.py`
- [x] Regression: the Stop hook shows the line of a failed proof also beside a failed gate (brief, invariant) → `tests/test_proof_quick.py::test_the_stop_summary_keeps_a_failed_proof_beside_a_failed_gate`; fixed file `.hooks/failed_gates.py`
- [x] Regression: a test that is skipped at the head is owed with a true reason and is not run again (round 1, finding 2) → `tests/test_proof_results.py::test_a_test_that_is_skipped_at_the_head_is_owed_and_not_run_again`; fixed file `.hooks/regression_reports.py`
- [x] Logic: a check that leaves its suites to CI refuses a row whose tests gate cannot run one test with its true cause, for `vitest run`, `jest`, `node --test` and `python -m unittest`; the base says that the test fails, and no test ran (round 1, finding 1; round 3, rule C) → `tests/test_proof_results.py::test_a_check_that_leaves_its_suites_to_ci_refuses_the_row_with_its_true_cause`
- [x] Logic: a row whose test gets no verdict has the class of the base where CI owns the suites, with its true cause (round 3, rule C) → `tests/test_proof_results.py::test_each_cause_with_no_verdict_has_the_class_of_the_base_where_ci_owns_the_suites`
- [x] Logic: a Dart row is owed in the quick run and starts no proof, also after an edit (round 3, rule D) → `tests/test_proof_quick.py::test_a_dart_row_is_owed_and_starts_no_proof`
- [x] Logic: a Bun test whose file ends with an `afterAll` that throws is refused in a check that leaves its suites to CI, as on the base (round 2, finding 1) → `tests/test_proof_results.py::test_an_after_all_of_bun_that_throws_refuses_the_test_that_passed`
- [x] Logic: a report that its exit code contradicts proves nothing, in the Dart form of a group whose `tearDownAll` throws and in each other row of rule E for Dart (round 2, finding 2) → `tests/test_proof_states.py::test_the_events_of_dart_and_their_exit_code_agree_or_prove_nothing`
- [x] Logic: a report that its exit code contradicts proves nothing, for each row of rule E in a JUnit file and in an Xcode bundle → `tests/test_proof_states.py::test_the_file_of_a_runner_and_its_exit_code_agree_or_prove_nothing`, `tests/test_proof_states.py::test_the_bundle_of_xcode_and_its_exit_code_agree_or_prove_nothing`, `tests/test_proof_states.py::test_a_pass_of_xcode_beside_a_failure_proves_nothing_and_a_retry_does_not_count`
- [x] Logic: a report that its exit code contradicts is owed and not run again, and a check that leaves its suites to CI refuses it → `tests/test_proof_results.py::test_a_report_that_its_exit_code_contradicts_is_owed_and_not_run_again`, `tests/test_proof_results.py::test_a_report_that_its_exit_code_contradicts_is_refused_where_ci_owns_the_suites`
- [x] Logic: a pass whose run fails before the fix still blocks, and its words are true → `tests/test_proof_results.py::test_a_pass_whose_run_fails_before_the_fix_still_blocks`, `tests/test_proof_states.py::test_a_pass_of_dart_before_the_fix_counts_only_when_the_last_word_gives_it`
- [x] Logic: a skip before the fix is refused by its name where CI owns the suites → `tests/test_proof_results.py::test_a_skip_before_the_fix_is_refused_by_its_name_where_ci_owns_the_suites`
- [x] Logic: a result that the base only owes is owed in the default check → `tests/test_proof_states.py::test_a_result_with_no_full_name_is_owed_in_the_default_check`, `tests/test_proof_states.py::test_an_expected_failure_with_no_full_name_blocks_only_the_quick_run`
- [x] Logic: a quick run owes a row whose tests gate cannot run one test, and starts no test (round 1, finding 1) → `tests/test_proof_results.py::test_a_gate_that_cannot_run_one_test_owes_the_row`
- [x] Logic: a skipped test is owed and not run again, also when it is skipped before the fix (H3b, H5) → `tests/test_proof_results.py::test_a_test_that_is_skipped_before_the_fix_is_owed_and_not_run_again`
- [x] Logic: a skip at the head is refused where CI owns the suites, with true words, and only owed in the quick run (rulings after round 2) → `tests/test_proof_results.py::test_a_skip_at_the_head_is_refused_where_ci_owns_the_suites`, `tests/test_proof_states.py::test_a_skip_with_a_full_name_is_refused_only_in_the_default_check`
- [x] Logic: a run with no result is owed: an error at the head, and no report before the fix (H3b, H5) → `tests/test_proof_results.py::test_a_run_with_no_result_is_owed_until_a_file_changes`, `tests/test_proof_results.py::test_an_open_fix_that_did_not_load_is_judged_at_its_next_edit`
- [x] Logic: the time limit and a tree that cannot be prepared are owed (H3b) → `tests/test_proof_results.py::test_a_test_that_passes_the_time_limit_is_owed`, `tests/test_proof_results.py::test_a_tree_that_cannot_be_prepared_is_owed`
- [x] Logic: a test name that two classes define is owed with a true reason in the quick run (H4) → `tests/test_proof_results.py::test_a_name_that_two_classes_define_is_owed`
- [x] Logic: a set-up error at the head is refused where CI owns the suites (addendum) → `tests/test_proof_results.py::test_a_set_up_error_at_the_head_is_refused_where_ci_owns_the_suites`
- [x] Logic: an expected failure at the head blocks the quick run, for both forms of the mark (rulings on the two open points, X1 and X2) → `tests/test_proof_results.py::test_an_expected_failure_at_the_head_blocks`
- [x] Logic: the same is refused in a check that leaves its suites to CI (X1) → `tests/test_proof_results.py::test_an_expected_failure_at_the_head_is_refused_where_ci_owns_the_suites`
- [x] Logic: an expected failure before the fix is owed in the quick run with its own words, for a mark and for a call, and a check that leaves its suites to CI refuses it (X3; round 3, cause 2) → `tests/test_proof_results.py::test_an_expected_failure_before_the_fix_is_owed`, `tests/test_proof_results.py::test_an_expected_failure_before_the_fix_is_refused_where_ci_owns_the_suites`
- [x] Logic: only a field of the report makes an expected failure (X2, X4) → `tests/test_proof_states.py::test_only_the_type_of_a_skip_makes_it_an_expected_failure`, `tests/test_proof_states.py::test_the_bundle_of_xcode_gives_the_result`
- [x] Logic: `failed` at the head keeps the words of the base, and an error there has its own (ruling 1) → `tests/test_proof_owner.py::test_wrong_result`
- [x] Logic: an error before the fix still blocks (addendum) → `tests/test_proof_results.py::test_an_error_before_the_fix_still_blocks`
- [x] Logic: a test that really fails at the head still blocks with the present line (rulings on round 1, near miss) → `tests/test_proof_results.py::test_a_test_that_can_be_skipped_but_fails_at_the_head_still_blocks`
- [x] Logic: one owner maps each report of each runner to one of the five results (H1b, H2) → `tests/test_proof_states.py::test_a_case_of_the_test_gives_its_result`, `tests/test_proof_states.py::test_a_report_with_no_case_of_the_test_is_an_error_or_not_run`, `tests/test_proof_states.py::test_the_events_of_dart_give_the_result`, `tests/test_proof_states.py::test_the_bundle_of_xcode_gives_the_result`
- [x] Logic: the reported case in a Bun project (brief, E1) → `tests/test_proof_quick.py::test_a_bun_test_that_cannot_start_before_its_fix_fails`
- [x] Logic: the same for a test that passes before the fix, and for a project that runs its suites here (brief, invariant) → `tests/test_proof_quick.py::test_a_quick_run_fails_a_test_that_passes_before_the_fix`
- [x] Logic: A quick run proves each candidate row that has no kept result for its present inputs. One table changes one input at a time: the test, a test helper, the code before the fix, a settings file, a package, a variable, the hook code (brief, R1) → `tests/test_proof_quick.py::test_each_changed_input_judges_the_row_again`
- [x] Logic: A quick run with no candidate row starts no added process and reads no added file (brief, R1 and E4) → `tests/test_proof_quick.py::test_a_quick_run_with_no_row_does_no_added_work`
- [x] Logic: a repeat quick run of the same state starts no process, also for Python; so a repeat quick run with every row kept starts no process and reads one record for each row (rulings, 6; brief, R1) → `tests/test_proof_quick.py::test_a_repeat_quick_run_starts_no_process`
- [x] Logic: a repeat quick run with every row kept loads no proof module; the first run and each changed input load them (ruling on a repeat) → `tests/test_proof_quick.py::test_a_repeat_quick_run_loads_no_proof_module`
- [x] Logic: the digest that a repeat makes without the proof modules sees each changed input that the proof modules see, for Python and Bun (ruling on a repeat) → `tests/test_proof_repeat.py::test_a_repeat_sees_each_changed_input_without_the_proof_modules`
- [x] Logic: a row is found by content: a plan commit and a folded fixup keep it; a changed input loses it (rulings, record key) → `tests/test_proof_quick.py::test_a_row_is_found_by_its_content`
- [x] Logic: for Python and Bun, three quick runs with three different edits of the open fix, and the quick run after the commit; the commit of the proved content (rulings, open fix and head part) → `tests/test_proof_quick.py::test_an_open_fix_is_proved_one_time`
- [x] Logic: a committed edit of a fix file that breaks the test fails the next quick run (ruling, head part) → `tests/test_proof_quick.py::test_a_committed_edit_that_breaks_the_test_fails_the_quick_run`
- [x] Logic: for Python and Bun, an open edit of a fix file, and its commit (ruling, head part) → `tests/test_proof_quick.py::test_a_later_edit_of_the_fix_is_judged_at_its_commit`
- [x] Logic: the choice of one named gate moves to `check_scope.py` with no change of behaviour (ruling, the move) → N/A — a move of code; the tests of the named gates pass with no change
- [x] Logic: A row whose test is not committed yet is not judged and prints no line and no stop. (rulings, open fix) → `tests/test_proof_quick.py::test_a_test_that_is_not_committed_is_not_judged`
- [x] Logic: a quick run gives no order fault for a row whose test no commit of the branch adds (last review, 23 Dec 2026) → `tests/test_proof_quick.py::test_an_open_row_beside_a_committed_fix_is_not_judged`
- [x] Logic: two rows of one Dart test are one owed proof (the coordinator's note on the same review) → `tests/test_proof_quick.py::test_two_dart_rows_of_one_test_are_one_owed_proof`
- [x] Logic: a test input that Git does not track yet goes into the tree before the fix, so a wrong row is not proved without it and a right row is not refused (a reader's finding, 24 Dec 2026) → `tests/test_proof_quick.py::test_an_untracked_test_input_shows_a_wrong_row`, `tests/test_proof_quick.py::test_an_untracked_test_input_leaves_a_right_row_proved`
- [x] Logic: the count line holds a kept row beside a row that is judged in the same run (a reader's finding, 24 Dec 2026) → `tests/test_proof_quick.py::test_the_count_holds_a_kept_row_beside_a_new_one`
- [x] Logic: a committed edit of a fix file that Git converts is judged again (a reader's finding, 24 Dec 2026) → `tests/test_proof_quick.py::test_a_committed_edit_of_a_file_that_git_converts_is_judged`, `tests/test_proof_quick.py::test_a_file_that_git_stores_as_it_is_keeps_its_record`
- [x] Logic: five texts say when the quick check judges the commit order and when it proves a row (#1817) → N/A — one new session read the texts and its points are repaired; another answered four questions of an agent case from them, and each answer follows the rules. The three README texts are in this change; the two texts for agents land right after it in the change of the rule texts
- [x] Logic: one search for each new commit, so an edit on the same commit starts no search (rulings, 7) → `tests/test_proof_quick.py::test_an_edit_on_the_same_commit_starts_no_search`
- [x] Logic: With `--plan-stage Ready` a test that fails at the head prints its line and does not fail the quick run. In each other quick run it fails. (rulings, 4) → `tests/test_proof_quick.py::test_a_failure_at_the_head_fails_only_outside_a_build`
- [x] Logic: An order fault that the search finds fails the quick run. (rulings, 5) → `tests/test_proof_quick.py::test_an_order_fault_fails_the_quick_run`
- [x] Logic: a row that this machine cannot prove is owed with its reason and does not fail (brief, R3, "owed with a reason") → `tests/test_proof_quick.py::test_a_row_that_cannot_be_proved_here_is_owed`
- [x] Logic: Static and single-gate runs start no proof and print no new line. The same for each run of the push hook (rulings, 10) → `tests/test_proof_quick.py::test_no_other_narrow_run_starts_a_proof`
- [x] Logic: a quick run starts the proofs through the new path (rulings, the changed landed expectation) → `tests/test_regression_red.py::test_pre_fix_red_check_runs_only_in_full_check_and_ci`
- [x] Logic: Every row that fails on the base still fails, in the same run or an earlier one. (brief, first clause and E5) → `tests/test_regression_owed.py::test_ci_rejects_a_failure_at_the_head`, `tests/test_regression_owed.py::test_ci_rejects_an_unprovable_row` and `tests/test_proof_kept.py::test_a_wrong_row_fails_in_each_check` pass with no changed expectation
- [x] Logic: No option, flag or environment value turns a proof off. (brief, first clause) → N/A — read from the diff: no new option, and the store variable can only hide a record
- [x] Logic: the text of `plan-checks.md` says what the quick check proves (rulings, 8; message with five points, 1) → N/A — fifteen fresh readers read it, five of them after round 3 and one after the closed check; the last one read the final text and gave each answer right. The text lands right after this code, in the change of the rule texts, whose plan names the Reader and the judged agent case
- [x] Logic: the lines of the failed proofs are found with plain string code (message with five points, 5) → `tests/test_proof_quick.py::test_the_stop_summary_keeps_a_failed_proof_beside_a_failed_gate`
- [x] Logic: no code reads the imports of a test to judge a row (brief, R4) → N/A — read from the diff
- [x] Logic: No file passes 1,000 lines. No test is removed to make room. (brief, E6) → N/A — read from the line counts and the diff
- [x] Logic: static 5, quick 7, rest 22, and the changed test files with `CI=true` (brief, E8) → N/A — the runs at the end; their logs are in the report

Later slices, with the first failing test of each. These are no steps of this change.

- Slice 2: state P3, where the base lets the push pass with no line. Then one test row for each state of the ruled table in each ownership mode, no test tool in any state, and a run of each printed command followed by a push that passes.
- Slice R6: the two reported forms, a filled parameter in the test name and a test in a Dart part file. The machine judges them and each other D1 form. Then one line for each of D2 to D8.
- Slice 3: a CI run whose long gate records its start; the proof's line must come before it.

## Baseline + execution

Result: Passed
Evidence: Before the build, on the base `960d8173b`: `tests/test_regression_owed.py`, `tests/test_proof_kept.py`, `tests/test_failed_gates.py`, `tests/test_regression_red.py` and `tests/test_failure_recap.py`, 179 passed. The counts above come from scripts on the same base.
Execution: One builder, at most 51 commits: the plan, then a red test and a fix for the quick run, for the records and for the Stop summary, the rule text, repairs, the plan. The new text of `plan-checks.md` follows "plan validation is unchanged". The coordinator runs the hook timing, the judge of the agent case, the review and delivery.

## Risks + recovery

- Existing tests, by function name. `check_regressions`, `_ci_proofs`, `_kept_proof`, `_proof_key`: 8 files. `finish_check`: 6 files, 3 of them in both lists. `failure_summary`, `Tally` and `unchanged_plan_test_problem`: found and run after the edit of each. Two landed expectations change, by the coordinator's rulings. The second is in part 3a. The first is the quick row of `test_pre_fix_red_check_runs_only_in_full_check_and_ci`. Old value: a quick run starts no proof. New value: a quick run with a noted row starts the proofs one time through the new path. The landed plans of batches 16, 25 and 37 name the test, so its name stays and only the row changes.
- Shared reach: `finish_check` has one caller, `gate_runner.py:740`. `unchanged_plan_test_problem` is called by `validate_plans` in each run. Batches 44 and 53 change no file of slice 1. Batch 39 changes one: `plan-checks.md`.
- Canary flows, read in `release_canary.py`: `install_new` writes no plan, so no flow there reaches a new stop. The agent sessions of the canary can write a `Regression:` row; their Stop check then proves it.
- Cost: with no candidate row, no import, open, start or regex compile is added to a hook entry. A row with no changed file costs the import of the proof module and no start. With a fix, the Stop hook gets the search one time for each new commit. A Dart row costs no test run. An Xcode proof builds the app two times; its time was not measured.
- A file that Git changes at checkout (line ends, large file storage) has another id on disk. A quick run can then take a clean file for an open edit: a later committed edit of such a fix file is not judged again at the head, and a row whose one fix file also holds its test can look like an open fix.
- `.hooks/regression_reports.py` has 983 lines. The readers of a Dart report of a tests gate (`_dart_passed` and its two helpers) stay in it: they use the path and title matchers of this module, so a move with no other change makes an import cycle.
- An owed row whose tool is missing inside a shell command is recorded. When the tool is installed outside the packages of the project, a quick run sees it after an edit. A default check and CI do not read that record.
- Boundary: the records are written in the shared Git folder of the repository, beside the kept gate results. The quick run makes one temporary worktree for each tree before a fix, as the default check does today. Nothing else outside the checkout.
- A Bun project with no Bun lock file, or whose packages have no known form (batch 37), cannot compare its inputs, so each quick run proves its rows again.
- A settings file that Hard Eng does not list, such as `requirements.txt` or `tsconfig.json`, does not start the proof again. A probe with real runs found this. The full check sees those changes.
- A Swift or other project has no reader for its packages; its record holds the settings and variables only. A changed Xcode is not seen until the test or the code before the fix changes. For Python an environment outside the `.venv` folders is not seen, and another `pytest` on `PATH` is not seen. Each default check and CI run proves the row again.
- Limits of the record key: a file that only the new base changed and that the test reads; a hand edit in a merge commit; an edit of a code file that the row does not name; a broken fix that is committed and pushed in one turn. CI still judges those rows.
- A path that stays open: a turn that ends with the test and the fix both not committed, and a next turn that only commits them. The Stop hook skips that turn, as no file changed.
- A path that stays open: a fix that is written and committed in one turn with a push in the same turn, and a turn that ends with no Stop check. Slice 1 does not see it; the push of slice 2 stops with L1. A turn that only commits an open fix is closed by the record of that fix.
- A project whose tests gate has no form that runs one test cannot pass the default check with a `Regression:` row. This is equal to `develop`; only the words are true now.
- When more than one class defines the name of a test, the agent finds the class itself.
- A Dart row that CI will fail is not shown at the fix. The full check shows it, as on the base (#1784).
- A second checkout without the mock image that Git ignores stops at a quick run with a row (`the Autonomous mock … is not on this machine`). The default check already stops there.
- There is no real proof result or proof time on installed projects yet: the copies of the comparison had no installed packages. Its 17 real rows are 11 in JavaScript or TypeScript and 6 in Dart.
- Recovery: delete the `row-` and `search-` entries of the gate store; the next check judges each row again.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: On 24 Dec 2026, on `a3ee395e0` as the base, with the rule text in a change of its own: two new sessions ran probes; the first proved four faults and the second one gap in their repair, all repaired tests first. The changed test files passed; static and quick passed; rest failed only at `source-freshness` (HTTP 403); the red proof gave `bad: 0`. Before that: On 23 and 24 Dec 2026, on `4707ee6db` as the base: with `CI=true` the changed test files gave 469 passed. The commit order check printed `None`, and the 3 tests of the `Regression:` rows failed on the tree before their fix. Static and quick passed. The rest shard passed 21 of 22; `source-freshness` may not read other repositories on this machine (HTTP 403), so CI judges it. `hook_work.py` gave counts at or under the base and CPU inside the control band for five hook entries. Before the rebase onto `4707ee6db`: On 22 Dec 2026, on `04e408af6`: static passed 5 gates, quick 7 and the rest shard 22, each with exit code 0; the quick run proved the 3 Regression rows of this plan. With `CI=true` the changed test files gave 500 passed on `acb376457`. The test files that a search by caller found gave 3,943 passed and 1 failed on `acb376457`, which differs from `04e408af6` only in `plan-checks.md` and this plan; the failed test needs `swiftc`, which this machine does not have, and fails on the base here too. With `CI=true` on `04e408af6`, each test file that names the rule text or a skill gave 5,345 passed and the same 1 failed. The comparison grid (630 cells) and the 48 causes gave no row of another class than the base `56a211d87`. Review round 1, on `6b8f0c2a1`: 4 findings to fix and 1 worth fixing, repaired by rule H and by the limit of the record key. Review round 2, on `7cefe485f`: 2 findings to fix with one cause and 5 worth fixing, repaired by rule E and the comparison with the base. That repair passed the line limit of `regression_reports.py` on the way, and the builder did not stop there as ordered; the coordinator then ordered the move by owner, which is done. Each reviewer was a new Claude Sonnet session, the same model family as the builder, because the other families had no usage left. The id of a file agrees with Git for each unchanged tracked file of this repository (4,057), and the package list agrees with `uv pip list` (11 of 11). Review round 3, on `6aec1b104`: 7 findings to fix and 2 worth fixing, with four causes, repaired by rule C, by the words for an expected failure before the fix, by the cut of the Dart proof in the quick run and by true sentences in the rule text. The start counts of the Stop hook are the same before and after that repair. The comparison on real projects gave no new fault, and the reader step is done. Red first: before the fix of rule C, 14 tests failed and 47 passed in the file of the cause table; before the cut of the Dart proof, both rows of its test failed. The coordinator's runs on `04e408af6`: the red replay gave 3 RED and 0 BAD; for the five hook entries the counts are not above the base and the CPU difference is inside the control band; a blind judge graded the agent run and 18 control replies, the 18 controls as the key says, and the agent run passed all eleven points. Closed check by the reviewer of round 3, on `0eff138d5`: eight points closed and two open, repaired by rule W and by rule Y. Red first for rule W: 3 rows of the cause table failed and 12 passed.
E2E: N/A — no user journey; the acceptance tests run the real Stop entry and the end of the quick check with real Git and test tools.
Real service: N/A — no outside service called.
AI calls: N/A — no model call in the changed code.
Retro: The regression tests are the prevention, at the smallest scope. Three review rounds came back to the class of a row in the default check → rule C, held by its table test. The lint gate refused a too complex function only in the first quick check after four commits → a step: run the lint gate after the first commit of each hook change. Faults that this work found → #1779 and #1784. One fault stood on the base: the default check with suites left to CI said that a test fails when no test ran. The gate that should catch it is the tests gate; its case is the table test of rule C, with one row for each cause, red before the fix.
Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the PR, runs the ship stages and lands it.
