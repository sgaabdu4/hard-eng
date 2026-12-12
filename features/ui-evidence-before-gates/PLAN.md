# A failed UI evidence step no longer stops the gates

Status: Ready

## Outcome + scope

Issue #944 is fixed. In the local full Complete check, a failed UI evidence step no longer stops the check before the gates. The gates run, and the UI evidence failure is listed at the end with the other rule findings, so the check still fails. Non-goals: the quick check, which still stops at once; pre-push, which already lists every failed record.
Journeys: N/A — Hard Eng has no app screens; the change is the order of a check.

## Sources + coverage

Sources: issue #944 body and its comments of 7 and 8 Dec 2026, read in full
Reviewer: N/A — one short issue with two short comments.
Deliverables: None

- #944 problem: a failed UI evidence step stops `check --full`, and the stages after it do not run: In scope — a failed UI evidence step still runs the gates and lists both
- #944 fix: run every stage that does not depend on UI evidence, and list all failures in one report: In scope — a failed UI evidence step is listed beside the rule findings
- #944 acceptance: a failing test first, then the gate runs and its result is listed: In scope — a failed UI evidence step still runs the gates and lists both
- #944 acceptance: wall time no worse; the stages keep their parallel runs: In scope — The gates run in the same parallel schedule
- #944 comment of 7 Dec: a failed plan form stage stops the check before the whole-project rows are listed: In scope — a plan refusal waits until the gates have run
- #944 comment of 8 Dec: `judged_stage` runs before `run_gates`, so a missing plan hides a format fault: In scope — a plan refusal waits until the gates have run

## Repository context

Owners: `.hooks/comments.py` `validate_rules` runs the UI evidence step; `.hooks/debt.py` `checked_rules` defers `RuleFindings` until the gates have run (#1074); `.hooks/change_size.py` `deferred_stage` defers plan refusals (#1028).
Same cause: #1074 and #1028 deferred rule findings and plan refusals, but the UI evidence step still raised a plain `ValueError`, which `checked_rules` does not catch. It also ran only after the rule findings passed. The UI source, instruction and text wall checks after the rule findings also raised a plain `ValueError`, so they stopped the full check the same way; in the full check they now join the rule findings too. Searched: `validate_local_ui_proof` callers (`comments.validate_rules`, `push_text`); pre-push already collects each failure in one list.
Single source: the UI evidence text stays in `local_ui_proof.local_ui_proof_problem`; the deferral uses the one `RuleFindings` type of `debt.py`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Coordinator brief of 12 Dec 2026: land #944 on the same branch as #924.

## Acceptance + steps

- [ ] Regression: a failed UI evidence step still runs the gates and lists both (`.hooks/comments.py`) → `tests/test_rules_then_gates.py::test_a_failed_ui_evidence_step_still_runs_the_gates_and_lists_both`
- [ ] Logic: a failed UI evidence step alone fails the check after the gates have run → `tests/test_rules_then_gates.py::test_a_failed_ui_evidence_step_alone_fails_the_check_after_the_gates`
- [ ] Logic: a failed UI evidence step is listed beside the rule findings → `tests/test_rules_then_gates.py::test_a_failed_ui_evidence_step_is_listed_beside_rule_findings`
- [ ] Logic: the quick check never runs the UI evidence step → `tests/test_local_ui_proof.py::test_the_quick_check_never_runs_the_local_ui_proof`
- [ ] Logic: a text wall refusal waits for the gates beside a failed UI evidence step (review round 1) → `tests/test_rules_then_gates.py::test_a_text_wall_refusal_waits_for_the_gates_beside_a_failed_ui_evidence_step`
- [ ] Logic: a plan refusal waits until the gates have run (on develop since #1028) → `tests/test_quick_check.py::test_the_full_and_quick_checks_run_their_gates_before_they_report_a_plan_refusal`
- [ ] The gates run in the same parallel schedule → N/A — not checked by a test; the change moves no gate and touches no scheduler code

## Baseline + execution

Result: Passed
Evidence: Base develop `9932c10d2`. On the base code the three new tests failed: two with `ValueError: UI evidence: capture the changed screen` raised before any gate ran, and the rule findings case printed the TODO finding with no UI evidence line (3 failed, 2 passed).
Execution: one builder; failing tests first, then the fix in `comments.validate_rules`.

## Risks + recovery

- A Complete check with no UI evidence now spends the gate time before it fails. That is the asked behavior: each later fault shows in the same run.
- Recovery: revert the fix commit.
- Review declined: .hooks/comments.py:838 .hooks/push_text.py:294 the full check that pre-push starts with no saved pass now runs the gates before it refuses missing UI evidence :: pre-push runs the same full check, so it lists every failure in one run, which is what #944 asks; a push with no clean look record is still refused first, at the challenge step

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — a check; proved by focused tests.
Real service: N/A — no outside service.
AI calls: N/A — no AI call.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
