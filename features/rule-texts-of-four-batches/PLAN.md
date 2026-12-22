# Rule texts of batches 87, 89, 90 and 91, with room in two full files

Status: Draft

## Outcome + scope

The agent rule texts say what the code of batches 87, 89, 90 and 91 now accepts and refuses. `requirements.md` and `checks.md` have room again, with no rule lost and no limit raised. Non-goals: a change of code, a new rule, a new check or option.
Journeys: N/A — agents and maintainers read these files; no person uses a screen or a message channel here.

## Sources + coverage

Sources: the coordinator's message of 23 Dec 2026 that asks for room, and the coordinator's message of 24 Dec 2026 that asks for rule texts apart from code, both read in full.
Reviewer: N/A — two short sources.
Deliverables: None

- "put the code-only fixes in commits that can land without it": In scope — each rule text agrees with the code of its batch
- "removing repeated text": In scope — each moved sentence keeps its meaning and its conditions
- "with no rule lost and no limit raised": In scope — each moved sentence keeps its meaning and its conditions
- "name the Claude judged case and its result in each plan": In scope — a Claude session acts right on the changed texts, and a blind judge grades it
- "leave a line for its result": Later — coordinator — Authority: "do not run it" (the coordinator's message of 24 Dec 2026); the Codex case waits for the owner, and Verification has its line

## Repository context

Owners: `.agents/skills/he/references/requirements.md`, new `real-service-run.md` beside it; `.agents/skills/he-ship/references/checks.md`, new `push-checks.md` beside it; `ux.md`, `review.md`, `ui.md`, `ui-source.md`, `workflow.md`, the `e2e` skill and `AGENTS.override.md`, one or two sentences each.
Same cause: N/A — no fault is fixed. The registry already keeps three long rules in their own files (`switch-offs.md`, `ui-source.md`, `env-config.md`); this change uses the same form.
Single source: the text of HE-REAL-SERVICE-RUN lives only in `real-service-run.md`, and the text on `shipping.pre_push_checks` only in `push-checks.md`; each old place says when to open the new file.

## Decisions + authorization

Blockers: None
Authority: Autonomous — the coordinator's messages authorize local commits and checks on this branch; the coordinator owns review, push and delivery.

- Order: this change lands after the code of batches 87, 89, 90 and 91, because its sentences describe that code.

## Acceptance + steps

- [ ] Logic: each rule text agrees with the code of its batch → N/A — text for agents; a Reader compares the text with the code, see Verification
- [ ] Logic: each moved sentence keeps its meaning and its conditions → N/A — a one-time comparison of the old and the new text; Verification gives its result
- [ ] Logic: each file stays inside its size limit and each link works → `tests/test_skill_links.py`
- [ ] Logic: a Claude session acts right on the changed texts, and a blind judge grades it → N/A — a model reads the text; Verification gives the result

## Baseline + execution

Result: Passed
Evidence: Before this change, `requirements.md` has 36,000 of 36,000 bytes and `checks.md` 35,975 of 36,000.
Execution: One builder; this plan, then one commit with the texts.

## Risks + recovery

A reader of a moved rule opens one more file. The old place says when, and links it. An open branch that edits a moved sentence gets a merge conflict there; its edit goes into the new file. Recovery: revert the commit.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Pending
Codex case: waits for the owner.
E2E: N/A — no user journey.
Real service: N/A — no outside service is called.
AI calls: N/A — no model call in changed code.
Retro: Pending

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the PR and lands it.
