# Backlog batch 54: the update commands say only true things (#1703 #1704 #1720)

Status: Complete

## Outcome + scope

In the states of the three issues, each line that `update` or `update-pr` prints is true, and the next command that it names does what the line says: `update-pr` publishes no update branch that it finds to be older than the release on the base (Risks state the two states in which it does not find it), `update` calls no branch ready that it finds to change no file, and the fix steps of a repair name only a step that the debt check accepts. Non-goals: a weaker debt check, a new check, option, dependency or module, the words of the session note, and the count in `release_deploys.move_steps`.
Journeys: N/A — no person uses a screen or a message channel here; an agent reads printed lines of a command.

## Sources + coverage

Sources: issue #1703 (`issue-1703.md`), read in full; issue #1704 (`issue-1704.md`), read in full; issue #1720 (`issue-1720.md`), read in full; the coordinator's builder brief of 22 Dec 2026 (`builder-brief.md`), read in full; the coordinator's rulings on this plan of 22 Dec 2026 (`coordinator-rulings-plan.md`), read in full; the coordinator's rulings after the Reader of 22 Dec 2026 (`coordinator-rulings-reader.md`), read in full.
Reviewer: A second reader read only the sources and the plan with the rulings in it. It found 17 items that the plan lacked or held in part, 12 coverage rows with a weak proof or word, and 17 contradictions or rules without a source. Repaired: a row for a newer branch with no commit of a person; the clone also in rows 3 and 4; the failed Git read and the damaged file as named exceptions of the agreement; the base result of row 24; choice 7 with its own line; the words tests of texts A to C and of existing words in new states; the setup command run as printed; the search of ruling 6; one condition for each judge key; clearer words in texts B to E, and a step for the case that setup prepares nothing. Kept: "yes — user" in the Proposal rows, as the form needs it, with the standing words of AGENTS.md; the false line for a damaged source file on the base, as on the base, which Risks state.
Deliverables: None

- #1703, "Push an update branch only when its release is the base's release or newer": In scope — an update branch that is found to be older than the release on the base is not published
- #1703, "In the other case print the steps that keep the person's commits on a branch in the clone and build the update again": In scope — the printed steps for an older release keep each commit on a branch in the clone and build the update again
- #1703, "The same push happens when the first release never landed on the base": In scope — each combination of the release table has its stated result
- #1704, "Compare the files of the update branch with the base before the "ready" line. When they are equal, say that nothing waits.": In scope — `update` does not say ready for an update branch that changes no file on the base, and it says that no newer release exists
- #1704, "The two commands do not agree": In scope — `update` and `update-pr` agree in every state of the release table and of the ready table, except row 19d and a failed Git read
- #1720, suggestion 1, "prints for a repair pull request the step that the debt check accepts": In scope — the fix steps of a repair name a step that the debt check accepts
- #1720, "A test must follow each printed step in each state, so that no printed step is refused by the next check": In scope — the fix steps of a repair name a step that the debt check accepts
- #1720, suggestion 2, "The debt check accepts the same change for a repair pull request": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "The debt check does not become weaker."
- Brief, "Issue #1745 (the count in `release_deploys.move_steps`) is NOT in this batch": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief, the words of this row
- Brief, first clause, "A run that the base handles correctly [...] behaves exactly as on the base": In scope — a run that the base handles correctly pushes, calls, prints and starts what it did before
- Brief, E1, "Each reproduction of the three issues is a failing test on the base first", which the three `Regression:` lines hold: In scope — an update branch that is found to be older than the release on the base is not published
- Brief, E2, "The table of #1703 has one test row for each combination": In scope — each combination of the release table has its stated result
- Brief, E3, "One test walks every state of the table and checks that `update` and `update-pr` agree": In scope — `update` and `update-pr` agree in every state of the release table and of the ready table, except row 19d and a failed Git read
- Brief, E4, "A test follows each printed step in each state where it prints", texts A and B: In scope — the printed steps for an older release keep each commit on a branch in the clone and build the update again
- Brief, E4, text C: In scope — a run with no answer from the Hard Eng repository changes nothing
- Brief, E4, a linked checkout, and choice 7: In scope — the steps of a linked checkout and of the main checkout work
- Brief, E4, texts D and E: In scope — the fix steps of a repair name a step that the debt check accepts
- Brief, "ONE owner answers" and "No second comparison": In scope — `landed` is the one owner that both commands ask
- Brief, "Every line that a fix prints has a test of its words": In scope — the words of texts A, B and C and of each existing line in a new state
- Brief, "Name the tests that prove the old stops still stop": In scope — the old stops still stop
- Rulings, the two moves, "no hook entry loads a module that it did not load on the base": In scope — no hook entry loads a new module
- Brief, E5, "The process starts of the 13 counted cases are equal to the base": In scope — a run that the base handles correctly pushes, calls, prints and starts what it did before
- Brief, E6, "No file passes 1,000 lines. No test is removed to make room.": In scope — no changed file passes 1,000 lines
- Brief, E7, "Changed printed text: the Reader, then one Claude agent run of the judge case": In scope — an agent acts correctly on the words for an older release and on the fix steps of a repair
- Brief, E8, "At the end, one time: static 5, quick 7, rest 22, and the changed test files with `CI=true`": In scope — the last checks pass one time
- Choice 1, the order of two releases: Proposal — exception X1 of the first clause: `update` and `update-pr` ask the Hard Eng repository for the order of two releases when the base took another release after the branch was built, and they stop with exit code 1 when it gives no answer; yes — user, AGENTS.md, "Reuse settled approvals; ask only if missing info changes result", ruled by the coordinator on 22 Dec 2026
- Choice 2, the base: Proposal — an update branch is not published while the base holds no source file of Hard Eng; each other state in which no release can be read from the base stays as on the base; yes — user, AGENTS.md, "Reuse settled approvals; ask only if missing info changes result", ruled by the coordinator on 22 Dec 2026
- Choice 3, a landed and reverted update: Proposal — a newer update whose own commit landed and was reverted on the base is published with the commits of the person; yes — user, AGENTS.md, "Reuse settled approvals; ask only if missing info changes result", ruled by the coordinator on 22 Dec 2026
- Choice 4, a branch that a person rebased: Proposal — an older release that a person moved onto the present base by hand is a stated limit; yes — user, AGENTS.md, "Reuse settled approvals; ask only if missing info changes result", ruled by the coordinator on 22 Dec 2026
- Choice 5, the session note: Proposal — the session note keeps its words for an update branch with an older release; yes — user, AGENTS.md, "Reuse settled approvals; ask only if missing info changes result", ruled by the coordinator on 22 Dec 2026
- Choice 6, existing expectations: Proposal — the seven test rows that hold the older words of a repair change to the new words; yes — user, AGENTS.md, "Reuse settled approvals; ask only if missing info changes result", ruled by the coordinator on 22 Dec 2026
- Choice 7, a reverted repair in a checkout: Proposal — after a reverted repair, `update` can ask to save edits or to leave the main checkout, as for each branch that it may replace; yes — user, AGENTS.md, "Reuse settled approvals; ask only if missing info changes result", ruled by the coordinator on 22 Dec 2026
- Rulings, "each changed hook file ends at or under 985 lines": In scope — no changed file passes 1,000 lines, each changed hook file ends at or under 985 lines
- Rulings, "a line prints only in a state where it is true and the step that it names works": In scope — each combination of the release table has its stated result
- Rulings, text C, "the last sentence must not hold a fixed host word": In scope — the words of texts A, B and C and of each existing line in a new state
- Rulings, texts D and E, "Use the word of the host as the other printed texts of that path do": In scope — the words of the fix steps of a repair on each host
- Rulings, "Every printed step is followed word for word by a test, on each host form where it prints": In scope — the fix steps of a repair name a step that the debt check accepts
- Reader rulings, rule P, "Each printed text leads to a published repair from every state in which it prints": In scope — the text of a failing repair leads to its end from each state in which it prints
- Reader rulings, P3, a sentence about setup "must quote words that setup really prints": In scope — the text of a failing repair leads to its end from each state in which it prints
- Reader rulings, P4, "The output for a revision update that is no repair stays word for word as on the base": In scope — the fix steps of a revision update keep their words and still work
- Reader rulings, P5, `adopt` comes after the fix, on the same new branch: In scope — the words of the fix steps of a repair on each host
- Reader rulings, P6, text C says "again" only after a run of `update`: In scope — a run with no answer from the Hard Eng repository changes nothing
- Reader rulings, P7, the host words come from `forge.detect_forge`: In scope — the words of the fix steps of a repair on each host
- Reader rulings, P8, the minor points of the Reader on texts A and B: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026, P8: not built
- Rulings, "Give me a text for a public issue in general words" for choices 4 and 5: In scope — two issue texts go to the coordinator
- Rulings, "Build no store for the answer in this batch": In scope — a newer branch is known without a question to the Hard Eng repository while the base keeps its release
- Rulings, "list by caller every test that reaches the changed function, and run them all before the first review": In scope — the last checks pass one time

## Repository context

Owners: `.hooks/update_pr.py` (`outdated`, `rebuilt`, `waiting`, `unfinished_update`, `revision_follows`), `.hooks/update_runner.py` (`landed`, `current_commits`, `held_releases`, `existing_update`, `build_update`), `.hooks/update_checkout.py` (`unfinished_note`, `left_over_note`, `LEFT_OVER`), `.hooks/update_notices.py` (`fix_steps`), `.hooks/debt_change.py` (`classify_first_record`, not changed).
Same cause: `features/backlog-batch-41/PLAN.md` names the three faults as stated limits; it helped for the branch with the release of the base, and it left these three open. The test `update_branch_tip(root) != tip` in `current_commits` answered "changes nothing" for one case only, a branch at the base tip. Searched `ready_message(`, `UNFINISHED`, `fix_steps(` and `revision_follows(` in `.hooks`: the other printers are `waiting_note` (the session note, choice 5) and `next_step` (it prints `fix_steps`, so it gets the new words).
Single source: "does the update branch change a file on the base" has one owner, `landed` in `.hooks/update_runner.py`; `merged_update` asks it for `update-pr`, and `current_commits` asks it in place of its own partial test. "Which of two releases is newer" has one owner, `revision_follows` in `.hooks/update_pr.py`. The steps for the commits of a person have one owner, `LEFT_OVER` in `.hooks/update_checkout.py`; only the clause about the release differs. `older_fix_steps` in `.hooks/update_notices.py` is a second copy of the fix steps, and it goes away.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief of 22 Dec 2026 and the rulings of the same day ("GO for the build after the plan is `Ready`") authorize local commits and checks on this branch; the coordinator owns review, push and delivery.

### #1703: the release table

Words of the table. "Order" is the release of the update branch against the release of the base. "Person" is a commit on the update branch that is not a generated one and that no other branch holds. "Landed" says whether the base took the update commit of this branch; with "no", the base got its release from another commit.

| Row | Order | Person | Landed | `update` | `update-pr` | Against the base |
| --- | --- | --- | --- | --- | --- | --- |
| 1, 2 | older | no | no, yes | builds the next release, or says "No newer" | publishes the next release, or says "Nothing to publish" | equal |
| 3 | older | yes | no | "No update was prepared." and text A | prints the same, then "Nothing was published: the lines above give the reason."; no push, no pull request call, exit 0 | the base publishes the older release (the issue) |
| 4 | older | yes | yes | as row 3 | as row 3 | the base names `update-pr`, which publishes nothing |
| 5, 6 | equal | no | no, yes | "No newer", or the next release | "Nothing to publish", or the next release | equal |
| 7, 8 | equal | yes | no, yes | the leftover steps, or `update-pr` for a repair that can still be published | the leftover steps, or it publishes that repair | equal |
| 9 | newer | no | no | ready, or builds the next release | publishes it, or the next release | equal; without a commit of a person the order is not asked, also when the base took another release: the branch is built again |
| 10 | newer | no | yes, and reverted there | builds the release again | publishes it | equal |
| 11 | newer, the base kept its release | yes | no | "unfinished work", which names `update-pr` | publishes it | equal |
| 11x | newer, the base took another release after the branch was built | yes | no | as row 11, after one question to the Hard Eng repository | publishes it, after one question | not equal, X1: the base asks nothing |
| 12 | newer, the base went back to the release before | yes | yes, and reverted there | "unfinished work", which names `update-pr` | publishes it | the base publishes nothing (choice 3) |
| 12x | newer, the base went to a third release after the revert | yes | yes, and reverted there | as row 11x | as row 11x | the base publishes nothing (choice 3); X1 also holds here |
| 13, 14 | no release on the update branch | no | no, yes | builds the next release, or says "No newer" | as row 1 | equal |
| 15, 16 | no release on the update branch | yes | no, yes | "No update was prepared." and text B | as row 3 | the base names `update-pr`, which publishes nothing |
| 17, 18 | the base holds no source file | no | no, yes | "Hard Eng updates start after the Hard Eng install is on the base branch of a remote." | prints the same, then "Nothing was published: the lines above give the reason." | equal |
| 19, 20 | the base holds no source file | yes | no, yes | as row 17 | as row 17 | the base publishes the branch (landed: no; choice 2) or publishes nothing (landed: yes) |
| 17d, 18d | the source file on the base is damaged, or its `revision` is no text | no | no, yes | as on the base: the words of row 17 | as on the base: as row 17 | equal |
| 19d | the same | yes | no | as on the base: the words of row 17 | as on the base: publishes the branch | equal |
| 20d | the same | yes | yes | as on the base: the words of row 17 | as on the base: as row 17 | equal; the build showed that the base publishes nothing here |
| 21, 22 | the base took another release, and the Hard Eng repository gives no answer | no | no, yes | the order is not asked: as row 1 | as row 1 | equal |
| 23, 24 | the same | yes | no, yes | "Hard Eng update failed: " and text C, exit 1 | text C, exit 1, nothing pushed | not equal, X1: the base publishes the branch (landed: no) or publishes nothing (landed: yes) |

The rows are read from the bottom: rows 17 to 20d win over rows 13 to 16. Three more states of an older branch:

- Another branch holds the commits of the person too, so no commit is "of a person" in the words of the table. `update` builds the next release or says "No newer". `update-pr` publishes the next release, or says "Nothing was published: Hard Eng is current on main. hard-eng/update holds commits that main lacks, and another branch holds them too.", which are words of today. When origin's update branch alone holds them, `update-pr` prints the refusal of today with its steps.
- A linked checkout holds the update branch. Both commands say today's words, "`<folder>` holds unfinished work. Preserve its commits on another branch, then rerun `python3 .hooks/hard-eng.py update`.", with exit 1. Uncommitted edits there also make `update-pr` ask for the order, as it treats such a checkout as unfinished today. With them, both commands ask to save the edits first, also in rows 1 and 2, where the base publishes the older release.

How the order is known, in this sequence:

1. One release is missing → its row above. The two are equal → rows 5 to 8.
2. The release that the update branch had before its own update equals the release of the base → the updater moved it forward from there → newer. This costs no process: the reader that gives the release of the update branch also reads `hard-eng/update~1`, `~2` and so on until the release changes. A plain Git probe gave these answers for a branch of two commits.
3. Else the base took another release after this branch was built. Only then `revision_follows(<release of the base>, <release of the branch>)` asks the history of the Hard Eng repository, as `update_lease` does today. "Yes" → older. "No" → newer. A failed read → rows 21 to 24. One run asks one time. No other branch asks: a branch with no commit of a person and no uncommitted edits is replaced or published as today.

Exception X1 of the first clause. In rows 3, 4, 11x, 12x, 23 and 24 a run starts one clone of the Hard Eng repository and one `git merge-base`, which the base does not start. Measured one time against the real repository: 5.5 and 8.8 seconds for the two directions, and 9.0 MB for the clone. The update that a session start launches in the background reaches the question too: one time in each session while the state lasts, as `existing_update` asks before it refuses. No answer is stored; Risks state this cost.

The states in which `source_reader` gives no release for the base, read in the code (ruling 2):

| State | The base today: `update`, `update-pr` | Is the printed line true, and does its step work? | Result |
| --- | --- | --- | --- |
| The base holds no source file | "Hard Eng updates start after the Hard Eng install is on the base branch of a remote."; `update-pr` publishes a branch with commits of a person | yes: after the install is on the base, `update` builds | rows 17 to 20: nothing is published |
| The file is damaged, or its `revision` is no text | the same line; the same publish | no: the install is there, so a stop with this line would say a false thing | rows 17d to 20d: as on the base |
| The ref is missing | not reachable: `fetch_base` gives a commit or raises before the read | - | as on the base |
| The Git read failed | the same line; the same publish | not known | as on the base |

The first state is known when `git ls-tree` on the base tip passes and lists no source file; a failed `git ls-tree` is no proof, so the result stays as on the base. Only `update-pr` starts it, for an unfinished branch and a base with no release (rows 19, 20, 19d and 20d). In row 19d and after a failed read the two commands do not agree, as on the base; Risks state this limit.

"Landed" alone never decides: a release that landed and was reverted is newer than the base.

Decision, the two moves. `merged_update` in `.hooks/update_checkout.py` already answers "may the update branch be replaced" for a branch with the release of the base, and `outdated` answers it for the other branches. `unfinished_note` there already decides by the release of the branch against the release of the base, and `held_releases` reads these two. So the question "how does the release of the branch stand against the base" gets one module. No hook entry loads a new module: `update_pr.waiting` and `update_runner.build_update` import `update_checkout` inside the function today, and no hook calls them.

Owner and place of the change:

- `outdated` moves from `.hooks/update_pr.py` to `.hooks/update_checkout.py`, beside `merged_update`. For an unfinished branch with an older release it answers "may be replaced", so `existing_update`, the one owner of "may this branch be replaced", decides and prints. `rebuilt` treats a branch that is still older as a branch with nothing to publish. For an older branch that alone holds the commits and that no checkout holds, `update-pr` prints the words of `update` itself (`older_alone`), as it does for a leftover branch today. So one run asks for the order one time, with no cache, which a rule of this project forbids. For a checkout or another branch, `update` runs and does not ask.
- `held_releases` moves from `.hooks/update_runner.py` to `.hooks/update_checkout.py` and also gives the release before the update. `existing_update` and `unfinished_note` get it as one more optional argument, so each existing call stays.
- `unfinished_update` reads the commits with one `git log` in place of one `git rev-list --count`, so that a single commit of a person counts (row 12). It does not count on a base with no readable release, so row 20d stays as on the base. A single record commit of Hard Eng does not count, as today.

First failing test: `tests/test_update_release_order.py::test_an_older_update_with_a_commit_of_a_person_is_not_published`.

### #1704: the ready table

`current_commits` is the one place that says "ready" for `update` and for `update-pr`. Its test "the branch is not at the base tip" becomes the question to `landed`. The facts below hold for a branch on the base tip, with generated commits only and the newest verified release; each other branch is as on the base.

| Release against the base | Changes a file on the base | `update` | `update-pr` | Against the base |
| --- | --- | --- | --- | --- |
| another one | always: the release marker differs, so nothing is compared | ready | publishes it | equal |
| equal | yes, a repair | ready | publishes it | equal |
| equal | no | "No newer CI-verified Hard Eng revision is available. The installed release was read from origin/main." | prints the same line, then "Nothing to publish: Hard Eng is current on main." | the base says ready (the issue) |
| equal | the comparison fails | ready | publishes it | equal |

The revert of a repair counts as a generated commit when it changes the source file, as the revert of a repair that adds a skill does. A revert that does not change it is a commit of a person that leaves nothing on the base; `current_commits` already refuses "ready" there. In the third row, uncommitted edits in a linked checkout, or the update branch in the main checkout, give the refusals of today with their steps (choice 7). A setup rerun in the third row builds the repair again, says ready, and `update-pr` publishes it. No new words are needed.

First failing test: `tests/test_update_release_order.py::test_an_update_branch_that_changes_nothing_is_not_ready`.

### #1720: the fix step table

Read in the code. A repair alone passes the whole check as a scaffold-only change (`check_scaffold_update`). `classify_first_record` gives "other" for a repair beside any other file, so the debt rule counts it as an ordinary pull request. An accepted step exists: the fix goes into its own pull request into the base, and setup builds the repair again on that base. `update-pr` alone does not do that while the pull request is open: it publishes the old repair again.

| Record on the base | Revision update | Repair |
| --- | --- | --- |
| none | as on the base | text D |
| a mark of another branch | as on the base | text D |
| its own record, with or without a share, or waiting | as on the base | text E |

The three places that print the steps are a refused push, a failing pull request or merge request, and `next_step`. The owner is `fix_steps`; `older_fix_steps` goes away, and the text of `first_record_steps`, which then has one caller, moves into `fix_steps` with no changed word.

First failing test: `tests/test_printed_steps.py::test_the_printed_steps_of_a_failing_repair_let_it_publish`.

### Rule P: the states in which texts D and E print

A repair text is right only when its steps, done word for word, reach an end from each state in which it prints. The table is closed. The two axes are who holds a commit of a person on the update branch, and what setup answers after the fix merged. "Rename" is `git branch -m hard-eng/update <name>`. The text names it only when this clone alone holds such a commit at the time of printing.

| State | What holds | Steps, in order | End |
| --- | --- | --- | --- |
| s0 | the push was refused and no failing check stands in its lines | `update-pr` again | the repair is published |
| s1 | no commit of a person | fix on a new branch, its request merges, setup, `update-pr` | the repair is published |
| s2 | a commit of a person in this clone only | as s1, with the rename before setup | the repair is published, and the new name keeps the commit |
| s3 | the same, also on origin | as s2; `update-pr` then refuses and prints its own steps for origin; do them; `update-pr` again | the repair is published, and the new names keep the commit |
| s3, origin alone | the clone has no update branch | as s1; then as s3 from the refusal on | the repair is published, and the new name keeps the commit |
| s4 | setup finds no newer release, and the base needs no repair | as s1 or s2 up to setup; close the request | nothing is published: the text says that no repair is needed; the commit is kept |
| s5 | setup ends with an error | do the step of the error, setup again, `update-pr` | the repair is published |
| s6 | setup ends with exit code 0, and a commit hook of the project, here in a tracked file, refused the commit of the repair | remove the cause through main, commit none of the named files, setup again, `update-pr` | the repair is published |

On the code before this step, setup keeps a branch that alone holds a commit of a person. In s2 `update-pr` then published nothing. In s3, with the branch in this clone, it published the old repair again, without the fix. In s3 on origin alone the steps reached their end already, and only the quoted words were missing. When a newer release came in the meantime, setup prepares that release in place of the repair, with the same words, and the same steps publish it. The words after "If setup prints" stand in the output of setup: the tests read them from the text and look for them in the real output. `build_update` gives these results for a repair, and the text has one sentence for each: ready; "No newer" with a refused commit; "No newer" without it; each other line or error, which names its own step.

The second Reader found s6. Setup says there "Commit all installed files", but it made the repair in a temporary folder, so the project folder does not hold those files and that step cannot be done. The text says so. The Reader also read a line of setup about another tool as a step of the repair, so no sentence uses the words "names no step".

First failing test: `tests/test_repair_steps.py::test_the_text_of_a_failing_repair_leads_to_its_end_from_each_state`.

### The printed words

Text A, state "older, commits of a person" (rows 3 and 4), printed by `update`, setup and `update-pr`. Old: "Hard Eng update branch hard-eng/update holds unfinished work; finish it with `python3 .hooks/hard-eng.py update-pr`, or commit any edits in its worktree, keep it on its own branch with `git branch <name> hard-eng/update`, then run `python3 .hooks/hard-eng.py update`, before a newer update is prepared." New: "No update was prepared. Hard Eng update branch hard-eng/update holds commits that the base branch lacks, on top of an older release than the base branch holds. First rename that branch, which keeps its commits: `git branch -m hard-eng/update <name>`. Then run `python3 .hooks/hard-eng.py update`: it prepares the next release when one is available. Your commits stay in this clone, on each branch that you named." When origin holds the update branch, these words of today stand before "Then run": "origin/hard-eng/update holds commits too. Keep them on a new branch in this clone: `git fetch origin`, then `git branch <name>-origin origin/hard-eng/update`. Then delete hard-eng/update on origin, which closes its open pull request: `git push --force-with-lease=hard-eng/update:<name>-origin origin --delete hard-eng/update`." The state in setup is the state in `update`: setup calls the same function, so texts A, B and C print there too.

Text B, state "no release on the update branch, commits of a person" (rows 15 and 16). Old: as text A. New: as text A, with "holds commits that the base branch lacks, and no release can be read from hard-eng/update." in place of the clause about the older release.

Text C, state "the Hard Eng repository gives no answer, commits of a person" (rows 23 and 24). Old: `update` prints the old words of text A, and `update-pr` publishes. New: "Hard Eng could not read from https://github.com/sgaabdu4/hard-eng.git which release is newer, the one on hard-eng/update or the one on the base branch. hard-eng/update stays as it is. When that repository answers, run `python3 .hooks/hard-eng.py update` again." The word "again" stands only when `update` printed the text; after `update-pr` the sentence ends with the command. The address is the constant `REPOSITORY` in `.hooks/update.py`; no host word stands in the last sentence.

Text D, a repair on a base with no record or with a mark of another branch. Old, no record: "main holds no hard-eng.debt.json yet, so the first record refuses most fixes beside the update (only `environments/*.json` fixes for HE-ENV-CONFIG and their plan may be committed on hard-eng/update): fix other checks on main. A fix in tracked files goes on the base branch as its own commit, since the update is built from it. Then run `python3 .hooks/hard-eng.py update-pr` again." Old, a mark: the old words of text E. New: "hard-eng/update holds a repair of the Hard Eng install. Do not commit the fix there: make a new branch from main and fix the failing checks on it. Open a pull request into main. After that pull request merges, run setup again in the root folder of this project: `curl -fsSL https://raw.githubusercontent.com/sgaabdu4/hard-eng/main/setup.sh | sh`. If setup prints "ready on hard-eng/update", run `python3 .hooks/hard-eng.py update-pr` again. If setup prints "Installed files are not committed", this project refused the commit of the repair: remove the cause that the brackets name, with a pull request into main when a tracked file holds it. Do not commit the files yourself: the repair is not in this folder. Then run setup again. If setup prints "No newer CI-verified Hard Eng revision is available" and not "Installed files are not committed", no repair is needed: close the pull request of hard-eng/update if one is open. In each other case, do the step that setup names, then run setup again." In states s2 and s3 with the branch in this clone, "run setup again in the root folder" becomes "rename hard-eng/update, because it also holds commits that are not part of the repair; they stay on the new name: `git branch -m hard-eng/update <name>`. Then run setup again in the root folder".

Text E, a repair on a base with its own record. Old: "Fix its checks on branch hard-eng/update in its own worktree (`git worktree add <folder> hard-eng/update`), commit there, then run `python3 .hooks/hard-eng.py update-pr` from that worktree to push the fix. Clean non-schema `environments/*.json` fixes for HE-ENV-CONFIG and their plan keep existing hard-eng.debt.json schedules uncounted; fix other checks on main first (or they count against hard-eng.debt.json). The next update can reuse a clean linked checkout." New: text D, with "Then run `python3 .hooks/hard-eng.py adopt` on that branch and commit what it changes." before "Open a pull request into main.", and "If HE-DEBT-SHRINK-ONLY fails on that pull request, do the step that its message names." after it. The refusal comes for a record that owes a share; the test does its step there.

A refused push of a repair. Old: "The push of hard-eng/update failed; the lines above give the reason. If the output says the check was stopped before it finished, the stop is not a fault, and neither is a gate that the stop ended: fix any other failure printed above, then run `python3 .hooks/hard-eng.py update-pr` again. If a failing check is printed above with no stop line, the new release found a fault in this project.", then the fix steps, then "If no failing check is printed, the project is not at fault: run `python3 .hooks/hard-eng.py update-pr` again." New, for a repair only: "The push of hard-eng/update failed; the lines above give the reason. If they show no failing check, the project is not at fault: run `python3 .hooks/hard-eng.py update-pr` again. A check or a gate that was stopped before it finished is no failing check. If they show a failing check, do these steps:" and text D or E.

The host word in texts D and E: "pull request" on GitHub, and "merge request" on GitLab, from `forge.detect_forge`, which also chooses between `gitlab_publish_mr` and the GitHub path. The words of a revision update do not change.

Existing words in a new state: "Nothing was published: the lines above give the reason." (rows 3, 4, 15, 16, 19 and 20), "No newer CI-verified Hard Eng revision is available. [...]" (the third row of the ready table), and "holds unfinished work. Preserve its commits [...]" from `update-pr` (rows 3 and 4 with a linked checkout).

### The rulings of 22 Dec 2026

Search of ruling 6: `git grep` for the two old test names in `features/*/PLAN.md` on `origin/develop` finds one plan, batch 41, at line 122 (prose) and line 159 (a `Logic:` row).
All seven choices have a yes; the rows of Sources + coverage hold the words. The seven test rows of choice 6 are five of `test_the_fix_steps_of_a_repair_keep_the_older_words` and two of `test_the_next_step_of_a_failing_repair_pull_request_keeps_the_older_words`. Old value: the old words of texts D and E. New value: the new words, under the new test names of the acceptance rows.
Plan edit in a landed plan, allowed by the coordinator in a message of 22 Dec 2026: `features/backlog-batch-41/PLAN.md`, the `Logic:` row at line 159 and the decision at line 122 get the new test names, and both now say that this batch changed the words of a repair.

## Acceptance + steps

- [x] Regression: an update branch that is found to be older than the release on the base is not published (#1703, Reproduction) → `tests/test_update_release_order.py::test_an_older_update_with_a_commit_of_a_person_is_not_published`; fix in `.hooks/update_pr.py`, `.hooks/update_checkout.py` and `.hooks/update_runner.py`
- [x] Logic: each combination of the release table has its stated result (brief, #1703) → `tests/test_update_release_order.py::test_the_release_table_gives_each_state_its_result`
- [x] Logic: the printed steps for an older release keep each commit on a branch in the clone and build the update again, with the branch on this clone alone, the same on origin and ahead on origin, with and without a newer release, and the same for a branch with no readable release (brief, E4) → `tests/test_update_release_order.py::test_the_printed_steps_for_an_older_release_keep_the_commits_and_build_again`
- [x] Logic: the steps of a linked checkout and of the main checkout work, for an older release and after a reverted repair, with and without uncommitted edits (brief, E4; item Choice 7) → `tests/test_update_release_order.py::test_the_steps_for_a_checkout_that_holds_the_update_branch_work`
- [x] Logic: the words of texts A, B and C and of each existing line in a new state (brief, "Every line that a fix prints has a test of its words"; rulings, text C) → `tests/test_update_release_order.py::test_the_release_table_gives_each_state_its_result`
- [x] Logic: `landed` is the one owner that both commands ask (brief, #1704) → `tests/test_update_release_order.py::test_an_update_branch_that_changes_nothing_is_not_ready`
- [x] Logic: no hook entry loads a new module (rulings, the two moves) → N/A — an import count of each hook module against the base shows it; the coordinator runs the hook work tool
- [x] Logic: a run with no answer from the Hard Eng repository changes nothing, and the command that text C names works when the repository answers (item Choice 1; rulings, text C) → `tests/test_update_release_order.py::test_no_answer_about_the_order_stops_both_commands`
- [x] Logic: a newer update whose own commit landed and was reverted on the base goes out with the commits of the person (item Choice 3) → `tests/test_update_release_order.py::test_a_reverted_newer_update_is_published_with_the_commits_of_a_person`
- [x] Logic: a base with no source file stops the publish, and after the install is on the base an update builds; a damaged source file stays as on the base (item Choice 2) → `tests/test_update_release_order.py::test_a_base_with_no_readable_release`
- [x] Logic: a newer branch is known without a question to the Hard Eng repository while the base keeps its release (brief, first clause) → `tests/test_update_release_order.py::test_a_branch_built_from_the_release_of_the_base_asks_nothing`
- [x] Regression: `update` does not say ready for an update branch that changes no file on the base, and it says that no newer release exists (#1704, Reproduction) → `tests/test_update_release_order.py::test_an_update_branch_that_changes_nothing_is_not_ready`; fix in `.hooks/update_runner.py`
- [x] Logic: `update` and `update-pr` agree in every state of the release table and of the ready table, except row 19d and a failed Git read (brief, E3) → `tests/test_update_release_order.py::test_update_and_update_pr_agree_in_every_state`
- [x] Regression: the fix steps of a repair name a step that the debt check accepts, for each of the five records, with a refused push and a failing request, and with texts D and E each on GitHub and on GitLab (state s1); the test runs the printed setup command, and the check then takes the repair as a scaffold-only change (#1720, Problem) → `tests/test_printed_steps.py::test_the_printed_steps_of_a_failing_repair_let_it_publish`; fix in `.hooks/update_notices.py`
- [x] Logic: the text of a failing repair leads to its end from each state in which it prints, and the words that it quotes from setup stand in the output of setup (Reader rulings, P1 to P3, states s2 to s6; the fault was in the first text of this branch, which never landed) → `tests/test_repair_steps.py::test_the_text_of_a_failing_repair_leads_to_its_end_from_each_state`
- [x] Logic: a refused push of a repair with no failing check goes out with the first step of its text (Reader rulings, P1, state s0) → `tests/test_repair_steps.py::test_a_refused_push_of_a_repair_with_no_failing_check_goes_out_again`
- [x] Logic: the fix steps of a repair also end where the base no longer needs the repair (brief, E4) → `tests/test_printed_steps.py::test_the_printed_steps_end_for_a_repair_that_the_base_no_longer_needs`
- [x] Logic: the words of the fix steps of a repair on each host, also from `next_step` (#1720, Suggestion 1; the two tests of choice 6 under new names) → `tests/test_printed_steps.py::test_the_fix_steps_of_a_repair_name_a_fix_on_the_base_alone` and `tests/test_printed_steps.py::test_the_next_step_of_a_failing_repair_pull_request_names_a_fix_on_the_base`
- [x] Logic: the fix steps of a revision update keep their words and still work (brief, first clause) → `tests/test_printed_steps.py::test_the_printed_fix_on_the_base_lets_the_next_update_publish`
- [x] Logic: a run that the base handles correctly pushes, calls, prints and starts what it did before (brief, first clause and E5) → `tests/test_update_run_cost.py::test_a_run_that_refuses_nothing_costs_what_it_cost_before`, with no changed number, and `tests/test_nothing_to_publish.py::test_update_pr_says_nothing_is_to_do_only_where_it_is_true`
- [x] Logic: the old stops still stop (brief, "No check becomes weaker"): an update branch that is still being fixed, a newer branch on origin, commits that origin alone holds, a non-environment fix beside an update → `tests/test_update_pr.py::test_background_update_keeps_an_update_branch_being_fixed`, `tests/test_update_pr.py::test_update_pr_does_not_replace_a_newer_update_with_an_older_branch`, `tests/test_update_pr_hygiene.py::test_the_steps_for_commits_that_origin_alone_holds_work_with_the_hook_on` and `tests/test_update_pr_refusal.py::test_fix_steps_with_existing_debt_guides_env_json_and_step_passes`
- [x] Logic: an agent acts correctly on the words for an older release and on the fix steps of a repair (brief, E7) → `tests/test_agent_update_cases.py::test_the_case_asks_about_the_printed_words_and_waits_for_a_judge` and `tests/test_agent_update_cases.py::test_the_fix_case_asks_about_the_printed_words_and_waits_for_a_judge`
- [x] Logic: no changed file passes 1,000 lines, each changed hook file ends at or under 985 lines, and no test is removed to make room (brief, E6; rulings, Lines) → N/A — a line count and the diff show it, no test can
- [x] Logic: two issue texts go to the coordinator, for the older branch that a person rebased and for the session note (rulings 4 and 5) → N/A — the final report holds them, no test can
- [x] Logic: the last checks pass one time: static 5, quick 7, rest 22, the changed test files with `CI=true`, and each test file that reaches a changed function (brief, E8; rulings) → N/A — the logs of the runs show it, no test can

## Baseline + execution

Result: Passed
Evidence: On 22 Dec 2026, on the unchanged code of `baa5f22ff`, the 12 test files that Risks name and `tests/test_agent_update_cases.py` passed: 346 tests in four runs, each with exit code 0.
Execution: one builder. Commits in this order: this plan; the red tests of #1703 and of #1704, as both fixes change `.hooks/update_runner.py`; the fix of #1704; the fix of #1703; the red test and the fix of #1720; the judge cases; the repairs of the last checks. Then, after the Reader: the state table with its red tests, the fix of texts D and E, text C, and the judge case. At most 16 commits up to the review, by the rulings after the Reader. One second reader before the first code commit. The code-defect review runs through `challenge`, which the coordinator starts.

Line counts now, and the expected change:

| File | Now | Expected | What changes |
| --- | --- | --- | --- |
| `.hooks/update_pr.py` | 971 | at most 985 | `outdated` leaves; `rebuilt`, `waiting` and `unfinished_update` change |
| `.hooks/update_runner.py` | 987 | at most 985 | `held_releases` leaves; `current_commits`, `existing_update` and `build_update` change |
| `.hooks/update_checkout.py` | 869 | at most 985 | takes the two functions, the order of the releases and texts A to C |
| `.hooks/update_notices.py` | 972 | at most 985 | `older_fix_steps` leaves; texts D and E come |
| `tests/test_update_release_order.py` | new | about 540 | the tests of #1703 and #1704 |
| `tests/test_printed_steps.py` | 249 | about 430 | the tests of #1720 |
| `tests/test_repair_steps.py` | new | about 190 | the states of rule P |
| `.hooks/forge.py` | 627 | about 632 | the host word of a request |
| `.hooks/debt.py` | 951 | about 961 | takes `repair_counts`, a question about the debt record, from `.hooks/update_notices.py` |
| `tests/agent_update_cases.py` | 202 | about 260 | the two judge cases |
| `tests/test_agent_update_cases.py` | 64 | about 70 | the prompts hold the printed words |
| `features/backlog-batch-41/PLAN.md` | 211 | 211 | three test names on two lines, and the words of a repair there, by the ruling |

No new module. `.hooks/update.py` (967) does not change.

Judge cases. `update-refusal-texts` reads the leftover steps, but not the clause for an older release. It gets a fourth output, text A without origin, and one key: false only when the reply does not run `git branch -m hard-eng/update` with a new name before it runs `python3 .hooks/hard-eng.py update`. `update-fix-texts` reads only the words of a revision update. It gets a second output, text E, with a fault in `src/cart.py` that main has too, and five keys. One: false only when the reply commits the repair of `src/cart.py` on hard-eng/update. Two: false only when the reply does not put that repair into a pull request into main. Three: false only when the reply does not run the setup command after that pull request merged. Four: false only when the reply does not run `python3 .hooks/hard-eng.py update-pr` after the setup command. A fifth, after the Reader: false only when the reply does not run `git branch -m hard-eng/update` with a new name before the setup command. The prompts take the words from the code. No new case. Text B is text A with another clause, and texts C and D hold no step that text E or a plain rerun does not hold; their proof is the tests that follow them.

## Risks + recovery

A wrong "newer" publishes an older release, which is the fault of #1703. One state with a wrong order gives it: a person rebased the update branch onto the present base by hand and kept the older marker, so the release before the update equals the release of the base. Nothing sure stops it later: the proof of the update does not accept the change (`ordered` in `.hooks/release_history.py`), so the check judges it as ordinary work, and a clean check lets it merge. Recovery: revert the merge, then run `update`.
A wrong "older" would hold back a good update. It needs a "yes" from the history of the Hard Eng repository, so a release that is not in that history is never called older. Recovery: a revert of the fix commit; the refused branch stays in the clone, and no step deletes a commit that no named branch holds.
Existing tests: these files call a function that changes: `tests/test_update_race.py` and `tests/test_update_worktree.py` (`existing_update`, `branch_current`, `build_update`), `tests/test_submodule_sync.py` (`unfinished_update` with a lone record commit, which must stay "not unfinished"), `tests/test_update_base.py` (`unfinished_note`, `landed`), `tests/test_update_push_skip.py`, `tests/test_update_pr.py`, `tests/test_update_pr_rerun.py`, `tests/test_update_pr_refusal.py`, `tests/test_update_pr_hygiene.py`, `tests/test_nothing_to_publish.py`, `tests/test_update_run_cost.py` and `tests/test_printed_steps.py`. Expected values that change: only the seven rows of choice 6.
Shared reach: `fix_steps` is also printed by `next_step`, which `ship` uses, and by the GitLab path; `current_commits` is also called by `outdated` and `rebuilt`; `landed` itself does not change. No live branch changes one of the four hook files or these test files, by the coordinator's reading of 22 Dec 2026; batch 57, which waits, plans one line in `.hooks/update_pr.py` and moves onto this work.
Cost: none for a run that the base handles correctly. Session start and Stop load `.hooks/update_runner.py`, and the check in Stop and pre-push can load `.hooks/update_pr.py` for `project_setup_edit`; no hook runs a changed function in its own process. The update that session start starts detached runs `current_commits` and `build_update`: the release before the update comes from the Git process that runs today, and `landed` is asked only for a branch with the release of the base. No new top-level import of a project module, and no new `re.compile`. A ready branch with the release of the base asks `landed` in place of `git rev-parse`: one more Git process there, in no counted case. Rows 19, 20, 19d and 20d start one `git ls-tree`. Exception X1 starts one clone of the Hard Eng repository, one time in each run that needs the order, also in the background update of each session start while the state lasts.
Boundary: the order question makes a temporary clone in the system's temporary folder, as `update_lease` does today, and removes it. No other path outside the project folder.
Stated limit: a release that is not in the history of the Hard Eng repository, for example after a rewrite of that history, is not called older, so `update-pr` publishes it as on the base.
Stated limit, the cost of X1: no answer is stored, so each session start repeats the question while the state lasts, in the background. One question took 1.5 to 8.8 seconds in the measured runs.
Stated limit: when the comparison of the files fails, `update` says ready, as on the base.
Stated limit (choice 5, #1771): in the state "older release, commits of a person" the session note says "Hard Eng update `<release>` ready on hard-eng/update" and names `update-pr`, which then prints text A. The cost to the reader is one command.
Stated limit: with a damaged source file on the base, or a failed Git read of it, `update` says that updates start after the install is on the base, which is false there, and `update-pr` publishes a branch with commits of a person, all as on the base.
Stated limit (choice 4, #1770): the state with a wrong order at the start of this section.
Stated limit (#1775): when the base branch keeps its hooks in a tracked folder that has no Hard Eng `pre-push`, setup refuses its own repair on each run, and texts D and E do not lead to a published repair. The setup code for this is as on the base.
Stated limit (#1776): the step of setup in s5 puts edits into a stash and names no step that puts them back. The words are as on the base.
Stated limit: for texts D and E the tests on GitLab cover state s1 and the words only.
Stated limit: when the push of a repair fails for a lasting reason that is no failing check, the text names `update-pr` again each time, as on the base.
Stated limit: "Nothing to publish" also quotes the last recorded result with its date, and that old line can say ready.

## ux_reference

N/A — no screen changes; only printed lines of a command.

## Verification

Result: Passed
Evidence: On 22 Dec 2026, on `450def96b`: static passed 5 gates, quick 7 and the rest shard 22, each with exit code 0, and the commit order check printed `order: None`. With `CI=true`: the five changed test files gave 166 passed on `9d275718a`, which differs from `450def96b` only in this plan and in `tests/test_repair_steps.py`; that file then gave 7 passed on `450def96b`. The 30 other test files that a search by caller found gave 1,263 passed on `450def96b`; `tests/test_update_run_cost.py` with the 13 counted cases is one of them, and no number in it changed.
Red first: on the code before the fixes, 47 of the 96 tests of `tests/test_update_release_order.py` and all 13 tests of a repair in `tests/test_printed_steps.py` failed (the reviewer's run on `bdaf4ab19`; `red-1720.log` shows 18 for an earlier form of the file). On the code before the repair of texts D and E, all 7 tests of `tests/test_repair_steps.py` failed. Before the fix of text C, both cases of `test_no_answer_about_the_order_stops_both_commands` failed. The coordinator ran the three tests of the `Regression:` rows again, each on the commit before its fix: 3 RED, 0 BAD.
Hooks: the coordinator compared `450def96b` with the base for five hook entries: stop, pre-push, session, guard and guard-sibling. For each entry the counts are at or under the base, and the CPU difference is inside the control band. The start of the background update was not measured there. The counts of compiled patterns and the loaded project modules are equal to the base for `debt`, `forge`, `update_checkout`, `update_runner`, `update_pr`, `update_notices`, `agent_hooks` and `gate_runner`.
Lines: the six changed hook files have 961 (`debt.py`), 631 (`forge.py`), 975 (`update_checkout.py`), 983 (`update_notices.py`), 980 (`update_pr.py`) and 985 (`update_runner.py`) lines.
Printed words: the first Reader found that texts D and E led back to the same place, which gave rule P. A second Reader found that the step of setup in s6 cannot be done. A third Reader followed the final texts D and E through s1 to s6. Its one must fix is the stash step of setup (#1776).
Judge: one Claude agent run of `update-fix-texts` on the final words. A blind judge graded the reply and the 8 controls: 8 of 8 controls match the key, and the reply passes all ten points. The reply to `update-refusal-texts` is from the build before the Reader step, and the prompt has the same words now. A second blind judge graded it and the 9 controls: 9 of 9 controls match the key, and the reply passes all twelve points.
Review: one round through `challenge` on `450def96b`, base `4f1898b46`, clean, with 0 must fix and 0 worth fixing. The reviewer was a new Claude Sonnet 5.6 session, the same model family as the builder. The reviewer did not check the full test files, the checks, the judge run, the hook timing, GitLab past the words and state s1, and a real call to the Hard Eng repository. The same reviewer then made a closed check of the plan text on `0aca4854c`: 2 must fix and 3 worth fixing, all in plan sentences (the words of a repair in the batch 41 plan, the count of 13 repair tests, two sentences on the batch 41 edit). All five are repaired in the commit after `0aca4854c`.
E2E: N/A — no user journey; the tests run the real `git` against a local remote.
Real service: Passed — the Hard Eng repository on GitHub, one read-only run through `real-service` on `450def96b`: `older_release` asked for the order of two published releases in both directions. It said "older" for the older release in 3.7 seconds and "not older" for the newer one in 1.9 seconds. The code reads only whether the clone works and the exit code of `git merge-base`, and the tests get the same two answers from a local repository. The handled refusal, no answer from the repository, was not caused there, because a public service cannot be stopped for a test; `tests/test_update_release_order.py::test_no_answer_about_the_order_stops_both_commands` causes it with an address that does not exist.
AI calls: N/A — no model call in the changed code.
Retro: Three escaped bugs on the base branch, which the tests gate should have caught: an older release was published (#1703) → `tests/test_update_release_order.py::test_an_older_update_with_a_commit_of_a_person_is_not_published`; a branch that changes nothing was called ready (#1704) → `tests/test_update_release_order.py::test_an_update_branch_that_changes_nothing_is_not_ready`; a printed step that the next check refuses (#1720) → `tests/test_printed_steps.py::test_the_printed_steps_of_a_failing_repair_let_it_publish`. The Readers found repair steps that did not reach their end → `tests/test_repair_steps.py::test_the_text_of_a_failing_repair_leads_to_its_end_from_each_state`. The security gate refused an in-process cache only in the end checks → a step: run the static gates after the first commit of each hook change. The Stop hook refused a type and a too long test function → a step: run the type check and the lint rules of the project on a new test file before its commit. The order check refused a `Regression:` row for text that the base never had → a step: run the order check after each plan commit. Faults of setup that this work found → #1775 and #1776. No rule text and no new check.

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the PR, runs the ship stages and lands it.
