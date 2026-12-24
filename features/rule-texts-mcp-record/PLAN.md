# Rule texts of the MCP record and the Android pair (#1452 #1468)

Status: Complete

## Outcome + scope

The agent rule texts say which MCP call `real-service` records now, and which Android projects may use two tracked pictures. Non-goals: a change of code, a new rule, a new check.
Journeys: N/A — agents and maintainers read these files; no person uses a screen or a message channel here.

## Sources + coverage

Sources: the coordinator's message of 24 Dec 2026, "any rule text in one last branch", read in full.
Reviewer: N/A — one short source.
Deliverables: None

- "any rule text in one last branch as you did now": In scope — each rule text agrees with the code of `features/mcp-record-rest/PLAN.md`

## Repository context

Owners: `.agents/skills/he/references/real-service-run.md` and `.agents/skills/he-ship/references/checks.md`.
Same cause: N/A — no fault is fixed.
Single source: each sentence stands only in the file that owns its rule.

## Decisions + authorization

Blockers: None
Authority: Autonomous — the coordinator's message authorizes local commits and checks on this branch; the coordinator owns review, push and delivery.

- Rule text is tested with Claude only: the owner decided this on 24 Dec 2026. No Codex run is made, so how Codex reads these texts is not known.
- Order: this change lands after the code it describes.

## Acceptance + steps

- [x] Logic: each rule text agrees with the code of `features/mcp-record-rest/PLAN.md` → N/A — text for agents; a Reader compares the text with the code, see Verification
- [x] Logic: each file stays inside its size limit and each link works → `tests/test_skill_links.py::test_distributed_skills_fit_the_codex_skill_limit` and `tests/test_skill_links.py::test_distributed_skill_links_resolve`
- [x] Logic: a Claude session acts right on the changed texts, and a blind judge grades it → N/A — a model reads the text; Verification gives the result

## Baseline + execution

Result: Passed
Evidence: `tests/test_skill_links.py` passed before the change.
Execution: One builder; this plan, then one commit with the texts.

## Risks + recovery

An agent that reads the old text makes the call in the main session only, which still counts. Recovery: revert the commit.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: `tests/test_skill_links.py` passed. A Reader who did not write the texts compared each sentence with the code: two false or incomplete sentences and three gaps, all repaired; no contradiction with another rule file. Then a new Claude session read only the two texts and answered ten cases, and a separate judge, who was not told where the replies came from, graded it against fixed pass points: 10 of 10. A second reply with five planted faults failed exactly on those cases. The judge called one pass a close call: the reply did not say in words that an Android pair needs no browser capture, and its steps had none. The Reader's repairs were read again only by that session and judge. Codex was not tested; the owner decided so.
Known gap: `ship` skips its browser capture rule only for Dart and Swift, so a Kotlin screen that did change has no stated way through that rule. This is older than this change and is not repaired here.
E2E: N/A — no user journey.
Real service: N/A — no outside service is called.
AI calls: N/A — no model call in changed code.
Retro: No fault on the base branch. No new check.

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the PR and lands it.
