# A Real service Passed line names a run that the session made

Status: Draft

## Outcome + scope

A `Real service: Passed` line that a session adds to a plan must name a run that the agent's own transcript records: a shell command in backticks that a shell tool call of this session ran to the end with no error, or the person's own words in double quotes for a run that the person made by hand. Else the Stop check holds the turn. Non-goals: a new command, a new record file, a network call in any hook, runs in other sessions or subagents, other evidence lines, and a change to `check`, pre-push or CI, which have no transcript and stay form-only.
Journeys: N/A — Hard Eng has no app screens; the change is in the Stop check of plan lines and its guidance text.

## Sources + coverage

Sources: issue #1011 with its comments of 9 Dec and 12 Dec, read in full; the coordinator's triage note for #1011 of 12 Dec, item 11, read in full; the coordinator's message that names #1011, 13 Dec, read in full; the coordinator's shared builder rules of 12 Dec, read in full
Reviewer: second reader (Codex gpt-6.2-sol, as Gemini 4 Neon had no quota), 14 Dec, on plan commit f8a86749c — 19 points; fixed: the regression row names the reported line and the hold, the hold names the missing run, an unfinished call is not a pass, fixtures copy real host records, the command compare keeps spaces, other sessions and subagents left out, Antigravity named, the hook work conflict is a Blocker, the hook work runs with a transcript, Delivery target Merge, the Later rows keep the record design, other evidence lines are Later, the by-hand form needs the person's own words, always-loaded text and the rule-text runs have rows, and the start and report steps are in Execution; declined: 17 and 18, as the shared builder rules bind the build and the plan does not copy them
Deliverables: None

- Issue #1011 reproduction, `Real service: Passed — svc: called create, got 201` with no run: In scope — Regression: the Stop check holds a session that adds `Real service: Passed — svc: called create, got 201` under Verification while its transcript records no run, and the hold asks for the run
- Issue #1011 reproduction, the plan check passes the line, and the triage note's first failing test in `tests/test_plan_runs.py`, as `check`, pre-push and CI have no transcript and need the record command of suggestions 1 and 2: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Comment item 4, a Stop rule refuses an evidence line whose backticked command is not among the session's tool calls: In scope — A line whose backticked command a shell tool call of this session ran to the end with no error passes; the same command only in an edit, in the agent's message or in a tool result does not
- Comment item 4, the message "this line names `<cmd>`, which this session did not run": In scope — A line whose backticked command this session did not run is held with "this line names `<cmd>`, which this session did not run"
- Comment item 3, an inconclusive run is not a pass: In scope — A run that ended with an error or has no finished result does not count
- Comment item 4, say which hosts it does not cover: In scope — A Stop payload with no readable transcript, as from Antigravity, is not held, while a readable transcript with no run is held
- Comment item 4, the hosts in the rule text: In scope — Rule text: HE-REAL-SERVICE-RUN says that the Stop check reads Claude Code and Codex transcripts, not Antigravity's, and that `check`, pre-push and CI read only the form
- Comment item 4, other evidence lines than `Real service: Passed`, and #1050 (picture and commit-order claims): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- HE-REAL-SERVICE-RUN, a run "by hand" is allowed: In scope — A line for a run by hand passes when it quotes the person's own words from this session, and a quote that the person never typed is held
- Comment item 4, a line "added in this session": In scope — An edit to a plan whose `Real service: Passed` line was there when the session began is not held
- Coordinator's message, the smallest proof that reuses an existing run record: In scope — Logic: the check reads only the agent's own transcript, which the Stop hook already reads for skip quotes, and writes no record
- Coordinator's message, no new service calls in hooks: In scope — Logic: the check makes no network call
- Issue suggestion 3 and the shared builder rules, any added hook work is a fault: In scope — Logic: hook work reads "counts head <= base: yes" on every entry, also for a Stop with a transcript and a changed plan that adds no `Real service: Passed` line
- Triage comment of 12 Dec, no always-loaded text: In scope — Logic: the diff changes no always-loaded file; `AGENTS.md` and each skill's `SKILL.md` keep their size
- Issue suggestions 1 and 2 and the triage note's smallest fix: a fixed command that runs a named one-time script against a test project named in `environments/`, and on a conclusive exit-0 run only writes a record of commit, target, command, output digest and time in the shared git folder; a plan check, run by Stop and pre-push, that refuses a `Passed` line with no matching record for the current head or an ancestor that covers the changed service files, with "No record of this run at <commit>; run it with <command>.", at most one file open and only when a changed plan has the line: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Comment item 1, run records for the browser command, the local stack E2E mode and focused tests: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Comment item 2, a target label that stops a local or stand-in run from passing as the real one: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)

## Repository context

Owners: `.hooks/turn_rules.py` (`plan_problems`, the Stop check of plan lines that a session adds); `.hooks/person_words.py` (the one reader of the agent's transcript: `transcript`, `person_words`, `cited_words`); `.hooks/turn_text.py` (`with_turn_problems`, which hands the readers to the check); `.hooks/plan_runs.py` (`REAL_HELP`, the guidance text of the line); `.agents/skills/he/references/requirements.md` (HE-REAL-SERVICE-RUN).
Same cause: earlier fixes of "a plan line claims what no run shows": `features/real-service-run/PLAN.md` (Decision 4: the check reads form only, no effect on this fault), `features/cited-session-words/PLAN.md` (a skip line quotes words that the transcript holds; helped, and this change reuses it), `.hooks/plan_ci_run.py` (an E2E line that cites a CI run is checked against GitHub; it does not fit, because HE-REAL-SERVICE-RUN keeps the real run out of the test suite and CI). Searched `.hooks` for `Passed —` readers: `plan_runs.run_line` and `plan_runs.real_service` read the form; `ship_actions` reads a put-off skip at delivery. No other place can hold a claimed run.
Single source: the transcript reader → `person_words.py`, extended with the run reader beside `person_words`; the session lookup → `person_words.cited_words`, reused; the quote form → `plan_runs.PERSON_QUOTE`; the line form → `plan_runs.RUN_LINE`.

## Decisions + authorization

Blockers: the check cannot add zero Stop work where a plan that the session changed holds a `Real service: Passed` line. Today such a Stop reads the plan text and stops when the plan holds no skip line. The check must start one `git show` of the plan at the session start to tell a new line from an old one; this is the same for an old line in an edited Complete plan, the common case. A new line that cites a command or the person's words also needs one transcript read; the reported bare line needs none, as it cites nothing. No Stop work on the session start text can be reused: the plan check reads old plan text only at the branch base, and an old line from an earlier session of the branch must not be held. Every other Stop adds no work: no changed plan, or a changed plan with no `Real service: Passed` line. The shared builder rules say "Any added hook work is a fault", so this cost needs the coordinator's yes before build, or a decision to keep the check out of hooks.
Decision: the existing run record is the agent's own transcript. Codex writes one `item_completed` event with a `CommandExecution` item for each command, holding `command` as an argument list and `exit_code`; Claude Code writes a `tool_use` entry with `input.command`, and a `tool_result` with the same `tool_use_id`, marked `is_error` when the command fails or a hook refuses it. Both shapes were read from real local records, with a failed command, a refused call and a background start; the test fixtures copy them, with the content replaced.
Decision: a command counts only from a shell tool call's command field: Claude Code `input.command`, and Codex `CommandExecution.command`, whose last item is the command text when the list is a shell, `-c` or `-lc` and the text. The recorded text must hold the cited text as it is, with no change to spaces, so a real call with a `cd` before it, a time limit or a redirect after it passes, and a plan line needs no local path.
Decision: a run counts only when it finished with no error: a Codex `exit_code` of 0, or a Claude Code `tool_result` for the call that is not marked as an error. A call with no finished result does not count, and neither does a Claude Code background start (`run_in_background`), whose result comes back at once; a real-service run goes in the foreground. An exit code of 0 cannot show that the service's reply was right; the line still states what the service returned.
Decision: the check reads only a `Real service: Passed` line that this session adds, as the skip check does, and only the transcript of this session. A run in another session or a subagent is out of this slice: the agent runs the command in its own session, or the person confirms a run by hand.
Decision: a run by hand passes with the person's own words in double quotes, read by the existing quote check. The check cannot tell that the words are about the run; it only proves that the person typed them.
Decision: a host whose transcript Hard Eng cannot read (Antigravity) is not held, as with skip lines today; the rule text names it.
Decision: #1011 stays open (`Refs #1011`), because `check` still passes the reproduction line and the record command of the issue is a Later row.
Handoff: Clarification
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
Hosts: the Stop check runs in Claude Code and Codex; both transcript forms are read.

## Acceptance + steps

- [ ] Regression: the Stop check holds a session that adds `Real service: Passed — svc: called create, got 201` under Verification while its transcript records no run, and the hold asks for the run → `tests/test_turn_text.py::test_a_real_service_passed_line_needs_a_run_in_the_transcript`, red on develop, asserting the hold text
- [ ] A line whose backticked command a shell tool call of this session ran to the end with no error passes; the same command only in an edit, in the agent's message or in a tool result does not → `tests/test_turn_text.py::test_a_real_service_passed_line_needs_a_run_in_the_transcript`, with a Claude Code and a Codex transcript and one near-miss case for each place, a command that differs only in its spaces, and a passing call with a `cd` before it and a redirect after it
- [ ] A line whose backticked command this session did not run is held with "this line names `<cmd>`, which this session did not run" → `tests/test_turn_text.py::test_a_real_service_passed_line_needs_a_run_in_the_transcript`
- [ ] A run that ended with an error or has no finished result does not count → `tests/test_turn_text.py::test_a_real_service_passed_line_needs_a_run_in_the_transcript`, for each host: a failed run and a call with no finished result; for Claude Code also a call that a hook refused and a background start
- [ ] A Stop payload with no readable transcript, as from Antigravity, is not held, while a readable transcript with no run is held → `tests/test_turn_text.py::test_a_real_service_passed_line_needs_a_run_in_the_transcript`
- [ ] A line for a run by hand passes when it quotes the person's own words from this session, and a quote that the person never typed is held → `tests/test_turn_text.py::test_a_real_service_passed_line_needs_a_run_in_the_transcript`
- [ ] An edit to a plan whose `Real service: Passed` line was there when the session began is not held → `tests/test_turn_text.py::test_a_real_service_passed_line_needs_a_run_in_the_transcript`
- [ ] Rule text: HE-REAL-SERVICE-RUN says that the Stop check reads Claude Code and Codex transcripts, not Antigravity's, and that `check`, pre-push and CI read only the form → N/A — rule text; the Writing Great Skills Reader pass on it and on `REAL_HELP`, then one Claude and one Codex `tests/agent_checks.py --judge` case that reads it, before the first review; every test in `tests/` that names the edited path, `tests/test_skill_links.py` and `biome ci .agents/skills`
- [ ] Logic: the check reads only the agent's own transcript, which the Stop hook already reads for skip quotes, and writes no record → N/A — code reading in review; the test above uses transcript files only
- [ ] Logic: the check makes no network call → N/A — code reading in review; `hook_work.py` counts process starts and file opens
- [ ] Logic: hook work reads "counts head <= base: yes" on every entry, also for a Stop with a transcript and a changed plan that adds no `Real service: Passed` line → N/A — measured with the shared builder rules' `hook_work.py` command on every entry, and a Stop run whose payload holds a transcript and whose changed plan has no such line; recorded in Verification
- [ ] Logic: the diff changes no always-loaded file; `AGENTS.md` and each skill's `SKILL.md` keep their size → N/A — `git diff --stat origin/develop` lists none of them, recorded in Verification

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --plan-stage Draft` on develop d43f92f6f with this plan: exit 0; the base commit passed its required CI checks, so only the secret scans ran, both PASS
Execution: one builder in this worktree, branch `fix/real-service-proof-1011` from develop d43f92f6f, started after #1209 merged (13 Dec, 11:46 UTC). The plan went to the coordinator before the build, and the second reader ran on f8a86749c. After the coordinator's answer on the Blocker: the failing test, the fix in `person_words.py` and `turn_rules.py`, then the rule text; one `challenge` round and one closing round; hook work; Complete with `--base origin/develop`; a PR into develop with `Refs #1011`, not merged by the builder.

## Risks + recovery

Risk: a false hold when a real run is recorded in a form the reader does not know, such as a new Codex tool form, or a run made in a subagent. Recovery: the held message names both pass forms, the command and the person's words, so the agent can rerun the command in its own session or ask the person; a new transcript form is a Hard Eng fault and gets an issue.

## ux_reference

N/A — no visible change; Hard Eng has no app screens.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — Hard Eng has no user journey; the Stop check is proven with transcript fixtures in the test above
Real service: N/A — the change calls no outside service; it reads local transcript files
AI calls: N/A — no AI or paid-media call is added
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
