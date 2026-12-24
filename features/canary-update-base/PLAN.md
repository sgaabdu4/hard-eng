# The release canary judges an update against the base of the updater (#1819)

Status: Complete

## Outcome + scope

The update PR check of an installed project uses the base that the updater built on. Non-goals: a change to the updater.
Journeys: N/A — no person uses a screen; a person or an agent runs a command and reads its lines.

## Sources + coverage

Sources: issue #1819 (`1819.md`), read in full
Reviewer: N/A — one short source, read by the builder; no second reader checked the coverage.
Deliverables: None

- #1819, "The trial uses the base that the updater used for this project, from the updater's own function": In scope — the update PR check of a project that updates from another branch judges only the update commit
- #1819, "A project that updates from its default branch gives the same result as today.": In scope — a project on its default branch or with no update keeps the base of today

## Repository context

Owners: `release_canary.py` (`update_installed`) and `.hooks/update_runner.py` (`update_base`, the base the updater builds on). `release_canary.py` holds 1000 lines, so it gets no more lines: its two local imports of `SOURCE_FILE` become one at the top.
Same cause: `update_to` gives the check no base, so it has no such fault.
Single source: the base of an update stays in `update_base`. Paths searched: `.hooks` and the root scripts.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner gave full authority for this backlog on 23 Dec 2026. Scope: local commits and checks on this branch; the coordinator owns review, push and delivery.

## Acceptance + steps

- [x] Regression: the canary judged an update against the default branch → `tests/test_canary_update_base.py::test_the_update_pr_check_judges_from_the_base_of_the_updater`. The fix changes `release_canary.py`.
- [x] Logic: the update PR check of a project that updates from another branch judges only the update commit → `tests/test_canary_update_base.py::test_the_update_pr_check_judges_from_the_base_of_the_updater`
- [x] Logic: a project on its default branch or with no update keeps the base of today → `tests/test_canary_update_base.py::test_the_update_pr_check_judges_from_the_base_of_the_updater`

## Baseline + execution

Result: Passed
Evidence: On the base commit `e983fbaba`, `pytest` on seven test files of the changed functions of this branch: 198 passed, exit 0.
Execution: One builder: this plan, a test commit that fails on the unchanged code, then the fix. The coordinator runs the code review through `challenge`.

## Risks + recovery

- With no update branch the base stays the default branch.
- The test uses a made-up updater in the project; no real installed project was run.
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
Retro: Escaped bug on the base branch: the canary judged the wrong base → `tests/test_canary_update_base.py::test_the_update_pr_check_judges_from_the_base_of_the_updater`.

Delivery target: Merge
Delivery: Pending — required remote proof.
