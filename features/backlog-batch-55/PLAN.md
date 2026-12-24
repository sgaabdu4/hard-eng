# Backlog batch 55: a wrong Regression row is found at the fix, and a push stays fast (#1634)

Status: Ready

## Outcome + scope

This change is slice 1: a `Regression:` row that CI will fail is shown to the agent at the fix, by the first quick run after the row and its fix commit exist. The other slices are planned here and built later: slice 2 (a push reads kept results and starts no proof), slice R6 (no row without a line) and slice 3 (proofs first in CI). Non-goals: any change of the push or of the CI job order in this change, a kept Python proof in the default check, a static reader that guesses from imports, and any new option.
Journeys: N/A — no person uses a screen here; an agent reads printed lines.

## Sources + coverage

Sources: Issue #1634 with its notes, read in full; Issue #1634, note of 22 Dec 2026 with the new order of work, read in full; builder brief for batch 55 with its coordinator notes, read in full; coordinator message of 22 Dec 2026 with rule R6, read in full; coordinator rulings of 22 Dec 2026 on the ten choices, read in full; coordinator rulings of 22 Dec 2026 on the record key and the open fix, read in full.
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
- Rulings on the open fix, "three quick runs with three different edits of the open fix start one proof": In scope — three quick runs with three different edits of the open fix start one proof
- Rulings on the open fix, "in slice 1 a test proves that the quick run after the commit starts no proof": In scope — the quick run after the commit starts no proof
- Rulings on the open fix, "A row whose test is not committed yet is not judged and prints no line and no stop.": In scope — A row whose test is not committed yet is not judged and prints no line and no stop.
- Rulings on the open fix, "your sequence 2": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: "A test proves that in slice 2"
- Rulings, 4, "With `--plan-stage Ready` a test that fails at the head prints its line and does not fail the quick run. In each other quick run it fails.": In scope — With `--plan-stage Ready` a test that fails at the head prints its line and does not fail the quick run. In each other quick run it fails.
- Rulings, 7, "one search for each new commit": In scope — one search for each new commit
- Rulings, 7, "The run with none must be equal to the base.": In scope — A quick run with no candidate row starts no added process and reads no added file
- Rulings, 8, "one sentence of `plan-checks.md` in each slice": In scope — one sentence of `plan-checks.md` says what the quick check proves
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
- #1634, item 7, "A duplicate-code finding does not wait for CI": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: "Build slice 1 only now, after two small plan answers."
- #1634, "The rebuild branch has no regression proof yet; its plan needs a row for it.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "You work on today's Hard Eng in your own worktree."

## Repository context

Owners: `.hooks/proof_owner.py` (which proofs a run starts, and their kept results), `.hooks/run_recap.py` (`Tally`, the words and counts of the proofs), `.hooks/plan_tests.py` (`unchanged_plan_test_problem` gets each changed plan of the branch in every run), `.hooks/process_group.py` (`finish_check`, the one door of a check), `.hooks/failed_gates.py` (what the Stop hook shows of a failed check), `.hooks/proof_packages.py` (the installed packages of a proof). Slice 2: `.hooks/push_text.py`.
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
| Every row kept, same commit | 0 starts. Reads: 1 search record, 1 record for each row, the changed test and settings files, and the package facts of batch 37 | Slice 2: 0 or 1 start |
| Every row kept, later commits change only plan files | The search one time for the new commit and no proof, then 0 | Slice 2: 1 start |
| One row with no kept result | The search (59 to 204 starts), 3 starts for each kept group, and the proof: 6 starts, or 7 with the run at the head | Slice 2: 0 or 1 start, then the stop. No search and no test |

Two small records remove the repeats. Both use the store of batch 37 and its functions `read_entry` and `write_entry`, and each name is a digest.

- The search record, one for each commit: named by the hook code, the commit, the branch point and the rows. It holds, for each row, the first commit of its fix or that the fix is open, and the content before the fix. A search with a fault is not kept. So an edit on the same commit starts no search.
- The row record, one for each proved row: named by the content of the row (part 4a), so it does not depend on the commit. It holds the inputs of the quick run: the hook code, the tests gate with its settings and variables, and the installed packages. A quick run uses it only when they are the same.

Only a proved row is recorded. A failed row and an owed row are judged again in each quick run; an owed row with a fixed reason starts nothing.

**Answer to ruling 6.** The row record stops the repeat. A repeat quick run on an unchanged commit with an unchanged tree starts no Python proof: `_quick_proofs` reads the records before the search and before each proof, for each language. So slice 1 builds no Python keep, no new module, no move and no `pyproject.toml` line. For Python the record takes the `uv` program, `VIRTUAL_ENV` and the name and install time of each package in the `.venv` folders from the package up to the checkout.

### 4. The closed table of the push (slice 2)

One function reads the record. It has two doors, one for each kind of push. CI owns the suites: `push_text_checks`, beside the plan checks. The suites run here: `finish_check` under `HARD_ENG_PUSH_REF`, in the full push check and in the `--quick` one of a spared push. A push that runs nothing, as a full check passed on this commit and base, already had its proofs in that check.

The push judges a row by the first line of this table that fits. `<row>` is `` `<test path>::<test>` ``. `<sha>` has 12 characters. P4 and P9 of the first design are gone, as the record is found by content.

| # | State | Result | Printed line |
|---|---|---|---|
| P1 | No plan that the branch changed holds a `Regression:` row, or its `Same cause:` line says N/A | Pass | None |
| P2 | No file that the row names differs from the branch point, so the row has no fix yet | Pass | None |
| P3 | No record for the content of this row | Stop | L1 |
| P5 | Proved | Pass | `Hard Eng: regression proofs: 2 proved (2 from an earlier check), 0 failed, 0 owed.` |
| P6 | Failed: the test passes before the fix, or cannot start there | Stop | The proof's own line, word for word |
| P7 | The test fails at the head | Stop | The proof's own line, word for word: `<row> fails at the head, so it cannot prove the fix; make it pass at the head first.` |
| P8 | Owed, because this machine cannot prove it | Pass, CI judges | `Hard Eng: regression proof owed: <reason>: <row>.` |
| P10 | The check judged the row as one that it cannot prove from the history (D2 to D8) | Pass, CI prints the same line | The R6 line of the row |

- L1: `Hard Eng: regression proof missing: no check has judged <row> on commit <sha>. Run python3 .hooks/hard-eng.py check --quick --base <branch point> in a checkout of that commit, then push again.`
- The reasons of P8 are a closed list, all in the code today: no tests gate at its path, a language with no run before the fix, `Podfile.lock` or `Package.resolved` in the fix, Xcode needed on macOS, no parent commit, no report from the run (also a time limit), a test that the report does not name, and more than one tests gate with no report that names it.
- The R6 lines use the form that the code has: `Hard Eng: regression proof owed: <reason>: <row>.` The reasons, one for each drop that slice R6 does not judge (it judges D1): D2 `no commit of this branch changes a file that the row names, so no proof ran`; D3 `the Same cause line of its plan says N/A, so no proof ran`; D4 `its fix is older than the installed Hard Eng release, so no proof ran`; D5 `the row has a form that Hard Eng cannot read, so no proof ran`; D8 `an earlier pull request judged its commits`. D6 and D7 have no row list: one line says that no row was judged, and why.
- Slice 2 also records a failed row and an owed row, for P6, P7 and P8. A quick run does not use such a record. A failed install is owed in the quick run, so the push passes it as P8.
- The stop adds a failure and hides none: the plan checks, the text rules and the secret scan of the push still run and print.
- The test that follows L1 runs the printed words in a real checkout, then pushes again and expects P5.

### 4a. The record key

By the coordinator's ruling a row is found by content. The first design found it by the commit, and each of sequences 2 to 4 then ended in a stop.

The key of a row:

1. The row: its test and its files.
2. The tests: the content of each test file that the branch changed and that the tree before the fix takes from the checkout. This holds the test of the row.
3. The code before the fix: the blob id of each other file as it was before the first commit that changes a file of the row, for each file that the branch had changed by then and for each changed file of the row.
4. The order: the test stood in the branch before that commit. The search proves it, and only then the row is recorded. In slice 2 the push reads it from the log.

Plans are no input. For an open fix, part 3 is the last commit. So an edit of the open fix changes no part of the key, and the commit of exactly that fix gives the same key.

| # | Sequence | Result with this key | Starts at the push (slice 2) |
|---|---|---|---|
| 1 | Quick run on a clean commit, push | Pass | 0 |
| 2 | Quick run with an open fix or other open changes, commit exactly those, push | Pass | 1 |
| 3 | Quick run, plan commit, rebase onto a moved base that changes no file of the branch, push | Pass | 1 |
| 3b | The same, but the base changes a file that the branch changed too | Stop if it is a fix file, a test file or a file changed before the fix; else pass | 1 |
| 4 | Quick run, fixup folded into the test commit or the fix commit, same end tree, push | Pass | 1 |
| 4b | The same, but the fixup moves a code change to before the fix, or puts the test in the fix commit | Stop | 1 |

The one start is `git log --raw` from the branch point. A script on made-up repositories gave the results of 1, 2, 3, 4 and of three changes that must not find the record: a new test helper, a base commit that edits a fix file, and a test joined with its fix in one commit. Rows 3b and 4b are read from the key.

What the key can miss, each a stated limit. CI still judges those rows.

- A file that only the new base changed and that the test reads.
- A hand edit in a merge commit.
- A later edit that breaks the test at the head. The test must pass at the head one time to be recorded. After that the key holds no code after the fix, as the ruling asks: "An edit of the open fix changes neither."
- At a push also the installed packages, the variables and the settings outside the branch (ruling 3).

### 5. The slices

The limit is 1,000 lines for each file. "Now" is the base.

| Slice | File | Now | After (estimate) |
|---|---|---|---|
| 1, at the fix | `.hooks/proof_owner.py` | 605 | 830 |
| | `.hooks/branch_cache.py` | 84 | 130 |
| | `.hooks/proof_packages.py` | 371 | 395 |
| | `.hooks/run_recap.py` | 178 | 190 |
| | `.hooks/plan_tests.py` | 443 | 465 |
| | `.hooks/failed_gates.py` | 84 | 90 |
| | `.hooks/process_group.py` | 997 | at most 1,000 |
| | `.agents/skills/he/references/plan-checks.md`, one sentence | | |
| | `tests/test_proof_quick.py` (new) | 0 | 600 |
| | `tests/test_regression_red.py`, the quick row of one test | 860 | 880 |
| 2, at the push | `.hooks/push_text.py` | 595 | 615 |
| | `.hooks/proof_owner.py` | 830 | 880 |
| | `.agents/skills/he/references/plan-checks.md`, one sentence | | |
| | `.hooks/process_group.py` | at most 1,000 | at most 1,000 |
| | `tests/test_proof_push.py` (new) | 0 | 450 |
| R6, no row without a line | `.hooks/plan_order_full.py` | 495 | 540 |
| | `.hooks/run_recap.py` | 178 | 200 |
| | `.hooks/proof_owner.py` | 880 | 900 |
| | `tests/test_row_lines.py` (new) | 0 | 300 |
| 3, in CI | `.hooks/gate_runner.py` | 977 | 990 |
| | `.hooks/proof_owner.py`, `.hooks/regression_red.py`, `.hooks/run_recap.py` | | under 1,000 |

- Slice 1 and slice 2 change none of the held files and wait for no branch. Batch 39 also changes `plan-checks.md`, in the same long line, so the branch that lands second repairs a small text conflict. Slice 2 builds on slice 1. Both land after the comparison on real projects, as both add a stop.
- Slice R6 waits for batch 44, which changes `.hooks/plan_order_full.py`. The reason of a drop is known only there. Until it lands, a dropped row prints no line, as on the base, and P10 has no line. Batch 44 also changes `.hooks/plan_parent.py`, so no slice here edits that file.
- Slice 3 waits for batch 53, which holds `.hooks/gate_runner.py`.
- No new module. `.hooks/process_group.py` has room for 3 lines, so the choice of the run kind is in `check_regressions` of `.hooks/proof_owner.py`.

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
5. An order fault that the search finds fails the quick run.
6. No Python keep in slice 1, as the row record stops the repeat (part 3).
7. One search for each new commit while a plan of the branch holds a `Regression:` row with a fix. The coordinator times the hooks with and without such a row.
8. One sentence of `plan-checks.md` in each slice; the coordinator runs the reader step.
9. The D1 rows are judged in slice R6, after batch 44 lands and after the comparison on real projects.

The ruling on the open fix: a quick run also proves a row whose fix is in the work tree and not committed, with the last commit as the code before the fix. A row whose test is not committed yet is not judged and prints no line and no stop. Order faults are judged only from commits, as today.

10. Static and single-gate runs start no proof and print no new line.

New stops of slice 1: (a) a quick run, and so the Stop hook, fails for a row whose test passes or cannot start before its fix; (b) it fails for a test that fails at the head, but not with `--plan-stage Ready`; (c) it fails for an order fault. Later slices add: the push stops for P3, P6 and P7, and a D1 row can fail.

The closed table of the quick run. It is for `check --quick` outside a push. A static run, a run of one gate, a run of the push hook and each other narrow run start no proof and print no new line, as on the base. A row is looked at when the branch changed its plan, the `Same cause:` line names a fix, and a file that the row names differs from the branch point. The first line that fits gives the result.

| # | State | Result | Printed line |
|---|---|---|---|
| Q1 | An order fault in the commits | Fail | `FAIL <fault>`, as in the default check |
| Q2 | The search drops the row (D1, D2, D4, D5, D8), or its test is not committed | Pass | None, as on the base; R6 is a later slice |
| Q3 | A record for this content and these inputs exists | Pass | The count line with the kept number |
| Q4 | No tests gate at its path, more than one tests gate, a language with no run before the fix, a failed install, a lockfile in a Swift fix, no parent commit, Xcode needed, no result at the head (also a time limit), or a result at the head that does not name the test | Pass | The owed line with that reason |
| Q5 | The test fails at the head, `--plan-stage Ready` | Pass | The owed line with the reason `the test fails at the head, so it cannot prove the fix; make it pass at the head first` |
| Q6 | The test fails at the head, each other quick run | Fail | `FAIL` with the proof's own line |
| Q7 | The test passes before the fix, cannot start there, or ends there with no result | Fail | `FAIL` with the proof's own line |
| Q8 | The test fails before the fix | Pass, recorded | The count line |

With an open fix the head is the work tree, and the same table holds. A ticked row with an open fix gives the fault "names no file that a commit of this branch changes" in the default check. In a quick run that fault waits for the commit, as the ruling judges an open fix by its proof.

Decision, how a quick run judges the code before the fix: as the full check in CI does. The path for a project that leaves its suites to CI (`_ci_proofs`) gives the run at the head, as a quick run has no report of a tests gate. But that path only owes a test that cannot start before its fix, because the report names no test then. The full check fails it, and the reported rows were of this kind. So a quick run makes its targets with no `on_missing`. The default check stays as it is.
Decision, the Bun program of a quick run: the one on `PATH`, as in a default check that runs its suites here.
Decision, a row with no tests gate at its path, or with a failed install: owed in a quick run, not failed. The full check in CI owes it too (`_no_owner` in `regression_red.py`); only the local default check of a project that leaves its suites to CI fails it, and that stays.
Decision, the records use the store of batch 37, which honours `HARD_ENG_GATE_STORE`. The variable can only hide a record, and a missing record means one more proof, never one less.

## Acceptance + steps

- [ ] Regression: the reported case, a row whose test uses a name that the fix adds, in a project that leaves its suites to CI: the first quick run after the fix commit fails with the proof's own line (brief, E1). The test starts the real Stop entry with a session base after the test commit, and reads the line in the reason of the block → `tests/test_proof_quick.py::test_the_first_quick_run_after_the_fix_shows_a_test_that_cannot_start_before_it`; fixed files `.hooks/proof_owner.py` and `.hooks/process_group.py`
- [ ] Regression: the Stop hook shows the line of a failed proof also beside a failed gate (brief, invariant) → `tests/test_proof_quick.py::test_the_stop_summary_keeps_a_failed_proof_beside_a_failed_gate`; fixed file `.hooks/failed_gates.py`
- [ ] Logic: the same for a test that passes before the fix, and for a project that runs its suites here (brief, invariant) → `tests/test_proof_quick.py::test_a_quick_run_fails_a_test_that_passes_before_the_fix`
- [ ] Logic: A quick run proves each candidate row that has no kept result for its present inputs. One table changes one input at a time: the test, a test helper, the code before the fix, a settings file, a package, a variable, the hook code (brief, R1) → `tests/test_proof_quick.py::test_each_changed_input_judges_the_row_again`
- [ ] Logic: A quick run with no candidate row starts no added process and reads no added file (brief, R1 and E4) → `tests/test_proof_quick.py::test_a_quick_run_with_no_row_does_no_added_work`
- [ ] Logic: a repeat quick run of the same state starts no process, also for Python; so a repeat quick run with every row kept starts no process and reads one record for each row (rulings, 6; brief, R1) → `tests/test_proof_quick.py::test_a_repeat_quick_run_starts_no_process`
- [ ] Logic: a row is found by content: a plan commit, a rebase onto a base with other changes and a folded fixup keep it; a changed input loses it (rulings, record key) → `tests/test_proof_quick.py::test_a_row_is_found_by_its_content`
- [ ] Logic: three quick runs with three different edits of the open fix start one proof, and the quick run after the commit starts no proof (rulings, open fix) → `tests/test_proof_quick.py::test_an_open_fix_is_proved_one_time`
- [ ] Logic: A row whose test is not committed yet is not judged and prints no line and no stop. (rulings, open fix) → `tests/test_proof_quick.py::test_a_test_that_is_not_committed_is_not_judged`
- [ ] Logic: one search for each new commit, so an edit on the same commit starts no search (rulings, 7) → `tests/test_proof_quick.py::test_an_edit_on_the_same_commit_starts_no_search`
- [ ] Logic: With `--plan-stage Ready` a test that fails at the head prints its line and does not fail the quick run. In each other quick run it fails. (rulings, 4) → `tests/test_proof_quick.py::test_a_failure_at_the_head_fails_only_outside_a_build`
- [ ] Logic: An order fault that the search finds fails the quick run. (rulings, 5) → `tests/test_proof_quick.py::test_an_order_fault_fails_the_quick_run`
- [ ] Logic: a row that this machine cannot prove is owed with its reason and does not fail (brief, R3, "owed with a reason") → `tests/test_proof_quick.py::test_a_row_that_cannot_be_proved_here_is_owed`
- [ ] Logic: Static and single-gate runs start no proof and print no new line. The same for each run of the push hook (rulings, 10) → `tests/test_proof_quick.py::test_no_other_narrow_run_starts_a_proof`
- [ ] Logic: a quick run starts the proofs through the new path (rulings, the changed landed expectation) → `tests/test_regression_red.py::test_pre_fix_red_check_runs_only_in_full_check_and_ci`
- [ ] Logic: Every row that fails on the base still fails, in the same run or an earlier one. (brief, first clause and E5) → `tests/test_regression_owed.py::test_ci_rejects_a_failure_at_the_head`, `tests/test_regression_owed.py::test_ci_rejects_an_unprovable_row` and `tests/test_proof_kept.py::test_a_wrong_row_fails_in_each_check` pass with no changed expectation
- [ ] Logic: No option, flag or environment value turns a proof off. (brief, first clause) → N/A — read from the diff: no new option, and the store variable can only hide a record
- [ ] Logic: one sentence of `plan-checks.md` says what the quick check proves (rulings, 8) → N/A — the coordinator runs the reader step
- [ ] Logic: no code reads the imports of a test to judge a row (brief, R4) → N/A — read from the diff
- [ ] Logic: No file passes 1,000 lines. No test is removed to make room. (brief, E6) → N/A — read from the line counts and the diff
- [ ] Logic: static 5, quick 7, rest 22, and the changed test files with `CI=true` (brief, E8) → N/A — the runs at the end; their logs are in the report

Later slices, with the first failing test of each. These are no steps of this change.

- Slice 2: state P3, where the base lets the push pass with no line. Then one test row for each state of the ruled table in each ownership mode, no test tool in any state, and a run of each printed command followed by a push that passes.
- Slice R6: the two reported forms, a filled parameter in the test name and a test in a Dart part file. The machine judges them and each other D1 form. Then one line for each of D2 to D8.
- Slice 3: a CI run whose long gate records its start; the proof's line must come before it.

## Baseline + execution

Result: Passed
Evidence: Before the build, on the base `960d8173b`: `tests/test_regression_owed.py`, `tests/test_proof_kept.py`, `tests/test_failed_gates.py`, `tests/test_regression_red.py` and `tests/test_failure_recap.py`, 179 passed. The counts above come from scripts on the same base.
Execution: One builder, at most 16 commits: the plan, then a red test and a fix for the quick run, for the records and for the Stop summary, the rule text, repairs, the plan. The new sentence of `plan-checks.md` follows "plan validation is unchanged". The coordinator runs the hook timing, the reader step, the comparison on real projects, the review and delivery.

## Risks + recovery

- Existing tests, by function name. `check_regressions`, `_ci_proofs`, `_kept_proof`, `_proof_key`: 8 files. `finish_check`: 6 files, 3 of them in both lists. `failure_summary`, `Tally` and `unchanged_plan_test_problem`: found and run after the edit of each. One landed expectation changes, by the coordinator's ruling: the quick row of `test_pre_fix_red_check_runs_only_in_full_check_and_ci`. Old value: a quick run starts no proof. New value: a quick run with a noted row starts the proofs one time through the new path. The landed plans of batches 16, 25 and 37 name the test, so its name stays and only the row changes.
- Shared reach: `finish_check` has one caller, `gate_runner.py:740`. `unchanged_plan_test_problem` is called by `validate_plans` in each run. Batches 44 and 53 change no file of slice 1. Batch 39 changes one: `plan-checks.md`.
- Canary flows, read in `release_canary.py`: `install_new` writes no plan, so no flow there reaches a new stop. The agent sessions of the canary can write a `Regression:` row; their Stop check then proves it.
- Cost: with no candidate row, no import, open, start or regex compile is added to a hook entry. A row with no changed file costs the import of the proof module and no start. With a fix, the Stop hook gets the search one time for each new commit, the proof one time for each new content, and one run at the head for each new edit until the test passes there one time. A Flutter proof took 9 to 21 s in batch 37, and it runs at the head too. An Xcode proof builds the app two times; its time was not measured.
- Boundary: the records are written in the shared Git folder of the repository, beside the kept gate results. The quick run makes one temporary worktree for each tree before a fix, as the default check does today. Nothing else outside the checkout.
- A Bun or Dart project whose packages have no known form (batch 37) cannot compare its inputs, so each quick run proves its rows again.
- A Swift or other project has no reader for its packages; its record holds the settings and variables only. A changed Xcode is not seen until the test or the code before the fix changes. For Python an environment outside the `.venv` folders is not seen. Each default check and CI run proves the row again.
- Limits of the record key: a file that only the new base changed and that the test reads; a hand edit in a merge commit; a later edit that breaks the test at the head. CI still judges those rows.
- A path that stays open: a fix that is written and committed in one turn with a push in the same turn, and a turn that ends with no Stop check. Slice 1 does not see it; the push of slice 2 stops with L1. A turn that only commits an open fix is closed by the record of that fix.
- Recovery: delete the `row-` and `search-` entries of the gate store; the next check judges each row again.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Stage 1 has no build.
E2E: N/A — no user journey; the acceptance tests run the real quick check and the real push check with real Git and test tools.
Real service: N/A — no outside service called.
AI calls: N/A — no model call.
Retro: Pending — the regression tests are the prevention, at the smallest scope.
Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the PR, runs the ship stages and lands it.
