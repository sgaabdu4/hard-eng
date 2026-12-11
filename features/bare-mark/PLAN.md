# CI refuses an update PR whose waiting mark records nothing while the update changed a gate

Status: Ready

## Outcome + scope

CI's judge of a Hard Eng update PR refuses a bare waiting mark when the update changed a gate, and names the step: run `adopt --update` in the update branch's worktree, commit the record, and push it with `update-pr` from there. Before, the judge accepted the bare mark. An older `update-pr`, which has no record step, pushed it, the update merged, and the next PR's plain `adopt` records rule lines only. So the old findings of a widened gate were never recorded, and they blocked later PRs (#1166). An update that changed no gate keeps its bare mark, as before. Non-goals: plain `adopt` at a merged mark, which keeps recording rule lines only; marks that already merged.
Journeys: N/A — no product user journey; these are agent tool commands.

## Sources + coverage

Sources: issue #1166, read in full
Reviewer: N/A — one issue, read in full
Deliverables: None

- #1166, a merged bare mark leaves the old findings of the gates the update changed unrecorded, so they block later PRs: In scope — CI refuses an update PR whose waiting mark records nothing while the update changed a gate, and accepts it once `adopt --update` records the old findings

## Repository context

Owners: `.hooks/debt_update.py` (`judge_update`, the one place where CI accepts a bare mark; `changed_gate_keys` already names the gates a release changed).
Same cause: the record step moved into `update-pr` on 9 Dec, but a project runs the `update-pr` of the release it has installed, so its first update to a release with the step goes through an older `update-pr`.
Single source: the judge already re-derives the record that `adopt --update` writes; refusing the bare mark there sends every such update through that one record path.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's standing goal says "fix all the issues and ensure everything works" (owner, 2026-12-11)

## Acceptance + steps

- [ ] CI refuses an update PR whose waiting mark records nothing while the update changed a gate, and accepts it once `adopt --update` records the old findings → `tests/test_debt_update.py::test_ci_refuses_a_waiting_mark_of_an_update_that_changed_a_gate_until_adopt_update_records_it`

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --plan-stage Draft` on the starting code (develop `be5259211` plus this plan): exit 0; performance, tests and security are left to CI.
Execution: the task owner builds it; a red test commit, then the fix commit; `challenge --local` and `check --plan-stage Complete` run at the end.

## Risks + recovery

A project on a release older than 9 Dec gets one failing CI run on its next update PR, and the message names the step that records it. One of the 34 harness projects already holds a merged bare mark; its next PR records rule lines only, as today. Recovery: revert the fix commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
Retro: Pending
E2E: N/A — Hard Eng commands with no user journey; the tests run the real commands on fixture repositories.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI call.

Delivery target: Merge
Delivery: Pending — required remote proof.
