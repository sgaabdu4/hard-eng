# End an Antigravity turn that the end-of-turn check already continued

Status: Complete

## Outcome + scope

On Antigravity, the end-of-turn check holds a turn once for each user message, as it does on Claude Code and Codex. Before, it held the turn again on every end of turn, without end, until the user stopped the run. The check now reads the counter that Antigravity sends, `executionNum`: 0 is the first end of a turn, and a larger number means the check already continued this turn. Non-goals: what the check holds a turn for, the wording of its messages, and a memory of earlier blocks that needs no signal from the host.

## Sources + coverage

Sources: GitHub issue 824 of this repository, read in full. Four real sessions of the Antigravity CLI (`agy --version` gives 1.5.21) with a Stop hook that logged every payload it got, read in full.
Reviewer: a subagent that saw only the issue, the logged payloads and this plan compared them. It confirmed each stated fact of the payloads. It named one case that no session showed, a continued turn in which the agent calls tools; a fourth session now shows it. It named one risk, a second Stop hook, which is added below, and one unclear reason, which is reworded.
Deliverables: None

- A turn that was continued once is not held again: In scope — An Antigravity turn that the hook already continued is not held again
- The first end of each turn is still held: In scope — An Antigravity turn that the hook already continued is not held again
- A value that is no count holds the turn: In scope — An Antigravity turn that the hook already continued is not held again
- The same holds under an old Python: In scope — The launcher under an old Python ends an Antigravity turn that it already continued

## Repository context

Owners:
- `.hooks/settings_merge.py` (`paused_turn`) says when an end of turn is not held: a subagent, a cancelled run, a turn that is not idle, and a turn that the check already continued.
- `.hooks/hard-eng.py` is the launcher. Under a Python older than 3.12 it answers a hook event itself, with the same four cases in short form.

Same cause: `paused_turn` knew a continued turn by two fields, `stop_hook_active` (Claude Code, Codex) and `continuationActive` (Antigravity). The real sessions show that Antigravity sends `continuationActive: false` on every end of turn, also on the one right after the hook answered `continue`. It counts instead: `executionNum` was 0, 1, 2, 3 over three continues of one turn, and 0 again at the first end of the next user message. The count also rises when the agent calls tools in the continued part: 0, 1, 2 over two continues that each read a file. So on Antigravity no end of turn ever looked continued, and a block that the agent could not clear came back each time. Searched for other readers of these fields: the launcher has its own copy of the test, and it is changed too.
Single source: the two places keep their two forms, because the launcher must run on an old Python before any import. Each has its own test.

Decision: the issue also proposes a memory of the last block in the session record, for hosts that send no signal. It is not built. Antigravity sends a signal, and it is now read, so the loop of the issue ends at its second end of turn. No host without a signal is known, and a second way to reach the same answer would be code with no case that needs it.

## Decisions + authorization

Blockers: None
Handoff: None
Authority: Autonomous: the maintainer asked in session for the open issues of this repository to be fixed.

## Acceptance + steps

- [x] An Antigravity turn that the hook already continued is not held again → `tests/test_hook_setup.py::test_an_antigravity_turn_that_the_hook_already_continued_is_not_held_again`
- [x] The launcher under an old Python ends an Antigravity turn that it already continued → `tests/test_hook_setup.py::test_old_python_ends_an_antigravity_turn_that_the_hook_already_continued`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`6ef14c31c`), the `Hard Eng` and `Canary` workflows passed.
Execution: One session, test first.

## Risks + recovery

- A turn on Antigravity can now end with a failing check, after the agent was told once in that turn. Claude Code and Codex have the same limit, and the push check, `ship` and CI still refuse the change.
- The fix trusts the counter. If a later Antigravity version stops sending it, every end of turn is held again, which is the old fault and not a silent pass. A count of 0, a missing count and a value that is no whole number all hold the turn.
- `executionNum` starts again at 0 with each user message, so the first end of every turn is held.
- The counter belongs to the host, not to Hard Eng. If a project runs a second Stop hook and that hook continues the turn first, Hard Eng sees a count above 0 at its own first check and does not hold the turn. Claude Code and Codex behave the same way with their own field.

Recovery: revert the commit on `develop`.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Red first: both tests failed before the change; the second end of turn was answered with `decision: continue`. After the change they pass, and the four test files of the hooks and the end-of-turn check pass, 269 of 269. The launcher stays at its limit of 45 lines.
E2E: N/A — no interactive journey; the tests call the real hook entry with the payload shape of the real sessions.
Real service: Passed — Antigravity CLI 1.5.21: four real sessions. In the first, a logging hook answered `continue` three times; the four payloads held `executionNum` 0, 1, 2, 3 and `continuationActive: false` each time. In the second, with two user messages, the count was 0, 1 and then 0, 1 again. In the third, the hook called the changed `paused_turn` and `agy_event_output`: the first end of turn was answered `continue`, the second (`executionNum` 1) was not held, and the session ended with the two replies `FIRST` and `AGAIN`. In the fourth, each of two continues made the agent read a file with its tool, and the count was 0, 1, 2. The test payload matches the raw payloads of the first, second and fourth session in every field that `paused_turn` reads: `executionNum`, `continuationActive`, `fullyIdle`, `terminationReason` and `parentConversationId` (absent in a main session). A count of `true` is no count and holds the turn; the test has that case. No refusal applies: the hook reads one payload and calls no service.
Retro: The loop breaker for Antigravity was written from the name of a field and tested with a payload that set it to `true`; no real payload ever did. A test for a host's signal should start from a payload that a real session of that host sent.

Delivery target: Merge
Delivery: Pending — quick, static and Complete checks, local `challenge`, PR to `develop`, CI, then a release to `main` with the next change.
