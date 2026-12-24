# Rules for coordinator facts and dates (#1456)

Status: Complete

## Outcome + scope

The Trello coordinator skill ties each posted fact to a source of this run and each due date to the owner's date (#1456). The rule text for embedded AI of #1284 was written, measured and taken out again: it showed no gain. Non-goals: a new check, hook, script or facts file.
Journeys: N/A — no app screen or message flow changes; agents read the text.

## Sources + coverage

Sources: issue #1284 (`issue-1284.md`), read in full; issue #1456 (`issue-1456.md`), read in full; the batch note (`batch-text.md`), read in full; the shared builder rules (`shared.md`), read in full; the coordinator's task message of 23 Dec 2026, read in full; the coordinator's repair message of 23 Dec 2026, read in full; the coordinator's decision on the AI text of 24 Dec 2026, read in full
Reviewer: A second reader and a text reader checked the built branch; the coordinator's repair message gives their points. On #1456 they found: its notes missing from its row and acceptance line; no word on a worker report as a source; "count, amount" narrower than "every number"; and rule lines that left open how often the owner is told. Each is repaired. Their points on #1284 are about text that is not in this change any more.
Deliverables: None

- #1284 suggestion 1, "Decision-model tier between deterministic code and generative LLMs for fixed classification, routing, and scoring.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator, 24 Dec 2026: the text showed no gain when measured, see Verification
- #1284 suggestion 2, "Bounded hybrid retrieval (vector + lexical BM25 + RRF + top-K rerank)": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator, 24 Dec 2026: the text showed no gain when measured, see Verification
- #1284 suggestion 2, "extractive-first / local embedding evaluation": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator, 24 Dec 2026: the text showed no gain when measured, see Verification
- #1284 suggestion 2, "programmatic verbatim citation verification": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator, 24 Dec 2026: the text showed no gain when measured, see Verification
- #1284 suggestion 3, "Reversible PII pseudonymization where external LLM providers process user records": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator, 24 Dec 2026: the text showed no gain when measured, see Verification
- #1284 suggestion 3, "cross-scope secret isolation and negative-refusal tests": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator, 24 Dec 2026: the text showed no gain when measured, see Verification
- #1284 suggestion 4, "Asynchronous/background AI tagging off user save paths": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator, 24 Dec 2026: the text showed no gain when measured, see Verification
- #1284 suggestion 4, "streaming for multi-second generative responses": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator, 24 Dec 2026: the text showed no gain when measured, see Verification
- #1284 suggestion, "keeping prose lean": In scope — each changed skill file stays under its size limit
- #1284 suggestion, "promoting deterministic static/contract checks where possible without adding hook overhead": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); batch note, 23 Dec 2026: "text-only, rule text"
- #1284 problem 1, the named models: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Not done: the rule names none of them, because model names go stale.
- Batch note, "Check each named model against the vendor page before it goes in the text.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator, 24 Dec 2026: the text showed no gain when measured, see Verification
- #1456 suggestion 1, "Every number or date in a post comes from a command output", with a named worker report as a second source (coordinator decision, 23 Dec 2026): In scope — every number, date and clock time in a post, note or report comes from a command output or tool result of this run, and a worker report counts when it is named as such
- #1456 suggestion 1, "saved in a facts file. The post cites that file.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); batch note, 23 Dec 2026: "A facts file is not needed for that."
- #1456 problem 1, "It also wrote wrong clock times in its notes.": In scope — every number, date and clock time in a post, note or report comes from a command output or tool result of this run, and a worker report counts when it is named as such
- #1456 suggestion 2, "Due dates equal the owner's target." and "It never pads a date.": In scope — a due date is the date that the owner gave
- #1456 suggestion 2, "The coordinator reports each slip.": In scope — the owner hears of a slip once, in the run that finds it, with the cause, and an overdue card gets no date of our own
- Task message, "add one case for each issue whose pass depends on the new text": In scope — the new coordinator rules have one agent case that fails when a new rule line is missing

## Repository context

Owners: `.agents/skills/trello-coordinator/references/run.md` (each run loads it); `tests/agent_rule_cases.py` (agent cases that depend on rule text)
Same cause: The coordinator skill banned memory only for click steps. Its `overdue` row told the coordinator to "set a new date", which invites a padded date; it was the only other due date rule found.
Single source: searched `.agents/skills`, `.claude/rules`, `docs`, `AGENTS.md` and `README.md` for due date and "from memory". Each new rule has one owner. The `overdue` row and the new due date rule must agree, so both change.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner gave full authority for this backlog on 23 Dec 2026 (shared builder rules); local commits and checks only.

- Decision of this plan, stated by no source: the owner hears of a slip "once, in the run that finds it". #1456 asks only that each slip is reported; a repeat in each run is noise.
- Decision of the coordinator, 23 Dec 2026: a worker report counts as a source when the post names it ("worker reported"). #1456 names only a command output.
- Decision: the two coordinator rules go in `references/run.md`, not in the Core rules that the batch note names. `tests/test_look_craft.py::test_always_loaded_text_keeps_its_size` pins the size of `SKILL.md`, and each run loads `run.md` first, so the rules reach the same reader with no change of that pin.

Closed table for a due date:

| Owner gave a date | Work meets it | Result |
| --- | --- | --- |
| Yes | Yes | that date |
| Yes | No | that date stays; the owner hears of the slip and its cause once, in the run that finds it |
| No | either | no due date |
| Later gives a new one | either | the new date |

## Acceptance + steps

- [x] Regression: every number, date and clock time in a post, note or report comes from a command output or tool result of this run, and a worker report counts when it is named as such, a due date is the date that the owner gave, and the owner hears of a slip once, in the run that finds it, with the cause, and an overdue card gets no date of our own (#1456, problem 1 and suggestions 1 and 2; "once, in the run that finds it" is a decision of this plan) → `tests/test_agent_rule_cases.py::test_the_coordinator_facts_case_needs_each_rule_and_a_judge`; the fix changes `.agents/skills/trello-coordinator/references/run.md`
- [x] Logic: the new coordinator rules have one agent case that fails when a new rule line is missing → `tests/test_agent_rule_cases.py::test_the_coordinator_facts_case_needs_each_rule_and_a_judge`
- [x] Logic: each changed skill file stays under its size limit → `tests/test_skill_links.py::test_distributed_skills_fit_the_codex_skill_limit`

## Baseline + execution

Result: Passed
Evidence: `tests/test_agent_rule_cases.py` on the unchanged rule text: the new case test failed, because no rule line of its case exists.
Execution: One builder. Order: this plan, the agent case with its red test, the coordinator text, the checks. A fresh reader compared the old and the new text after the build, and one repair round followed.

## Risks + recovery

- Limit: the unit tests prove that the case needs the rule lines, not that an agent follows them. One judged run with Claude passed; see Verification.
- Limit: no check finds a padded date or a remembered number in an installed project.
- Recovery: revert the text commits; nothing else depends on them.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On 24 Dec 2026, on the joined `develop`: static and quick pass. In the rest shard all gates pass but `source-freshness`, which gets HTTP 403 on this machine because it cannot read other repositories; CI runs it.
Agent case, 24 Dec 2026: a new agent got only the reference text and a task, one agent the old text and another the new text. Another new agent graded the replies with a rubric and was not told which text each one had. Coordinator facts, with the prompt and the rubric of the new case: old text 7 of 8 points, because the reply set its own due date; new text 8 of 8. AI feature (#1284), with a case of the same form: old text 8 of 8, new text 8 of 8. The text only added length for this model, so it and its case are not part of this change, and #1284 stays open. One run for each text, all with one model family. This is not the run of `tests/agent_checks.py --judge` with Claude and Codex that `AGENTS.override.md` asks for: no agent client is signed in on this machine. So this plan does not claim that run. Codex case: not run, so Codex is not tested. The owner decided on 24 Dec 2026: "No, test with Claude only".
Focused tests: the case test fails on the old rule text and passes on the new one. Of the test files that name a changed file, one test failed: `tests/test_trello_health.py::test_check_key_file_permissions_role_names_and_single_gates_read` needs a user other than root, and these runs are root.
Judged case, 24 Dec 2026, on a machine with a signed-in Claude: `python tests/agent_checks.py --client claude --judge --judge-agent claude --case coordinator-facts-dates` printed `PASS     coordinator-facts-dates #1    agent and judge are both claude`. 
E2E: N/A — rule text and agent case definitions; no program behavior changes.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — no AI call is added.
Retro: The coordinator skill let an agent set its own date for an overdue card and post a number from memory → `tests/test_agent_rule_cases.py::test_the_coordinator_facts_case_needs_each_rule_and_a_judge`. The changed rule text is part of this change.

Delivery target: Merge
Delivery: Pending — the checks of the pull request.
