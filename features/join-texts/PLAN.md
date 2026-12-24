# Two rule texts agree with the code: a join and `--plan`, the closing record (#1816)

Status: Complete

## Outcome + scope

The hotfix line says how a join is shipped. The `No model run` text names the reviews that are never closed without a reviewer. Non-goals: a code change.
Journeys: N/A — no person uses a screen; a person or an agent runs a command and reads its lines.

## Sources + coverage

Sources: issue #1816 (`1816.md`), read in full
Reviewer: N/A — one short source, read by the builder; no second reader checked the coverage.
Deliverables: None

- #1816, "The hotfix line says that a join and a release are shipped without `--plan`.": In scope — the hotfix line says how a join is shipped
- #1816, "The \"No model run\" text and the code agree.": In scope — the text names the reviews that are never closed without a reviewer

## Repository context

Owners: `AGENTS.override.md` and `.agents/skills/code-review/references/challenge.md`. Read on the code of `e983fbaba`: `plan_scope` in `.hooks/ship_scope.py` and `carried` in `.hooks/challenge_carry.py`.
Same cause: N/A — only two rule texts change and no code, so no test can fail before the change; both cases where a findings review is never settled are named.
Single source: each rule stays in its one text. Paths searched: `.agents` and `AGENTS.override.md`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner gave full authority for this backlog on 23 Dec 2026. Scope: local commits and checks on this branch; the coordinator owns review, push and delivery.
Decision: the text changes, not the code. A review by the builder's own agent counts for its run only, so the builder must not decline its findings and close it alone.
Codex case: not run, so Codex is not tested. The owner decided on 24 Dec 2026: "No, test with Claude only". Judged Claude case, 24 Dec 2026, one run each: a new agent answered from the new text, another from the old text, and a third graded both without knowing which was which: 3 of 3 points with the new text, 1 of 3 with the old. The tasks were answered on paper, not in a project, and this is not the run of `tests/agent_checks.py --judge`.

| Last review with findings, all answered, only plan files changed | Result |
| --- | --- |
| another agent, not a join | closing record, no reviewer |
| same agent as the builder, big change | one more review |
| a join | one more review |

## Acceptance + steps

- [x] Text: the hotfix line says how a join is shipped → N/A — rule text; the judged Claude case is in Verification.
- [x] Text: the text names the reviews that are never closed without a reviewer → N/A — rule text; the existing test `tests/test_challenge_same_model.py` holds the same-agent case.

## Baseline + execution

Result: Passed
Evidence: On the base commit `e983fbaba`, `pytest` on seven test files of the changed functions of this branch: 198 passed, exit 0.
Execution: One builder: this plan, a test commit that fails on the unchanged code, then the fix. The coordinator runs the code review through `challenge`.

## Risks + recovery

- `ship` takes the one plan of a big branch also for a join, so a join with exactly one plan for `PR` delivery is still refused. The text says so; the code does not change here.
- Cost: no new import, file read or process start on a path that Stop, pre-push, session or guard runs.
- Recovery: revert the commits of this issue; no stored state stays behind.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On this branch, `pytest` on the 10 test files of the changed functions: 546 passed, exit 0.
E2E: N/A — no user journey; the named tests run the command path.
Real service: N/A — no outside service is called in the tests.
AI calls: N/A — none.
Retro: Escaped fault on the base branch: two rule texts disagreed with the code.

Delivery target: Merge
Delivery: Pending — required remote proof.
