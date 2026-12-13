# Review brief rules: the review bundle names the recorded Hard Eng findings that the change clears

Status: Draft

## Outcome + scope

A reviewer no longer calls a rule-required change extra work. When a branch lowers counts in the project's debt record (`hard-eng.debt.json`), the open review bundle lists each recorded rule or gate line whose count dropped between the bundle's start and the reviewed revision, with both counts, under a byte cap. The lines come from the record at each commit, read from git, with no new stored state and no rule run. With no record, an unchanged record or a record that cannot be read, the bundle is the same as today. The PR uses `Refs #1135`. Non-goals: findings that were never recorded (a finding on the branch's own new lines, or any finding in a project with no debt record), closing review rounds, and any change to how findings are recorded.
Journeys: N/A — no user-facing journey; Hard Eng's review brief changes.

## Sources + coverage

Sources: issue #1135 with its comments, item 9, read in full; the coordinator's task message of 13 Dec 2026, read in full
Reviewer: Pending — the coordinator starts the second reader on this plan's first commit
Deliverables: None

- #1135 item 9, pass the rule findings that the change fixes into the review brief: In scope — The open review bundle lists each recorded debt line whose count the change lowers
- #1135 item 9, the bundle stays the same when nothing recorded is cleared: In scope — with no debt record, an unchanged record or an unreadable one, the bundle holds no such part
- #1135 item 9, findings that were never recorded: Proposal — not covered; the debt record is the only deterministic record of findings at the branch point, and running every rule at the branch point is not bounded
- #1135 "Seen once" needs a second sighting or a repro first: Proposal — the coordinator's order is the authority, and the red test reproduces the missing brief text, not the reviewer's verdict
- Coordinator, keep it small and bounded: In scope — the part has its own byte cap, so the diff room and the cut-file list stay the same
- Coordinator, hook work: In scope — hook_work on an installed project shows head at or under base for each entry

## Repository context

Owners: `.hooks/challenge_bundle.py` (`open_bundle`, the open review bundle), `.hooks/debt.py` (`base_record`, the debt record at a commit).
Same cause: `open_bundle` passes commits, changed plan parts and the diff, and nothing about the Hard Eng findings that the change clears, so a reviewer sees a rule-required change, such as a shared part that clears a copy finding, as more than needed (#1135 item 9).
Single source: the record at a commit stays `debt.base_record`; the bundle stays `open_bundle`.

## Decisions + authorization

Blockers: Second reader — the coordinator starts it on this plan's first commit; its findings come back to this builder. Proposals for the coordinator: not covered; the debt record is the only deterministic record of findings at the branch point, and running every rule at the branch point is not bounded | the coordinator's order is the authority, and the red test reproduces the missing brief text, not the reviewer's verdict
Handoff: Clarification
Authority: Autonomous — the coordinator's task message: "#1135 item 9, the review brief does not name the Hard Eng rule findings that the branch clears ... Keep it small and bounded; Refs #1135."

## Acceptance + steps

- [ ] Regression: The open review bundle lists each recorded debt line whose count the change lowers, with both counts, through `challenge.prompt_for` → `tests/test_challenge_bundle.py::test_the_open_bundle_names_the_recorded_findings_that_the_change_clears` (fails before the fix in `.hooks/challenge_bundle.py` and `.hooks/debt.py`)
- [ ] Logic: with no debt record, an unchanged record or an unreadable one, the bundle holds no such part, and a record whose counts only rise or whose schedule alone changes adds none → `tests/test_challenge_bundle.py::test_the_open_bundle_names_no_cleared_findings_when_none_drop`
- [ ] Logic: the part has its own byte cap, so the diff room and the cut-file list stay the same → `tests/test_challenge_bundle.py::test_the_cleared_findings_part_keeps_to_its_own_cap`
- [ ] Logic: hook_work on an installed project shows head at or under base for each entry → N/A — a measure; result in Verification

## Baseline + execution

Result: Pending
Evidence: Pending
Execution: One builder, this session. The red test is committed first, then the fix. Reviews run through `challenge`.

## Risks + recovery

A long list of cleared lines crowds the bundle. Recovery: the part has its own byte cap and is clipped by line. A record that cannot be parsed at one commit. Recovery: the part is left out and the review goes on as today.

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
