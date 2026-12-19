# Count rule text returned before a shell chain fails

Status: Complete

## Outcome + scope

Grade reads from command output. Keep action success, source checks and write credit unchanged.
Journeys: N/A — only the offline grader changes.

## Sources + coverage

Sources: issue #1534 read in full
Reviewer: N/A — one short issue.
Deliverables: None

- Recorded chain: In scope — The Codex read counts when the last step exits 2.
- Missing rule: In scope — A failed command without the required line gets no credit.
- Subagent: In scope — A Codex subagent must return the installed rule even if its chain fails.
- Writes: In scope — Failed edits and shell writes get no credit.
- Other reads: In scope — Claude Bash and file reports count returned text under the same rule.

## Repository context

Owners: `tests/agent_actions.py` pools results. `tests/agent_rule_cases.py` checks subagent sources and writes.
Same cause: #1055 tightened source checks but did not cover failed chains. Searching all action success checks in tests found lost command text in the shared pool, file reports and subagent reads. Both clients keep the output. Skill names, captures and writes still need success.
Single source: Share one read filter in `tests/agent_actions.py` across both pools. Let the subagent check paths before using that filter.

## Decisions + authorization

Blockers: None
Authority: Autonomous — local plan, test and fix commits only. The coordinator owns independent review, completion and delivery.

## Acceptance + steps

- [x] Regression: The Codex read counts when the last step exits 2. Issue #1534 reproduction in `tests/agent_actions.py` → `tests/test_agent_doc_cases.py::test_rule_returned_before_ls_fails`
- [x] A failed command without the required line gets no credit. Issue #1534 suggestion → `tests/test_agent_doc_cases.py::test_failed_chain_without_rule`
- [x] Regression: A Codex subagent must return the installed rule even if its chain fails. Issue #1534 suggestion in `tests/agent_actions.py` and `tests/agent_rule_cases.py` → `tests/test_agent_rule_cases.py::test_subagent_read_before_chain_failure`
- [x] Failed edits and shell writes get no credit. Builder brief → `tests/test_agent_rule_cases.py::test_failed_subagent_writes`
- [x] Claude Bash and file reports count returned text under the same rule. Issue #1534 suggestion → `tests/test_agent_results.py::test_failed_bash_keeps_returned_rule_text`

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --base origin/develop --plan-stage Draft` passed on 8c2b99e25 after adding the Draft handoff. Both secret scans passed. Offline replay reproduced the missing sentence on the exit 2 command.
Execution: One builder. Commit the plan, then the failing pytest cases, then the shared filter. Replay the recorded failure offline. Independent review through challenge stays with the coordinator.

## Risks + recovery

An error or command name alone cannot prove a read. The output must contain the full required rule line or the complete sentence the case checks. Keep the installed path checks for subagents. Revert the filter if a missing line earns credit.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: Focused pytest run on the original grader had five failures and three passing controls. All eight passed after the fix. Offline replay of the original event went from missing the sentence to accepting the read. The 462 tests of the eight tool test files passed, and the 22 gates of the rest shard passed. After the rebase onto develop bf7b3ed70 the independent review, one round in a new session, was clean at `e1d77f80c`.
E2E: N/A — only recorded events enter the grader.
Real service: N/A — no service call changes.
AI calls: N/A — replay uses saved output.
Retro: Issue #1534 → `tests/test_agent_doc_cases.py::test_rule_returned_before_ls_fails`. The Draft check caught the missing handoff. HE-FILE-LENGTH caught the oversized test file. The subagent cases now live with the rule tests.
Delivery target: Merge
Delivery: Pending — required remote proof.
