# The person's words: typed mid-turn words count, a relayed message does not

Status: Ready

## Outcome + scope

`person_words` counts the words that the person types while a turn runs and the words typed in the plain Claude Code terminal, and it no longer counts a message that the harness relays: a message from another agent thread, a delegated-task notice, and each other notice that the harness writes as a user message. Non-goals: a new check, any change to which rules read the person's words, and a refactor outside the touched code.
Journeys: N/A — Hard Eng has no app screens; the change is in the reader of the session log that the Stop check and the question guard use.

## Sources + coverage

Sources: issue #1499, read in full; the coordinator's brief for #1499 of 18 Dec, read in full; the coordinator's note of 18 Dec about the held branch for #1475, read in full; the coordinator's second note of 18 Dec about the pull request leads, read in full
Reviewer: second reader (Claude), 18 Dec, round 1 — 16 points; fixed: the `human` origin names its evidence and has a find-out row, the lead near-miss row and its risk no longer disagree, the extra leads and the open gap are Proposal rows, Codex has a find-out row and a still-counts row, each caller is named, the tool result has a row, the case 2 row names both forms, and privacy, scope, the held branch, order, way of working, shipping and the reports each have a row; round 2, with the second note — 5 points; fixed: the split with #1475 names what is taken and what stays, the pull request case names its failing run and its own test for both hosts, and the Delivery line names both remote proofs; declined: the tool result row and the lead near-miss row keep `test_a_skip_that_the_person_did_not_name_first_fails`, a table of entries whose rows state both outcomes
Deliverables: None

- Issue #1499 case 1 and the brief, words typed mid-turn count, read from the host's `queued_command` entry: In scope — Regression: words that the person types while a turn runs count, read only from the host's `queued_command` entry
- Issue #1499 and the brief, never read them from a tool result: In scope — Words inside a tool result do not count
- The brief, a task notice does not count: In scope — A queued task notice, a queued entry of another mode or origin, and a queued message from another agent do not count
- Issue #1499 case 2 and the brief, a message from another agent thread and a delegated-task notice do not count: In scope — Regression: a message from another agent thread and a delegated-task notice are not the person's words, in Claude Code and in Codex
- Issue #1499, each case gets a test from a recorded log shape: In scope — Order: each new case fails before its fix, on develop or against the prefix form of the pull request leads, and the Learn escaped-bug step names the gate that missed it
- The brief, a normal message from the person still counts: In scope — Regression: a message typed in the plain Claude Code terminal counts, and a short entry before a tool result row is still read
- The brief, nothing that counts today for a real person message stops counting: In scope — A person's sentence that begins like a harness lead, but not with the lead itself, still counts
- The brief, nothing that counts today, for a person who starts a message with the exact words of a harness lead: Proposal — such a message does not count, because no field of the log tells it from a relayed one; the agent then asks again; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- The brief, Codex keeps its present behaviour unless the same faults are there: In scope — A normal Codex message from the person still counts, and a Codex agent message does not
- The brief, if the faults are in Codex, say so and fix them: In scope — Find out: whether Codex rollouts hold the two faults
- The brief, find out whether plain Claude Code writes the same entry, and keep the fix to the proven shape: In scope — Find out: the plain Claude Code terminal writes the `queued_command` entry for a message typed mid-turn
- The brief, the entry has no `origin` key: Proposal — an `origin` of kind `human` also counts, because the plain terminal writes it on each typed message and on the queued entry of a message typed mid-turn (the find-out row holds the evidence); each other kind does not count; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- The brief, other callers of `person_words` (approvals, mock approval, hotfix quote, skip lines): In scope — Each reader of the person's words goes through `person_words.person_words`
- The brief, a real log is read only and nothing from it enters the repository; fixtures are synthetic: In scope — Privacy: fixtures are synthetic; code, tests, plan, commits and PR text hold no private name, path or text
- The brief, no client or project name, private path or private text in code, tests, the plan, commits, the pull request or the issue: In scope — Privacy: fixtures are synthetic; code, tests, plan, commits and PR text hold no private name, path or text
- The brief, the real log to study: In scope — Compare: the reader and a plain JSON count agree on real local logs
- The brief, a failing repro test first, one for each case, then the fix; the Learn escaped-bug step: In scope — Order: each new case fails before its fix, on develop or against the prefix form of the pull request leads, and the Learn escaped-bug step names the gate that missed it
- The brief, no new check and no refactor outside the touched code: In scope — Scope: the diff adds no check, changes only the reader and its tests, and does not change how messages are joined
- The brief, the rebuild folder, its branch and its processes; free memory before the full gate; never stop a process by its command text: In scope — Way of working: the rebuild folder, its branch, its processes and the held worktree stay untouched; one heavy run at a time, after a look at free memory; a process is stopped only by a PID that this session started
- The brief, ship by a task PR into `develop`, a rebase merge when green and the release into `main`; stop at a missing approval; never weaken or skip a check: In scope — Delivery order: a task PR into `develop`, merged by rebase when green, then the release from `develop` into `main`; a step with no approval stops the work and is reported; no check is weakened or skipped
- The brief, one message to the coordinator thread at the end, with its five items: In scope — Report: the coordinator thread gets what R-F covers, by line; the end of the last heavy run; and at the end the PR number and state, whether the fix is on `main`, the tests added, what was not confirmed, the Codex result, the open gap, what the check of each lead found and what is not done
- Issue #1499 suggestion, ask the app for a field that marks a relayed entry: Proposal — outside this repository, so this change files nothing with the app; an agent message that the app gives no lead still counts until the app marks it; the limit is in Risks and in the report; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator's brief of 18 Dec: "Keep the scope to this fault."
- The note, take the held branch's correct code for a case as it is, with the same names: In scope — Held branch: the relayed-message code has the names and the form of the held branch for #1475
- The note, the held branch's other leads come with that code: In scope — Each other harness lead is not the person's words: the app's tools message, a scheduled task prompt, a restart or runtime notice, the note after a cut-short turn, and a pull request notice in its full form, in Claude Code and in Codex
- The app's own text, two more leads that say "not the user", for its tools message and for a scheduled task prompt: Proposal — both join `RELAYED`, because an agent can send either one, and the log cannot tell a person's scheduled prompt from an agent's; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- The note, keep the change in that file small: In scope — Scope: the diff adds no check, changes only the reader and its tests, and does not change how messages are joined
- The note, do not change the held worktree; one heavy job at a time: In scope — Way of working: the rebuild folder, its branch, its processes and the held worktree stay untouched; one heavy run at a time, after a look at free memory; a process is stopped only by a PID that this session started
- The note, say whether ruling R-F covers case 2, and tell the thread when the last heavy run has ended: In scope — Report: the coordinator thread gets what R-F covers, by line; the end of the last heavy run; and at the end the PR number and state, whether the fix is on `main`, the tests added, what was not confirmed, the Codex result, the open gap, what the check of each lead found and what is not done
- The brief asks for one message at the end, the note asks for two more: Proposal — three messages: the R-F answer at once, the end of the last heavy run, and the end report; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- The note, the release hold is lifted for fixes to today's Hard Eng: In scope — Delivery order: a task PR into `develop`, merged by rebase when green, then the release from `develop` into `main`; a step with no approval stops the work and is reported; no check is weakened or skipped
- The second note, do not take the two pull request leads as they are; match only a lead that a person would not type: In scope — Each other harness lead is not the person's words: the app's tools message, a scheduled task prompt, a restart or runtime notice, the note after a cut-short turn, and a pull request notice in its full form, in Claude Code and in Codex
- The second note, a typed message that starts "Pull request #12 can skip the local check" counts, with a failing test first: In scope — A typed message that starts like a pull request notice counts, in Claude Code and in Codex
- The second note, find the real full form of each pull request notice in real session log entries on this machine: Proposal — no session log on this machine holds a pull request notice, so the two full forms come from the app's own text, which holds the same two sentences in both installed builds; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- The second note, a notice with no distinguishing form is not dropped by prefix and goes in the report: In scope — Report: the coordinator thread gets what R-F covers, by line; the end of the last heavy run; and at the end the PR number and state, whether the fix is on `main`, the tests added, what was not confirmed, the Codex result, the open gap, what the check of each lead found and what is not done
- The second note, check the other leads the same way once: In scope — Find out: each lead is a full sentence of the harness that a person is unlikely to type
- The second note, the flattened message boundaries stay with #1475; keep each message separate: In scope — Scope: the diff adds no check, changes only the reader and its tests, and does not change how messages are joined
- The second note, the split is accepted: In scope — Held branch: the relayed-message code has the names and the form of the held branch for #1475

## Repository context

Owners: `.hooks/person_words.py` (`person_words`, the one reader of the person's typed words; `_claude_text`, `_codex_text`); `tests/test_turn_text.py` (the reader's cases, through `turn_text.with_turn_problems`); `tests/test_cited_session_words.py` (reuses `NOT_THE_PERSON`).
Same cause: the reader keyed on the entry shapes of one host mode. Searched `.hooks` for `transcript_path`, `person_in`, `person_words`, `cited_words` and `transcript(`: `turn_text.with_turn_problems` (skip offers and plan skip lines), `command_guard.question_refusal` (question cards) and `cited_words` (a cited session) all go through `person_words.person_words`, so one fix covers them; `merge_refused` reads tool results on purpose and reads no person words. Of the callers that the brief names, only skip lines read the person's words on develop: approvals, the `Mock approval:` line and the `Hotfix:` quote are plan lines that no hook compares with the transcript, so they need no change and no test here. Earlier work on this reader: #1238 (`features/cited-session-words/PLAN.md`) added the cited session and kept the filters, no effect on this cause. The held branch for #1475 holds the same relayed-message fix for user entries; this change takes `RELAYED`, `HEAD`, `HEADS` and the two tests with the same names, and leaves the `kind` argument and the `Text` block change of `_codex_text` with #1475.
Single source: the person's words → `person_words.person_words`; the harness leads → `person_words.RELAYED` and `person_words.WATCHED`, read by one test, `_relayed`, for user entries, queued entries and Codex messages; searched `.hooks` for `T3 Code` and `Delegated task`, no other copy.

## Decisions + authorization

Blockers: None
Decision: a queued entry counts only as the user entry it would have been: `commandMode` is `prompt`, the `origin` is absent or of kind `human`, and the text passes the same filters as a user entry.
Decision: an `origin` of kind `human` is the person. Evidence: a plain terminal session of Claude Code 2.1.352, run for this task, wrote it on each typed message and on the queued entry of the message typed mid-turn; a session under the app wrote no `origin` on the same entries. Any other `origin` stays not the person.
Decision: the check for a tool result near a match stops at the end of its line, so a short entry before a tool result row is still read. The scan then goes on from the end of that line, which pays for the new entries that it reads: the reader may not get slower.
Decision: the leads for the app's tools message and its scheduled task prompt join `RELAYED`; the app's own text holds both forms beside the two agent forms.
Decision: a pull request notice is refused only in its full form: its lead, and its closing words on the first line (`, which T3 Code is watching for you:` or `, so T3 Code stopped watching it.`). A person may open a message with `Pull request #12`.
Decision: the release from `develop` into `main` is part of this task; the brief asks for it and the note says that the release hold is lifted for fixes.
Decision: the coordinator gets three messages, not one: the R-F answer at once, the end of the last heavy run, and the end report.
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); the coordinator's brief for #1499 of 18 Dec asks for the fix, a task PR into `develop`, a rebase merge when green and the release.
Hosts: the reader serves Claude Code and Codex sessions; both transcript forms are read.

## Acceptance + steps

- [ ] Regression: words that the person types while a turn runs count, read only from the host's `queued_command` entry → `tests/test_turn_text.py::test_the_hosts_entries_for_typed_words_count_and_its_notices_do_not`, fixed in `.hooks/person_words.py`
- [ ] A queued task notice, a queued entry of another mode or origin, and a queued message from another agent do not count → `tests/test_turn_text.py::test_the_hosts_entries_for_typed_words_count_and_its_notices_do_not`
- [ ] Regression: a message typed in the plain Claude Code terminal counts, and a short entry before a tool result row is still read → `tests/test_turn_text.py::test_the_hosts_entries_for_typed_words_count_and_its_notices_do_not`, fixed in `.hooks/person_words.py`
- [ ] Regression: a message from another agent thread and a delegated-task notice are not the person's words, in Claude Code and in Codex → `tests/test_turn_text.py::test_a_message_that_the_harness_relays_is_not_the_persons_words`, fixed in `.hooks/person_words.py`
- [ ] Each other harness lead is not the person's words: the app's tools message, a scheduled task prompt, a restart or runtime notice, the note after a cut-short turn, and a pull request notice in its full form, in Claude Code and in Codex → `tests/test_turn_text.py::test_a_message_that_the_harness_relays_is_not_the_persons_words`
- [ ] A typed message that starts like a pull request notice counts, in Claude Code and in Codex → `tests/test_turn_text.py::test_a_typed_message_that_starts_like_a_harness_notice_counts`
- [ ] Find out: each lead is a full sentence of the harness that a person is unlikely to type → N/A — a read of the app's text and of the local logs; the result is in Verification and in the report
- [ ] A person's sentence that begins like a harness lead, but not with the lead itself, still counts → `tests/test_turn_text.py::test_a_skip_that_the_person_did_not_name_first_fails` and `tests/test_turn_text.py::test_a_typed_message_that_starts_like_a_harness_notice_counts`
- [ ] Words inside a tool result do not count → `tests/test_turn_text.py::test_a_skip_that_the_person_did_not_name_first_fails`
- [ ] A normal Codex message from the person still counts, and a Codex agent message does not → `tests/test_turn_text.py::test_codex_counts_only_the_messages_that_the_person_typed`
- [ ] Each reader of the person's words goes through `person_words.person_words` → `tests/test_cited_session_words.py::test_a_skip_line_may_cite_the_session_where_the_person_decided` and `tests/test_turn_text.py::test_a_skip_that_the_person_did_not_name_first_fails`
- [ ] Logic: a row that is not relayed makes no lead call → `tests/test_turn_text.py::test_a_row_that_is_not_relayed_makes_no_lead_call`
- [ ] Logic: the Stop and guard hooks do no more work than on the base → N/A — measured with `hook_work.py --base origin/develop`, recorded in Verification
- [ ] Compare: the reader and a plain JSON count agree on real local logs → N/A — a count over local session logs that stay on this machine, recorded in Verification
- [ ] Find out: the plain Claude Code terminal writes the `queued_command` entry for a message typed mid-turn → N/A — a plain terminal session of Claude Code 2.1.352 on Linux, run for this task; the entry shapes are in Verification and in the report
- [ ] Find out: whether Codex rollouts hold the two faults → N/A — a read of the local rollouts and of the app's text; the result is in Verification and in the report
- [ ] Order: each new case fails before its fix, on develop or against the prefix form of the pull request leads, and the Learn escaped-bug step names the gate that missed it → N/A — the failing run on develop, and the failing run against the prefix form for the pull request case, are in Verification; the gate is in Execution
- [ ] Scope: the diff adds no check, changes only the reader and its tests, and does not change how messages are joined → N/A — the diff stat in Verification
- [ ] Held branch: the relayed-message code has the names and the form of the held branch for #1475 → N/A — a diff against the held branch's hunk, in Verification; taken with the same names: `RELAYED`, `HEAD`, `HEADS` and the two tests; `WATCHED`, `LEADS` and `_relayed` are new and hold the two pull request leads, which differ on purpose by the second note; the `kind` argument and the `Text` block change stay with #1475
- [ ] Privacy: fixtures are synthetic; code, tests, plan, commits and PR text hold no private name, path or text → N/A — a read of the diff and the PR text check, in Verification
- [ ] Way of working: the rebuild folder, its branch, its processes and the held worktree stay untouched; one heavy run at a time, after a look at free memory; a process is stopped only by a PID that this session started → N/A — a way of working, recorded in Verification
- [ ] Delivery order: a task PR into `develop`, merged by rebase when green, then the release from `develop` into `main`; a step with no approval stops the work and is reported; no check is weakened or skipped → N/A — a delivery order; the Delivery line below records it
- [ ] Report: the coordinator thread gets what R-F covers, by line; the end of the last heavy run; and at the end the PR number and state, whether the fix is on `main`, the tests added, what was not confirmed, the Codex result, the open gap, what the check of each lead found and what is not done → N/A — messages; the first went on 18 Dec, before the tests

## Baseline + execution

Result: Passed
Evidence: develop 9b95ece42 passed CI (Hard Eng run 50263493369, Canary run 50263493346)
Execution: one builder in this worktree, branch `fix/person-words-1499` from `origin/develop`; plan rows, then the failing tests, then the fix; review through `challenge`; Complete against `origin/develop`. Escaped bug: the gate that should have caught it is the reader's own test, `tests/test_turn_text.py`, whose entries came from one host mode only; the new cases come from the entry shapes of real logs of both modes and fail on develop before the fix.

## Risks + recovery

- The app adds no lead to an agent message that starts with `/` or with a currency sign and a word, so such a message still reads as the person's; no field of the log marks it. Recovery: none in this repository; the app must mark the entry.
- A person who starts a message with the exact words of a harness lead loses that message as proof; the agent then asks again. A sentence that only begins like a lead still counts. Recovery: revert this change.
- The plain terminal shape is proven on Claude Code 2.1.352 on Linux only; no Mac log was read. Recovery: a later shape gets its own case.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — session log reader logic; the tests run the real Stop entry `turn_text.with_turn_problems`.
Real service: N/A — the reader reads local transcript files and calls no service.
AI calls: N/A — no AI or paid-media call.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof: the task PR merged into `develop` by rebase with green checks, then the release PR from `develop` merged into `main` with green checks, so that `main` holds the fix.
