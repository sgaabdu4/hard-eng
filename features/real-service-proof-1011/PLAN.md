# A Real service Passed line names a run that the session made

Status: Draft

## Outcome + scope

A `Real service: Passed` line that a session adds to a plan must name a run that the agent's own transcript records: a shell command in backticks that a tool call of this session, of one of its subagents or of a cited session ran with no error, or the person's own words in double quotes for a run that the person made by hand. Else the Stop check holds the turn. Non-goals: a new command, a new record file, a network call in any hook, a change to `check`, pre-push or CI, which have no transcript and stay form-only.
Journeys: N/A — Hard Eng has no app screens; the change is in the Stop check of plan lines and its guidance text.

## Sources + coverage

Sources: issue #1011 with its comment of 9 Dec, read in full; the coordinator's brief for #1011 of 12 Dec, read in full; the coordinator's triage note for #1011, read in full
Reviewer: Pending
Deliverables: None

- Issue #1011 problem and reproduction, `Real service: Passed — svc: called create, got 201` with no run passes: In scope — Regression: a `Real service: Passed` line that this session adds and that names no run of this session is held by the Stop check
- Comment item 4, an evidence line names a command that the session ran, read from the transcript that the Stop hook already reads: In scope — A line whose backticked command a shell tool call of this session ran with no error passes; the same command only in an edit, in the agent's message or in a tool result does not
- Comment item 3, an inconclusive run is not a pass: In scope — A run of the cited command that ended with an error does not count: a Codex exit code other than 0, or a Claude Code tool result marked as an error
- Comment item 4, say which hosts the check does not read: In scope — Rule text: HE-REAL-SERVICE-RUN says that the Stop check reads Claude Code and Codex transcripts, and that `check`, pre-push, CI and other hosts read only the form
- Rule HE-REAL-SERVICE-RUN, a run by hand is allowed: In scope — A line that quotes the person's own words from this session or a cited session about a run by hand passes
- Run in another session or a subagent: In scope — A line that cites `(session <id>)` passes when that session's transcript holds the run, and a run in a Claude Code subagent of this session counts
- Coordinator's brief, the smallest proof that reuses an existing run record: In scope — Logic: the check reads only the transcripts that the skip quote check already finds, and writes no record
- Coordinator's brief, no new service calls in hooks: In scope — Logic: the check makes no network call and starts no process beyond the one `git show` that the skip check already makes for a changed plan
- Issue suggestion 3, no hook gets slower: In scope — Logic: Stop hook work reads "counts head <= base: yes"
- Issue suggestions 1 and 2, a fixed command that writes a run record in the shared git folder and a plan check that refuses a `Passed` line with no matching record: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Comment item 1, run records for the browser command, the local stack E2E mode and focused tests: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Comment item 2, a target label that stops a local or stand-in run from passing as the real one: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)

## Repository context

Owners: `.hooks/turn_rules.py` (`plan_problems`, the Stop check of plan lines that a session adds); `.hooks/person_words.py` (the one reader of the agent's transcript: `transcript`, `person_words`, `cited_words`); `.hooks/turn_text.py` (`with_turn_problems`, which hands the readers to the check); `.hooks/plan_runs.py` (`REAL_HELP`, the guidance text of the line); `.agents/skills/he/references/requirements.md` (HE-REAL-SERVICE-RUN).
Same cause: earlier fixes of "a plan line claims what no run shows": `features/real-service-run/PLAN.md` (Decision 4: the check reads form only, no effect on this fault), `features/cited-session-words/PLAN.md` (a skip line quotes words that the transcript holds; helped, and this change reuses it), `.hooks/plan_ci_run.py` (an E2E line that cites a CI run is checked against GitHub; it does not fit, because HE-REAL-SERVICE-RUN keeps the real run out of the test suite and CI). Searched `.hooks` for `Passed —` readers: `plan_runs.run_line` and `plan_runs.real_service` read the form; `ship_actions` reads a put-off skip at delivery. No other place can hold a claimed run.
Single source: the transcript reader → `person_words.py`, extended with the run reader beside `person_words`; the session lookup → `person_words.cited_words`, reused; the quote form → `plan_runs.PERSON_QUOTE`; the line form → `plan_runs.RUN_LINE`.

## Decisions + authorization

Blockers: Reviewer Pending — the coordinator starts the second reader at this plan's first commit, f8a86749c; repair its findings before Ready
Decision: the existing run record is the agent's own transcript. Codex writes one `CommandExecution` item for each command, with `command` and `exit_code`; Claude Code writes a `tool_use` entry with an `input.command` field and a `tool_result` marked `is_error` when the command fails. The Stop check already reads these files for skip quotes.
Decision: a command counts only from a shell tool call's command field (Claude Code `input.command`, Codex `CommandExecution.command`), so the edit that writes the plan line, the agent's message and a tool result do not count. Spaces are folded before the compare.
Decision: the check reads only a `Real service: Passed` line that this session adds, as the skip check does; an unchanged line and a plan with no such line add no work.
Decision: a run by hand passes with the person's words in double quotes, read by the existing quote check, so no new form is needed for it.
Decision: a host whose transcript Hard Eng cannot read is not held, as with skip lines today; the rule text names the covered hosts.
Decision: #1011 stays open (`Refs #1011`), because `check` still passes the reproduction line and the record command of the issue is a Later row.
Handoff: Clarification
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
Hosts: the Stop check runs in Claude Code and Codex; both transcript forms are read.

## Acceptance + steps

- [ ] Regression: a `Real service: Passed` line that this session adds and that names no run of this session is held by the Stop check → `tests/test_turn_text.py::test_a_real_service_passed_line_needs_a_run_in_the_transcript`, red on develop
- [ ] A line whose backticked command a shell tool call of this session ran with no error passes; the same command only in an edit, in the agent's message or in a tool result does not → `tests/test_turn_text.py::test_a_real_service_passed_line_needs_a_run_in_the_transcript`, with a Claude Code and a Codex transcript and one near-miss case for each place
- [ ] A run of the cited command that ended with an error does not count: a Codex exit code other than 0, or a Claude Code tool result marked as an error → `tests/test_turn_text.py::test_a_real_service_passed_line_needs_a_run_in_the_transcript`
- [ ] A line that quotes the person's own words from this session or a cited session about a run by hand passes → `tests/test_turn_text.py::test_a_real_service_passed_line_needs_a_run_in_the_transcript`
- [ ] A line that cites `(session <id>)` passes when that session's transcript holds the run, and a run in a Claude Code subagent of this session counts → `tests/test_turn_text.py::test_a_real_service_passed_line_needs_a_run_in_the_transcript`
- [ ] Rule text: HE-REAL-SERVICE-RUN says that the Stop check reads Claude Code and Codex transcripts, and that `check`, pre-push, CI and other hosts read only the form → N/A — rule text; Writing Great Skills Reader pass on it and on `REAL_HELP`; `tests/test_skill_links.py` and `biome ci .agents/skills` check it
- [ ] Logic: the check reads only the transcripts that the skip quote check already finds, and writes no record → N/A — code reading in review; the test above runs with transcript files only
- [ ] Logic: the check makes no network call and starts no process beyond the one `git show` that the skip check already makes for a changed plan → N/A — code reading in review; `hook_work.py --entry stop` counts process starts
- [ ] Logic: Stop hook work reads "counts head <= base: yes" → N/A — measured with `hook_work.py --base origin/develop --entry stop` on a case whose session changes a plan, recorded in Verification

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --plan-stage Draft` on develop d43f92f6f with this plan: exit 0; the base commit passed its required CI checks, so only the secret scans ran, both PASS
Execution: one builder in this worktree, branch `fix/real-service-proof-1011` from develop d43f92f6f; the coordinator starts the second reader at this plan's first commit; then the failing test, then the fix in `person_words.py` and `turn_rules.py`, then the rule text; each code review runs through `challenge`; hook work on the Stop entry; Complete with `--base origin/develop`.

## Risks + recovery

Risk: a false hold when a real run is recorded in a form the reader does not know, such as a new Codex tool form. Recovery: the held message names every pass form, including the person's words and `(session <id>)`, so the agent is never stuck; a new transcript form is a Hard Eng fault and gets an issue.

## ux_reference

N/A — no visible change; Hard Eng has no app screens.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — Hard Eng has no user journey; the Stop check is proven with transcript fixtures in the test above
Real service: N/A — the change calls no outside service; it reads local transcript files
AI calls: N/A — no AI or paid-media call is added
Retro: Pending

Delivery target: PR
Delivery: Pending — required remote proof.
