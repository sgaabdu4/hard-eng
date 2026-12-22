# Daily tool pins and the check state that one test leaves for the next

Status: Complete

## Outcome + scope

The mise pin moves to 2026.12.14 in the pin table and every workflow line, and each test starts with no install result and no gate left to CI from an earlier test's check, so these two records no longer make a test's result depend on test order (#1705); non-goals: no other pin moves, the two dated holds stay, and no change to how a real check records installs or leaves gates to CI.
Journeys: N/A — the change is a tool version and a test fixture; no app screen or message flow changes.

## Sources + coverage

Sources: the scheduled daily tool version task prompt, read in full; issue #1705, read in full.
Reviewer: One second reader read only the two sources and this plan and gave 4 points. Repaired: a row for findings from the new mise version; a row for the copies of the version; the reason why the reset is in the test fixture; the scope and acceptance rows name the two records and claim no more. It found no client or project name.
Deliverables: None

- mise pin that the daily `tool-pins` check names: In scope — the daily pin check finds no pinned tool behind its newest stable release without a hold
- The same version in every file that holds it: In scope — each workflow line that starts mise names the version of the pin table
- New findings from the new tool version on Hard Eng's own code: In scope — the gates of `check` give no finding with mise 2026.12.14
- Test order fault of #1705 (an earlier test's failed install changes the owed reason): In scope — `INSTALLS` and `CI_LEAVES` from the check of an earlier test change nothing in the next test
- Same kind of state in the other module-level sets and maps that a check fills (#1705 Suggestion): In scope — `INSTALLS` and `CI_LEAVES` from the check of an earlier test change nothing in the next test
- "one owner that each check run starts empty" (#1705 Suggestion): In scope — `INSTALLS` and `CI_LEAVES` from the check of an earlier test change nothing in the next test

## Repository context

Owners: `.hooks/tool_setup.py` (`TOOL_VERSIONS`) and the mise package lines in `.github/hard-eng.yml`, `.github/workflows/hard-eng.yml` and `.github/workflows/canary.yml`; `.hooks/process_group.py` (`INSTALLS`, emptied by `read_installed` at the start of each real check); `.hooks/gate_schedule.py` (`CI_LEAVES`, set or cleared by `quick_groups` in `.hooks/reports.py` in each real check); `tests/conftest.py` (`own_temporary`, the per-test reset that already empties `STATIC_RUN`). A real check already starts both records empty, so the missing reset was only between tests, and it goes in the fixture that owns the per-test reset.
Same cause: `2e947c886c` put the `STATIC_RUN` reset in `own_temporary` for the same kind of state; it helped for that record only. A probe that logs what each test leaves found two more: `INSTALLS` (left by `tests/test_plans.py`, `tests/test_check_controls.py`, `tests/test_quick_check.py`, `tests/test_runner.py` and `tests/test_tool_execution.py`) and `CI_LEAVES` (left by `tests/test_resolved_settings.py` and `tests/test_single_gate_coverage.py`). Both are reset here. With `CI_LEAVES` left set, tests in `tests/test_proof_packages.py`, `tests/test_proof_kept.py` and `tests/test_regression_red.py` fail on `develop`. The probe also watched `STOPPED` and ran over about 86% of the tests; it was stopped there, because a rebase changed files under it. The other module-level sets and maps in `.hooks` were read, not probed: most have a path in the key or are emptied by the code that fills them, and no failing order is known for the rest.
Single source: `TOOL_VERSIONS` in `.hooks/tool_setup.py` owns the mise version; the workflow lines copy it because CI starts mise before Hard Eng runs, and `tests/test_tool_pins.py` checks that they agree; searched the repository for `2026.12.13` and moved all five copies. `own_temporary` in `tests/conftest.py` owns the per-test reset of module state; searched `tests/` for other resets of the two records and found only resets inside single tests, which stay.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the scheduled task says "move each stale pin to the newest stable release it names" and "New findings from a new tool version on Hard Eng's own code: fix the code in its own commit first"; AGENTS.md says "Repair every code finding (unrelated too) in its own commit first" (scheduled task prompt and AGENTS.md, this session).

## Acceptance + steps

- [x] Regression: `INSTALLS` and `CI_LEAVES` from the check of an earlier test change nothing in the next test → `tests/test_regression_owed.py::test_the_check_of_an_earlier_test_leaves_no_state_for_the_next` passes for both cases; fixed file `tests/conftest.py`
- [x] Logic: the daily pin check finds no pinned tool behind its newest stable release without a hold → N/A — no test reads the live release feeds; `python3 .hooks/hard-eng.py tool-pins` exits 0 with 31 checked
- [x] Logic: each workflow line that starts mise names the version of the pin table → `tests/test_tool_pins.py::test_no_started_tool_takes_a_floating_version`
- [x] Logic: the gates of `check` give no finding with mise 2026.12.14 → N/A — the gates themselves are the proof; `check --base origin/develop` reports no failed gate
- [x] Logic: the CI start line installs mise 2026.12.14 → N/A — the CI runs on the PR start it; `bun x --package=@jdxcode/mise-darwin-arm64@2026.12.14 mise --version` prints `2026.12.14`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`946085a6a3`), `tool-pins` failed for mise only (pinned 2026.12.13, newest stable release at least 2 days old 2026.12.14). The PR's CI shard 5 failed `tests/test_regression_owed.py::test_a_gate_with_no_language_owes_the_proof` with "the install or code generation of . failed in this check". On the same tree, `tests/test_plans.py` before that test gave `1 failed, 91 passed`, and the test alone passed.
Execution: Single builder. Plan first, then the failing order test, then the fixture fix, then the pin move, each its own commit; then `check`, `challenge`, hook work and the PR into `develop`.

## Risks + recovery

The reset runs before each test; a test that sets one of the two records in its own body or fixtures keeps that value, because autouse fixtures start first. Recovery: revert the commits of this PR on `develop`.

## ux_reference

N/A — no screen changes; the change is a tool version and a test fixture.

## Verification

Result: Passed
Evidence: On the branch rebased on `origin/develop` (`94157bf4a7`): `tool-pins` exits 0 with 31 checked. The order test fails for both cases on the tree before the fix (`2 failed`) and passes after it (`2 passed`); `check` also proved it on the code before the fix (`1 proved, 0 failed, 0 owed`). The 16 test files that fill or read the two records, or read the pins, passed (1,211 tests). `check --base origin/develop` on these commits: 20 gates passed, none failed; performance, tests and security run in CI. Hook work: the run on a real project and the standard run, before the last rebase and with the same hook change: `counts head <= base: yes` and `CPU difference inside the control band: yes` for stop, pre-push, session, guard and guard-sibling. Independent review: clean at `c73b259251`, by a reviewer of another model family. Not checked here: the GitLab install line, Windows, and the Linux and x64 runners before CI.
E2E: N/A — no user journey; a tool version and a test fixture change.
Real service: N/A — no outside service call changes.
AI calls: N/A — no AI or paid-media calls.
Retro: Escaped bug — the state that one test leaves for the next was on `develop`, where the test gate passes or fails by test order; prevention `tests/test_regression_owed.py::test_the_check_of_an_earlier_test_leaves_no_state_for_the_next`. CI shard failure of this PR — same cause, same test. First fix emptied one record of two — the probe over all tests found the second; the test holds both orders. `check` refused the plan with an open `Reviewer:` line — HE-SOURCE-COVERAGE. Five local tests read an old compiled `tool_setup` after the rebase — None: a rebase wrote two versions of one size in one second while tests ran; CI starts from a clean checkout; the step is to run no tests during a rebase. Two local security scans ran out of time — None: machine load; the third scan passed on the same bytes.

Delivery target: Merge
Delivery: Pending — required remote proof.
