# Backlog batch 62: four open points of the update commands (#1770 #1771 #1775 #1776)

Status: Ready

## Outcome + scope

An update branch that a person rewrote is never published, and never called ready, with an older release than the base holds; the session note says "ready" only where `update-pr` would publish; setup does not refuse its own repair; and each printed step that puts edits away also says whose they are and brings them back. Non-goals: a stored answer about the order of two releases, a new check, option, dependency or module, and a changed decision of batch 54.
Journeys: N/A — no person uses a screen or a message channel here; an agent reads printed lines of a command.

## Sources + coverage

Sources: issue #1770 (`issue-1770.md`), read in full; issue #1771 (`issue-1771.md`), read in full; issue #1775 (`issue-1775.md`), read in full; issue #1776 (`issue-1776.md`), read in full; the coordinator's builder brief of 22 Dec 2026 (`builder-brief.md`), read in full; the coordinator's shared rules (`shared-rules.md`), read in full.
Reviewer: a second reader read the six sources and this plan. It found no lost issue, and it found missing rows (the newer branch, the other install paths, the refusals that must stay, GitLab), tests that no row named, places where the plan did not agree with itself, and printed lines that a reader could follow wrongly. Repaired: the rows and tests are here, the counts agree, and four printed lines changed. Its points on D2, D3, D4 and D5 are the second readings of these cells; D7 and D8 are new because of it. Not taken: words that tell the reader to delete left edits, because a wrong delete loses work
Deliverables: None

- #1770, "It should publish nothing and print the steps that keep the commits": In scope — `update-pr` publishes nothing after a person rebased the update branch by hand and kept the older release, and it prints the steps that keep the commits
- Brief, U1, "whatever a person did to the history of the branch": In scope — each cell of the history table has its stated result and its stated count of questions
- Brief, U1, "a branch that holds a newer release is published as on `develop`, also after a person rewrote it": In scope — a branch with a newer release still goes out after a person rewrote it
- Brief, U1, "A branch that nobody rewrote gets its answer with no question to the Hard Eng repository": In scope — a branch that nobody rewrote gets its answer with no question to the Hard Eng repository
- Brief, U1, "With no answer the commands stop with the words that batch 54 gave, and change nothing": In scope — with no answer both commands stop with the words of batch 54 and change nothing
- #1771, "In each other case the note can use a neutral word": In scope — the session note says "ready" only in a state where `update-pr` would publish, and in each other state its words are true and name the right command
- Brief, U2, "the session start adds no process start, import, file open or regex compile": In scope — the session start does not change, and the note starts, opens and imports no more than before
- #1775, "The expected line is "ready on hard-eng/update"": In scope — setup prints "ready on hard-eng/update" for a tracked hook folder that has no Hard Eng `pre-push`
- Brief, U3, "a real local change of the project in that hook folder is still refused, with the present words": In scope — a `pre-push` that a person or a hook of the project removes, edits or adds keeps its present result and its present words
- Brief, U3, "No other install path changes its result": In scope — each other state of the hook folder and each other install path keeps its result
- #1776, "A test follows the printed steps word for word and finds the edits again at the end": In scope — the stash step names whose edits it saves and brings them back, for edits of a person, of a hook and of a stopped update
- Brief, U4, "list in the plan every place that prints a stash step": In scope — each other place that prints a stash step brings the edits back too
- Brief, U4, "Keep the form that the code already prints for a file marked with intent to add": In scope — the intent-to-add form keeps its words and still works
- Brief, "each input that `develop` refuses or stops is still refused or stopped": In scope — each old refusal still stops, with the same first line or a line that says more
- Brief, "The changed printed lines are instructions": In scope — an agent acts correctly on the changed printed lines
- Brief, "one real question in each direction is a probe that you report": In scope — one real question in each direction gets the right answer
- Brief, "No hook file may pass 1,000 lines": In scope — no changed file passes 1,000 lines
- Brief, "Static, quick and rest run one time at the end of the build stage": In scope — the last checks pass one time
- Shared rules, "No hook becomes slower": In scope — a run that the base handles correctly starts what it did before
- #1775 and #1776, "Not checked: GitLab": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); shared rules, "a row that says it is open": no changed line or function names the host, and no run on GitLab is planned
- Cell D1, an update commit that an older Hard Eng wrote: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); builder brief, "A cell that you cannot decide: mark it, give both readings, and I rule."
- Cell D2, a damaged source file on the base and a branch that a person rebased: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); builder brief, the same words
- Cell D3, a stop of `update-pr` that the note cannot see: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); builder brief, the same words
- Cell D4, the dated last result at session start: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); builder brief, the same words
- Cell D5, a hook folder whose `pre-push` Git ignores: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); builder brief, the same words
- Cell D6, the form of the stash step: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); builder brief, the same words
- Cell D7, an edited hook of the project beside the missing `pre-push`: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); builder brief, the same words
- Cell D8, a commit hook that refuses the second paragraph: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); builder brief, the same words

## Repository context

Owners: `.hooks/update_checkout.py` (`branch_releases`, `older_release`, `save_worktree_edits`, `reattachment_step`), `.hooks/update_runner.py` (`source_reader`, `commit_update`, `waiting_note`), `.hooks/project_files.py` (the name of the update branch; it takes the words of the update commit and their reader), `.hooks/update.py` (`repair_installation`), `.hooks/debt_update.py` and `.hooks/update_gates.py` (one printed line each).
Same cause: `features/backlog-batch-54/PLAN.md` fixed the order for a branch that nobody rewrote and named these four points as stated limits; it helped, and it left them open. Searched `ready_message(`, `stash`, `local_state(` and `older_release(` in `.hooks`, `setup.py` and `setup.sh`: the two printers of "ready" outside the update itself are `waiting_note` and the dated last result (cell D4); the four printers of a stash step are in table 3; `install` in `setup.py` reads the local state before it writes, so it has no such fault.
Single source: "which release did the updater move this branch from" gets one owner, the update commit itself; one function in `.hooks/project_files.py` writes these words and one reads them, for `older_release` and for `waiting_note`. "Which of two releases is newer" keeps its one owner, `revision_follows`. "Which commit did the updater write in this clone" keeps its one owner, `prepared_update_tip`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief of 22 Dec 2026 authorizes this plan, the tables and the red rows as local commits. Fix code waits for the coordinator's ruling on the tables; the coordinator owns review, push and delivery.

### U1: the fact that decides

Today the free answer is "newer" when the release before the update commit equals the release of the base. A rebase by hand puts the update commit on another base, so that fact is then false.

The updater knows the fact when it writes the commit: it moved the project from release F to release T, and `ordered` in `.hooks/release_history.py` refused each other direction. So the update commit says it. Its subject stays "Update Hard Eng to T". Its message gets one more line: "From release F." A rebase, a cherry-pick and the amend of `update-pr` keep the message, so the words stay true wherever the commit goes.

The free answer is trusted, and nothing is asked, exactly when the commit that moved the release on the branch says "Update Hard Eng to T" and "From release F.", T is the release of the branch, and F is the release of the base. In each other state, when the releases differ and a commit of a person is on the branch, the history of the Hard Eng repository is asked, one time in each run of a command. (Cell D1, reading A, adds one more trusted fact.) A branch with no commit of a person gets its answer before the releases are compared, so "as the updater left it" never asks. The words come from the Git process that already reads the releases, so no run starts one more process.

Why not the record in the reflog alone, as #1770 suggests: `tests/test_update_run_cost.py` holds the count of processes for a branch with a second commit, and the reflog needs two more; the session note cannot read it at all (U2); and another clone has no such record.

### Table 1: the states of batch 54 against the history of the branch

"Left" is the branch as the updater left it. The three other columns hold one fix of a person on top. Such a fix rewrites nothing, and when the base went on it asks one question, as on the base. "Old marker" and "new marker" say which release marker the person kept in the conflict of a real `git rebase`. Results: "next" = nothing waits, so the next release is built or "No newer" is said; "ready" = `update` says ready and `update-pr` publishes; "goes out" = `update` says "unfinished work" and names `update-pr`, which publishes; "older", "same" and "unreadable" = the three texts with the steps that keep the commits, and nothing is published; "no install" and "no answer" = the words of batch 54. The number is the count of questions in one run of one command. All 72 cells were run on the base with the real `update` and `update-pr`; an arrow marks a cell that changes.

| State | Left | A fix on top | Rebased, old marker | Rebased, new marker |
| --- | --- | --- | --- | --- |
| 1, 3 | next, 0 | older, 1 | goes out, 0 → older, 1 | same, 0 |
| 2, 4 | next, 0 | older, 1 | goes out, 0 → older, 1 | same, 0 |
| 5, 7 | next, 0 | same, 0 | same, 0 | same, 0 (no conflict) |
| 6, 8 | next, 0 | same, 0 | same, 0 | same, 0 (no conflict) |
| 9, 11 | ready, 0 | goes out, 0 | goes out, 0 | goes out, 0 (no conflict) |
| 9x, 11x: the branch is newer, the base took a release between | next, 0 | goes out, 1 | goes out, 0 → goes out, 1 | same, 0 |
| 10, 12 | ready, 0 | goes out, 0 | goes out, 0 | goes out, 0 (no conflict) |
| 10x, 12x | next, 0 | goes out, 1 | goes out, 0 → goes out, 1 | same, 0 |
| 13, 15 | next, 0 | unreadable, 0 | unreadable, 0 | unreadable, 0 (no conflict) |
| 14, 16 | next, 0 | unreadable, 0 | unreadable, 0 | unreadable, 0 (no conflict) |
| 17, 19 | no install, 0 | no install, 0 | no install, 0 | no install, 0 |
| 18, 20 | no install, 0 | no install, 0 | no install, 0 | no install, 0 |
| 17d, 19d | no install, 0 | `update`: no install; `update-pr` publishes, 0 | the same as on top, 0: cell D2 | no install, 0 |
| 18d, 20d | no install, 0 | no install, 0 | `update`: no install; `update-pr` publishes, 0: cell D2 | no install, 0 |
| 21, 23 | next, 0 | no answer, 1 | goes out, 0 → no answer, 1 | same, 0 |
| 22, 24 | next, 0 | no answer, 1 | goes out, 0 → no answer, 1 | same, 0 |
| A repair | ready, 0 | goes out, 0 | goes out, 0 | goes out, 0 (no conflict) |
| A reverted repair | next, 0 | goes out, 0 | goes out, 0 | goes out, 0 (no conflict) |

Six of the 72 cells change: four get another result, and two keep their result and ask one question. In states 13 to 16 "old marker" is the damaged marker of the branch. A rebased branch with no fix of a person is replaced by the next release, as a branch that nobody rewrote; `update-pr` never published the older one in that state.

Other histories, each with a fix of a person on top, in the states where the base went on to another release (1, 3 and 9x, 11x) or kept its release (9, 11):

| History | The branch is older | The branch is newer, the base went on | The base kept its release |
| --- | --- | --- | --- |
| Started again at the base, the old commits merged, the old marker kept | goes out, 0 → older, 1 | goes out, 0 → goes out, 1 | goes out, 0 → goes out, 1 |
| Started again at the base, a commit of the person writes the marker | goes out, 0 → older, 1 | goes out, 0 → goes out, 1 | goes out, 0 → goes out, 1 |
| Another clone fetched the branch from origin | older, 1 | goes out, 1 | goes out, 0 |
| The person amended the fix into the update commit | next, 0 | next, 0 | next, 0 |
| `update-pr` amended the update commit with the debt record | older, 1 | goes out, 1 | goes out, 0 |
| A commit hook of the project removed the line, or an older Hard Eng wrote the commit | older, 1 | goes out, 1 | goes out, 0: cell D1 |

Both commands ran on the base for each cell of this table but the last row, which is read in the code. Six more cells change here: two results and four counts.

A repair of the installed release, and then a newer release on the base: with a fix on top "older, 1", as on the base; rebased with the old marker "goes out, 0 → older, 1", one more changed cell. #1770 does not name this state; the base publishes the older release there too.

With no answer, each cell with a question ends with the words "Hard Eng could not read from [...] which release is newer" and exit code 1, and nothing changes.

Cell D1. The update commit has no such line, but nobody rewrote it. Reading A, the value in the table: `older_release` then also asks `prepared_update_tip` whether the reflog of this clone records that commit as the updater's own; yes → no question. It costs two Git processes in this state only, and about three lines. In a clone with no such record, one question. Reading B: one question, and with no answer a stop. The state ends when each project has one update that this release built. Recommended: A, as the brief says that a branch that nobody rewrote gets no question.

Cell D2. No release can be read from a damaged source file on the base, so no order exists. Batch 54 (its choice 2) keeps this state as on the base. Reading A, the value in the table: as on the base. Reading B: `update-pr` stops there after a rewrite. The end of U1 read strictly ("never publishes") asks for B, but there no release of the base is known, so nothing shows that the branch is older. Recommended: A, as the decision of batch 54 covers it.

### Table 2: the session note

The note is `waiting_note` in `.hooks/update_runner.py`. The Stop hook prints it at the end of a turn that changed nothing; the session start prints another line (cell D4). It reads the release of the update branch and of the base as this clone last fetched them. It can read the words of the update commit in the same Git process.

Rule: "ready" exactly when the update commit says that the updater moved it from the release that the base holds now. The base is `origin/<shipping base>`; when this clone has no such branch, it is the default branch of origin.

| State | Words on the base | Words after the change | Does `update-pr` publish? |
| --- | --- | --- | --- |
| No update branch, or no release can be read from it (13 to 16; 17 to 20 and 17d to 20d with the new marker) | no line about the branch | the same | no |
| This checkout already holds the release of the branch, also for a repair | no line about the branch | the same | a repair: yes; a reverted repair as left: no |
| The base holds the release of the branch (5 to 8, and a rebase with the new marker) | "is already on origin/main; this checkout does not hold it yet" and the Git step | the same: true, and the named step is the next one for this checkout | no; a repair: yes |
| The base kept its release (9 to 12, also rebased) | ready | ready | yes |
| The default branch has another name than `main` and the project names no shipping base; the base kept its release | ready | ready | yes |
| The base has a newer release (1 to 4), as left, with a fix, or rebased with the old marker | ready | neutral | no |
| The base has a release between (9x to 12x), as left | ready | neutral | no: it builds the next release first |
| The same with a fix, or rebased with the old marker | ready | neutral | yes, after one question |
| No source file on the base (17 to 20) | ready | neutral | no |
| A damaged source file on the base (17d to 20d) | ready | neutral | as left: no; 17d and 19d with a fix, and all four rebased with the old marker: yes (cell D2) |
| The Hard Eng repository gives no answer (21 to 24) | ready | neutral | no |
| The branch was merged or typed by hand, or its update commit has no such line | ready | neutral | when the branch is newer, after a question; without the line see cell D1 |
| `update-pr` stops for a reason that the note cannot see: cell D3 | ready | ready | no; it prints its own step |

In the 72 cells of table 1 the note changes from ready to neutral in 30 cells, stays ready in 8, stays "already on origin/main" in 14, and has no line about the branch in 20.

The "ready" words, in full, do not change: "Hard Eng update `<release>` ready on hard-eng/update → `python3 .hooks/hard-eng.py update-pr` (own PR beside the task's; merges on green)."

Neutral words, in full: "hard-eng/update holds Hard Eng update `<release>`. This note cannot tell if it can be published: run `python3 .hooks/hard-eng.py update`, which names the next step if there is one."

Cost. The note adds requests to the open Git process, and only when a branch waits: one for each commit down to the update commit, and one for its message. It adds no process, file open, import or compiled pattern. The plain ready state pays these requests too: they are the proof that "ready" is true. For a repair on a base that went on to a newer release, the walk goes back to the last update commit of the project. A test holds the counts of the base: 6 file opens, 2 processes, 0 imports.

Cell D3. The note cannot see some stops: commits of other people on origin's update branch, commits under the update commit, edits beside a waiting debt record, a failing check, a base that moved since the last fetch. Reading A, the value in the table: "would publish" means that the releases allow it; each of these stops prints its own step, as today. Reading B: the note never says ready, as it can never know all of them. The word "only" in U2 read strictly asks for B. Recommended: A, because the plain ready state must still say ready.

Cell D4. #1771 says "at session start". The session start does not print the note; it prints "Last: `<date>`: `<result of the last update>`", and that dated line can hold "ready on hard-eng/update" from the session before. So step 3 of the issue can still show the word there. Reading A: it stays, as it is a quote with its date, and the update that starts at that moment writes the new result. Reading B: it gets the words of the note; the session start reads no release today, so this adds one Git process, which the brief forbids. Reading C: only after a quoted "ready" one sentence follows: "That was true then. If the base branch took another Hard Eng release since, run `python3 .hooks/hard-eng.py update` first." It costs one string search. Recommended: C. The value in this plan is A, and no row tests C before the ruling.

### U3: the hook that setup writes

`repair_installation` in `.hooks/update.py` works in a new checkout of the base. The state of `.husky/pre-push` there before setup writes decides:

| Before setup writes | On the base | After the change |
| --- | --- | --- |
| Not there, and not tracked (#1775) | refused, "these paths already had local changes: .husky/pre-push" | ready: setup wrote it |
| Not there and not tracked, and Git ignores it | refused, the same words | ready, or as on the base: cell D5 |
| Tracked, and a hook of the project removed it; setup writes the tracked text again | ready | ready |
| Tracked, and a hook of the project removed it; setup writes another text | refused, the same words | refused, the same words |
| Tracked, and a hook of the project edited it | "Existing pre-push hook must be preserved; run the setup command to keep it" | the same |
| There, not tracked, and it is the hook that setup would write | ready, and the repair has no `pre-push` | the same |
| A person's own `pre-push` in the project folder | "Existing pre-push hook must be preserved [...]" | the same |
| Tracked: a person committed the hook of setup by hand | ready | the same |
| Not there; the hook folder has another name (`.githooks`) | ready, and the repair has no `pre-push` | the same |
| Tracked, and a hook of the project edits another hook of that folder | ready; the repair does not hold that edit | the same |
| Not there, and a hook of the project edits another hook of that folder | refused, and the words name only `.husky/pre-push` | ready; the repair does not hold that edit: cell D7 |

Change: the entry of that one file is no local change when setup created it in this run and Git does not know it. To read the state before the write, as #1775 suggests, would refuse the third row, which passes today. So the read stays where it is. Each other path in the list is judged as today. All rows ran on the base. The row that Git ignores, the row "There, not tracked" and the two rows with another edited hook are probes; each other row has a test.

Cell D5. The project tracks other hooks in `.husky` and ignores `.husky/pre-push`. Reading A: refused as on the base, with words that call a file of setup a local change. Reading B: ready, and the repair adds the file with force, as `commit_install` does for each other installed file. Recommended: B, because the end of U3 has no exception, and B needs no added condition. No row tests it before the ruling.

Cell D7. Reading A, the value in the table: ready, because setup never judged a file that it does not write, and the edit does not go into the repair. Reading B: refused, as "a real local change of the project in that hook folder"; then setup must read the whole folder, and the row above it, which is ready today, needs the same refusal or a reason why not. Recommended: A.

### Table 3: each printed step that puts edits away

Can a stopped update leave edits of its own in that checkout? Yes, in two ways, both run on the base. A signal that ends `git switch` in the middle leaves the files of the next release there. A commit hook that refuses the debt record leaves `hard-eng.debt.json` there. A Git hook of the project can leave edits too. So the words of the three steps for the update checkout name all of these. The two other places speak of edits in the reader's own checkout.

| Place | Words now | Words after |
| --- | --- | --- |
| `save_worktree_edits`: `update`, setup and `update-pr` find edits in the checkout of the update branch | "Save the edits in W with `git -C W stash push --include-untracked`, then rerun `python3 .hooks/hard-eng.py update`." | "Save the edits in W with `git -C W stash push --include-untracked`, put them back on a new branch of their own with `git -C W -c core.hooksPath=/dev/null stash branch <branch>`, then rerun `python3 .hooks/hard-eng.py update`. A person or an agent made these edits, or a Git hook of the project or a stopped update left them." |
| The same, for edits in a submodule S of the checkout W | the same words for S | "Save the edits in S with `git -C S stash push --include-untracked`, put them back beside a new branch of W with `git -C W -c core.hooksPath=/dev/null switch -c <branch> && git -C S stash pop`, then rerun `python3 .hooks/hard-eng.py update`. A person or an agent made these edits, or a Git hook of the project or a stopped update left them." |
| `reattachment_step`: a stopped update left the checkout detached, with edits | "Run `git -C W stash push --include-untracked && git -C W -c core.hooksPath=/dev/null switch [...] hard-eng/update` to restore the update checkout." | "Run `git -C W stash push --include-untracked && git -C W -c core.hooksPath=/dev/null switch [...] hard-eng/update` to restore the update checkout, then put the edits back on a new branch of their own with `git -C W -c core.hooksPath=/dev/null stash branch <branch>`, then rerun `python3 .hooks/hard-eng.py update`. A person or an agent made these edits, or a Git hook of the project or a stopped update left them." |
| `_pending_judge_problems` in `.hooks/debt_update.py`, in CI | "[...] set any edits aside with `git stash`, run `git fetch [...]`, then `git switch --detach [...]`, then `python3 .hooks/hard-eng.py update-pr`, so [...] replaces the branch" | "[...] if you have edits that are not committed, set them aside with `git stash`; run `git fetch [...]`, then `git switch --detach [...]`, then `python3 .hooks/hard-eng.py update-pr`, so [...] replaces the branch; then go back with `git switch -`, and if you set edits aside, put them back with `git stash pop`" |
| `formatted_changes` in `.hooks/update_gates.py` | "would overwrite local changes: `<files>`. Run `git stash push -u`" | "would overwrite local changes: `<files>`. If a person or an agent made these edits, commit them on a separate branch, then go back with `git switch -`. If not, a Git hook or a filter of the project made them in a new checkout: change that hook or filter on the shipping base" |

The formatter line gets the "separate branch" form, because the files that it names are the ones that the update formats, so a later `stash pop` meets a changed file. Its caller adds "Retry with" and the setup command after it, as today.

What may follow a stash step, closed: the command that the step was for (the switch in the restore step; the fetch, the switch and `update-pr` in CI), then the step that brings the edits back, then the rerun of `update` where it is not done yet, then the sentence that names whose they are. No other place in `.hooks`, `setup.py` or `setup.sh` prints a stash step. These places print no stash step and stay: the two intent-to-add forms ("Keep the intent-to-add edits [...] on their own branch", "Commit the edits [...] on a separate branch"), "Commit or remove them" in `record_waiting`, and "Move the ignored file [...] out of the update checkout" (the reader chooses the place, and the file stays there).

Why a branch, and not `git stash pop` after the update: run with real Git, a pop on the next release stops with exit code 1 when that release changes the same line or brings the same new file, and the edits then stay in the stash. `git stash branch` starts at the commit of the edits, so it cannot conflict; it also frees the update branch. All worktrees share one stash list, so the step follows at once. The hooks are off for that command and for the `switch` in the submodule form, because a hook that wrote the edits writes them again and the stash then does not apply.

Cell D6. Reading A, the words of the table: the stash step stays and one step follows it. Reading B: one step, `git -C W switch -c <branch>`, which the intent-to-add form prints today; nothing goes into a stash. B is shorter, and it changes the expectations of five existing tests that name the stash step. A changes one helper of a test (below) and no expected value. Recommended: A.

Cell D8. The new line gives the update commit a second paragraph. A project whose commit hook accepts the subject and refuses a second paragraph gets a refusal that it does not have today; the update prints the words of that hook. No such project is known to me. Reading A: accepted, as the line is what makes U1 and U2 possible at no cost. Reading B: the release goes into the subject ("Update Hard Eng to T from F"), which changes the subject that tests and other code read. Recommended: A.

### Existing tests that must change

Expected values stay. Two helpers must change; the second is read in the code. The coordinator rules on them with the tables:

- `tests/test_update_release_order.py`, `build_the_branch`: it writes the update commit by hand, so the branch looks rewritten, and rows 11 and 12 would ask one question. Old: `built = hold_release(work, revision)`. New: the commit comes from `commit_update` itself, as `updater_commit` in `tests/test_update_branch_history.py` does.
- `tests/test_repair_steps.py`, `run_setup_by_the_text`: it takes exactly one Git command from the refusal of setup. Old: `(step,) = commands(ran.stderr, "git")`, then that step. New: each Git command of the text in its order, and the edits are in the tree at the end.

## Acceptance + steps

- [ ] Regression: `update-pr` publishes nothing after a person rebased the update branch by hand and kept the older release, and it prints the steps that keep the commits (#1770, Reproduction) → `tests/test_update_branch_history.py::test_an_older_update_that_a_person_rebased_is_not_published`; fix in `.hooks/update_checkout.py`, `.hooks/update_runner.py` and `.hooks/project_files.py`
- [ ] Logic: each cell of the history table has its stated result and its stated count of questions (brief, U1 and table 1) → `tests/test_update_branch_history.py::test_the_history_table_gives_each_cell_its_result` for the rewritten histories and `tests/test_update_release_order.py::test_the_release_table_gives_each_state_its_result` for the two others
- [ ] Logic: a branch with a newer release still goes out after a person rewrote it (brief, U1) → `tests/test_update_branch_history.py::test_the_history_table_gives_each_cell_its_result`, the cells 9x to 12x
- [ ] Logic: a branch that nobody rewrote gets its answer with no question to the Hard Eng repository (brief, U1) → `tests/test_update_release_order.py::test_a_branch_built_from_the_release_of_the_base_asks_nothing`
- [ ] Logic: with no answer both commands stop with the words of batch 54 and change nothing (brief, U1) → `tests/test_update_branch_history.py::test_the_history_table_gives_each_cell_its_result` and `tests/test_update_release_order.py::test_no_answer_about_the_order_stops_both_commands`
- [ ] Regression: the session note says "ready" only in a state where `update-pr` would publish, and in each other state its words are true and name the right command (#1771, Reproduction; brief, table 2) → `tests/test_update_branch_history.py::test_the_note_says_ready_only_where_update_pr_publishes` and, for a base with another name, `tests/test_update_branch_history.py::test_the_note_reads_the_default_branch_of_a_project_with_another_name`; fix in `.hooks/update_runner.py` and `.hooks/project_files.py`
- [ ] Logic: the session start does not change, and the note starts, opens and imports no more than before (brief, U2) → `tests/test_update_branch_history.py::test_the_note_opens_and_starts_what_it_did_before`; the hook work tool of the coordinator counts compiled patterns too
- [ ] Regression: setup prints "ready on hard-eng/update" for a tracked hook folder that has no Hard Eng `pre-push` (#1775, Reproduction) → `tests/test_update_edits_kept.py::test_setup_prepares_a_repair_that_adds_the_pre_push_of_a_tracked_hook_folder`; fix in `.hooks/update.py`
- [ ] Logic: a `pre-push` that a person or a hook of the project removes, edits or adds keeps its present result and its present words (brief, U3) → `tests/test_update_edits_kept.py::test_a_pre_push_that_the_project_removes_keeps_its_result`, `tests/test_update_edits_kept.py::test_a_pre_push_that_the_project_edits_is_refused` and `tests/test_update_edits_kept.py::test_a_pre_push_of_a_person_is_refused`
- [ ] Logic: each other state of the hook folder and each other install path keeps its result (brief, U3) → `tests/test_update_edits_kept.py::test_a_hook_folder_that_setup_accepts_keeps_its_result`, `tests/test_updates.py::test_install_commits_only_clean_installed_paths`
- [ ] Regression: the stash step names whose edits it saves and brings them back, for edits of a person, of a hook and of a stopped update (#1776, Reproduction; brief, U4) → `tests/test_update_edits_kept.py::test_the_stash_step_brings_the_edits_back` and `tests/test_update_edits_kept.py::test_the_steps_of_update_end_with_the_edits_in_the_tree`; fix in `.hooks/update_checkout.py`
- [ ] Logic: each other place that prints a stash step brings the edits back too (brief, table 3) → `tests/test_update_edits_kept.py::test_the_stash_step_of_a_submodule_brings_the_edits_back`, `tests/test_update_edits_kept.py::test_the_restore_step_brings_the_edits_back`, `tests/test_update_edits_kept.py::test_the_stash_step_of_a_waiting_record_brings_the_edits_back` and `tests/test_update_edits_kept.py::test_the_step_of_the_formatter_refusal_keeps_the_edits`
- [ ] Logic: the intent-to-add form keeps its words and still works (brief, U4) → `tests/test_update_race.py::test_update_recovery_preserves_intent_to_add_and_staged_edits`
- [ ] Logic: each old refusal still stops, with the same first line or a line that says more (brief, "Never weaker") → `tests/test_update_release_order.py::test_the_release_table_gives_each_state_its_result`, `tests/test_update_race.py::test_the_failed_hook_recovery_command_saves_an_overlapping_edit`, `tests/test_update_worktree.py::test_an_unfinished_update_checkout_with_edits_still_asks_to_save_them` and `tests/test_repair_steps.py::test_the_text_of_a_failing_repair_leads_to_its_end_from_each_state`, with no changed expected value
- [ ] Logic: a run that the base handles correctly starts what it did before (shared rules, "No hook becomes slower") → `tests/test_update_run_cost.py::test_a_run_that_refuses_nothing_costs_what_it_cost_before`, with no changed number
- [ ] Logic: an agent acts correctly on the changed printed lines (brief, "Limits and order") → N/A — the Writing Great Skills Reader, one Claude agent run and a blind judge grade the lines in the build stage, no test can
- [ ] Logic: one real question in each direction gets the right answer (brief, "Limits and order") → N/A — a read-only probe of the Hard Eng repository in the build stage, no test may call it
- [ ] Logic: no changed file passes 1,000 lines (brief) → N/A — a line count shows it, no test can
- [ ] Logic: the last checks pass one time: static 5, quick 7, rest 22, the changed test files with `CI=true`, and each test file that reaches a changed function (brief; shared rules) → N/A — the logs of the runs show it, no test can

## Baseline + execution

Result: Passed
Evidence: 1,333 tests passed in 23 minutes on the unchanged code: the 40 test files that reach a function to change. A run of five of them (`test_update_release_order.py`, `test_repair_steps.py`, `test_update_race.py`, `test_update_worktree.py`, `test_submodule_sync.py`) with the planned answers put in from outside: 192 passed and 6 failed, all six in rows 11 and 12, for the first helper below "Existing tests that must change". That run does not reach the text that setup prints in a process of its own.
Execution: one builder. Commits of this stage: this plan; the red rows. Then the coordinator rules on the tables. Then, for each rule, one fix commit: U1 with its words in the update commit, U2, U3, U4; the two test helpers go with the fix that needs them. At most 14 commits. One second reader before the first commit. The code-defect review runs through `challenge`, which the coordinator starts.

Line counts now, and the expected change:

| File | Now | Expected | What changes |
| --- | --- | --- | --- |
| `.hooks/update_runner.py` | 985 | about 997 | `source_reader` also gives the text of a commit; `commit_update` writes the words; `waiting_note` uses them |
| `.hooks/project_files.py` | 964 | about 985 | the owner of the words of the update commit and their reader, beside the name of the update branch; the Stop hook has this module loaded, and `.hooks/update_checkout.py` not |
| `.hooks/update_checkout.py` | 975 | about 988 | `branch_releases`, `older_release` and the two texts |
| `.hooks/update.py` | 967 | about 970 | `repair_installation` |
| `.hooks/update_gates.py` | 958 | about 960 | one text |
| `.hooks/debt_update.py` | 915 | 915 | one text |
| `tests/test_update_branch_history.py` | new | about 450 | tables 1 and 2, #1770 and #1771 |
| `tests/test_update_edits_kept.py` | new | about 320 | #1775 and #1776 |

`.hooks/update_runner.py` is almost full: it has room for this change (with reading C of cell D4 about 1,000) and for no other. The two files above 970 lines take only the calls and the changed texts of functions that they own. No new module.

## Risks + recovery

A wrong "newer" publishes an older release. After the change it needs a commit that holds the words of the updater with a false release, so a person must type them; no Git command writes them. Recovery: revert the merge, then run `update`.
The new line in the update commit reaches the history of each project. A commit hook that refuses it is cell D8. A hook that removes the line leads to cell D1.
Existing tests: 40 test files call a function that changes or that reaches one; the baseline names them. Expected values that change: none. Helpers that change: the two under "Existing tests that must change".
Shared reach: `source_reader` also serves `revision_at`, `current_commits` and `waiting` in `.hooks/update_pr.py`; they keep their calls. `save_worktree_edits` also speaks for submodules. `commit_update` is called by `install_revision` alone. No other open branch is known to me that changes these files; the coordinator knows.
Cost: no import, file open, process start or compiled pattern in a hook entry. U1 adds one request to an open Git process in each run that finds two releases. Cell D1, reading A, adds two Git processes in its own state.
Boundary: none beyond batch 54; the tests set `core.hooksPath` only in a new fixture repository in a temporary folder; the printed steps work in the checkout that they name.
Stated limit: after a kill that Git cannot handle, `index.lock` stays in the checkout. The first printed step then stops, and Git names that file and says to remove it.
Stated limit: another worktree that puts edits into the stash between the two printed steps gets its entry taken by the second one. The steps stand in one sentence for that reason.
Stated limit: the note reads the base as this clone last fetched it.
Stated limit, from batch 54: a release that is not in the history of the Hard Eng repository is not called older.
Stated limit: a person who amends their fix into the update commit makes no commit of their own. The next update replaces the branch, as on the base; the older release does not go out.

## ux_reference

N/A — no screen changes; only printed lines of a command.

## Verification

Result: Pending
Evidence: Pending — the build stage has not started.
E2E: N/A — no user journey; the tests run the real `git` against a local remote.
Real service: Required — the Hard Eng repository on GitHub: one question about the order of two releases in each direction, read-only.
AI calls: N/A — no model call in the changed code.
Retro: Four faults on the base branch, each with a regression test in the acceptance rows; the regression test is the prevention. No rule text and no new check.

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the PR, runs the ship stages and lands it.
