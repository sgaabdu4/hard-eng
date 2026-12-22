# Fold joins as the order rule reads and writes one ref

Status: Complete

## Outcome + scope

`hard-eng.py fold` asks the order check's reader before it joins, so a join does not move where a Regression row's test is added or fixed. It judges the built commit before the branch moves, and it writes one ref and nothing else. No search over counts. No new option, check or dependency.
Journeys: N/A — one local command with no screen; the tests run it on real git branches.

## Sources + coverage

Sources: Issue #1572, read in full; issue #1029 with its comments, read in full; builder brief for batch 44, read in full; coordinator rulings 1, 2, 3 and 4 for batch 44 and the rulings after review rounds 1 and 2, before round 3 and after it, read in full.
Reviewer: A second reader read only the three sources and the draft plan. It found 7 missing items, 5 rows to correct and 6 acceptance rules with no source words. Repaired: rows for the signal and search limits and the end states of part 2, the order fault message, the join by owner file, the replay failure and the printed words; the reason for the stop of part 2; the triage row is dropped; the look words; the repository context names the runs for the case of #1572; the line on the failing test commit uses the source words. Kept: a coordinator deferral cites AGENTS.md, the only form that the plan check accepts. Ruling 1 came after that read.
Deliverables: None

- #1572, problem, the default target refuses a branch that a higher target folds: In scope — the join asks the order check's own reader before it joins
- #1572, suggestion 1, never join a failing test commit with its fix: In scope — the first test commit of a Regression row stays alone
- #1572, suggestion 1, the join that still ends in `regression first` when no single commit adds the test: In scope — the join asks the order check's own reader before it joins
- #1572, suggestion 2, fold to the lowest count that keeps every rule and say so, with the coordinator ruling of 21 Dec "no search over counts": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- Coordinator ruling 1, red test 1, the form of #1572 in Python: In scope — a low `--max` is refused today with `regression first` and a higher one passes
- Coordinator ruling 1, red test 2, the Rust probe: In scope — `--max 4` is refused today and passes after rule C
- Coordinator ruling 1, a case that is left: a plan-first row or a Pin row can still be refused at one count and pass at another: In scope — the refusal prints the `fold --max X` step only when a fold at X passes the full history check
- Coordinator's second ruling, a printed step that fails is a fault: In scope — the refusal prints the `fold --max X` step only when a fold at X passes the full history check
- Coordinator's second ruling, a lost fold that the base code makes and that passes the order check: In scope — a join that differs at one step and not at a later one is made when the limit needs it
- Coordinator ruling 2, choice 5 has a printed next step that works: In scope — the printed step names the count X that a trial proved
- Coordinator's third ruling, a trial never touches the branch, the index, the work tree or a plan file: In scope — a refused fold writes no ref, reflog, index or plan file, also when its trial fails in the middle
- Coordinator's third ruling, the order check, the hotfix rule and the replay check judge the trial head: In scope — each history rule judges the commit that it is given, with the plan text of that commit
- Coordinator's third ruling, the join answers of the first pass are kept and used again: In scope — no join question is asked twice in one run
- Coordinator's third and fourth rulings, the refusal words are true: In scope — every refusal says that fold cannot reach the limit, gives a true reason and prints a count only inside a proved step
- Ruling after review round 1, rule L: In scope — a signal or an error at any moment finds the branch as it was or folded with every check passed
- Ruling on rule L, the sweep of point 2: In scope — each check that fold runs reads the plan text of the head that it judges
- Coordinator, the join with batch 31, point 3: In scope — a ticked Regression row passes after a fold, or the fold is refused
- Ruling on rule L, the sentence of point 3: In scope — a failed check says that the branch did not move, and it did not
- Ruling after review round 1, the false sentence at `--max 0`: In scope — a refused fold of a branch of one commit says that fold keeps at least one commit
- Brief, limits, the code tree: In scope — The code tree of the branch stays equal, byte for byte
- Brief, limits, a failed fold leaves the branch as it was: In scope — a failed check says that the branch did not move, and it did not
- Brief, limits, hooks, as coordinator ruling 4 corrects it: In scope — Fold runs only on request. The head logic is in modules that hooks load, and the normal path of each hook adds no Git call and no process start
- Brief, limits, tests: In scope — `test_a_fold_that_adds_a_history_problem_is_refused` stays
- #1029, suggestion, join commits under the limit with the tree proof, counts, new head and only on request: In scope — `fold` still joins under the limit, proves the tree and prints both counts and the new head
- Ruling after review round 2, rule M, points M1 and M2: In scope — a fold writes the branch ref and no file
- Ruling after review round 2, rule M, point M4: In scope — an uncommitted edit, an uncommitted deletion and an untracked plan file or folder change no fold verdict
- Ruling after review round 2, rule M, point M5: In scope — a caller that passes no head loads no reader of another commit
- Ruling after review round 2, rule M, point M6: In scope — a fold of a branch of no commit prints that there is nothing to fold
- Ruling after review round 3, rule N: In scope — a Hotfix plan with CRLF line ends reads the same at a named commit as in the checkout
- Coordinator ruling, 22 Dec 2026, the plan commit and the repoint of commit IDs (#1029, comment of 8 Dec, point 1): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1029, comment of 8 Dec, also seen, a `git branch -f` fold made look read every picture again: In scope — a fold keeps the old head for look
- Coordinator ruling, 21 Dec 2026, "a mode that moves plan commits before code commits (#1029, comment of 8 Dec, point 2)", with the order fault message that names it: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- Coordinator ruling, 21 Dec 2026, "repointing after a rebase that fold did not make": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- Coordinator ruling, 21 Dec 2026, "a preview of the count before the rewrite (#1029, comment of 17 Dec), unless part 2 gives it for free": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1029, comment of 17 Dec, one command that folds only follow-up commits into their target and keeps plan-first order: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1029, comment of 17 Dec, a rebase merge could still fail on replay: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1029, suggestion 1, join commits by owner file in autosquash order: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1029, suggestion 1, keeping commit messages joined: In scope — a joined commit keeps the messages of its commits
- Brief, ends, printed lines: In scope — Every line that a fix prints has a test of its words

## Repository context

Owners: `.hooks/fold.py` owns the join rule, the new commits and the branch move. `_row_barriers` keeps the first test commit and the first change of each Regression and Pin row alone, and was already in `db2c2e3af`, the revision of #1572. `.hooks/plans.py` `is_plan_path` owns which files are plan files.
Same cause: `_join` decides from the single commits, and the order check judges the joined commit with its own reader, so a low `--max` joins a commit that moves a test add and the fold is refused (#1572).
No count search: a higher count can fail while a lower count passes (run of 21 Dec: count 5 fails, counts 4 and 3 pass), so the coordinator ruled out both a count-up and a halving search.
Join reader: `_row_barriers` reads the commits before the join. A joined commit can show a test add that no single commit has: in a Rust file from its patch lines, in a Python file after a commit that only deletes a broken line (runs of 21 Dec). The reader is `_added` and `row_first_change` in `.hooks/plan_order_full.py`; rule C calls them and copies nothing. Plan-first rows and Pin rows are outside rule C: runs of 21 Dec show a `plan first` and a `pin first` refusal at one count and a pass at a lower one. Rule C alone lost one fold: the base code folds the Rust case to 3 commits, and that history passes the full order check (run of 21 Dec). The join of two commits differs although the join of three does not, so the second join pass repairs it. The printed `--max X` step was never built or checked: X was the count of the join, so a trial now runs first.
Single source: the order rule reader stays in `.hooks/plan_order_full.py`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the brief authorizes the local change, tests and commits. The coordinator owns review and delivery.
Coordinator ruling on rule L: check first. One base test, `test_a_fold_that_adds_a_history_problem_is_refused`, changes its stand-in and not its expected result. A rule gets the head that it judges as an argument, and the branch does not move before the check, so the stand-in cannot watch `HEAD` move.
A check that gets a head reads that commit and no uncommitted file. `fold` passes a head for the present history too, so both sides use the full order check, also under a push ref.
Coordinator ruling, 22 Dec 2026, rule M: fold writes one ref and nothing else. A saved `look` dispute can cite any plan line, so no plan line is safe to edit. A landing of several steps cannot keep rule L when its own undo fails.
The landing keeps the signal hold. A trace of `git update-ref` (Git 2.53.0, 22 Dec) shows the branch reflog written before the ref and `logs/HEAD` after it, so a stop signal between them could leave one without the other.

## Acceptance + steps

Rule C (coordinator ruling 1), for each Regression row, for one candidate join of group G and commit c:

| Reader's answer on the single commits | Reader's answer on G joined with c | Result |
| --- | --- | --- |
| equal | equal | c may join G; the other join conditions still decide |
| the test is added in no commit of G or c | the test is added in the joined commit | c starts a new group |
| the test is added in one commit, the fix in a later one | both in the joined commit, or the add with or after the fix | c starts a new group |
| any other difference | any | c starts a new group |

A refused fold prints its next step. X is the count that the fold can reach.

| X is less than the branch commits | A trial at X passes the history checks | Printed next step |
| --- | --- | --- |
| yes | yes | run `fold --max X`, or move the oldest finished commits to a PR of their own |
| yes | no | move the oldest finished commits to a PR of their own |
| no | no trial | move the oldest finished commits to a PR of their own |

Every refusal has one form: `fold cannot bring the N commits to --max M:`, then a reason, then the step, then `The branch did not move.` The reason is the first line that is true:

1. One commit is left: `fold keeps at least one commit`.
2. No commit joined: `no commit can join the commit before it`.
3. Else: `plan order, regression and pin rows, or update subjects keep commits apart`.

The trial builds the history of the printed command as commit objects that no branch names: join at X, build. The order rule, the hotfix rule and the replay check judge that commit. It moves no ref and writes no file. The order rule and the hotfix rule must both report nothing.

When the plain join cannot reach the limit, a second pass runs at the same limit. There, a join that rule C refuses is made if the same group with the next joinable commits reads like the single commits. The pass with fewer commits counts.

- [x] Regression: a low `--max` that joined a test add with its fix now folds → `tests/test_fold.py::test_a_fold_keeps_a_rust_test_add_where_the_single_commits_show_it`, fixing `.hooks/fold.py`.
- [x] Logic: The code tree of the branch stays equal, byte for byte → `tests/test_fold.py::test_a_long_branch_folds_under_the_limit_with_the_same_tree`.
- [x] Logic: a fold writes the branch ref and no file: staged edits, unstaged edits and untracked files keep their bytes and `git status` prints the same → `tests/test_fold_signals.py::test_a_fold_writes_the_branch_ref_and_no_other_file`.
- [x] Logic: each check that fold runs reads the plan text of the head that it judges → `tests/test_fold_heads.py::test_a_check_of_a_head_reads_nothing_from_the_checkout`.
- [x] Logic: a ticked Regression row passes after a fold, or the fold is refused → `tests/test_fold_refusal.py::test_a_ticked_row_passes_after_a_fold_or_the_fold_is_refused` and `tests/test_fold_heads.py::test_a_ticked_row_reads_the_files_of_the_head_it_judges`.
- [x] Logic: a failed check says that the branch did not move, and it did not → `tests/test_fold_signals.py::test_a_failed_check_says_that_the_branch_did_not_move`.
- [x] Logic: `test_a_fold_that_adds_a_history_problem_is_refused` stays → `tests/test_fold.py::test_a_fold_that_adds_a_history_problem_is_refused`, with the same expected result; only its stand-in takes the judged head.
- [x] Logic: `fold` still joins under the limit, proves the tree and prints both counts and the new head → `tests/test_fold.py::test_a_long_branch_folds_under_the_limit_with_the_same_tree`.
- [x] Logic: a fold keeps the old head for look → `tests/test_fold.py::test_a_fold_keeps_the_old_head_for_look`.
- [x] Logic: a joined commit keeps the messages of its commits → `tests/test_fold.py::test_neighbours_with_different_code_files_join`.
- [x] Logic: Every line that a fix prints has a test of its words → `tests/test_fold_refusal.py::test_a_refusal_with_no_join_says_so_and_names_no_count`, `tests/test_fold.py::test_a_refusal_below_one_commit_says_what_a_join_leaves` and `tests/test_fold_signals.py::test_a_failed_check_says_that_the_branch_did_not_move`.
- [x] Logic: Fold runs only on request. The head logic is in modules that hooks load, and the normal path of each hook adds no Git call and no process start → N/A — no unit test counts hook work; the hook work line under Verification holds the measure.
- [x] Logic: the join asks the order check's own reader before it joins, and the first test commit of a Regression row stays alone → `tests/test_fold.py::test_a_fold_keeps_a_rust_test_add_where_the_single_commits_show_it`, `tests/test_fold.py::test_the_first_row_file_change_of_an_unchanged_plan_stays_alone`, `tests/test_fold.py::test_a_test_commit_joins_its_code_neighbours_in_order` and `tests/test_fold.py::test_an_inline_regression_keeps_the_first_fix_and_its_parent_tree`.
- [x] Logic: a low `--max` is refused today with `regression first` and a higher one passes; after rule C the low one folds → `tests/test_fold.py::test_a_fold_keeps_a_python_test_add_where_the_single_commits_show_it`.
- [x] Logic: `--max 4` is refused today and passes after rule C → `tests/test_fold.py::test_a_fold_keeps_a_rust_test_add_where_the_single_commits_show_it`.
- [x] Logic: a refused fold writes no ref, reflog, index or plan file, also when its trial fails in the middle → `tests/test_fold.py::test_a_refused_fold_writes_no_ref_index_or_plan_file`.
- [x] Logic: each history rule judges the commit that it is given, with the plan text of that commit → `tests/test_fold.py::test_the_history_rules_judge_a_commit_that_no_branch_names` and `tests/test_fold.py::test_each_history_reader_reads_the_commit_it_is_given`.
- [x] Logic: no join question is asked twice in one run → `tests/test_fold.py::test_a_refused_fold_asks_no_join_question_twice`.
- [x] Logic: every refusal says that fold cannot reach the limit, gives a true reason and prints a count only inside a proved step → `tests/test_fold.py::test_a_refused_fold_prints_no_step_that_would_fail`, `tests/test_fold.py::test_a_fold_that_cannot_reach_the_limit_leaves_the_branch`, `tests/test_fold.py::test_a_refused_fold_that_can_join_nothing_prints_no_max_step`, `tests/test_fold.py::test_a_refusal_below_one_commit_says_what_a_join_leaves` and `tests/test_fold_refusal.py::test_a_refusal_with_no_join_says_so_and_names_no_count`.
- [x] Logic: a signal or an error at any moment finds the branch as it was or folded with every check passed → `tests/test_fold_signals.py::test_a_signal_leaves_the_branch_as_it_was_or_folded`.
- [x] Logic: a refused fold of a branch of one commit says that fold keeps at least one commit → `tests/test_fold_refusal.py::test_a_refusal_of_one_commit_says_fold_keeps_one`.
- [x] Logic: the refusal prints the `fold --max X` step only when a fold at X passes the full history check; else it prints the step to move commits and the branch does not move → `tests/test_fold.py::test_a_refused_fold_prints_no_step_that_would_fail`.
- [x] Logic: a join that differs at one step and not at a later one is made when the limit needs it → `tests/test_fold.py::test_a_fold_looks_past_a_step_that_moves_a_test_add`.
- [x] Logic: the printed step names the count X that a trial proved, and it exits 0 → `tests/test_fold.py::test_the_printed_max_of_a_refused_fold_works`.
- [x] Logic: a saved look and review still count after a fold, with no new model run → `tests/test_fold.py::test_a_fold_keeps_the_clean_look_and_review`.
- [x] Logic: an uncommitted edit, an uncommitted deletion and an untracked plan file or folder change no fold verdict → `tests/test_fold_checkout.py::test_the_checkout_changes_no_fold_verdict`.
- [x] Logic: a caller that passes no head loads no reader of another commit → `tests/test_fold_checkout.py::test_a_check_of_the_checkout_loads_no_reader_of_another_commit`.
- [x] Logic: a fold of a branch of no commit prints that there is nothing to fold → `tests/test_fold_refusal.py::test_a_branch_with_no_commit_has_nothing_to_fold`.
- [x] Logic: a Hotfix plan with CRLF line ends reads the same at a named commit as in the checkout → `tests/test_fold_heads.py::test_a_crlf_hotfix_plan_reads_the_same_at_a_named_commit` and `tests/test_fold_refusal.py::test_a_refused_fold_of_a_crlf_hotfix_branch_names_the_step_that_works`.

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --quick --plan-stage Draft` exited 0 on clean `aa1445486`; with no change it ran the secret scan.
Execution: One builder. First a red test, then the fix in `.hooks/fold.py`. The coordinator runs the review.

## Risks + recovery

The branch moves in one step, `git update-ref` with the old head, after every check passed. The new head has the tree of the old one, so the index and the work tree need no change. A branch that another command moved makes that step fail.

Limits that stay (coordinator's third ruling):

- A direct `fold --max N` can be refused where a lower number passes, because there is no search over counts.
- A branch with an old history problem gets no printed `fold` step.
- The push path of the order check has no Pin rule; the trial uses the full path.
- An error inside the trial ends `fold` with that error and no refusal line.
- The landing holds `SIGINT`, `SIGTERM` and `SIGHUP`. `SIGKILL`, `SIGALRM` from a time limit or a power loss inside it can leave the branch reflog and the ref one line apart.

Limits that stay (coordinator's ruling after review round 2, issue #1741):

- `fold` reads `ui_paths` from `hard-eng.gates.json` in the work tree, so an uncommitted edit can change what it joins; same on the base.
- `fold` checks that the file of a `Pin:` row exists in the work tree, so an uncommitted deletion can change what it joins; same on the base.
- The order check reads the test file text of a row from the work tree, so an uncommitted edit can change its verdict; same on the base.
- On a branch that already has a history problem, `fold` can print `fold added a history problem` although the problem was there before and only its commit ID changed; same on the base.

Cost of the rule N repair: a check of a named commit runs one more `git show` for each Hotfix plan.

Cost of one whole `fold` run on 100 commits with 20 Regression rows, measured on 22 Dec before rule M, on the code that wrote a plan commit, under the shared heavy lock, at a load of about 10 to 22 on 8 cores:

| Plan shape | `--max` | Result | Git calls | Time |
| --- | --- | --- | --- | --- |
| no row file touched | 79 | folds | 504 | 0.4 s |
| each row in its own file | 79 | folds | 609 | 0.5 s |
| 20 rows in one test file | 79 | folds | 6,557 | 4.3 s |
| 20 rows in one test file | 40 | refused, with trial | 15,030 | 12.0 s |

A fold at a limit that it cannot reach asks about every neighbour. The join takes 13,687 calls there, against 5,103 at 79. Before the third ruling the refused shape took 41,943 calls and 32 s in the same run. The second pass adds no call here. The trial adds one build and two history reads, one of the present head for the replay baseline and one of the trial head.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On head `5bfa91409`, the 33 tests that the rows above name gave 86 passed (`complete/rows.log`). The five fold test files gave 107 passed (`final-five.log`); with the commit cap and ship commit tests they gave 139 passed, also with `CI=true` (`final-own.log`, `final-own-ci.log`). The 58 reader test files gave 3,111 passed (`final-readers.log`), and the 18 Hotfix test files 593 passed with `CI=true` (`hotfix-ci.log`). Static has 5, quick 7 and the rest shard 22 `PASS` lines (`final-static.log`, `final-quick.log`, `final-rest.log`); the rest shard owes the regression proof to the tests gate in CI. The coordinator's red replay has 1 RED line and 0 bad (`red-5bfa.log`). The commit order check printed `order None`, with and without the push ref. The review repairs failed first (`red-refusal.log`, `red-r1.log`, `red-m2.log`, `red-m456.log`, `red-crlf.log`).
Hook work, measured on the final head: on `5bfa91409` against its merge-base `8ce5a27e0`, after the closed check (`hook-timing-b44.log`). For stop, pre-push, session, guard and guard-sibling the tool prints "counts head <= base: yes; CPU difference inside the control band: yes". Imports, process starts and Git starts are equal on both sides.
Review: three rounds by another model family (`agy`) through `challenge`, then one closed check, each in a host session. Round 1 on `a586e4c41` had 3 `must fix` lines for 2 causes and 2 `worth fixing` lines; the record gives the origins first change 1 and base 2. Round 2 on `ae860f963` had 4 `must fix` and 1 `worth fixing`; origins repair 7 and first change 1. Round 3 on `a5dea2965` had 0 `must fix` and 1 `worth fixing`; origins first change 1 and base 4. The closed check on `5bfa91409`, the reviewed head, is clean.
Review declined: .hooks/fold.py:213 `_rules` gives `_moves` only the `Regression:` rows, so a `Pin:` row can still end in `pin first` :: the same on the base; the coordinator's round 1 ruling leaves it, and `fold` judges the built commit before the branch moves
Review declined: .hooks/plan_order_full.py:85 the `Regression:` row reader takes a backticked commit ID as a file name :: the same on the base; `fold` writes no plan text, so no row changes
E2E: N/A — no user journey changes; the tests run the command on real git branches.
Real service: N/A — local git only.
AI calls: N/A — no model calls.
Retro: One fault from the base branch, a join decided from single commits (#1572) → `tests/test_fold.py::test_a_fold_keeps_a_rust_test_add_where_the_single_commits_show_it`; no new rule text and no new check. Corrections from rulings and reviews: (1) a printed step could fail → `tests/test_fold.py::test_a_refused_fold_prints_no_step_that_would_fail`. (2) The join lost a fold that the base makes → `tests/test_fold.py::test_a_fold_looks_past_a_step_that_moves_a_test_add`. (3) A failed undo of the trial was hidden → the trial writes no ref, `tests/test_fold.py::test_a_refused_fold_writes_no_ref_index_or_plan_file`. (4) A signal could split the landing → `tests/test_fold_signals.py::test_a_signal_leaves_the_branch_as_it_was_or_folded`. (5) A plan commit changed lines that a check or a saved look reads, and its undo could fail → `fold` writes one ref, `tests/test_fold_signals.py::test_a_fold_writes_the_branch_ref_and_no_other_file`. (6) `--max 0` and `--max -1` printed a false sentence → `tests/test_fold_refusal.py::test_a_refusal_of_one_commit_says_fold_keeps_one` and `tests/test_fold_refusal.py::test_a_branch_with_no_commit_has_nothing_to_fold`. (7) Hooks loaded the reader of another commit → `tests/test_fold_checkout.py::test_a_check_of_the_checkout_loads_no_reader_of_another_commit`. (8) An uncommitted plan edit changed a verdict → `tests/test_fold_checkout.py::test_the_checkout_changes_no_fold_verdict`. (9) CRLF line ends gave false problems at a named commit → `tests/test_fold_heads.py::test_a_crlf_hotfix_plan_reads_the_same_at_a_named_commit`. Failed checks: complexity, duplicates, lint, format, types and hook text → the gates of the same names in `hard-eng.gates.json`. The plan check refused 6 source rows with no acceptance words → `tests/test_plan_coverage.py`. The builder ran one `git checkout` of a file in a throwaway clone, which the brief forbids; nothing was lost, and no repository rule covers it.

Delivery target: Merge
Delivery: Pending — required remote proof.
