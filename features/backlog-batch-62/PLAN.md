# Backlog batch 62: four open points of the update commands (#1770 #1771 #1775 #1776)

Status: Complete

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
- Brief, U2, "the session start adds no process start, import, file open or regex compile": In scope — the session start and the note start, open and import no more than before
- #1775, "The expected line is "ready on hard-eng/update"": In scope — setup prints "ready on hard-eng/update" for a tracked hook folder that has no Hard Eng `pre-push`
- Brief, U3, "a real local change of the project in that hook folder is still refused, with the present words": In scope — a `pre-push` that a person or a hook of the project removes, edits or adds keeps its present result and its present words
- Brief, U3, "No other install path changes its result": In scope — each other state of the hook folder and each other install path keeps its result
- #1776, "A test follows the printed steps word for word and finds the edits again at the end": In scope — the stash step names whose edits it saves and brings them back, for edits of a person, of a hook and of a stopped update
- Brief, U4, "list in the plan every place that prints a stash step": In scope — each other place that prints a stash step brings the edits back too
- Brief, U4, "Keep the form that the code already prints for a file marked with intent to add": In scope — the intent-to-add edits stay marked and the printed step still works
- Brief, "each input that `develop` refuses or stops is still refused or stopped": In scope — each old refusal still stops, with the same first line or a line that says more
- Brief, "The changed printed lines are instructions": In scope — an agent acts correctly on the changed printed lines
- Brief, "one real question in each direction is a probe that you report": In scope — one real question in each direction gets the right answer
- Brief, "No hook file may pass 1,000 lines": In scope — no changed file passes 1,000 lines
- Brief, "Static, quick and rest run one time at the end of the build stage": In scope — the last checks pass one time
- Shared rules, "No hook becomes slower": In scope — a run that the base handles correctly starts what it did before
- #1775 and #1776, "Not checked: GitLab": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); shared rules, "a row that says it is open": no changed line or function names the host, and no run on GitLab is planned
- Cell D1, ruled A (the coordinator's ruling of 22 Dec 2026): In scope — an update commit of an older Hard Eng gets its answer from the record of this clone, and one question in another clone
- Cell D2, ruled A: In scope — each cell of the history table has its stated result and its stated count of questions
- Cell D3, ruled A: In scope — the session note says "ready" only in a state where `update-pr` would publish, and in each other state its words are true and name the right command
- Cell D4, ruled C: In scope — a quoted "ready" at session start says that it was true then and names `update`
- Cell D5, ruled B: In scope — setup prints "ready on hard-eng/update" for a tracked hook folder that has no Hard Eng `pre-push`
- Cell D6, ruled A: In scope — the stash step names whose edits it saves and brings them back, for edits of a person, of a hook and of a stopped update
- Cell D7, ruled A: In scope — an edit of another hook of the project stays out of the repair
- Cell D8, ruled A: In scope — the plan and the pull request text state the limit of a commit hook that refuses a second paragraph

## Repository context

Owners: `.hooks/update_checkout.py` (`branch_releases`, `older_release`, `save_worktree_edits`, `reattachment_step`), `.hooks/update_runner.py` (`source_reader`, `commit_update`, `waiting_note`), `.hooks/project_files.py` (the name of the update branch; it takes the words of the update commit and `moved_from`, which compares them), `.hooks/local_edits.py` (local edits that an update meets; it takes `edits_back`, the step after a stash), `.hooks/update.py` (`repair_installation`), `.hooks/debt_update.py` and `.hooks/update_gates.py` (one printed line each).
Same cause: `features/backlog-batch-54/PLAN.md` fixed the order for a branch that nobody rewrote and named these four points as stated limits; it helped, and it left them open. Searched `ready_message(`, `stash`, `local_state(` and `older_release(` in `.hooks`, `setup.py` and `setup.sh`: the two printers of "ready" outside the update itself are `waiting_note` and the dated last result (cell D4); the four printers of a stash step are in table 3; `install` in `setup.py` reads the local state before it writes, so it has no such fault.
Single source: "which release did the updater move this branch from" gets one owner, the update commit itself; one function in `.hooks/project_files.py` writes these words and one reads them, for `older_release` and for `waiting_note`. "Which of two releases is newer" keeps its one owner, `revision_follows`. "Which commit did the updater write in this clone" keeps its one owner, `prepared_update_tip`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief of 22 Dec 2026 authorizes this plan, the tables and the red rows as local commits. The coordinator ruled on the tables and on cells D1 to D8 on 22 Dec 2026 and authorized the build; the coordinator owns review, push and delivery.

### U1: the fact that decides

Today the free answer is "newer" when the release before the update commit equals the release of the base. A rebase by hand puts the update commit on another base, so that fact is then false.

The updater knows the fact when it writes the commit: it moved the project from release F to release T, and `ordered` in `.hooks/release_history.py` refused each other direction. So the update commit says it. Its subject stays "Update Hard Eng to T". Its message gets one more line: "From release F." A rebase, a cherry-pick and the amend of `update-pr` keep the message, so the words stay true wherever the commit goes.

The free answer is trusted, and nothing is asked, exactly when the update commit on the branch says "Update Hard Eng to T" and "From release F.", T is the release of the branch, and F is the release of the base. An updater wrote these words, and it moves a project only forward, so T is newer than F wherever the commit now stands. In each other state, when the releases differ and a commit of a person is on the branch, one more fact is trusted (cell D1), and else the history of the Hard Eng repository is asked, one time in each run of a command. A branch with no commit of a person gets its answer before the releases are compared, so "as the updater left it" never asks.

How the words are found: one request to the Git process that already reads the releases. `<branch>^{/^Update Hard Eng to T}` is the newest commit of the branch with that subject, and `^{/!-<words>}` after it stays on that commit when it does not hold the words, and leaves it when it does. So the release at that place is T for "not said" and another one for "said". No run starts one more process, and no walk over the commits is needed.

Changed after the ruling, for the line limit: the first plan took the words only from the commit that moved the release on the branch, which needed a walk and a second reader. Now they count wherever the branch holds the update commit. One cell of the tables changes for it: "started again at the base, the old commits merged", on a base that kept its release, asks nothing (as on the base) and not one question, and the note stays ready there. The result of the cell is the same.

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
| Started again at the base, the old commits merged, the old marker kept | goes out, 0 → older, 1 | goes out, 0 → goes out, 1 | goes out, 0 |
| Started again at the base, a commit of the person writes the marker | goes out, 0 → older, 1 | goes out, 0 → goes out, 1 | goes out, 0 → goes out, 1 |
| Another clone fetched the branch from origin | older, 1 | goes out, 1 | goes out, 0 |
| The person amended the fix into the update commit | next, 0 | next, 0 | next, 0 |
| `update-pr` amended the update commit with the debt record | older, 1 | goes out, 1 | goes out, 0 |
| A commit hook of the project removed the line, or an older Hard Eng wrote the commit | older, 1 | goes out, 1 | goes out, 0; in another clone 1: cell D1 |

Both commands ran on the base for each cell of this table but the last row, which is read in the code. Five more cells change here: two results and three counts.

A repair of the installed release, and then a newer release on the base: with a fix on top "older, 1", as on the base; rebased with the old marker "goes out, 0 → older, 1", one more changed cell. #1770 does not name this state; the base publishes the older release there too.

With no answer, each cell with a question ends with the words "Hard Eng could not read from [...] which release is newer" and exit code 1, and nothing changes.

Cell D1, ruled A. The update commit has no such line, but nobody rewrote it. When the release before that commit is the release of the base, `older_release` also asks `prepared_update_tip` whether the reflog of this clone records that commit as the updater's own; yes means no question. It costs two Git processes in this state only. In a clone with no such record, one question. The state ends when each project has one update that this release built.

Cell D2, ruled A. No release can be read from a damaged source file on the base, so no order exists. Batch 54 (its choice 2) keeps this state as on the base, and so does this batch.

### Table 2: the session note

The note is `waiting_note` in `.hooks/update_runner.py`. The Stop hook prints it at the end of a turn that changed nothing; the session start prints another line (cell D4). It reads the release of the update branch and of the base as this clone last fetched them. It can read the words of the update commit in the same Git process.

Rule: "ready" exactly when the update commit says that the updater moved it from the release that the base holds now. With a named shipping base the base is `origin/<shipping base>`, and when no release can be read there the words are neutral. With no named base the note reads `origin/HEAD` and `origin/main`: when both hold a release and these differ, one of them is stale and the words are neutral; else the base is the one that holds a release. One case of that is neutral too: `origin/HEAD` is there and gives no release while `origin/main` gives one, so a left over `main` cannot speak for it.

| State | Words on the base | Words after the change | Does `update-pr` publish? |
| --- | --- | --- | --- |
| No update branch, or no release can be read from it (13 to 16; 17 to 20 and 17d to 20d with the new marker) | no line about the branch | the same | no |
| This checkout already holds the release of the branch, also for a repair | no line about the branch | the same | a repair: yes; a reverted repair as left: no |
| The base holds the release of the branch (5 to 8, and a rebase with the new marker) | "is already on origin/main; this checkout does not hold it yet" and the Git step | true, and the named step is the next one for this checkout; when the release was read from `origin/HEAD` the words name the default branch of origin and no branch name | no; a repair: yes |
| The base kept its release (9 to 12, also rebased) | ready | ready | yes |
| The default branch has another name than `main` and the project names no shipping base; the base kept its release | ready | ready; neutral when an `origin/main` holds another release | yes |
| The named shipping base has no branch here or no readable release, and the default branch kept the old release | ready | neutral | the note cannot tell |
| The project names no shipping base, `origin/HEAD` has no readable release, and an `origin/main` keeps the old release or holds the one of the branch | ready, or "already on origin/main" | neutral | the note cannot tell |
| The base has a newer release (1 to 4), as left, with a fix, or rebased with the old marker | ready | neutral | no |
| The base has a release between (9x to 12x), as left | ready | neutral | no: it builds the next release first |
| The same with a fix, or rebased with the old marker | ready | neutral | yes, after one question |
| No source file on the base (17 to 20) | ready | neutral | no |
| A damaged source file on the base (17d to 20d) | ready | neutral | as left: no; 17d and 19d with a fix, and all four rebased with the old marker: yes (cell D2) |
| The Hard Eng repository gives no answer (21 to 24) | ready | neutral | no |
| The old commits were merged by hand; the base kept its release | ready | ready | yes |
| The marker was typed by hand, or the update commit has no such line | ready | neutral | when the branch is newer, after a question; without the line see cell D1 |
| `update-pr` stops for a reason that the note cannot see: cell D3 | ready | ready | no; it prints its own step |

In the 72 cells of table 1 the note changes from ready to neutral in 30 cells, stays ready in 8, stays "already on" the base in 14, and has no line about the branch in 20.

Words for an update that the default branch of origin holds, in full: "Hard Eng update `<release>` is already on the default branch of origin; this checkout does not hold it yet. On that branch: `git pull`. On another branch: `git rebase origin/HEAD`."

The "ready" words, in full, do not change: "Hard Eng update `<release>` ready on hard-eng/update → `python3 .hooks/hard-eng.py update-pr` (own PR beside the task's; merges on green)."

Neutral words, in full: "hard-eng/update holds Hard Eng update `<release>`. This note cannot tell if it can be published: run `python3 .hooks/hard-eng.py update`, which names the next step if there is one."

Cost. The note adds one request to the open Git process, and only when a branch waits; with no named base it reads both `origin/HEAD` and `origin/main` there, and one more request asks whether `origin/HEAD` is there when only `origin/main` gives a release. It adds no process, file open, import or compiled pattern. The plain ready state pays that request too: it is the proof that "ready" is true. When no commit in the whole history has the subject of the waiting update, Git reads each commit to know that: 50 ms in a repository of 12,617 commits. That needs a marker that a person typed by hand. A test holds the counts of the base: 6 file opens, 2 processes, 0 imports.

Cell D3, ruled A. The note cannot see some stops: commits of other people on origin's update branch, commits under the update commit, edits beside a waiting debt record, a failing check, a base that moved since the last fetch. "Would publish" means that the releases allow it; each of these stops prints its own step, as today.

Cell D4, ruled C. The session start does not print the note; it prints "Last: `<date>`: `<result of the last update>`", and that dated line can hold "ready on hard-eng/update" from the session before. After such a line one sentence follows: "That was true then. If the base branch took another Hard Eng release since, run `python3 .hooks/hard-eng.py update` first." It costs one string search.

### U3: the hook that setup writes

`repair_installation` in `.hooks/update.py` works in a new checkout of the base. The state of `.husky/pre-push` there before setup writes decides:

| Before setup writes | On the base | After the change |
| --- | --- | --- |
| Not there, and not tracked (#1775) | refused, "these paths already had local changes: .husky/pre-push" | ready: setup wrote it |
| Not there and not tracked, and Git ignores it | refused, the same words | ready: setup wrote it (cell D5) |
| Tracked, and a hook of the project removed it; setup writes the tracked text again | ready | ready |
| Tracked, and a hook of the project removed it; setup writes another text | refused, the same words | refused, the same words |
| Tracked, and a hook of the project edited it | "Existing pre-push hook must be preserved; run the setup command to keep it" | the same |
| There, not tracked, and it is the hook that setup would write | ready, and the repair has no `pre-push` | the same |
| A person's own `pre-push` in the project folder | "Existing pre-push hook must be preserved [...]" | the same |
| Tracked: a person committed the hook of setup by hand | ready | the same |
| Not there; the hook folder has another name (`.githooks`) | ready, and the repair has no `pre-push` | the same |
| Tracked, and a hook of the project edits another hook of that folder | ready; the repair does not hold that edit | the same |
| Not there, and a hook of the project edits another hook of that folder | refused, and the words name only `.husky/pre-push` | ready; the repair does not hold that edit: cell D7 |

Change: the entry of that one file is no local change when setup created it in this run and Git does not know it. To read the state before the write, as #1775 suggests, would refuse the third row, which passes today. So the read stays where it is. Each other path in the list is judged as today. All rows ran on the base. The row "There, not tracked" and the row with a tracked `pre-push` and another edited hook are probes; each other row has a test.

Cell D5, ruled B. The project tracks other hooks in `.husky` and ignores `.husky/pre-push`. Setup says ready, and the repair adds the file with force, as `commit_install` does for each other installed file.

Cell D7, ruled A. Setup never judged a file that it does not write, and the edit of the other hook does not go into the repair.

### Table 3: each printed step that puts edits away

Can a stopped update leave edits of its own in that checkout? Yes, in two ways, both run on the base. A signal that ends `git switch` in the middle leaves the files of the next release there. A commit hook that refuses the debt record leaves `hard-eng.debt.json` there. A Git hook of the project can leave edits too. So the words of the three steps for the update checkout name all of these. The two other places speak of edits in the reader's own checkout.

| Place | Words now | Words after |
| --- | --- | --- |
| `save_worktree_edits`: `update`, setup and `update-pr` find edits in the checkout of the update branch | "Save the edits in W with `git -C W stash push --include-untracked`, then rerun `python3 .hooks/hard-eng.py update`." | "The checkout W has edits that are not committed. Leave hard-eng/update with `git -C W -c core.hooksPath=/dev/null switch --detach`; the edits stay in W with no branch checked out, then rerun `python3 .hooks/hard-eng.py update`, which leaves that checkout alone. A person or an agent made these edits, or a Git hook of the project or a stopped update left them." |
| The same, for edits in a submodule S of the checkout W | the same words for S | the same words: S has the edits, and the command names W |
| `reattachment_step`: a stopped update left the checkout detached, with edits | "Run `git -C W stash push --include-untracked && git -C W -c core.hooksPath=/dev/null switch [...] hard-eng/update` to restore the update checkout." | "Run `git -C W stash push --include-untracked && git -C W -c core.hooksPath=/dev/null switch [...] hard-eng/update` to restore the update checkout, then put the edits back on a new branch of their own with `git -C W -c core.hooksPath=/dev/null stash branch <branch>`, then rerun `python3 .hooks/hard-eng.py update`, which leaves that checkout alone. A person or an agent made these edits, or a Git hook of the project or a stopped update left them." |
| `_pending_judge_problems` in `.hooks/debt_update.py`, in CI | "[...] set any edits aside with `git stash`, run `git fetch [...]`, then `git switch --detach [...]`, then `python3 .hooks/hard-eng.py update-pr`, so [...] replaces the branch" | "[...] if you have edits that are not committed, set them aside with `git stash`; run `git fetch [...]`, then `git switch --detach [...]`, then `python3 .hooks/hard-eng.py update-pr`, so [...] records those findings into the update commit and replaces the branch; then go back with `git checkout -`, and if you set edits aside, put them back with `git stash pop`" |
| `formatted_changes` in `.hooks/update_gates.py` | "would overwrite local changes: `<files>`. Run `git stash push -u`" | "would overwrite local changes: `<files>`. If a person or an agent made these edits, commit them on a separate branch, then go back with `git checkout -`. If nobody made them, a Git hook or a filter of the project makes them in each new checkout: change that hook or filter on the shipping base" |

The formatter line gets the "separate branch" form, because the files that it names are the ones that the update formats, so a later `stash pop` meets a changed file. Its caller adds "Retry with" and the setup command after it, as today.

Reader: a new session with no context read the seven outputs of the agent case and wrote the right commands for each. Repaired after it: the three steps now say that the next update leaves that checkout alone, the submodule step no longer reads as if the new branch holds the edits, "records them" is "records those findings", and "If not" is "If nobody made them". One Claude agent run of the case did the right steps for each output; the run ends BLOCKED with no judge, and the coordinator grades it blind. Not taken: other words for "to restore the update checkout" (existing words of the first step), and what it means when `update` names no next step (then `update` itself says why).

What may follow a stash step, closed: the command that the step was for (the switch in the restore step; the fetch, the switch and `update-pr` in CI), then the step that brings the edits back, then the rerun of `update` where it is not done yet, then the sentence that names whose they are. No other place in `.hooks`, `setup.py` or `setup.sh` prints a stash step. These places print no stash step and stay: the intent-to-add form of the reader's own checkout ("Commit the edits [...] on a separate branch"), "Commit or remove them" in `record_waiting`, and "Move the ignored file [...] out of the update checkout" (the reader chooses the place, and the file stays there).

Why a branch, and not `git stash pop` after the update: run with real Git, a pop on the next release stops with exit code 1 when that release changes the same line or brings the same new file, and the edits then stay in the stash. `git stash branch` starts at the commit of the edits, so it cannot conflict; it also frees the update branch. All worktrees share one stash list, so the step follows at once. The hooks are off for that command and for the `switch` in the submodule form, because a hook that wrote the edits writes them again and the stash then does not apply.

Changed after a reader's finding on this branch: an update branch can hold a commit of a person beside the edits. A new branch name on that tip, from `stash branch` or `switch -c`, makes the next update treat that commit as kept elsewhere, and nobody sees it again. So the first two texts, the staged submodule, the intent-to-add edits and a dropped submodule now print one step: leave the branch with every edit in place. Only the restore step keeps the stash, because there the checkout stands at the commit of a stopped update. A second reader found that this step still drops a commit that a person amended into the update commit: off the branch, the next update no longer sees a checkout and replaces the branch. So `update` decides first whether a linked checkout, or a main checkout with edits, holds an update commit that the updater did not record; if so it prints the refusal that keeps the commits, also beside edits. `git checkout -` replaces `git switch -`, which fails from a detached checkout.

Cell D6, ruled A, before that change: the stash step stays and one step follows it. The other form, only `git -C W switch -c <branch>`, changes the expectations of five existing tests.

Cell D8, ruled A. The new line gives the update commit a second paragraph. Stated limit: a project whose commit hook accepts the subject and refuses a second paragraph now gets a refused update, and the update prints the words of that hook. The pull request text says so too. No such project is known to me.

### Existing tests that must change

Expected values stay, but one: `tests/test_update_runner.py::test_the_note_says_pull_when_the_update_is_already_on_the_base` expects the words for the default branch of origin. Two helpers change, `tests/test_update_edits_kept.py::test_the_steps_of_update_end_with_the_edits_in_the_tree` records its update commit as the updater does, and three files take the constant `UPDATE_SUBJECT` from another module, because its owner is now `.hooks/project_files.py`:

- `tests/test_update_release_order.py`, `build_the_branch`: it writes the update commit by hand, so the branch looks rewritten, and rows 11 and 12 would ask one question. Old: `built = hold_release(work, revision)`. New: `built = updater_commit(work, revision)`, which calls `commit_update` itself.
- `tests/test_repair_steps.py`, `run_setup_by_the_text`: it takes exactly one Git command from the refusal of setup. Old: `(step,) = commands(ran.stderr, "git")`, then that step. New: each Git command of the text in its order, and the edits are in the tree at the end.

## Acceptance + steps

- [x] Regression: `update-pr` publishes nothing after a person rebased the update branch by hand and kept the older release, and it prints the steps that keep the commits (#1770, Reproduction) → `tests/test_update_branch_history.py::test_an_older_update_that_a_person_rebased_is_not_published`; fix in `.hooks/update_checkout.py`, `.hooks/update_runner.py` and `.hooks/project_files.py`
- [x] Logic: each cell of the history table has its stated result and its stated count of questions (brief, U1 and table 1) → `tests/test_update_branch_history.py::test_the_history_table_gives_each_cell_its_result` for the rewritten histories and `tests/test_update_release_order.py::test_the_release_table_gives_each_state_its_result` for the two others
- [x] Logic: a branch with a newer release still goes out after a person rewrote it (brief, U1) → `tests/test_update_branch_history.py::test_the_history_table_gives_each_cell_its_result`, the cells 9x to 12x
- [x] Logic: a branch that nobody rewrote gets its answer with no question to the Hard Eng repository (brief, U1) → `tests/test_update_release_order.py::test_a_branch_built_from_the_release_of_the_base_asks_nothing`
- [x] Logic: with no answer both commands stop with the words of batch 54 and change nothing (brief, U1) → `tests/test_update_branch_history.py::test_the_history_table_gives_each_cell_its_result` and `tests/test_update_release_order.py::test_no_answer_about_the_order_stops_both_commands`
- [x] Logic: an update commit of an older Hard Eng gets its answer from the record of this clone, and one question in another clone (cell D1) → `tests/test_update_branch_history.py::test_the_history_table_gives_each_cell_its_result`, the cells "an older Hard Eng"
- [x] Regression: a quoted "ready" at session start says that it was true then and names `update` (#1771, Reproduction, step 3; cell D4) → `tests/test_update_runner.py::test_a_quoted_ready_says_when_it_was_true`; fix in `.hooks/update_runner.py`
- [x] Logic: the sentence of cell D4 stands after the "ready" line and not after a tidy line that follows it (first review of the group) → `tests/test_update_runner.py::test_a_quoted_ready_is_judged_before_the_lines_after_it`
- [x] Logic: an edit of another hook of the project stays out of the repair (cell D7) → `tests/test_update_edits_kept.py::test_an_edit_of_another_hook_stays_out_of_the_repair`
- [x] Logic: the plan and the pull request text state the limit of a commit hook that refuses a second paragraph (cell D8) → N/A — a sentence in two texts, no test can
- [x] Regression: the session note says "ready" only in a state where `update-pr` would publish, and in each other state its words are true and name the right command (#1771, Reproduction; brief, table 2) → `tests/test_update_branch_history.py::test_the_note_says_ready_only_where_update_pr_publishes` and, for a base with another name, `tests/test_update_branch_history.py::test_the_note_reads_the_default_branch_of_a_project_with_another_name`; fix in `.hooks/update_runner.py` and `.hooks/project_files.py`
- [x] Logic: the session start and the note start, open and import no more than before (brief, U2) → `tests/test_update_branch_history.py::test_the_note_opens_and_starts_what_it_did_before`; the hook work tool of the coordinator counts compiled patterns too
- [x] Regression: setup prints "ready on hard-eng/update" for a tracked hook folder that has no Hard Eng `pre-push` (#1775, Reproduction) → `tests/test_update_edits_kept.py::test_setup_prepares_a_repair_that_adds_the_pre_push_of_a_tracked_hook_folder`; fix in `.hooks/update.py`
- [x] Logic: a `pre-push` that a person or a hook of the project removes, edits or adds keeps its present result and its present words (brief, U3) → `tests/test_update_edits_kept.py::test_a_pre_push_that_the_project_removes_keeps_its_result`, `tests/test_update_edits_kept.py::test_a_pre_push_that_the_project_edits_is_refused` and `tests/test_update_edits_kept.py::test_a_pre_push_of_a_person_is_refused`
- [x] Logic: each other state of the hook folder and each other install path keeps its result (brief, U3) → `tests/test_update_edits_kept.py::test_a_hook_folder_that_setup_accepts_keeps_its_result`, `tests/test_updates.py::test_install_commits_only_clean_installed_paths`
- [x] Regression: the stash step names whose edits it saves and brings them back, for edits of a person, of a hook and of a stopped update (#1776, Reproduction; brief, U4) → `tests/test_update_edits_kept.py::test_the_stash_step_brings_the_edits_back` and `tests/test_update_edits_kept.py::test_the_steps_of_update_end_with_the_edits_in_the_tree`; fix in `.hooks/update_checkout.py`
- [x] Logic: the step for edits keeps a person's commit on the update branch in sight of the next update (a reader's finding on this branch) → `tests/test_update_edits_kept.py::test_the_step_for_edits_never_drops_a_commit_of_a_person`
- [x] Logic: beside edits, in a linked checkout and in the main checkout, an update commit that a person amended is kept: `update` gives the refusal that preserves the commits before it asks about the edits (a reader's finding on this branch) → `tests/test_update_edits_kept.py::test_edits_beside_an_amended_update_commit_never_drop_it`
- [x] Logic: an `origin/HEAD` with no release leaves the note neutral also beside an `origin/main` with one, and a clone with no `origin/HEAD` keeps its words (a reader's finding on this branch) → `tests/test_update_branch_history.py::test_the_note_is_neutral_when_the_default_branch_gives_no_release`
- [x] Logic: with a named shipping base the note says "ready" only when the release was read from that base (a reader's finding on this branch) → `tests/test_update_branch_history.py::test_the_note_says_ready_only_from_the_named_shipping_base`
- [x] Logic: with no named shipping base the note says neither "ready" nor "already" when `origin/HEAD` and `origin/main` hold different releases (a reader's finding on this branch) → `tests/test_update_branch_history.py::test_the_note_reads_the_default_branch_before_a_left_over_main`
- [x] Logic: for an update on the default branch of origin the note starts no process for its name and prints words that need none (a reader's finding on this branch) → `tests/test_update_branch_history.py::test_the_note_opens_and_starts_what_it_did_before` and `tests/test_update_runner.py::test_the_note_says_pull_when_the_update_is_already_on_the_base`
- [x] Logic: the way back works from a detached checkout (a reader's finding on this branch) → `tests/test_update_edits_kept.py::test_the_printed_way_back_works_from_a_branch_and_from_a_commit`
- [x] Logic: with no named shipping base the note reads both the default branch and `main`, and it names no rebase onto another branch than the shipping base (two readers' findings on this branch) → `tests/test_update_branch_history.py::test_the_note_reads_the_default_branch_before_a_left_over_main` and `tests/test_update_branch_history.py::test_the_note_names_no_rebase_onto_a_branch_that_is_not_the_shipping_base`
- [x] Logic: each other place that prints a stash step brings the edits back too (brief, table 3) → `tests/test_update_edits_kept.py::test_the_stash_step_of_a_submodule_brings_the_edits_back`, `tests/test_update_edits_kept.py::test_the_restore_step_brings_the_edits_back`, `tests/test_update_edits_kept.py::test_the_stash_step_of_a_waiting_record_brings_the_edits_back` and `tests/test_update_edits_kept.py::test_the_step_of_the_formatter_refusal_keeps_the_edits`
- [x] Logic: the intent-to-add edits stay marked and the printed step still works (brief, U4) → `tests/test_update_race.py::test_update_recovery_preserves_intent_to_add_and_staged_edits`
- [x] Logic: each old refusal still stops, with the same first line or a line that says more (brief, "Never weaker") → `tests/test_update_release_order.py::test_the_release_table_gives_each_state_its_result`, `tests/test_update_race.py::test_the_failed_hook_recovery_command_saves_an_overlapping_edit`, `tests/test_update_worktree.py::test_an_unfinished_update_checkout_with_edits_still_asks_to_save_them` and `tests/test_repair_steps.py::test_the_text_of_a_failing_repair_leads_to_its_end_from_each_state`, with no changed expected value
- [x] Logic: a run that the base handles correctly starts what it did before (shared rules, "No hook becomes slower") → `tests/test_update_run_cost.py::test_a_run_that_refuses_nothing_costs_what_it_cost_before`, with no changed number
- [x] Logic: an agent acts correctly on the changed printed lines (brief, "Limits and order") → N/A — the Writing Great Skills Reader, one Claude agent run and a blind judge grade the lines in the build stage, no test can
- [x] Logic: one real question in each direction gets the right answer (brief, "Limits and order") → N/A — a read-only probe of the Hard Eng repository in the build stage, no test may call it
- [x] Logic: no changed file passes 1,000 lines (brief) → N/A — a line count shows it, no test can
- [x] Logic: the last checks pass one time: static 5, quick 7, rest 22, the changed test files with `CI=true`, and each test file that reaches a changed function (brief; shared rules) → N/A — the logs of the runs show it, no test can

## Baseline + execution

Result: Passed
Evidence: 1,333 tests passed in 23 minutes on the unchanged code: the 40 test files that reach a function to change. A run of five of them (`test_update_release_order.py`, `test_repair_steps.py`, `test_update_race.py`, `test_update_worktree.py`, `test_submodule_sync.py`) with the planned answers put in from outside: 192 passed and 6 failed, all six in rows 11 and 12, for the first helper below "Existing tests that must change". That run does not reach the text that setup prints in a process of its own.
Execution: one builder. Commits: this plan; the red rows; this plan with the rulings; the red rows of the rulings with the two helpers; U3; U4; cell D4; last U1 and U2 together, because both read the words of the update commit from `.hooks/project_files.py`, which two other open branches change. The branch stands on the joined `develop`, without batch 55. At most 14 commits. One second reader before the first commit. The code-defect review runs through `challenge`, which the coordinator starts.

Line counts now, and the expected change:

| File | Before | After | What changes, and the owner of each new function |
| --- | --- | --- | --- |
| `.hooks/update_runner.py` | 985 | 990 | `commit_update` writes the words; `waiting_note` uses them; two constants with the texts of the note and of the session start. The text of the note stays beside `ready_message`: the notices module is not loaded when the note prints, and to load it is one more import |
| `.hooks/project_files.py` | 964 | 974; about 989 with batches 55 and 57 | new `moved_from` and the two constants of the words, beside the name of the update branch; the Stop hook has this module loaded |
| `.hooks/update_checkout.py` | 975 | 989 | `branch_releases`, `older_release`, new `updater_wrote` beside `prepared_update_tip`, and the two texts |
| `.hooks/local_edits.py` | 500 | 514 | new `edits_back`: the step after a stash and whose edits these are, for both texts of `.hooks/update_checkout.py` |
| `.hooks/update.py` | 967 | 969 | `repair_installation` |
| `.hooks/update_notices.py` | 983 | 984 | one import |
| `.hooks/update_pr.py` | 980 | 980 | one import |
| `.hooks/update_gates.py` | 958 | 958 | one text |
| `.hooks/debt_update.py` | 915 | 915 | one text |
| `tests/test_update_branch_history.py` | new | about 465 | tables 1 and 2, #1770 and #1771 |
| `tests/test_update_edits_kept.py` | new | about 330 | #1775 and #1776 |
| `tests/agent_update_cases.py` | 266 | 398 | the agent case `update-edit-texts`, which reads the seven changed lines |
| `tests/update_edit_texts.py` | new | 4 | two of these lines as plain text, with no import of hook code, so each regression test also loads on the code before its fix |

The "After" column is the plan of the build stage. After the repairs of the readers' findings `.hooks/update_runner.py` has 1,000 lines, `.hooks/project_files.py` 983 and `.hooks/local_edits.py` 527: none is over the limit of 1,000, and `.hooks/update_runner.py` has no room for one more line. No new module, and no old code moved but the constant `UPDATE_SUBJECT`, which the reader of the words needs too.

## Risks + recovery

A wrong "newer" publishes an older release. After the change it needs a commit that holds the words of the updater with a false release, so a person must type them; no Git command writes them. Recovery: revert the merge, then run `update`.
The new line in the update commit reaches the history of each project. A commit hook that refuses it is cell D8. A hook that removes the line leads to cell D1.
Existing tests: 40 test files call a function that changes or that reaches one; the baseline names them. Expected values that change: the note in `tests/test_update_runner.py`. Helpers that change: the two under "Existing tests that must change".
Shared reach: `source_reader` also serves `revision_at`, `current_commits` and `waiting` in `.hooks/update_pr.py`; they keep their calls. `save_worktree_edits` also speaks for submodules. `commit_update` is called by `install_revision` alone. No other open branch is known to me that changes these files; the coordinator knows.
Cost: no import, file open, process start or compiled pattern in a hook entry. U1 adds one request to an open Git process in each run that finds two releases. Cell D1 adds two Git processes in its own state. In a main checkout that holds the update branch, `update` can now read the status of that checkout two times.
Boundary: none beyond batch 54; the tests set `core.hooksPath` only in a new fixture repository in a temporary folder; the printed steps work in the checkout that they name.
Stated limit: after a kill that Git cannot handle, `index.lock` stays in the checkout. The first printed step then stops, and Git names that file and says to remove it.
Stated limit: another worktree that puts edits into the stash between the two printed steps gets its entry taken by the second one. The steps stand in one sentence for that reason.
Stated limit: the note reads the base as this clone last fetched it.
Stated limit, from batch 54: a release that is not in the history of the Hard Eng repository is not called older.
Stated limit: a person who amends their fix into the update commit makes no commit of their own. When no checkout holds the branch, or a main checkout with no edits holds it (after the step that switches it to another branch), the next update replaces the branch, as on the base; the older release does not go out. In a linked checkout, and in a main checkout with edits that are not committed, `update` refuses and names the step that keeps the commits.

## ux_reference

N/A — no screen changes; only printed lines of a command.

## Verification

Result: Passed
Evidence: On 24 Dec 2026, on `a3ee395e0` as the base, after the last repairs: the changed test files gave 447 passed; static and quick passed; rest failed only at `source-freshness` (HTTP 403); the red proof gave `bad: 0`; two new sessions ran probes on the last repairs. Before that, on `60ac003be` as the base: with `CI=true` the changed test files gave 442 passed; static and quick passed; rest failed only at `source-freshness` (HTTP 403); the commit order check printed `None` and the red proof `bad: 0`; `hook_work.py` gave counts at or under the base and CPU inside the band for five entries. Before the move to that base, after the repair of a reader's findings on this branch: 1,714 of 1,716 tests of the 56 test files that reach a changed module passed, and the other 2 (one in `tests/test_gate_speed.py`, one in `tests/test_pr_text_local.py`) also fail on `develop` on this machine; 177 tests of the 5 most changed test files passed; static and quick passed; rest failed only at `source-freshness` (HTTP 403); `hook_work.py` gave counts at or under the base and CPU inside the band for five entries. After the repair of four more faults that a fresh reader proved, the 9 test files of the update commands gave 328 passed with `CI=true`, the commit order check ended with `bad: 0`, static and quick passed, rest failed only at `source-freshness` (HTTP 403), and no Reader read the new line of the session note. On 23 Dec 2026, on `4707ee6db` as the base. With `CI=true` the 8 changed test files gave 334 passed. The commit order check printed `None`, and each of the 7 tests of the `Regression:` rows failed on the tree before its fix. Before the rebase, the test files that reach a changed function gave 2,097 passed and 15 failed. The same 15 fail on `develop` on this machine: 13 cases of `tests/test_update_run_cost.py`, with equal numbers on both sides, one of `tests/test_gate_speed.py` and one of `tests/test_pr_text_local.py`. So the numbers of `tests/test_update_run_cost.py` did not change with this branch; CI judges them against their stored values. After the repair of two more faults that a reader proved (an amended update commit in a main checkout with edits, and an `origin/HEAD` with no release beside a left over `main`), the new tests failed before the fix and passed after it; `test_update_branch_history.py`, `test_update_edits_kept.py` and `test_update_runner.py` gave 132 passed; `test_update_release_order.py`, `test_update_worktree.py`, `test_update_pr.py` and `test_update_run_cost.py` gave 144 passed and 13 failed, all 13 in `test_update_run_cost.py` with the same numbers on `48c9a7308`; static and quick passed; rest, `hook_work.py` and a Reader were not repeated.
Gates: static and quick passed. The rest shard passed 21 of 22; `source-freshness` may not read other repositories on this machine (HTTP 403), so CI judges it.
Hooks: `hook_work.py` gave counts at or under the base and CPU inside the control band for stop, pre-push, session, guard and guard-sibling, measured on top of batch 55.
Printed words after the repair: a new Reader read the changed lines and its three points on them are repaired; a new session wrote the right commands for all seven outputs, graded by the builder with the rubric of the case. Before the repair: a Reader read the seven changed lines, and its points are repaired. One Claude agent run of the case followed them, and a blind judge graded it: 9 of 9 controls match the key, and the reply passes all eight points.
E2E: N/A — no user journey; the tests run the real `git` against a local remote.
Real service: Passed — the Hard Eng repository on GitHub, one read-only run through `real-service`: `older_release` asked for the order of two published releases in both directions. It said "older" for the older release in 2.2 seconds and "not older" for the newer one in 2.1 seconds. The code reads only whether the clone works and the exit code of `git merge-base`, and the tests get the same two answers from a local repository. The handled refusal, no answer, was not caused there, because a public service cannot be stopped for a test; the cells 21 to 24 of the history table cause it with an address that does not exist.
AI calls: N/A — no model call in the changed code.
Retro: Four faults on the base branch, each with a regression test in the acceptance rows; the regression test is the prevention. No rule text and no new check.

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the PR, runs the ship stages and lands it.
