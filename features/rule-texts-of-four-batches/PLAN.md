# Rule texts of batches 55, 87, 89, 90 and 91, with room in two full files

Status: Complete

## Outcome + scope

The agent rule texts say what the code of batches 55, 87, 89, 90 and 91 now accepts and refuses. `requirements.md` and `checks.md` have room again, with no rule lost and no limit raised. Non-goals: a change of code, a new rule, a new check or option.
Journeys: N/A — agents and maintainers read these files; no person uses a screen or a message channel here.

## Sources + coverage

Sources: the coordinator's message of 23 Dec 2026 that asks for room, and the coordinator's messages of 24 Dec 2026 on rule texts, one of them with the owner's answer, all read in full.
Reviewer: N/A — two short sources.
Deliverables: None

- "put the code-only fixes in commits that can land without it": In scope — each rule text agrees with the code of its batch
- "removing repeated text": In scope — each moved sentence keeps its meaning and its conditions
- "with no rule lost and no limit raised": In scope — each moved sentence keeps its meaning and its conditions
- "name the Claude judged case and its result in each plan": In scope — a Claude session acts right on the changed texts, and a blind judge grades it
- "leave a line for its result": In scope — a Claude session acts right on the changed texts, and a blind judge grades it
- The owner's answer of 24 Dec 2026 on changed rule text, "No, test with Claude only": In scope — a Claude session acts right on the changed texts, and a blind judge grades it
- "move its rule text into your last rule text branch": In scope — each rule text agrees with the code of its batch

## Repository context

Owners: `.agents/skills/he/references/requirements.md`, new `real-service-run.md` beside it; `.agents/skills/he-ship/references/checks.md`, new `push-checks.md` beside it; `ux.md`, `review.md`, `ui.md`, `ui-source.md`, `workflow.md`, the `e2e` skill and `AGENTS.override.md`, one or two sentences each; `plan-checks.md` and `branch-checks.md`, the text on the quick check of batch 55.
Same cause: N/A — no fault is fixed. The registry already keeps three long rules in their own files (`switch-offs.md`, `ui-source.md`, `env-config.md`); this change uses the same form.
Single source: the text of HE-REAL-SERVICE-RUN lives only in `real-service-run.md`, and the text on `shipping.pre_push_checks` only in `push-checks.md`; each old place says when to open the new file.

## Decisions + authorization

Blockers: None
Authority: Autonomous — the coordinator's messages authorize local commits and checks on this branch; the coordinator owns review, push and delivery.

- Rule text is tested with Claude only: the owner decided this on 24 Dec 2026. No Codex run is made, so how Codex reads these texts is not known.
- Order: this change lands after the code of batches 55, 87, 89, 90 and 91, because its sentences describe that code.

## Acceptance + steps

- [x] Logic: each rule text agrees with the code of its batch → N/A — text for agents; a Reader compares the text with the code, see Verification
- [x] Logic: each moved sentence keeps its meaning and its conditions → N/A — a one-time comparison of the old and the new text; Verification gives its result
- [x] Logic: each file stays inside its size limit and each link works → `tests/test_skill_links.py::test_distributed_skills_fit_the_codex_skill_limit` and `tests/test_skill_links.py::test_distributed_skill_links_resolve`
- [x] Logic: a Claude session acts right on the changed texts, and a blind judge grades it → N/A — a model reads the text; Verification gives the result

## Baseline + execution

Result: Passed
Evidence: Before this change, `requirements.md` has 36,000 of 36,000 bytes and `checks.md` 35,975 of 36,000.
Execution: One builder; this plan, then one commit with the texts.

## Risks + recovery

A reader of a moved rule opens one more file. The old place says when, and links it. An open branch that edits a moved sentence gets a merge conflict there; its edit goes into the new file. Recovery: revert the commit.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On 24 Dec 2026, on `60ac003be` as the base, with the code of batches 91, 90 and 87 below it: each sentence of the two old rule files was looked up in the new files; no rule is lost, and three short sentences have new words with the same meaning. The test files `tests/test_skill_links.py` and `tests/test_agent_doc_cases.py` passed. Static and quick passed; rest failed only at `source-freshness` (HTTP 403). `requirements.md` has 28,087 bytes and `checks.md` 32,051.
Reader: two new sessions read the changed texts against the code. Five points are repaired: when to open each of the two new files, the form of the `Proposal` yes, which `DESIGN.md` line keeps the proposal, and a spec that the check does not name.
Claude case: a new Claude session answered seven cases from the final texts (a payment call, an MCP call beside an open code change, a failed last MCP call, a native picture in one commit with code, a nightly spec, a yes for `DESIGN.md`, a CI step with a line after the check). A blind judge passed all seven, and failed a false reply on each of its four planted mistakes. It ran by hand with two sessions, not through `tests/agent_checks.py --judge`, because the Claude command is not signed in on this machine.
Texts of batch 55: they moved here with no new word. Fifteen readers read them on their own branch; the last one gave each answer right. A Claude session followed them in an agent run, and a blind judge passed its eleven points and graded 18 control replies as the key says.
Codex case: N/A — the owner chose the Claude test only (24 Dec 2026). These texts are not tested with Codex.
E2E: N/A — no user journey.
Real service: N/A — no outside service is called.
AI calls: N/A — no model call in changed code.
Retro: No fault on the base branch; two files at their size limit asked for the split. No new check.

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the PR and lands it.
