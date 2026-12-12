# CI refuses an update PR whose waiting mark records nothing while the update changed a gate

Status: Complete

## Outcome + scope

CI's judge of a Hard Eng update PR refuses a bare waiting mark when the update changed a gate, and names the step: in the update branch's worktree, set any edits aside with `git stash`, run `git switch --detach`, then `update-pr`, which rebuilds the update when the base moved, folds the record into the update commit and replaces the branch. Before, the judge accepted the bare mark. An older `update-pr`, which has no record step, pushed it, the update merged, and the next PR's plain `adopt` records rule lines only. So the old findings of a widened gate were never recorded, and they blocked later PRs (#1166). An update that changed no gate keeps its bare mark, as before. Non-goals: plain `adopt` at a merged mark, which keeps recording rule lines only; marks that already merged.
Journeys: N/A — no product user journey; these are agent tool commands.

## Sources + coverage

Sources: issue #1166, read in full
Reviewer: N/A — one issue, read in full
Deliverables: None
Review declined: .hooks/debt_update.py:269 .hooks/debt.py:643 .hooks/debt_update.py:129 .hooks/debt_update.py:154 a record committed apart from the update commit after a bare mark is judged as the old rule-only hop, so a changed gate that fails in a way the record cannot hold can drop out of the scan :: the message now names `update-pr` in the update worktree, which folds the record into the update commit; the separate commit is the old rule-only path that this change leaves as it was; the owner's standing goal says "For challenging ignore stupid niche cases" (2026-12-10)
Review declined: .hooks/debt_update.py:272 features/bare-mark/PLAN.md:7 features/bare-mark/PLAN.md:39 tests/test_debt_update.py:362 plain `git stash` leaves a new untracked file in the detached checkout :: with the branch freed, `update-pr` records and publishes from its own tree of the committed branch, so the untracked file is neither lost nor published; same goal quote
Review declined: .hooks/debt_update.py:265 setup.py:804 .hooks/debt_update.py:80 a base gates file in the retired `families` form fails the gate comparison with a parser error :: 0 of the 34 harness projects hold a `families` form on their base branch, and `adopt --update` parses the base the same way today; same goal quote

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

- [x] CI refuses an update PR whose waiting mark records nothing while the update changed a gate, and accepts it once `adopt --update` records the old findings → `tests/test_debt_update.py::test_ci_refuses_a_waiting_mark_of_an_update_that_changed_a_gate_until_adopt_update_records_it`
- [x] The probe runs in CI only, so the local pre-push path starts no new process, and the record that holds the gate's finding is folded into the update commit, as `update-pr` folds it → `tests/test_debt_update.py::test_ci_refuses_a_waiting_mark_of_an_update_that_changed_a_gate_until_adopt_update_records_it`
- [x] The installed-project canary records the old findings with `update-pr`'s record step before its update PR check → `tests/test_release_canary.py::test_the_installed_canary_records_the_old_findings_before_its_update_pr_check`
- [x] The canary runs the installed update runner with no fallback for an updater older than it, since 33 of 33 installed projects run a release that has it; the fallback's own test goes with it, and the real update runner path stays proved → `tests/test_release_canary.py::test_the_update_target_moves_an_installed_project_to_the_candidate_from_a_local_host`
- [x] The CI message has the operator free the update branch first, so `update-pr` can rebuild the update when the base moved, and with no branch worktree it still folds the record into the update commit → `tests/test_debt_update.py::test_ci_refuses_a_waiting_mark_of_an_update_that_changed_a_gate_until_adopt_update_records_it`, `tests/test_debt_update.py::test_update_pr_folds_the_new_release_scan_into_the_update_commit`
- [x] The CI message has the operator set edits aside with `git stash`, so the update worktree is clean before the detach and `update-pr` records into the one update commit → `tests/test_debt_update.py::test_ci_refuses_a_waiting_mark_of_an_update_that_changed_a_gate_until_adopt_update_records_it`
- [x] The canary runs the record step of the release's own `update-pr` as a logged step, so its output and time land in the project log → `tests/test_release_canary.py::test_the_installed_canary_records_the_old_findings_before_its_update_pr_check`

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --plan-stage Draft` on the starting code (develop `be5259211` plus this plan): exit 0; performance, tests and security are left to CI.
Execution: the task owner builds it; a red test commit, then the fix commit; `challenge --local` and `check --plan-stage Complete` run at the end.

## Risks + recovery

A project on a release older than 9 Dec gets one failing CI run on its next update PR, and the message names the step that records it. One of the 34 harness projects already holds a merged bare mark; its next PR records rule lines only, as today. Recovery: revert the fix commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: `tests/test_debt_update.py` 25 passed; `tests/test_release_canary.py` and `tests/test_canary_installed_release.py` 55 passed; the judge's caller tests 273 passed; pyrefly 1.5.2 0 diagnostics; Semgrep performance rules 0 findings; `challenge --local` clean at `b6964d7bc`; `check --base origin/develop --plan-stage Complete` at the branch head, with performance, tests and security left to CI.
Retro: (1) Escaped bug: an update that a project's installed older `update-pr` pushed merged with a bare waiting mark; CI accepted it, plain `adopt` recorded rule lines only, and a widened Semgrep rule then blocked that project's merges; found by that project's full check and traced on 11 Dec (#1166) → `tests/test_debt_update.py::test_ci_refuses_a_waiting_mark_of_an_update_that_changed_a_gate_until_adopt_update_records_it`; the record step moved into `update-pr` on 9 Dec, but the judge kept accepting a bare mark, and no test ran an older `update-pr` against the new judge → step: a change that moves a step between releases checks what the previous release's code still sends. (2) The release compare runs the plain check, which leaves the security gate to CI, so it cannot prove a Semgrep rule change → None — the release of 11 Dec proved its rule change by scanning every project's SQL files with both rules; a compare step for the security gate is queued in the ideas list.
E2E: N/A — Hard Eng commands with no user journey; the tests run the real commands on fixture repositories.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI call.

Delivery target: Merge
Delivery: Pending — required remote proof.
