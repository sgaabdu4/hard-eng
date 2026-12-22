# Backlog batch 60: one commit and one review record give one answer (#1772)

Status: Complete

## Outcome + scope

A plain `challenge` reads a stored review and changes no record that existed, so it says the same as the push gate and the ship stage on each read. Non-goals: a change of `challenge --local`, of the push gate, of the ship stage, of the carry rules or of the order of the reviewers.
Journeys: N/A — no person uses a screen or a message here; agents run a command.

## Sources + coverage

Sources: issue #1772 with its comment (`issue-1772.md`), read in full; the coordinator's builder brief of 22 Dec 2026 (`builder-brief.md`), read in full; the shared builder rules (`shared.md`), read in full; the coordinator's rulings of 22 Dec 2026 (`coordinator-rulings-1.md`), read in full; the coordinator's second message of 22 Dec 2026 (`coordinator-rulings-2.md`), read in full; the coordinator's third message of 22 Dec 2026 (`coordinator-rulings-3.md`), read in full; the coordinator's fourth message of 22 Dec 2026 (`coordinator-rulings-4.md`), read in full; the coordinator's ruling after the closed check of 22 Dec 2026 (`coordinator-rulings-5.md`), read in full
Reviewer: a second reader read only the sources and this plan. It found 16 points, all repaired below: the second case that sets `seen` (it is a review run, so it stays) and the squash limit were not in the table text; no row for the other readers of `once`, two tests that must stay, the line counts and the outputs of the report; acceptance lines narrower than the rulings for I4, narrowed I2 and the probe; missing marks and counts in the `develop` table; a wrong status for suggestion 1; the clean-only rule of the sentence with no mark as an inference; and smaller gaps.
Deliverables: None

- #1772 problem, "A second plain `challenge` on the same commit, with no change between, prints "open, no review yet" and asks for a new session.": In scope — a second plain `challenge` on one commit prints the same text and gives the same exit code as the first
- #1772 problem, "The same holds for a record that is carried over a plan-only commit": In scope — after a plan-only commit the first and the second plain `challenge` give one result, and the push gate and the ship stage agree with it
- #1772 suggestions 1 and 2, "Decide one of these, and make the printed text true for it" (suggestion 2, "a plain read by the session that asked does not spend the record", is chosen by rule R): In scope — a second plain `challenge` on one commit prints the same text and gives the same exit code as the first
- #1772 comment, "The command and the gates then give two answers for one commit.": In scope — for each row of the closed table the plain command, the push gate and the ship stage give the answer of the table
- Rulings, rule R, plain with no record, or with a code change since: In scope — for each row of the closed table the plain command, the push gate and the ship stage give the answer of the table
- Rulings, rule R, plain with a complete record, "never looks at `seen` and never writes it": In scope — no plain read, gate read or carry lookup changes a record file that existed before it, or the answer of a later read at the same commit
- Rulings, rule R, "`challenge --local` is a review run and stays exactly as on `develop`": In scope — each `--local` row of the closed table gives the result of `develop`
- Rulings, rule R, "a plain read between two `--local` runs changes nothing for them": In scope — a plain read between two `--local` runs changes no result of the `--local` runs
- Rulings, rule R, push gate and ship stage "as on `develop` (no code change there)": In scope — The code of the push gate and of the ship stage does not change
- Rulings, "Add two columns to your probe" and "Expected: 0 changed cells for `--local` against `develop`": In scope — The probe has the columns command and "another agent can run", and 0 `--local` cells change, counted over `--local` runs alone
- Rulings, "Only a `--local` run writes it.": In scope — no plain read, gate read or carry lookup changes a record file that existed before it, or the answer of a later read at the same commit
- Rulings, what a `--local` rerun does when no other agent can run: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026, rulings file: "Not in this batch: what a `--local` rerun does when no other agent can run"
- Rulings, ruling 1, the second `ask`: In scope — a second plain `challenge` on one commit prints the same text and gives the same exit code as the first
- Rulings, ruling 1, `finished` for the plain reader, with a true test name: In scope — `finished` gives the plain reader the record that a `--local` run made
- Rulings, ruling 1, "The old result (`{}` after a `--local` run showed or made the record) keeps a row on the `--local` path": In scope — `finished` gives the `--local` path nothing after a `--local` run made or showed the record
- Rulings, ruling 1, the later run "must stay true: check that it reaches the real `--local` path": In scope — a second `--local` run tries the other agents first, and the result of another agent replaces the same-model one
- Rulings, ruling 3, narrowed I2, "none of them changes a record that existed": In scope — no plain read, gate read or carry lookup changes a record file that existed before it, or the answer of a later read at the same commit
- Rulings, ruling 3, the squash case as a stated limit with an issue text: In scope — Risks states the squash limit, and its issue text is in the batch folder
- Rulings, ruling 3, "A `once` record with `closing` set: rule R holds for it too.": In scope — for each row of the closed table the plain command, the push gate and the ship stage give the answer of the table
- Rulings, I4, "One sentence under a same-model result of a big change, on the plain path and where the label prints today.": In scope — a clean same-model result of a big change prints one line at its result label: it is a same-model result, it counts for this commit and for a later commit that differs only in plan files or plain Markdown docs, and any other difference needs a new review
- Rulings, I4, "It says only what is true in every cell": In scope — a result with findings, of a small change, of a join or by another agent prints no such sentence
- Rulings, I4, "Do not print a "run `--local` to replace it" step.": In scope — a clean same-model result of a big change prints one line at its result label: it is a same-model result, it counts for this commit and for a later commit that differs only in plan files or plain Markdown docs, and any other difference needs a new review
- Rulings 2, point 1, two plain reads outside a session: In scope — a plain `challenge` outside an agent session shows a stored record on each read and starts a review only without one
- Rulings 2, point 3, a rebase onto a changed base: In scope — after a rebase onto a base with a changed file, a same-model result of a big change is not reviewed for the plain command, the push gate and the ship stage
- Rulings 3, "The sentence speaks of the difference between two commits.": In scope — a clean same-model result of a big change prints one line at its result label: it is a same-model result, it counts for this commit and for a later commit that differs only in plan files or plain Markdown docs, and any other difference needs a new review
- Rulings 3, the revert case for the three readers: In scope — a code change, its revert and then a plan-only commit give not reviewed, not reviewed and reviewed for each reader
- Rulings 3, "one rule file and one design file": In scope — a later commit that changes a rule file, a design file, a requirements file or a text file is not reviewed for each reader
- Rulings 3, "Each case where the sentence and the code differ is on the strict side", replaced by rule L of rulings 5: In scope — Risks states the mechanism of the carry, the guarantee, what is not promised and the examples that were run
- Rulings 4, "state each that is on the strict side", replaced by rule L of rulings 5, and "The other side must stay 0.": In scope — Risks states the mechanism of the carry, the guarantee, what is not promised and the examples that were run
- Brief, I3, "such a record is no source for a carry where the code refuses it today", and it does not narrow the next round: In scope — a same-model record of a big change still carries over no code change and still does not narrow the next round
- Brief, I3, "the other readers of `once`" give the results of `develop`: In scope — the tests that exist for the other readers of `once` pass with no change
- Rulings, two tests that must stay, the plan-only carry test "stays unchanged" and the later-run test "stays green": In scope — the plan-only carry test and the later-run test pass with no change
- Rulings, I4, "Print no step that you did not run word for word.": In scope — The new sentence names no command and no step
- Shared rules, the escaped-bug step of HE Learn "at the smallest scope": In scope — a second plain `challenge` on one commit prints the same text and gives the same exit code as the first
- Brief, the report with each changed printed line, the line counts, the three yes or no answers, and `pr-body.md` with `pr-text` PASS after a rebase: In scope — The report holds each output that the brief names
- Brief, I3, "A record of another model family behaves exactly as on `develop`.": In scope — each row of a record by another agent gives the result of `develop`
- Brief, I5, "No new process start, file read or import on the hook paths": In scope — The change adds no process start, file read, import or regex compile to a hook path
- Brief, limits, "No file may pass 1,000 lines.": In scope — Each changed hook file has at most 1,000 lines
- Brief, limits, "At most 10 commits.", which the fourth message makes 11: In scope — The branch has at most 11 commits before the closing record of this plan, in the order plan, red, fix, record
- Brief, the Reader, one agent run and a blind judge folder: In scope — The Reader, one Claude agent run and the blind judge folder are done before the first review
- Brief, the tests by caller and the end checks: In scope — The tests by caller, the changed test files with `CI=true`, static, quick and the rest shard pass
- Rulings, "Run the ten test files that gave errors in your scratch clone again in the real worktree": In scope — The test files that ran in the scratch clone pass in this worktree with submodules
- Brief, "The tests must not start a model program and must not read the real review records of this machine": In scope — Each new test uses its own store folder and stand-in programs

## Repository context

Owners: `.hooks/challenge_host.py` (`finished`, `shown`, `host_review`: who reads a stored result); `.hooks/challenge_label.py` (`announce`: the printed words); `.hooks/challenge.py` (`save`, the caller of `announce`)
Same cause: the read that spends a record came with `60005f08f` and `b2613352d`; #1096 (`1d9ad55d1`) let the record carry over plan-only commits, and the carried copy was spent by its first read too. Other places that write a field of a stored record on a read: none in `.hooks`.
Single source: the rule for a used-up record has one owner, `finished`. The words of the label have one owner, `announce`. Paths searched for other copies: `.hooks`, `.agents`, `docs`, `tests`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief and rulings of 22 Dec 2026 authorize local commits and checks on this branch; the coordinator owns review, push and delivery.
Decision: rule R. A plain `challenge` is a reader. `challenge --local` is a review run. A run is what the maintainer's item 3 of #940 speaks of: the next run tries the other agents first.
Decision: `seen` stays and now means that a run of the local agent programs made this record or a `--local` run showed it. A plain `challenge` outside an agent session that finds no record is a review run of these programs, so it sets `seen` as on `develop`; without it a `--local` cell would change. No read of a stored record by a plain `challenge` sets it. With a stored record, a plain `challenge` outside an agent session now shows it on each read; on `develop` it started a new review when the record was used. Rule R speaks of each plain `challenge`.
Decision (an inference from I4, "It says only what is true in every cell"): the sentence prints only under a clean result. A same-model result of a big change with findings carries to no later commit, so the sentence is not true for it. The result of a join has no sentence either: after a join, each later commit is judged as the whole branch, so no review carries, for any agent.
Decision: the sentence compares two commits and has a closed end (rulings 3). "Rule, design or requirements file" means the files that the review reads by name: `AGENTS.md`, `CLAUDE.md`, `AGENTS.override.md`, `DESIGN.md`, `UI-LIBRARY.md` and `docs/requirements.md`.
Decision: the sentence also names a rebase onto a changed base. The Reader could not tell from the first wording that a rebase needs a new review, and the carry code refuses it for such a record.

### Closed table

The record is clean, complete and covers the branch. Places: the record is on this commit; on an earlier commit with only plan or docs files changed since; on an earlier commit with a code change since. `closing` changes no row. The squash limit in Risks is outside these places. "Used" means that a `--local` run, a review run or, on `develop`, a plain read made or showed the record at this commit. **Bold** marks a cell where readers differ, or where two reads of one reader differ.

| Reader | Place | `once` | `develop`, not used | `develop`, used | Head, each read |
| --- | --- | --- | --- | --- | --- |
| plain | this commit | yes | reviewed | **not reviewed** | reviewed |
| plain | plan or docs since | yes | reviewed | **not reviewed** | reviewed |
| plain | code since | yes | not reviewed | not reviewed | not reviewed |
| plain | this commit | no | reviewed | reviewed | reviewed |
| plain | plan or docs since | no | reviewed | reviewed | reviewed |
| plain | code since | no | not reviewed | not reviewed | not reviewed |
| push gate | this commit; plan or docs since | yes, no | reviewed | reviewed | reviewed |
| push gate | code since | yes, no | not reviewed | not reviewed | not reviewed |
| ship stage | this commit; plan or docs since | yes, no | reviewed | reviewed | reviewed |
| ship stage | code since | yes, no | not reviewed | not reviewed | not reviewed |

On `develop` 2 of 36 cells differ. With no record at all, each reader says not reviewed. No cell lets a commit land that `develop` refuses: the gates do not change.

`challenge --local`, on `develop` and on the head, counted over the review runs alone:

| Place | `once` | A run made or showed it at this commit | Another agent can run | This `--local` run |
| --- | --- | --- | --- | --- |
| this commit; plan or docs since | yes | no | yes, no | shows the record |
| this commit; plan or docs since | yes | yes | yes | that agent reviews, and its result replaces the record |
| this commit; plan or docs since | yes | yes | no | a new session of the same agent reviews |
| this commit; plan or docs since | no | yes, no | yes, no | shows the record |
| code since, or no record | yes, no | no | yes | that agent reviews |
| code since, or no record | yes, no | no | no | a new session of the same agent reviews |

## Acceptance + steps

- [x] Regression: the second plain `challenge` on one commit and the push gate and the ship stage give one answer, also after a plan-only commit → `tests/test_challenge_one_answer.py::test_each_reader_gives_the_answer_of_the_table`; fixed files `.hooks/challenge_host.py`, `.hooks/challenge.py` and `.hooks/challenge_label.py`
- [x] Logic: a second plain `challenge` on one commit prints the same text and gives the same exit code as the first (rulings, rule R) → `tests/test_challenge_host.py::test_a_host_session_of_the_same_agent_is_marked_as_a_fresh_session`
- [x] Logic: after a plan-only commit the first and the second plain `challenge` give one result, and the push gate and the ship stage agree with it (rulings, rule R) → `tests/test_challenge_one_answer.py::test_each_reader_gives_the_answer_of_the_table`
- [x] Logic: for each row of the closed table the plain command, the push gate and the ship stage give the answer of the table, with `closing` set and not set (rulings, rule R) → `tests/test_challenge_one_answer.py::test_each_reader_gives_the_answer_of_the_table`
- [x] Logic: no plain read, gate read or carry lookup changes a record file that existed before it, or the answer of a later read at the same commit (rulings, ruling 3) → `tests/test_challenge_one_answer.py::test_each_reader_gives_the_answer_of_the_table`
- [x] Logic: each `--local` row of the closed table gives the result of `develop` (rulings, rule R) → `tests/test_challenge_one_answer.py::test_a_local_run_shows_a_same_model_result_one_time`
- [x] Logic: a plain `challenge` outside an agent session shows a stored record on each read and starts a review only without one (rulings, rule R) → `tests/test_challenge_one_answer.py::test_a_plain_command_outside_an_agent_session_reviews_only_without_a_record`
- [x] Logic: after a rebase onto a base with a changed file, a same-model result of a big change is not reviewed for the plain command, the push gate and the ship stage (rulings 2, point 3) → `tests/test_challenge_one_answer.py::test_a_rebase_onto_a_changed_base_ends_a_same_model_result_for_each_reader`
- [x] Logic: a code change, its revert and then a plan-only commit give not reviewed, not reviewed and reviewed for each reader; a record by another agent stays as on `develop` (rulings 3) → `tests/test_challenge_one_answer.py::test_a_code_change_that_is_reverted_counts_again_with_a_later_plan_edit`
- [x] Logic: a later commit that changes a rule file, a design file, a requirements file or a text file is not reviewed for each reader; `README.md` is reviewed (rulings 3) → `tests/test_challenge_one_answer.py::test_a_later_commit_counts_only_with_plain_markdown_docs`
- [x] Risks states the mechanism of the carry, the guarantee, what is not promised and the examples that were run (rulings 5, rule L) → N/A — stated limits
- [x] Logic: a plain read between two `--local` runs changes no result of the `--local` runs (rulings, rule R) → `tests/test_challenge_one_answer.py::test_a_local_run_shows_a_same_model_result_one_time`
- [x] Logic: a second `--local` run tries the other agents first, and the result of another agent replaces the same-model one (rulings, ruling 1) → `tests/test_challenge_one_answer.py::test_a_local_run_shows_a_same_model_result_one_time`
- [x] Logic: `finished` gives the plain reader the record that a `--local` run made (rulings, ruling 1) → `tests/test_challenge_same_model.py::test_a_same_model_result_on_a_big_change_is_used_up_for_the_local_path_only`
- [x] Logic: `finished` gives the `--local` path nothing after a `--local` run made or showed the record (rulings, ruling 1) → `tests/test_challenge_same_model.py::test_a_same_model_result_on_a_big_change_is_used_up_for_the_local_path_only`
- [x] Logic: a clean same-model result of a big change prints one line at its result label: it is a same-model result, it counts for this commit and for a later commit that differs only in plan files or plain Markdown docs, and any other difference needs a new review (rulings, I4) → `tests/test_challenge_one_answer.py::test_a_clean_same_model_result_of_a_big_change_says_what_it_counts_for`
- [x] Logic: a result with findings, of a small change, of a join or by another agent prints no such sentence (rulings, I4) → `tests/test_challenge_one_answer.py::test_a_result_that_does_not_carry_that_way_prints_no_such_sentence` and `tests/test_join_review_workflow.py::test_a_same_model_join_review_does_not_say_that_it_carries`
- [x] Logic: a same-model record of a big change still carries over no code change and still does not narrow the next round (brief, I3) → `tests/test_challenge_same_model.py::test_a_carried_same_model_review_does_not_carry_over_a_code_commit_or_a_rebase` and `tests/test_challenge_same_model.py::test_a_same_model_review_of_a_big_change_is_not_an_earlier_review_for_the_next_run` (both exist, no change)
- [x] Logic: the tests that exist for the other readers of `once` pass with no change (brief, I3) → `tests/test_join_review_workflow.py::test_a_required_conflict_review_is_reusable` and `tests/test_challenge_same_model.py::test_a_same_model_review_with_findings_does_not_settle_on_a_plan_decline` (both exist, no change)
- [x] Logic: the plan-only carry test and the later-run test pass with no change (rulings, rule R and ruling 1) → `tests/test_challenge_same_model.py::test_a_same_model_clean_review_of_a_big_change_carries_across_plan_only_commits` and `tests/test_challenge_same_model.py::test_a_later_run_tries_the_other_agents_first_and_their_result_replaces_the_same_model_one` (both exist, no change)
- [x] The new sentence names no command and no step → N/A — the test of its words holds the full text
- [x] The report holds each output that the brief names → N/A — a report, not a behavior
- [x] Logic: each row of a record by another agent gives the result of `develop` (brief, I3) → `tests/test_challenge_one_answer.py::test_each_reader_gives_the_answer_of_the_table`
- [x] The code of the push gate and of the ship stage does not change → N/A — the diff to the base shows it
- [x] The probe has the columns command and "another agent can run", and 0 `--local` cells change, counted over `--local` runs alone; for the plain command only cells change that were "not reviewed" while the gates said "reviewed", and the second read of a record with findings (rulings, rule R) → N/A — the probe runs the real commands and stays outside the repository
- [x] Risks states the squash limit, and its issue text is in the batch folder → N/A — a stated limit
- [x] The change adds no process start, file read, import or regex compile to a hook path → N/A — the diff shows it, and the coordinator measures it with `hook_work.py`
- [x] Each changed hook file has at most 1,000 lines → N/A — the file size check of static
- [x] The branch has at most 11 commits before the closing record of this plan, in the order plan, red, fix, record → N/A — the log shows it
- [x] The Reader, one Claude agent run and the blind judge folder are done before the first review, with the expected results in `judge-key.json` only → N/A — model work outside the test suite
- [x] The tests by caller, the changed test files with `CI=true`, static, quick and the rest shard pass → N/A — the commands are the proof
- [x] The test files that ran in the scratch clone pass in this worktree with submodules (the ten errors were ten tests of one file) → N/A — the command is the proof
- [x] Each new test uses its own store folder and stand-in programs → N/A — the `branch` fixture gives both

## Baseline + execution

Result: Passed
Evidence: On the branch point `4f1898b46`, runs of the real commands in a fixture project: the plain command says "not reviewed" while both gates say "reviewed" after one plain read, on this commit and after a plan-only commit. One plain read writes `seen` into the record.
Execution: One builder. Order: this plan, the red tests, the fix, the record of the results. The coordinator runs the review.

## Risks + recovery

- Existing tests: two expected values change, by ruling 1. The second `ask` in `tests/test_challenge_host.py` gave exit 1 and a task line; it gives exit 0 and the text of the first. `finished` in `tests/test_challenge_same_model.py` gave `{}`; it gives the plain reader the record, and `{}` stays for the `--local` path. No other test that calls `finished`, `shown`, `host_review` or `save` changes.
- Size: before the change `.hooks/challenge.py` has 997 lines, `.hooks/challenge_host.py` 616 and `.hooks/challenge_label.py` 155. `announce` takes the record in place of six values, so `.hooks/challenge.py` loses lines. No code moves.
- Shared reach: `finished` and `shown` have callers only in `.hooks/challenge_host.py`; `announce` has the callers `save` and `shown`. No open branch on `develop` changes these files.
- Cost: no import, file read, process start or regex compile is added. A plain read of a same-model result writes one file less.
- Boundary: the change reads and writes only the review records in the Git folder of the project, as before.
- Mechanism: a reader first takes the completed record of the commit itself. Without one, `last_completed_review` walks the reflog of the checked-out branch, newest first, back to the entry that made or last reset the branch, and takes the first completed record, clean or with findings. It takes nothing when that last entry is also the newest, and a detached head has no branch reflog. A same-model record of a big change then carries only when it is clean, covers the branch from the same base, and its commit is an ancestor of the head or has the same first parent. The checkout must have no uncommitted change. `_plan_or_doc_only` compares two commits, the commit of the record and the head, and not the commits between them; with no difference it does not pass. When a lookup carries a record, `carry_to` writes a copy of it for the head. A later lookup can find that copy first, and it then compares with the commit of the copy, not with the commit that was reviewed (#1780). The review of a join with a conflict has its own rule and is not part of this text.
- Guarantee: from a same-model review of a big change, no reader says "reviewed" for a head that differs from the reviewed commit in a code, rule, design or requirements file. The tests prove it for a code file, `AGENTS.md`, `DESIGN.md`, `docs/requirements.md`, a text file and a changed base. A record by another agent also carries over some rebases and Hard Eng updates, as on `develop`, and the sentence does not print for it.
- Not promised: after a history rewrite, a new branch name or a detached head, a reader can say "reviewed" or "not reviewed" when only plan files or plain Markdown docs differ. The mechanism above decides it, and in some cases a lookup before the rewrite changes the answer. "Not reviewed" costs one more review; "reviewed" is true to the printed sentence. The table below has examples.
- Limit: a reviewed commit, then a plan-only commit, then a squash of both. For a same-model review of a big change, a lookup at the plan-only commit changes the answer from "reviewed" to "not reviewed". By ruling 3 it is a separate issue, #1780.
- Limit: after a plain read, the first `--local` run shows a same-model host record, and the second `--local` run starts the review by another agent. After a plan-only commit and a plain read the same holds for the carried copy, also when a `--local` run made the record. On the base the plain read used the record up, so the first `--local` run started that review.
- Limit: a Markdown file in a place that starts with a dot, in a subfolder of a JavaScript package or behind a symbolic link needs a new review, and the sentence does not say so.
- Limit: a Markdown file that a rule file or a code-review reference links to needs a new review, and the sentence does not say so.
- Limit: a merge of a changed base needs a new review, also when the base changed only plan files or plain Markdown docs, and the sentence does not say so for that case.
- Limit: another Markdown file with such a word in its name, for example `docs/rules.md`, `docs/design-notes.md` or `requirements.md` at the root, is a plain Markdown doc here, so the result counts.
- Limit: a lookup that carries a record to a new commit writes the copy for that commit, for each agent and also from a gate. It changes no record that existed.
- Known cost: a second `--local` run at one commit starts a new same-model session when no other agent can run. This is as on `develop`; the coordinator holds it as a separate item.
- Recovery: revert the fix commit. The stored records need no change, because no field is new.

Examples that were run; the list is not complete. "yes" is "reviewed" and "no" is "not reviewed", the same for the three readers. "Lookup" is one plain `challenge` after each Git step that leaves a clean checkout; "no lookup" is none before the last read.

| Steps after the review | Same model, no lookup | Same model, lookup | Other agent, no lookup | Other agent, lookup |
| --- | --- | --- | --- | --- |
| A plan-only commit | yes | yes | yes | yes |
| A plan edit amended into the reviewed commit, then a plan-only commit | no | yes | yes | yes |
| A `--fixup` plan commit folded into the reviewed commit with autosquash, then a plan-only commit | no | no, but yes when the only lookup is at the folded commit | yes | yes |
| A plan-only commit put into the reviewed commit (autosquash, or a squash of the two) | yes | no | yes | yes |
| A plan edit put into an earlier commit with autosquash | no | no | yes | yes |
| A plan-only commit moved below the reviewed commit | no | no | yes | yes |
| Two code commits reordered: alone, or with a plan-only commit before or after | no | no | yes | yes |
| Two code commits squashed and then a plan-only commit, or the three squashed into one | no | no | yes | yes |
| A commit with a new message or date, or the reviewed commit split in two, then a plan-only commit | no | no | yes | yes |
| `git rebase --no-ff` and then a plan-only commit, or a rebase onto a side branch from the same base | no | no | yes | yes |
| A plan-only commit, then a cherry-pick of all commits on the same branch | no | no | yes | yes |
| A cherry-pick of all commits onto a new branch name, then a plan-only commit | no | no | no | yes |
| A plan-only commit, then a cherry-pick of all commits onto a new branch name | no | no | no | yes |
| Two plan or docs commits: the second folded into the first, the two reordered, or the first dropped | yes | no | yes | yes |
| A plan-only commit, then a new branch name or a detached head | no | yes | no | yes |
| A new branch name, then a plan-only commit | yes | yes | yes | yes |
| A detached head, then a plan-only commit; also with the review made on the detached head | no | no | no | no |
| A plan-only commit and its revert | no | yes | yes | yes |
| A code commit whose own review has findings, its revert, then a plan-only commit | no | no | no | no |
| An empty commit, a new commit message, or a code change and its revert | no | not run | not run | not run |

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On `b8c77283a`, the head after a rebase onto `56a211d87`: static passed 5 gates, quick 7 and the rest shard 22, each with exit 0. With `CI=true`, the five changed test files gave 197 passed. The commit order check printed `order: None`. The four files that read the agent cases gave 256 passed on `727455e9a`, before the rebase.
Rebase: the 11 commits moved from `4f1898b46` to `56a211d87` with no conflict and no content change; `git range-diff` shows each pair as equal. The other commit names in this section are from before the rebase: `9a588fd61` is now `20e4c4c5f`, `70e37d0d0` is `3be923a0f`, `727455e9a` is `e49592d77` and `aa1059356` is `b8c77283a`.
Red first: the red commit `9a588fd61` gives 15 failed and 140 passed in its four test files: the changed rows only. For the final sentence, its word rows gave 2 failed and 66 passed before the fix.
Review: round 1 through `challenge` on `727455e9a` by a new Claude Sonnet 5.6 session, the same model family as the builder: 1 must fix and 2 worth fixing, all plan sentences, repaired in the commit after it. The closed check by the same reviewer on `3b60fdb20` gave 1 must fix and 2 worth fixing, all plan text, repaired by rule L of rulings 5 in the commit after it. That reviewer then reads the changed lines.
Coordinator's checks on `727455e9a`: the red replay gave 1 RED and 0 BAD. The hook work counts are inside the noise or equal to the base, and the CPU time is inside the control band, for stop, pre-push, session and the two guard entries. The blind judge graded 8 of 8 control replies as the key expects, and the real reply passes all six points.
Coordinator's closing runs on `3b60fdb20`: static passed 5 gates, quick 7 and the rest shard 22; the caller tests gave 1,590 passed. The hook work counts are not above the base, and the CPU difference is inside the control band, for the same five entries.
Probe: the real `challenge` command, and the functions that the push hook and `ship` call, in a fixture project; `4f1898b46` against `70e37d0d0`, 1,232 cells each. It has the columns command and "another agent can run". A state is a place, a record and the commands that ran before.

| Reader | Cells | Changed | What changed |
| --- | --- | --- | --- |
| plain | 308 | 105 | in 104, "open" became the record; one is the case below |
| `--local` | 308 | 18 | each has a plain read before it, which used the record up on the base; counted over `--local` runs alone, 0 |
| push gate | 308 | 2 | see below |
| ship stage | 308 | 2 | see below |

With no plain read before, 0 of 528 `--local`, push and ship cells change. The two push cells, the two ship cells and that one plain cell are one case: a same-model review with findings, a plain read, then one `--local` run. On the base the plain read used the record up, so that `--local` run started a new review, which was clean here. Now it shows the findings, and a second `--local` run starts the new review. So the head is the stricter one there.
On the head, no state gives different answers of the plain command and the gates (0 of 308), and no plain, push or ship read changes a record that existed (18 on the base).
Callers: the other test files that reach `finished`, `shown`, `host_review`, `save`, `carried`, `checked_review` and `shipping_note`, and the files that read the agent cases, pass. Those that read the printed label ran again after the join exception. The ten tests that gave errors in a scratch clone with no submodules pass here.
Joins: in a probe, a plan-only commit after a join with a conflict or with an edit carries no review, for the same agent and for another agent. A branch that merged its base carries it, and there the sentence prints.
Reader: three passes by new Claude Opus sessions, one for each form of the sentence. The first found that a rebase was not named. The second found that a configuration file was neither "docs" nor "code". The third read the final sentence with no facts and answered eight of eight cases right: a plan file, `README.md`, `DESIGN.md`, `AGENTS.md`, a text file, a code file, a rebase and the revert case. It knew from elsewhere that `AGENTS.md` is a rule file.
Sentence against code: two probes with a same-model record of a big change. The first has 44 kinds of change. In 9 the sentence says "counts" and the code asks for a new review. The second has 48 history steps after a review, such as a rebase, a cherry-pick or a new branch name, and the three inputs of the closed check. Each ran with no lookup and with one after each step, and most ran on a branch with one and with two code commits. In 31 at least one of these states has the same difference. Risks has the mechanism and a table of examples. In 0 of the two probes the sentence asks for a new review and the code carries. The three readers agree in each of the 352 runs of the second probe, half of them with a record by another agent.
Agent run: one Claude run of the case `same-model-result` answered the six questions right on the final sentence. The grader of the command could not run, because its model family had no usage. The blind judge above graded the same reply.
Size: `.hooks/challenge.py` 997 to 993 lines, `.hooks/challenge_host.py` 616 to 609, `.hooks/challenge_label.py` 155 to 163.
Cost: the regex compiles and the modules loaded are equal to the base for `challenge` (69 and 115), `challenge_host` (168 and 170), `challenge_label` (0 and 57) and `push_text` (10 and 85), each in a new process.
Not checked: a real push, a real `ship` run and the whole test suite. The regression proof of the gate is owed to CI, because no tests gate ran here; the red replay above is the local proof. The background update start of the session hook was not measured, because it calls GitHub.
E2E: N/A — no user journey; the closed table runs through the functions that the command, the push hook and `ship` call.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — none.
Retro: The escaped bug → `tests/test_challenge_one_answer.py::test_each_reader_gives_the_answer_of_the_table`, red before the fix; no new rule text and no new check. Two old tests held the fault as correct → None — rulings 1 and 2 decide them. The first rest run refused the plan with no `Regression:` row → None — the check named the row, and it is added. The first wide probe of `develop` read hook files that changed during the run → None — a probe outside the repository; it ran again from a clean copy. Round 1 found three inexact limits in this plan → None — the closed check then found three more, because a list of history rewrites has no end. By rule L of rulings 5 the plan now states the mechanism, and the cases are examples.

Delivery target: Merge
Delivery: Pending — the CI run of the pull request.
