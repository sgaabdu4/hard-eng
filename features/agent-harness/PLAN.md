# Agent harness cost faults: a same-model review carries across plan edits, a cut review diff names its files and needs them read, agent cases prove their reads and skip repeat runs

Status: Draft

## Outcome + scope

Agents spend fewer model rounds where code can decide: a clean same-model review of a big change carries across plan/docs-only commits, also when a plan edit is folded into the reviewed commit, and never across a Hard Eng update; a review prompt whose diff is cut names every file it cuts or leaves out, and a clean review of it counts only with the line that says it read each one; an agent case run lists the rule files its tool results returned, and a rule-text case fails a run that never read its rule file; the agent case runner starts no client that `challenge` saw at its usage limit and does not run a case again on the same clean tree with the same settings. Non-goals: rule text, the two issues the coordinator moved off this branch, and every #1135 row outside row 8 and the rows develop already settled.
Journeys: N/A — no user-facing journey; Hard Eng's review records and its own agent case runner change.

## Sources + coverage

Sources: the coordinator's task brief in this session, read in full; the common builder brief `builder-brief-common-1212.md`, read in full; issue #1096 with its comment, read in full; issue #1135, read in full; issue #1055 and the first point of its first comment, read in full; issue #1056 with its comment, read in full; the coordinator's decisions of 12 Dec 2026 after the second reader, read in full
Reviewer: Pending — the coordinator starts the second reader on this plan's first commit
Deliverables: None

- #1096, a clean same-model review of a big change carries across plan/docs-only commits with no model run: In scope — A clean same-model review of a big change carries across plan/docs-only commits, and no reviewer runs
- #1096 test 1, a plan-only commit after a same-model clean review passes with "carried ... across plan/docs-only commits": In scope — A clean same-model review of a big change carries across plan/docs-only commits, and no reviewer runs
- #1096 test 2, a one-line code commit still needs a review: In scope — A carried same-model review does not carry over a code commit or a rebase
- #1096 test 3, a rebase with the same patches still needs a review: In scope — A carried same-model review does not carry over a code commit or a rebase
- #1096 comment, a same-model round that ended with findings does not carry across a plan amend: In scope — A same-model review with findings does not settle on a plan decline
- #1096, a same-model review keeps from carrying across a Hard Eng update: In scope — A same-model review does not carry across a Hard Eng update
- #1135 rows 1 to 7, plan checks: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the task brief says "Leave rows in look, capture, plan checks or the coordinator to their owners and list them in your report."
- #1135 row 8, a cut review diff names each file it leaves out: In scope — A cut review diff names each file it cuts or leaves out
- #1135 row 8, the cut note names every cut file, with no cap: In scope — The cut note of a change with many files names every cut file
- #1135 row 8, a clean verdict counts only when the review covers each cut file: In scope — A clean review of a cut diff counts only with the line that says it read each cut file
- #1135 row 8, the checked or not checked mark of each file and the record of files not checked: In scope — A clean review of a cut diff counts only with the line that says it read each cut file; without it the run is not done
- #1135 row 8, the split by commit range: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "Fix row 8 for real with the smallest deterministic change: the cut note names every cut file, with no cap. A clean verdict counts only when the review covers each cut file"; a split adds a second review mode, and the read line already makes each cut file count
- #1135 row 9, the rule findings that a change fixes go into the review brief: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "for #1135, this branch covers row 8 and the rows already settled by develop (#1066, #1093, #940 evidence)"
- #1135 rows 10 to 13, look, capture and UI rules: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the task brief says "Leave rows in look, capture, plan checks or the coordinator to their owners and list them in your report."
- #1135 rows 14 to 17, the test gate and `check`: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the task brief says "fix only the rows still open that sit in review, challenge or agent-case code"
- #1135 rows 18 to 21, coordinators, workers and PR create: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the task brief says "Leave rows in look, capture, plan checks or the coordinator to their owners and list them in your report."
- #1135 row 22, local and CI findings differ: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the task brief says "fix only the rows still open that sit in review, challenge or agent-case code"
- #1135 evidence for #1096 and #1101, a plan-only change folded into the reviewed commit does not carry: In scope — A plan edit folded into the reviewed commit carries its clean review
- #1135 evidence for #1066, the hand-in command first: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the Stop hook holds a reviewer that took a task until it hands in (develop 43007eb4d), so the row's cost is closed
- #1135 evidence for #940, refuse a hand-in whose Not checked list names changed files: In scope — A host hand-in of a cut diff needs the line that it read each cut file
- #1135 evidence for #1093, an open round after a rebase: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); #1093 is closed, and a closing round needs every changed code file to be one it cited (develop 0e2812e1d)
- #1135 evidence for the other 29 issues (plan checks, look, capture, gates, CI, update, coordinators): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the task brief says "Leave rows in look, capture, plan checks or the coordinator to their owners and list them in your report."
- #1055 part 1, the runner records the rule files the agent read: In scope — A run lists a rule file only when its tool results returned whole lines
- #1055 part 1, a rule-text case passes only when it read the file, on by default: In scope — A rule-text case fails a run that never read its rule file
- #1055 part 3, a case where the agent never opens the file fails: In scope — A rule-text case fails a run that never read its rule file
- #1055 comment point 1, a case counts only if the agent read the rule: In scope — A rule-text case fails a run that never read its rule file
- #1055 part 2, a text check refuses new rule lines longer than the agent search cut: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "take #1055 points 2 and 3 out of Sources and use 'Refs #1055'"; the check belongs to the rule text checks, and this branch changes no rule text or text check
- #1055 comment point 2, a subagent case that proves the subagent read the rule: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "take #1055 points 2 and 3 out of Sources and use 'Refs #1055'"; no case starts a subagent today, so the read check has no subagent transcript to read
- #1055 comment point 3, a prune threshold in `--compare`: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "take #1055 points 2 and 3 out of Sources and use 'Refs #1055'"; the runner has no `--compare` option to hold a threshold
- #1055 comment point 3, a judge from the other client: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "Judge from the other client: build it if small; else take #1055 points 2 and 3 out of Sources and use 'Refs #1055'"; the judge runs on the case's client with that client's model and calibration, so the other client needs its own sign-in check, model and calibration, which is not small
- #1056 part 1, the runner reads the challenge quota record before it starts a case: In scope — A client that challenge saw at its usage limit is not started
- First review, the quota read shares `challenge`'s record reader: In scope — the runner reads the record with `challenge.delayed_reviewers`
- #1056 part 2, a repeated case row reuses the earlier run and says "same run as", unless two samples are asked for: In scope — A case that ran on the same clean tree is not run again
- Coordinator, hook files: In scope — hook_work on an installed project shows head at or under base for each entry

## Repository context

Owners: `.hooks/challenge_carry.py` (`last_completed_review`, `carried`, `_carry_clean`, `carry_to`), `.hooks/challenge_host.py` (`finished`, `shown`: a `once` record counts for its run only and is marked `seen`), `.hooks/challenge_bundle.py` (`open_bundle`, `_split_diff_sections`, `_cut_note`), `.hooks/challenge.py` (`review`) and `.hooks/challenge_host.py` (`task`, `answer`): both review paths read the verdict with one helper, `challenge_bundle.verdict_of`; `tests/agent_checks.py` (`Case`, `execute`, `main`), `tests/agent_actions.py` (`returned_text`, `read_reference`, `rule_lines`), `.hooks/challenge.py` (`delay_path`, `DELAY_SECONDS`, `program_identity`: the reviewer delay record).
Same cause: #940 made a same-model review of a big change count for its run only, and `last_completed_review` dropped such a record for every carry; this change opens only the plan/docs-only carry. #1101 added the equal-tree carry for a history rewrite; a folded plan edit changes the tree, and the plan-only carry asked for an ancestor, so neither carried. Other carries (`clean_start`, `challenge_tree.equal_tree_review`, `earlier_reviews`, `covered_point`) still skip a `once` record, searched by `once` in `.hooks/`.
Single source: the plan/docs-only test is `_plan_or_doc_only`, reused for the folded and the same-model carry; the results.json key, reuse and report have one owner, the new `tests/agent_results.py`, and `agent_checks.main` calls it; the rule-file read test reuses `returned_text`; the quota record is read with `challenge.delay_path`, `DELAY_SECONDS` and `program_identity`. Searched `tests/` and `.hooks/` for other readers of `reviewer-delays.json` and of results.json: none.

## Decisions + authorization

Blockers: Second reader — the coordinator starts it on this plan's first commit; its findings come back to this builder
Handoff: Clarification
Authority: Autonomous — the coordinator's task brief: "agent harness cost faults on one new branch fix/agent-harness from origin/develop" and "Do not overengineer: the smallest change that removes the cost."

## Acceptance + steps

- [x] Regression: A clean same-model review of a big change carries across plan/docs-only commits, and no reviewer runs; a second plan commit carries from the first; the ship note and the push check's review test pass, also when the ship note asks first → `tests/test_challenge_same_model.py::test_a_same_model_clean_review_of_a_big_change_carries_across_plan_only_commits` (fails before the fix in `.hooks/challenge_carry.py`)
- [x] Regression: A carried same-model review does not carry over a code commit or a rebase → `tests/test_challenge_same_model.py::test_a_carried_same_model_review_does_not_carry_over_a_code_commit_or_a_rebase` (fails before the fix in `.hooks/challenge_carry.py`)
- [x] Logic: A same-model review does not carry to a rewritten history with a plan edit, such as a squash; a plan edit folded into the reviewed commit carries it → `tests/test_challenge_same_model.py::test_a_same_model_review_does_not_carry_to_a_rewritten_history_with_a_plan_edit` (a guard on this branch's own carry; it failed on the code before its fix)
- [x] Logic: A same-model review with findings does not settle on a plan decline → `tests/test_challenge_same_model.py::test_a_same_model_review_with_findings_does_not_settle_on_a_plan_decline`
- [x] Regression: A plan edit folded into the reviewed commit carries its clean review; a code edit folded in does not → `tests/test_challenge_carry.py::test_a_plan_edit_folded_into_the_reviewed_commit_carries_its_clean_review` (fails before the fix in `.hooks/challenge_carry.py`)
- [x] Logic: A cut review diff names each file it cuts or leaves out, and no file that it shows whole, also under Git's no-prefix setting; the instruction to read them sits in the trusted prompt, outside the data block → `tests/test_challenge_rules.py::test_the_cut_note_names_each_file_the_diff_cuts_or_leaves_out`
- [x] Logic: The cut note of a change with many files names every cut file, with no cap, and the prompt stays under its limit → `tests/test_challenge_rules.py::test_the_cut_note_of_a_change_with_many_files_names_every_cut_file`
- [x] Logic: A clean review of a cut diff counts only with the line that says it read each cut file; without it the run is not done, and a review with findings counts as before → `tests/test_challenge_rules.py::test_a_clean_review_of_a_cut_diff_counts_only_when_it_says_it_read_each_cut_file`
- [x] Logic: A host hand-in of a cut diff needs the line that it read each cut file; a clean answer without it is refused and can be handed in again → `tests/test_challenge_rules.py::test_a_host_hand_in_of_a_cut_diff_needs_the_line_that_it_read_each_cut_file`
- [x] Logic: A same-model review does not carry across a Hard Eng update; a review by another model at the same commit does → `tests/test_challenge_same_model.py::test_a_same_model_review_does_not_carry_across_a_hard_eng_update`
- [x] Logic: A run lists a rule file only when its tool results returned whole lines; a line cut by a tool, or an `ls` of the file, does not count → `tests/test_agent_results.py::test_a_run_lists_a_rule_file_only_when_its_tool_results_returned_whole_lines`
- [x] Logic: A Claude Read of a skill reference and a Claude skill load list their files; a Claude Read of only a skill's title does not → `tests/test_agent_results.py::test_a_claude_read_and_skill_load_list_their_rule_files`
- [x] Logic: A rule-text case fails a run that never read its rule file, before any grading and with no flag; a rule line cut before its first whole sentence does not count, and one whole sentence of a graded rule line, the whole line or the whole file does → `tests/test_agent_results.py::test_a_rule_text_case_fails_a_run_that_never_read_its_rule_file`
- [x] Logic: A client that challenge saw at its usage limit is not started; an expired record or a live record of another failure starts it; the runner reads the record with `challenge.delayed_reviewers` and the profile that `challenge` records → `tests/test_agent_results.py::test_a_client_that_challenge_saw_at_its_usage_limit_is_not_started`
- [x] Logic: A case that ran on the same clean tree is not run again and prints "same run as"; `--repeat 2` and `--source` run it → `tests/test_agent_results.py::test_a_case_that_ran_on_the_same_clean_tree_is_not_run_again`
- [x] Logic: A later run reuses the newest sample of a case → `tests/test_agent_results.py::test_a_later_run_reuses_the_newest_sample_of_a_case`
- [x] Logic: hook_work on an installed project shows head at or under base for each entry → N/A — a measure; result in Verification

## Baseline + execution

Result: Passed
Evidence: develop CI on the branch point 9932c10d2: Hard Eng https://github.com/sgaabdu4/hard-eng/actions/runs/48973500201 success. A local focused run of the challenge and agent case tests began on that commit but overlapped this branch's first edits, so it is not baseline evidence.
Execution: One builder, this session. Slices: #1096 carry, #1135 row 8 cut note, #1055 reads, #1056 skips. Reviews run through `challenge`.
Review declined: .hooks/challenge_bundle.py:315 a closing round keeps a generic cut note :: a closing round re-checks the last review's points, and its bundle already holds numbered source lines around each cited file:line at the revision
Review declined: .hooks/challenge_bundle.py:183 .hooks/challenge_bundle.py:209 a later plan's summary can be clipped and its diff left out of the cut note :: needs several changed plans past the 6,000-byte summary room; plans are not the code under review, and `challenge` checks plan format elsewhere
Review declined: tests/test_challenge_same_model.py:98 the test does not call the pre-push entry point :: it calls `challenge.shipping_note` and `push_text._has_clean_challenge`, the two review tests that ship and pre-push run; the acceptance line now says so
Review declined: tests/agent_actions.py:176 tests/agent_actions.py:85 `AGENTS.md` and `.claude/rules` are not in the read list :: the client loads those files into every session itself, so no tool read can prove or disprove that the agent saw them
Review declined: tests/agent_checks.py:961 preflight starts the client before the quota check :: preflight asks for the version and sign-in state and starts no model turn, so it spends no tokens
Review declined: tests/agent_results.py:72 a completed but ungraded run is not reused :: a case that needs judgement and runs without `--judge` is blocked by design; a builder reruns it with `--judge`, which changes the key
Review declined: tests/agent_actions.py:176 templates count as read rule files :: the list records which skill files the run read; a template read is a true entry, and a case's rule names the file it needs
Review declined: tests/agent_checks.py:973 an all-reused call still opens an executor with no work :: it starts no thread and no client
Review declined: tests/agent_results.py:88 the `same_run` field repeats the evidence path :: it marks which rows of results.json were reused; `evidence` alone cannot tell a reused row from a fresh one
Review declined: tests/agent_results.py:97 the reasons fallback :: the `isinstance` narrows the row value for the type checker; every row holds a list
Review declined: .hooks/challenge_bundle.py:140 .hooks/challenge.py:104 a tracked path that holds a newline can end the cut note early :: needs a tracked file name with a line break in it, which normal work does not produce

## Risks + recovery

A carry that skips a review that was needed. Recovery: the carry needs a clean round, the same branch point and a plan/docs-only tree difference, the same test that other clean reviews use; a carried same-model record keeps `once`, so a later code commit or rebase needs a new review. A change too big for its review prompt. The cut note has no cap and grows by each cut file's name and two bytes; past the 118,000-byte prompt limit, several thousand cut files with short names, the reviewer reads nothing and the run is not done. Recovery: split the change. A reused agent run that hides a changed result. Recovery: reuse needs the same tested commit on a clean tree and equal settings, client version included; `--repeat` above 1 always runs.

## ux_reference

N/A — Hard Eng internals; no visible UI.

## Verification

Result: Passed
Evidence: On head 1d8d41017 (develop 9ee369adf): the agent case, bundle and doc case tests, 192 passed; the challenge, carry, host, delta and same-model tests, 214 passed. Red runs before each fix: the four #1096 tests and the rewritten-history test failed on the code before their fixes; the cut note test was not run on the code before its fix. Quick check (format, lint, types, annotations, secrets): pass. Semgrep `performance.yaml` on the changed hook files: 0 findings. hook_work against develop on an installed project: pre-push, session and guard "counts head <= base: yes" with CPU inside the control band (session calls +16, noise 360); stop found nothing to check. Reviews through `challenge --local`: round 1 by Codex, 19 points (9 fixed, 10 declined); closing round by Codex, 6 points (5 fixed, 1 declined); round 3 on the final head, clean, by Claude as a same-model closing round, as Codex hit its 1,800 s limit and agy failed. Not checked: the full suite (CI runs it); a real agent case run (no model run was needed to prove the runner logic).
E2E: N/A — no user journey changes.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI call is added; the change removes model runs.
Retro: (1) the Stop hook failed seven times on "plan is Draft": first while the second reader was pending, then while the coordinator's repairs and their tests ran; one cause, code built before Ready → None — the coordinator starts the second reader; the plan's Blockers line names the wait. (2) focused test runs hit their 900 s limit three times on a Mac at load near 400 → None — outside cause; reruns with a 3,600 s limit. (3) the first read check failed 3 of 11 stored good runs, as it asked for a whole 851-character rule line → fixed before the review: one whole sentence counts, and a replay of the stored runs is the proof. (4) 14 review points across two rounds → each fixed with a test or declined above; the carry and cut-note rows hold them.

Delivery target: Merge
Delivery: Pending — required remote proof.
