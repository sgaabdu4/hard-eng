# Review brief rules: the review bundle names the rules that the changed plans cite, so a part a rule requires is not called extra work

Status: Draft

## Outcome + scope

A reviewer no longer calls a rule-required change extra work. When the changed plans cite rule IDs (`HE-*` from Hard Eng's requirements, `REQ-*` from the project's), the open review bundle names each cited ID once, says where its text lives, and adds one fixed line: a part that one of these rules requires is not extra work, so judge it against the rule. The IDs come from the changed plan texts that the bundle already reads, with no rule run and no stored state, and the part adds bytes only when a plan cites an ID. The PR uses `Refs #1135`. Non-goals: a rule that no changed plan cites, closing review rounds, and the debt record, which the reported finding never reached because the branch's own new code raised it.
Journeys: N/A — no user-facing journey; Hard Eng's review brief changes.

## Sources + coverage

Sources: issue #1135 with its comments, item 9, read in full; the coordinator's task message of 13 Dec 2026, read in full; the coordinator's decision message of 13 Dec 2026 (the reported case, the cited-rules shape, decisions 1 and 2), read in full
Reviewer: Pending — the coordinator starts the second reader on this plan's first commit
Deliverables: None

- #1135 item 9, pass the rule findings that the change fixes into the review brief: In scope — The open review bundle names each rule ID that a changed plan cites, with one line that a part a cited rule requires is not extra work
- #1135 item 9, the reported case, a shared part that the same-part rule required, called more than needed: In scope — The open review bundle names each rule ID that a changed plan cites
- #1135 item 9, the bundle stays the same when no changed plan cites a rule: In scope — with no changed plan, or no cited ID, the bundle holds no such part
- #1135 item 9, findings outside the reported case, such as a rule that no changed plan cites: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 13 Dec 2026: "1 accepted for findings outside the reported case."
- #1135 "Seen once" needs a second sighting or a repro first: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 13 Dec 2026: "2 accepted: build it now, as a Later — coordinator row with the ADR 0003 authority form; the red test reproduces the missing brief text."
- Coordinator, the smallest fix that reaches the reported case: In scope — The open review bundle names each rule ID that a changed plan cites
- Coordinator, keep it small and bounded: In scope — the part has its own byte cap, so the diff room and the cut-file list stay the same
- Coordinator, hook work: In scope — hook_work on an installed project shows head at or under base for each entry

## Repository context

Owners: `.hooks/challenge_bundle.py` (`open_bundle`, the open review bundle, which already reads the changed plan texts), `.hooks/requirement_registry.py` (`REQUIREMENT_ID`, the rule ID form).
Same cause: `open_bundle` passes commits, changed plan parts and the diff, and nothing about the Hard Eng findings that the change clears, so a reviewer sees a rule-required change, such as a shared part that clears a copy finding, as more than needed (#1135 item 9).
Single source: the rule ID form stays `REQUIREMENT_ID`; the bundle stays `open_bundle`.

## Decisions + authorization

Blockers: Second reader — the coordinator starts it on this plan's commit; its findings come back to this builder.
Handoff: Clarification
Authority: Autonomous — the coordinator's task message: "#1135 item 9, the review brief does not name the Hard Eng rule findings that the branch clears ... Keep it small and bounded; Refs #1135."

## Acceptance + steps

- [ ] Regression: The open review bundle names each rule ID that a changed plan cites, with one line that a part a cited rule requires is not extra work, through `challenge.prompt_for` → `tests/test_challenge_bundle.py::test_the_open_bundle_names_the_rules_that_the_changed_plans_cite` (fails before the fix in `.hooks/challenge_bundle.py`)
- [ ] Logic: with no changed plan, or no cited ID, the bundle holds no such part → `tests/test_challenge_bundle.py::test_the_open_bundle_names_no_rules_when_no_plan_cites_one`
- [ ] Logic: the part has its own byte cap, so the diff room and the cut-file list stay the same → `tests/test_challenge_bundle.py::test_the_cited_rules_part_keeps_to_its_own_cap`
- [ ] Logic: hook_work on an installed project shows head at or under base for each entry → N/A — a measure; result in Verification

## Baseline + execution

Result: Pending
Evidence: Pending
Execution: One builder, this session. The red test is committed first, then the fix. Reviews run through `challenge`.

## Risks + recovery

A plan that cites many rules crowds the bundle. Recovery: the part has its own byte cap. A plan that cites a rule for a part the rule does not require. Recovery: the line asks the reviewer to judge the part against the rule, not to accept it.

## ux_reference

N/A — Hard Eng internals; no visible UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey changes.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI call is added.

Delivery target: Merge
Delivery: Pending — required remote proof.
