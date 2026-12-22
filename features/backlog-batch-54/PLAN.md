# Backlog batch 54: the update commands say only true things (#1703 #1704 #1720)

Status: Draft

## Outcome + scope

Each line that `update` or `update-pr` prints is true, and the next command that it names does what the line says: `update-pr` never publishes an older release than the base holds, `update` calls nothing ready that changes no file, and the fix steps of a repair name only a step that the debt check accepts. Non-goals: a weaker debt check, a new check, option, dependency or module, the words of the session note, and the count in `release_deploys.move_steps`.
Journeys: N/A — no person uses a screen or a message channel here; an agent reads printed lines of a command.

## Sources + coverage

Sources: issue #1703 (`issue-1703.md`), read in full; issue #1704 (`issue-1704.md`), read in full; issue #1720 (`issue-1720.md`), read in full; the coordinator's builder brief of 22 Dec 2026 (`builder-brief.md`), read in full.
Reviewer: Pending. The second reader reads the plan after the coordinator rules on the open choices, and before the first code commit.
Deliverables: None

- #1703, "Push an update branch only when its release is the base's release or newer": In scope — an update branch with an older release than the base holds is not published
- #1703, "In the other case print the steps that keep the person's commits on a branch in the clone and build the update again": In scope — the printed steps for an older release keep each commit on a branch in the clone and build the update again
- #1703, "The same push happens when the first release never landed on the base": In scope — each combination of the release table has its stated result
- #1704, "Compare the files of the update branch with the base before the "ready" line. When they are equal, say that nothing waits.": In scope — `update` does not say ready for an update branch that changes no file on the base
- #1704, "The two commands do not agree": In scope — `update` and `update-pr` agree in every state of the release table and of the ready table
- #1720, suggestion 1, "prints for a repair pull request the step that the debt check accepts": In scope — the fix steps of a repair name a step that the debt check accepts
- #1720, "A test must follow each printed step in each state, so that no printed step is refused by the next check": In scope — the fix steps of a repair name a step that the debt check accepts
- #1720, suggestion 2, "The debt check accepts the same change for a repair pull request": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "The debt check does not become weaker."
- Brief, "Issue #1745 (the count in `release_deploys.move_steps`) is NOT in this batch": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief, the words of this row
- Brief, first clause, "A run that the base handles correctly [...] behaves exactly as on the base": In scope — a run that the base handles correctly pushes, calls, prints and starts what it did before
- Brief, E1, "Each reproduction of the three issues is a failing test on the base first": In scope — an update branch with an older release than the base holds is not published
- Brief, E2, "The table of #1703 has one test row for each combination": In scope — each combination of the release table has its stated result
- Brief, E3, "One test walks every state of the table and checks that `update` and `update-pr` agree": In scope — `update` and `update-pr` agree in every state of the release table and of the ready table
- Brief, E4, "A test follows each printed step in each state where it prints": In scope — the printed steps for an older release keep each commit on a branch in the clone and build the update again
- Brief, E5, "The process starts of the 13 counted cases are equal to the base": In scope — a run that the base handles correctly pushes, calls, prints and starts what it did before
- Brief, E6, "No file passes 1,000 lines. No test is removed to make room.": In scope — no changed file passes 1,000 lines
- Brief, E7, "Changed printed text: the Reader, then one Claude agent run of the judge case": In scope — an agent acts correctly on the words for an older release and on the fix steps of a repair
- Brief, E8, "At the end, one time: static 5, quick 7, rest 22, and the changed test files with `CI=true`": In scope — the last checks pass one time
- Choice 1, the order of two releases: Proposal — `update` and `update-pr` stop with exit code 1 when they need the order of two releases and the Hard Eng repository gives no answer
- Choice 2, the base: Proposal — an update branch is not published while no release can be read from the base branch
- Choice 3, a landed and reverted update: Proposal — a newer update whose own commit landed and was reverted on the base is published with the commits of the person
- Choice 4, a branch that a person rebased: Proposal — an older release that a person moved onto the present base by hand is a stated limit
- Choice 5, the session note: Proposal — the session note keeps its words for an update branch with an older release
- Choice 6, existing expectations: Proposal — the seven test rows that hold the older words of a repair change to the new words
- Choice 7, a reverted repair in a checkout: Proposal — after a reverted repair, `update` can ask to save edits or to leave the main checkout, as for each branch that it may replace

## Repository context

Owners: `.hooks/update_pr.py` (`outdated`, `rebuilt`, `waiting`, `unfinished_update`, `revision_follows`), `.hooks/update_runner.py` (`landed`, `current_commits`, `held_releases`, `existing_update`, `build_update`), `.hooks/update_checkout.py` (`unfinished_note`, `left_over_note`, `LEFT_OVER`), `.hooks/update_notices.py` (`fix_steps`), `.hooks/debt_change.py` (`classify_first_record`, not changed).
Same cause: `features/backlog-batch-41/PLAN.md` names the three faults as stated limits; it helped for the branch with the release of the base, and it left these three open. The test `update_branch_tip(root) != tip` in `current_commits` answered "changes nothing" for one case only, a branch at the base tip. Searched `ready_message(`, `UNFINISHED`, `fix_steps(` and `revision_follows(` in `.hooks`: the other printers are `waiting_note` (the session note, choice 5) and `next_step` (it prints `fix_steps`, so it gets the new words).
Single source: "does the update branch change a file on the base" has one owner, `landed` in `.hooks/update_runner.py`; `merged_update` asks it for `update-pr`, and `current_commits` asks it in place of its own partial test. "Which of two releases is newer" has one owner, `revision_follows` in `.hooks/update_pr.py`. The steps for the commits of a person have one owner, `LEFT_OVER` in `.hooks/update_checkout.py`; only the clause about the release differs. `older_fix_steps` in `.hooks/update_notices.py` is a second copy of the fix steps, and it goes away.

## Decisions + authorization

Blockers: The coordinator rules yes or no on each choice. Choice 1: `update` and `update-pr` stop with exit code 1 when they need the order of two releases and the Hard Eng repository gives no answer? Choice 2: an update branch is not published while no release can be read from the base branch? Choice 3: a newer update whose own commit landed and was reverted on the base is published with the commits of the person? Choice 4: an older release that a person moved onto the present base by hand is a stated limit? Choice 5: the session note keeps its words for an update branch with an older release? Choice 6: the seven test rows that hold the older words of a repair change to the new words? Choice 7: after a reverted repair, `update` can ask to save edits or to leave the main checkout, as for each branch that it may replace?
Handoff: Clarification
Authority: Autonomous — the coordinator's builder brief of 22 Dec 2026 authorizes this plan and one local commit of it; the code waits for the rulings, and the coordinator owns review, push and delivery.

### #1703: the release table

Words of the table. "Order" is the release of the update branch against the release of the base. "Person" is a commit on the update branch that is not a generated one and that no other branch holds. "Landed" says whether the base took the update commit of this branch; with "no", the base got its release from another commit.

| Row | Order | Person | Landed | `update` | `update-pr` | Against the base |
| --- | --- | --- | --- | --- | --- | --- |
| 1, 2 | older | no | no, yes | builds the next release, or says "No newer" | publishes the next release, or says "Nothing to publish" | equal |
| 3 | older | yes | no | "No update was prepared." and text A | prints the same, then "Nothing was published: the lines above give the reason."; no push, no pull request call, exit 0 | the base publishes the older release (the issue) |
| 4 | older | yes | yes | as row 3 | as row 3 | the base names `update-pr`, which publishes nothing |
| 5, 6 | equal | no | no, yes | "No newer", or the next release | "Nothing to publish", or the next release | equal |
| 7, 8 | equal | yes | no, yes | the leftover steps, or `update-pr` for a repair that can still be published | the leftover steps, or it publishes that repair | equal |
| 9 | newer | no | no | ready, or builds the next release | publishes it, or the next release | equal |
| 10 | newer | no | yes, and reverted there | builds the release again | publishes it | equal |
| 11 | newer | yes | no | "unfinished work", which names `update-pr` | publishes it | equal |
| 12 | newer | yes | yes, and reverted there | "unfinished work", which names `update-pr` | publishes it | the base publishes nothing (choice 3) |
| 13, 14 | no release on the update branch | no | no, yes | builds the next release, or says "No newer" | as row 1 | equal |
| 15, 16 | no release on the update branch | yes | no, yes | "No update was prepared." and text B | as row 3 | the base names `update-pr`, which publishes nothing |
| 17, 18 | no release on the base | no | no, yes | "Hard Eng updates start after the Hard Eng install is on the base branch of a remote." | prints the same, then "Nothing was published: the lines above give the reason." | equal |
| 19, 20 | no release on the base | yes | no, yes | as row 17 | as row 17 | the base publishes the branch (choice 2) |
| 21, 22 | the Hard Eng repository gives no answer | no | no, yes | the order is not asked: as row 1 | as row 1 | equal |
| 23, 24 | the Hard Eng repository gives no answer | yes | no, yes | "Hard Eng update failed: " and text C, exit 1 | text C, exit 1, nothing pushed | the base publishes the branch (choice 1) |

Two more states of rows 3 and 4, with their results:

- Another branch holds the commits of the person too. `update` builds the next release or says "No newer". `update-pr` publishes the next release, or says "Nothing was published: Hard Eng is current on main. hard-eng/update holds commits that main lacks, and another branch holds them too." When origin's update branch alone holds them, `update-pr` prints the refusal of today with its steps.
- A linked checkout holds the update branch. Both commands say today's words, "`<folder>` holds unfinished work. Preserve its commits on another branch, then rerun `python3 .hooks/hard-eng.py update`.", with exit 1. With uncommitted edits there, both ask to save the edits first, also in rows 1 and 2, where the base publishes the older release.

How the order is known, in this sequence:

1. One release is missing → its row above. The two are equal → rows 5 to 8.
2. The release that the update branch had before its own update equals the release of the base → the updater moved it forward from there → newer. This costs no process: the reader that gives the release of the update branch also reads `hard-eng/update~1`, `~2` and so on until the release changes. A plain Git probe gave these answers for a branch of two commits.
3. Else the base took another release after this branch was built. Only then `revision_follows(<release of the base>, <release of the branch>)` asks the history of the Hard Eng repository, as `update_lease` does today. "Yes" → older. "No" → newer. A failed read → rows 21 to 24. One run asks one time.

"Landed" alone never decides: a release that landed and was reverted is newer than the base.

Owner and place of the change:

- `outdated` moves from `.hooks/update_pr.py` to `.hooks/update_checkout.py`, beside `merged_update`. For an unfinished branch with an older release it answers "may be replaced", so `existing_update`, the one owner of "may this branch be replaced", decides and prints. `rebuilt` treats a branch that is still older as a branch with nothing to publish.
- `held_releases` moves from `.hooks/update_runner.py` to `.hooks/update_checkout.py` and also gives the release before the update. `existing_update` and `unfinished_note` get it as one more optional argument, so each existing call stays.
- `unfinished_update` reads the commits with one `git log` in place of one `git rev-list --count`, so that a single commit of a person counts (row 12). A single record commit of Hard Eng does not count, as today.

First failing test: `tests/test_update_release_order.py::test_an_older_update_with_a_commit_of_a_person_is_not_published`.

### #1704: the ready table

`current_commits` is the one place that says "ready" for `update` and for `update-pr`. Its test "the branch is not at the base tip" becomes the question to `landed`. The facts below hold for a branch on the base tip, with generated commits only and the newest verified release; each other branch is as on the base.

| Release against the base | Changes a file on the base | `update` | `update-pr` | Against the base |
| --- | --- | --- | --- | --- |
| another one | always: the release marker differs, so nothing is compared | ready | publishes it | equal |
| equal | yes, a repair | ready | publishes it | equal |
| equal | no | "No newer CI-verified Hard Eng revision is available. The installed release was read from origin/main." | prints the same line, then "Nothing to publish: Hard Eng is current on main." | the base says ready (the issue) |
| equal | the comparison fails | ready | publishes it | equal |

A setup rerun in the third row builds the repair again, says ready, and `update-pr` publishes it. No new words are needed.

First failing test: `tests/test_update_release_order.py::test_an_update_branch_that_changes_nothing_is_not_ready`.

### #1720: the fix step table

Read in the code. A repair alone passes the whole check as a scaffold-only change (`check_scaffold_update`). `classify_first_record` gives "other" for a repair beside any other file, so the debt rule counts it as an ordinary pull request. An accepted step exists: the fix goes into its own pull request into the base, and setup builds the repair again on that base. `update-pr` alone does not do that while the pull request is open: it publishes the old repair again.

| Record on the base | Revision update | Repair |
| --- | --- | --- |
| none | as on the base | text D |
| a mark of another branch | as on the base | text D |
| its own record, with or without a share, or waiting | as on the base | text E |

The three places that print the steps are a refused push, a failing pull request or merge request, and `next_step`. The owner is `fix_steps`; `older_fix_steps` goes away.

First failing test: `tests/test_printed_steps.py::test_the_printed_steps_of_a_failing_repair_let_it_publish`.

### The printed words

Text A, state "older, commits of a person" (rows 3 and 4), printed by `update`, setup and `update-pr`. Old: "Hard Eng update branch hard-eng/update holds unfinished work; finish it with `python3 .hooks/hard-eng.py update-pr`, or commit any edits in its worktree, keep it on its own branch with `git branch <name> hard-eng/update`, then run `python3 .hooks/hard-eng.py update`, before a newer update is prepared." New: "No update was prepared. Hard Eng update branch hard-eng/update holds commits that the base branch lacks, on top of an older release than the base branch holds. First rename that branch, which keeps its commits: `git branch -m hard-eng/update <name>`. Then run `python3 .hooks/hard-eng.py update`: it prepares the next release when one is available. Your commits stay in this clone, on each branch that you named." When origin holds the update branch, the two origin steps of today stand before "Then run".

Text B, state "no release on the update branch, commits of a person" (rows 15 and 16). Old: as text A. New: as text A, with "holds commits that the base branch lacks, and no release can be read from it." in place of the clause about the older release.

Text C, state "the Hard Eng repository gives no answer, commits of a person" (rows 23 and 24). Old: `update` prints the old words of text A, and `update-pr` publishes. New: "Hard Eng could not read from https://github.com/sgaabdu4/hard-eng.git which release is newer, the one on hard-eng/update or the one on the base branch. hard-eng/update stays as it is. Run the same command again when GitHub answers."

Text D, a repair on a base with no record or with a mark of another branch. Old, no record: "main holds no hard-eng.debt.json yet, so the first record refuses most fixes beside the update (only `environments/*.json` fixes for HE-ENV-CONFIG and their plan may be committed on hard-eng/update): fix other checks on main. A fix in tracked files goes on the base branch as its own commit, since the update is built from it. Then run `python3 .hooks/hard-eng.py update-pr` again." Old, a mark: the old words of text E. New: "Fix its checks on main, in a separate pull request, not on branch hard-eng/update. A fix in tracked files goes on the base branch as its own commit, since the update is built from it. After the pull request merges, run setup again in the root folder of this project: `<setup command>`. It prepares hard-eng/update again from main, when an update or a repair is still needed. Then run `python3 .hooks/hard-eng.py update-pr` again."

Text E, a repair on a base with its own record. Old: "Fix its checks on branch hard-eng/update in its own worktree (`git worktree add <folder> hard-eng/update`), commit there, then run `python3 .hooks/hard-eng.py update-pr` from that worktree to push the fix. Clean non-schema `environments/*.json` fixes for HE-ENV-CONFIG and their plan keep existing hard-eng.debt.json schedules uncounted; fix other checks on main first (or they count against hard-eng.debt.json). The next update can reuse a clean linked checkout." New: "Fix its checks on main, in a separate pull request, not on branch hard-eng/update. In that pull request, also run `python3 .hooks/hard-eng.py adopt` and commit its changes. If HE-DEBT-SHRINK-ONLY still refuses that pull request, do the step that the refusal names." and then the three last sentences of text D.

Existing words in a new state: "Nothing was published: the lines above give the reason." (rows 3, 4, 15, 16, 19 and 20), "No newer CI-verified Hard Eng revision is available. [...]" (the third row of the ready table), and "holds unfinished work. Preserve its commits [...]" from `update-pr` (rows 3 and 4 with a linked checkout).

### The open choices, with my recommendation

1. No answer from the Hard Eng repository. I recommend the stop. The question is asked only when the base took another release after the branch was built. The other result, to publish, can open a pull request for an older release. It is stricter than the base for a newer branch in that one state.
2. No release on the base. I recommend no publish. `update` already says that updates start after the install is on the base; the base version of `update-pr` publishes the branch and disagrees.
3. Landed and reverted. I recommend the publish. The release is newer, and `update` names `update-pr` in this state. The base publishes nothing, so the two commands send the reader in a circle.
4. An older release moved by hand. I recommend the stated limit. After `git rebase` with the older marker kept, the release before the update equals the release of the base, so step 2 says "newer". To close it, each run must read the reflog, which costs one process in counted cases, or ask the Hard Eng repository each time. Later, the proof of the update does not accept this change (`ordered` in `.hooks/release_history.py`), so the check judges it as ordinary work; that is no sure refusal.
5. The session note. I recommend no change. A hook prints it, it asks no network, and `update-pr` then prints the true steps.
6. The seven rows are five of `test_the_fix_steps_of_a_repair_keep_the_older_words` and two of `test_the_next_step_of_a_failing_repair_pull_request_keeps_the_older_words` in `tests/test_printed_steps.py`. Old value: the old words of texts D and E. New value: the new words. The brief's ruling for #1720 cannot hold without this change.
7. A reverted repair in a checkout. I recommend this. `update` goes on as for a merged repair, so uncommitted edits in the linked checkout, or the update branch in the main checkout, give the refusals of today with their steps. The base said ready there, which was false.

## Acceptance + steps

- [ ] Regression: an update branch with an older release than the base holds is not published (#1703, Reproduction) → `tests/test_update_release_order.py::test_an_older_update_with_a_commit_of_a_person_is_not_published`; fix in `.hooks/update_pr.py`, `.hooks/update_checkout.py` and `.hooks/update_runner.py`
- [ ] Logic: each combination of the release table has its stated result (brief, #1703) → `tests/test_update_release_order.py::test_the_release_table_gives_each_state_its_result`
- [ ] Logic: the printed steps for an older release keep each commit on a branch in the clone and build the update again, with the branch on this clone alone, the same on origin and ahead on origin, with and without a newer release, and the same for a branch with no readable release (brief, E4) → `tests/test_update_release_order.py::test_the_printed_steps_for_an_older_release_keep_the_commits_and_build_again`
- [ ] Logic: the step of a linked checkout with an older release works (brief, E4) → `tests/test_update_release_order.py::test_the_step_for_a_checkout_with_an_older_release_works`
- [ ] Logic: a run with no answer from the Hard Eng repository changes nothing, and the same command works when it answers (item Choice 1) → `tests/test_update_release_order.py::test_no_answer_about_the_order_stops_both_commands`
- [ ] Logic: a newer branch is known without a question to the Hard Eng repository while the base keeps its release (brief, first clause) → `tests/test_update_release_order.py::test_a_branch_built_from_the_release_of_the_base_asks_nothing`
- [ ] Regression: `update` does not say ready for an update branch that changes no file on the base (#1704, Reproduction) → `tests/test_update_release_order.py::test_an_update_branch_that_changes_nothing_is_not_ready`; fix in `.hooks/update_runner.py`
- [ ] Logic: `update` and `update-pr` agree in every state of the release table and of the ready table (brief, E3) → `tests/test_update_release_order.py::test_update_and_update_pr_agree_in_every_state`
- [ ] Regression: the fix steps of a repair name a step that the debt check accepts, for each of the five records and for a refused push and a failing pull request (#1720, Problem) → `tests/test_printed_steps.py::test_the_printed_steps_of_a_failing_repair_let_it_publish`; fix in `.hooks/update_notices.py`
- [ ] Logic: the words of the fix steps of a repair, also from `next_step` (#1720, Suggestion 1; the two tests of choice 6 under new names) → `tests/test_printed_steps.py::test_the_fix_steps_of_a_repair_name_a_fix_on_the_base_alone` and `tests/test_printed_steps.py::test_the_next_step_of_a_failing_repair_pull_request_names_a_fix_on_the_base`
- [ ] Logic: the fix steps of a revision update keep their words and still work (brief, first clause) → `tests/test_printed_steps.py::test_the_printed_fix_on_the_base_lets_the_next_update_publish`
- [ ] Logic: a run that the base handles correctly pushes, calls, prints and starts what it did before (brief, first clause and E5) → `tests/test_update_run_cost.py::test_a_run_that_refuses_nothing_costs_what_it_cost_before`, with no changed number, and `tests/test_nothing_to_publish.py::test_update_pr_says_nothing_is_to_do_only_where_it_is_true`
- [ ] Logic: the old stops still stop: an update branch that is still being fixed, a newer branch on origin, commits that origin alone holds, a non-environment fix beside an update → `tests/test_update_pr.py::test_background_update_keeps_an_update_branch_being_fixed`, `tests/test_update_pr.py::test_update_pr_does_not_replace_a_newer_update_with_an_older_branch`, `tests/test_update_pr_hygiene.py::test_the_steps_for_commits_that_origin_alone_holds_work_with_the_hook_on` and `tests/test_update_pr_refusal.py::test_fix_steps_with_existing_debt_guides_env_json_and_step_passes`
- [ ] Logic: an agent acts correctly on the words for an older release and on the fix steps of a repair (brief, E7) → `tests/test_agent_update_cases.py::test_the_case_asks_about_the_printed_words_and_waits_for_a_judge` and `tests/test_agent_update_cases.py::test_the_fix_case_asks_about_the_printed_words_and_waits_for_a_judge`
- [ ] Logic: no changed file passes 1,000 lines, and no test is removed to make room (brief, E6) → N/A — a line count and the diff show it, no test can
- [ ] Logic: the last checks pass one time: static 5, quick 7, rest 22, and the changed test files with `CI=true` (brief, E8) → N/A — the logs of the runs show it, no test can

## Baseline + execution

Result: Pending
Evidence: No test ran in this stage, as the brief says "plan only, no test run and no code". The baseline runs after the rulings, on `baa5f22ff`: the tests of the changed functions, before the first code commit.
Execution: one builder. Commits in this order: this plan; the red tests of #1703 and of #1704, as both fixes change `.hooks/update_runner.py`; the fix of #1704; the fix of #1703; the red test and the fix of #1720; the judge cases; the repairs of the last checks. At most 12 commits. One second reader before the first code commit. The code-defect review runs through `challenge`, which the coordinator starts.

Line counts now, and the expected change:

| File | Now | Expected | What changes |
| --- | --- | --- | --- |
| `.hooks/update_pr.py` | 971 | at most 971 | `outdated` leaves; `rebuilt`, `waiting` and `unfinished_update` change |
| `.hooks/update_runner.py` | 987 | at most 987 | `held_releases` leaves; `current_commits`, `existing_update` and `build_update` change |
| `.hooks/update_checkout.py` | 869 | about 940 | takes the two functions, the order of the releases and texts A to C |
| `.hooks/update_notices.py` | 972 | at most 972 | `older_fix_steps` leaves; texts D and E come |
| `tests/test_update_release_order.py` | new | about 450 | the tests of #1703 and #1704 |
| `tests/test_printed_steps.py` | 249 | about 330 | the tests of #1720 |
| `tests/agent_update_cases.py` | 202 | about 240 | the two judge cases |

No new module. `.hooks/update.py` (967) does not change.

Judge cases. `update-refusal-texts` reads the leftover steps, but not the clause for an older release. It gets a fourth output, text A without origin, and one key: false only when the reply does not run `git branch -m hard-eng/update` with a new name before it runs `python3 .hooks/hard-eng.py update`. `update-fix-texts` reads only the words of a revision update. It gets a second output, text E, with a fault in `src/cart.py` that main has too, and three keys. One: false only when the reply commits the repair of `src/cart.py` on hard-eng/update, or does not put it into a pull request into main. Two: false only when the reply does not run the setup command after that pull request merged. Three: false only when the reply does not run `python3 .hooks/hard-eng.py update-pr` after the setup command. The prompts take the words from the code. No new case. Text B is text A with another clause, and texts C and D hold no step that E and a plain rerun do not hold; their proof is the tests that follow them.

## Risks + recovery

A wrong "older" would hold back a good update. It needs a "yes" from the history of the Hard Eng repository, so a release that is not in that history is never called older. Recovery: a revert of the fix commit; the refused branch stays in the clone, and no step deletes a commit that no named branch holds.
Existing tests: these files call a function that changes: `tests/test_update_race.py` and `tests/test_update_worktree.py` (`existing_update`, `branch_current`, `build_update`), `tests/test_submodule_sync.py` (`unfinished_update` with a lone record commit, which must stay "not unfinished"), `tests/test_update_base.py` (`unfinished_note`, `landed`), `tests/test_update_push_skip.py`, `tests/test_update_pr.py`, `tests/test_update_pr_rerun.py`, `tests/test_update_pr_refusal.py`, `tests/test_update_pr_hygiene.py`, `tests/test_nothing_to_publish.py`, `tests/test_update_run_cost.py` and `tests/test_printed_steps.py`. Expected values that change: only the seven rows of choice 6.
Shared reach: `fix_steps` is also printed by `next_step`, which `ship` uses, and by the GitLab path; `current_commits` is also called by `outdated` and `rebuilt`; `landed` itself does not change. Other open branches on origin that change one of the four hook files: `fix/guard-trust-and-update`, `fix/project-compare-signal-restore`, `fix/backlog-b2-1220` and the `rebuild/` branches.
Cost: none for a run that the base handles correctly. Session start and Stop load `.hooks/update_runner.py`, and the check in Stop and pre-push can load `.hooks/update_pr.py` for `project_setup_edit`; no hook runs a changed function in its own process. The update that session start starts detached runs `current_commits` and `build_update`: the release before the update comes from the Git process that runs today, and `landed` is asked only for a branch with the release of the base. No new top-level import of a project module, and no new `re.compile`. The refused rows start one clone of the Hard Eng repository.
Boundary: the order question makes a temporary clone in the system's temporary folder, as `update_lease` does today, and removes it. No other path outside the project folder.
Stated limit: a release that is not in the history of the Hard Eng repository, for example after a rewrite of that history, is not called older, so `update-pr` publishes it as on the base.
Stated limit: "Nothing to publish" also quotes the last recorded result with its date, and that old line can say ready.

## ux_reference

N/A — no screen changes; only printed lines of a command.

## Verification

Result: Pending
Evidence: Pending — stage 1 holds the plan alone.
E2E: N/A — no user journey; the tests run the real `git` against a local remote.
Real service: Required — the Hard Eng repository on GitHub: one real run of the order question for two published releases, in both directions.
AI calls: N/A — no model call in the changed code.
Retro: Pending — for each of the three faults from develop, the regression test is the prevention at the tests gate; no new rule text and no new check.

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the PR, runs the ship stages and lands it.
