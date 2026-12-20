# Backlog batch 6: the process list keeps whole commands on any Python build

Status: Complete

## Outcome + scope

One open issue gets a test that fails on develop and a fix at the owner of the fault: #1497 (five tests fail on a Python 3.14 build). Non-goals: no new check, option, module or dependency; no Python version pin; no test skipped or made weaker.
Journeys: N/A — no person uses a screen or a message here; the fix changes a process list.

## Sources + coverage

Sources: the coordinator's builder brief of 20 Dec 2026 for this batch (`builder-brief.md`), read in full; issue #1496 (body), read in full; issue #1497 (body), read in full.
Reviewer: A second reader read only the three sources and the first version of this plan. It found 14 missing items: the xdist check and its stop rule, the owner of the kill line, the plan-only branch, the scratch Python and the worktree `.venv`, the choice of a new red test for #1497, the red proof, the browser fixture, the Retro line, the plan-alone first commit, the repair of every finding, the empty test list, the file with room, the closing proof and "partly fixed", and #1497's "every Python version". It found 5 rows with a wrong status: the peak, the failed test names and the rerun behind UTC were put off with no brief words; the hook rule and the brief's "do not push" list were put off though they bind now. It found 8 acceptance lines whose rule no source states: the worker count 7, the choice of 9.04 GB, the forms of the count, the words of the kill line, the `-n auto` limit, the xdist compare, the old-stop tests and the missing race test file. It found 4 rows not copied word for word. Each now has a row, a corrected status with the brief's words, a line that names its source or marks the builder's design, or copied words; the rerun behind UTC row left, as no source names it. The coordinator's ruling of 20 Dec 2026 then took #1496 out of this branch; its rows gave way to one `Later` row.
Deliverables: None

- Brief, "The owner ordered the open issue count to go down.": In scope — gives, for each issue, which faults are gone and which stay open
- #1496, "The tests gate of `check --full` picks its worker count from the CPU count only.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026: "#1496 leaves this branch and gets its own pull request"
- #1497, "Five Hard Eng tests fail on Python 3.14 and pass on Python 3.12.": In scope — `process_table` and the race test read whole command lines when `COLUMNS` is set
- #1497, "Expected: pass on every Python version that `requires-python` allows, or one pinned version for the tool environment.": In scope — the two test files pass on 3.12, 3.13 and 3.14
- #1497 brief, "First find the cause of each of the five failures.": In scope — the cause of each failure is in the builder's log
- #1497 brief, "Make a Python 3.14 environment in a scratch folder … Do not change the worktree's own `.venv`. Keep the failing output in your log.": In scope — the two test files pass on 3.12, 3.13 and 3.14
- #1497 brief, "If the code under test behaves wrongly on 3.14: fix it so that the five tests pass on 3.12 and on 3.14.": In scope — `process_table` and the race test read whole command lines when `COLUMNS` is set
- #1497 brief, "A new test commit is not needed where the five existing tests are the red proof on 3.14; say so in the plan row, with the log.": In scope — a new test fails on every Python build while `COLUMNS=80`
- #1497 brief, "If only the tests are wrong (they assert a detail that the two versions do differently and the code is right on both): repair the tests so that they prove the same outcome on both versions.": In scope — `process_table` and the race test read whole command lines when `COLUMNS` is set
- #1497 brief, "Do not pin a Python version. If neither path works, stop and report the cause; the pin is my decision.": In scope — no Python version pin
- #1497 brief, "Proof: the two test files on 3.12 and on 3.14, with pass counts.": In scope — the two test files pass on 3.12, 3.13 and 3.14
- #1497 suggestion, "If the code is right for both, pin the tool environment's Python in one place so that every checkout runs the same version.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "Do not pin a Python version. If neither path works, stop and report the cause; the pin is my decision."
- Brief, "If a red test cannot be made for an issue because the fault is already gone, do not change code for it. Record the proof (test name or code line) in your report so the coordinator can close it.": In scope — each regression test failed on the unchanged code
- Brief, "a test file that holds a `Regression:` test must load on the code before its fix: read a name that the fix adds at call time, not at load time. Prove it before you report with" the red proof script, "(each line `RED`, last line `bad: 0`)": In scope — the red proof prints `RED` for each regression test and ends `bad: 0`
- Brief, "A test that starts a real browser asks for the `browser` fixture.": In scope — no test of this plan starts a browser
- Brief, "The smallest change at the owner of the fault. No new module unless a file would pass 1,000 lines; if you add one, the plan has a row that says why. No new check, no new option, no new dependency.": In scope — no new module, check, option or dependency
- Brief, "No check becomes weaker. Name the tests that prove the old stops still stop.": In scope — the old stops still stop
- Brief, "No suppression, no skip marker, no ignore comment, no allowlist entry, no baseline.": In scope — no suppression, skip marker, ignore comment, allowlist entry or baseline
- Brief, "No hook becomes slower. Added work is allowed only when it is the fix itself and runs only in the fixed case; every other run costs the same.": In scope — the same `ps` process starts as before, with `ww` added
- Brief, "Say in your report which fixes touch code that a hook runs (Stop, pre-push, session, guard). The coordinator times them.": In scope — the report names each fix that touches a hook path
- Brief, "Every line that a fix prints has a test of its words.": In scope — the fix prints no new line
- Brief, "Where an issue names more than one form ("and the other forms that … already knows"), list the forms and give each a test row or a row that says it is open.": In scope — the two `ps` calls that cut lines
- Brief, "No code comment unless one terse line of "why" is needed. Never rewrite a whole file: small exact edits.": In scope — no code comment
- Brief, "No project, client or person name and no local path in a test, the plan, a commit message or a fixture.": In scope — no project, client or person name and no local path
- Brief, "Remove dead old code only in the functions you touch, and only with proof that nothing calls it.": In scope — no old code removed
- Brief, "A failing assertion must not print a mapping built from the process environment: assert on the one value.": In scope — no assertion prints a mapping built from the process environment
- Brief, "the escaped-bug step of `.agents/skills/he-learn/SKILL.md` applies to each. Keep it at the smallest scope: the regression test is the prevention. Write no new rule text and build no new check for it. If the skill asks for more than a test, name what it asks in your report and do not build it. Say on the plan's Retro line what you did.": In scope — each regression test failed on the unchanged code
- Brief, "Run the plan check, then commit the plan alone as the first commit.": In scope — each fix commit follows its own test commit, after this plan
- Brief, "One issue, one test commit, one fix commit." and "Commit count: at most 16 commits on the branch.": In scope — each fix commit follows its own test commit
- Brief, "After each fix run only its focused tests … Guard an empty list: never run `pytest` with no file argument.": In scope — focused tests after each fix name their files
- Brief, "When every issue is done, once: static, then quick (commands below). Repair every finding in its own commit, also one that is not from your change. Then check the commit order.": In scope — static and quick pass once at the end, each finding repaired in its own commit
- Brief, "check the size of each file you change, and move a test to a file with room before you squeeze one.": In scope — each changed file stays at or under 1,000 lines
- Brief, "Stop and report. Do not push. Do not open a pull request. Do not run `challenge` on your own branch. Do not set the plan to Complete: leave `Status: Ready`." and "Do not run the rest shard": In scope — the builder does not push, open a PR, run `challenge` or the rest shard, or set the plan to Complete
- Brief, "Say "partly fixed" where a part stays open.": In scope — gives, for each issue, which faults are gone and which stay open

## Repository context

Owners: `.hooks/process_group.py` (`process_table`) and `tests/test_update_race.py` (`workers_running`) (#1497).
Same cause: #1497 → `ps` cuts each line at the width that `COLUMNS` gives; under pytest the system Python 3.14 build loads GNU readline, which sets `COLUMNS=80` in the C environment, while the uv Python 3.12 build loads libedit, which does not (builder's probe, log outside the repository). A hook started from a terminal with `COLUMNS` set has the same fault on any Python. `browser_engine.running_commands` and `tests/agent_browser.py` already pass `ww`.
Single source: the process list → `process_group.process_table`; the race test's own listing → `workers_running`; both now pass `ww`, as `browser_engine.running_commands` does.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief of 20 Dec 2026 authorizes local commits and checks on this branch; the coordinator owns review, push and delivery.

## Acceptance + steps

- [x] Regression: `process_table` and the race test read whole command lines when `COLUMNS` is set: with `COLUMNS=80`, a process whose command is longer than 80 characters is listed with its whole command (#1497) → `tests/test_process_group.py::test_the_process_table_keeps_whole_commands_when_columns_is_set`; fixed files `.hooks/process_group.py` and `tests/test_update_race.py`
- [x] Logic: a new test fails on every Python build while `COLUMNS=80`, so the red proof and CI, which run Python 3.13 with libedit, see it fail; the five existing tests are red only on a GNU readline build (brief: "A new test commit is not needed where the five existing tests are the red proof on 3.14; say so in the plan row, with the log.") → `tests/test_process_group.py::test_the_process_table_keeps_whole_commands_when_columns_is_set`; the builder's log of the five failures on 3.14
- [x] Logic: the cause of each failure is in the builder's log: the four broker cases read `process_table`, and the race test reads `workers_running`, which cuts the same way (a test fault) → N/A — the builder's log of the five failures on 3.14, outside the repository
- [x] Logic: the two test files pass on 3.12, 3.13 and 3.14, with no Python version pin; the worktree `.venv` stays unchanged and 3.12 and 3.14 run from scratch environments → N/A — the builder's runs of `tests/test_process_group.py` and `tests/test_update_race.py` on each version, with pass counts
- [x] Logic: the fix prints no new line; the two `ps` calls that cut lines, `process_table` and `workers_running`, both pass `ww`; the same `ps` process starts as before, with `ww` added → `tests/test_process_group.py::test_the_process_table_keeps_whole_commands_when_columns_is_set`
- [x] Logic: `ps -Awwo` and `ps -axwwo` list whole commands on macOS → N/A — a helper agent ran both commands on macOS 27 for the coordinator: each exits 0 with no error text (second-hand)
- [x] Logic: the old stops still stop: a broker with no job is still stopped → `tests/test_process_group.py::test_stops_broker_without_a_job`
- [x] Logic: no new module, check, option or dependency; no suppression, skip marker, ignore comment, allowlist entry or baseline; no code comment; no project, client or person name and no local path; no old code removed; no assertion prints a mapping built from the process environment; no Python version pin; no test of this plan starts a browser → N/A — the static and quick checks and the coordinator's review of the diff
- [x] Logic: each fix commit follows its own test commit, after this plan, which the first commit holds alone after the plan check; each regression test failed on the unchanged code, and its failing output is in the builder's log; at most 16 commits; each changed file stays at or under 1,000 lines → N/A — the builder runs `plan_order.order_problem`, which must print `order: None`, and counts the lines of each changed file
- [x] Logic: the red proof prints `RED` for each regression test and ends `bad: 0` (brief) → N/A — the coordinator's red proof script, run by the builder
- [x] Logic: focused tests after each fix name their files, found by a search of `tests/` for the changed function; static and quick pass once at the end, each finding repaired in its own commit → N/A — the builder's logs
- [x] Logic: the builder does not push, open a PR, run `challenge` or the rest shard, or set the plan to Complete → N/A — the coordinator's review
- [x] Logic: the report names each fix that touches a hook path, and gives, for each issue, which faults are gone and which stay open, with "partly fixed" where a part stays open → N/A — the builder's final report to the coordinator

## Baseline + execution

Result: Passed
Evidence: The branch was built on develop `b4ac9f884` (its CI not checked here). On this machine the two #1497 files gave 5 failed and 46 passed on Python 3.14.4 and 51 passed on Python 3.12.16 at develop `6bb333da0` (builder's log); develop changed none of this plan's files between the two commits.
Execution: One builder. A test commit that fails on the unchanged code, then a fix commit. Focused tests after the fix; static and quick once at the end; the commit order check and the red proof. The coordinator runs `hook_work.py`, the rest shard, `challenge`, the Complete check, push and delivery.

## Risks + recovery

Not checked: the five tests on a macOS Python build with GNU readline; on macOS only the two `ps` commands ran (a helper agent, exit 0 each). The test sets `COLUMNS=80` in the test process; a `ps` that ignores `COLUMNS` and cuts lines another way is not covered. Recovery: revert the fix commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Coordinator runs at the reviewed commit b18b3bc2f on develop b4ac9f884: the static, quick and rest checks passed 5, 7 and 22 gates with exit 0; the commit order check printed `order: None`; the red proof printed 1 `RED` and `bad: 0`; round 1 of the independent review (Codex, a host session) was clean; `hook_work.py` against develop gave equal counts and CPU inside the control band for stop, pre-push, session, guard and guard-sibling. Builder's focused runs on this machine. The new test failed on the unchanged code on Python 3.13 (the listed command was cut at 80 columns); after the fix `tests/test_process_group.py` and `tests/test_update_race.py` gave 52 passed on Python 3.12.16 and 52 passed on Python 3.14.4 (5 failed and 46 passed there before), and with `tests/test_stop_checks.py` and `tests/test_agent_hooks.py` 206 passed on Python 3.13, before and after the rebuild on develop `b4ac9f884`. Static, quick, the commit order and the red proof on the rebuilt branch: in the builder's report.
E2E: N/A — no user journey; each fix is proved by its unit or fixture test.
Real service: N/A — no outside service is called.
AI calls: N/A — no model call.
Retro: An escaped fault from develop, now caught by a test that failed there, at the tests gate that should have caught it: the process table cut each command at the `COLUMNS` width (`tests/test_process_group.py::test_the_process_table_keeps_whole_commands_when_columns_is_set`). The escaped-bug step asks for a case at that gate before the fix, and nothing more here; no new rule text and no new check.

Delivery target: Merge
Delivery: Pending — required remote proof.
