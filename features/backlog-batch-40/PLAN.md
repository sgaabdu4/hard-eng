# Read each plan once in the parent plan check

Status: Complete

## Outcome + scope

The parent plan check answers every child-step search of one run from one index. Non-goals: the other rows of the profile in the issue, any new check or option, and any change outside `.hooks/plan_parent.py` and `tests/test_plan_parent_index.py`.
Journeys: N/A — no screen or message changes; Stop only starts its gates sooner.

## Sources + coverage

Sources: Issue #1584, read in full; builder brief for batch 40 with its coordinator notes, read in full; coordinator rulings 1 to 3 on the batch 40 report, read in full.
Reviewer: A second reader (reasoning role) read only the two sources and the draft plan. It found 33 points: 11 missing rows, 5 rows with wrong words or decider, 13 weak acceptance lines and 4 claims to explain. Repaired: rows for the wanted gain, the repeat of the numbers, values from the rule, comments, line counts, cost of other runs, the scope stop, commit, check and report duties and safe assertions; the deferred rows name the ruling and lose the duplicate; three rows now hold the full words; the table gains rows for order, letter case and bad lines; the rule is a closed set of three facts; the read counts and the baseline are explained. Not repaired: no test counts the walk over all plans, because such a test would copy the code; the timing on the 373 plan tree proves it. The reader ran before the coordinator rulings and did not read them; ruling 2 later added a count test.
Deliverables: None

- #1584, one index for each run: In scope — Build one index of the plan snapshot per run and answer every child-step lookup from it
- #1584, what the check reports stays: In scope — Keep the folder boundaries, the name resolution, the order and the invalid parent lines that the check reports now
- #1584, the parent check itself: In scope — The parent check itself stays
- #1584, read count test: In scope — A test counts the plan text reads for a tree with many completed parents
- #1584, function timer and call count: In scope — time Stop from its start to the entry of the first gate with a function timer on `plan_parent.steps`. Count the calls
- Brief, part 1, one index from the kept values: In scope — Build the list "parent, then its steps" one time from the plan files and answer each `steps` call from it. Use the kept values that exist
- Brief, part 1, outside the scope: In scope — Outside such a scope, read again at each call, as on the base
- Brief, part 1, read count end: In scope — a tree with 50 Complete parents and 100 steps reads each plan text at most one time for this check
- Brief, part 1, red test first: In scope — a red test counts these reads on the base code first
- Brief, part 1, equal results end: In scope — each result, each order of results and each error text equals the base
- Brief, part 2, measure: In scope — Give launch to first gate for Stop on this repository, base and head, two runs each, in the report
- Brief, no red test: In scope — If no red test can be made for a part because the fault is gone, change no code for it
- Brief, one generated table: In scope — Prove equal results with one generated table
- Brief, table rows: In scope — Rows: no plan; one plan; a parent with no step; a step in a nested folder; a step beside its parent (not a step); a Parent line that names no plan; a Parent line that names two plans; a step named in `invalid`; two parents with the same short name; each status of parent and step
- Brief, table values: In scope — Each expected value comes from a run of the base code
- Brief, file changed between runs: In scope — A plan file that changes on disk between two runs in one process must give the new result. Pin it with a test
- Brief, Stop runs in the scope: In scope — Show that Stop runs inside one of them
- Brief, two files only: In scope — Change that file and its test only (`tests/test_plan_parent.py`). If another file must change, stop and report
- Brief, process starts: In scope — Stop, pre-push and the session hook read this code. Process starts must stay equal
- Brief, smallest change: In scope — The smallest change at the owner of the fault. No new check, no new option, no new dependency
- Brief, file size: In scope — no file passes 1,000 lines
- Brief, no weaker check: In scope — No check becomes weaker. Name the tests that prove the old stops still stop
- Brief, no suppression: In scope — No suppression, no skip marker, no ignore comment, no allowlist entry, no baseline
- Brief, no slower hook: In scope — No hook becomes slower
- Brief, closed table: In scope — A rule is a closed table. When a fix decides between results, write the few facts that decide it and give every combination one stated result
- Brief, old expectations: In scope — An existing test expectation never changes to fit new code
- Brief, printed words: In scope — Every line that a fix prints has a test of its words
- Brief, rule text report: In scope — say so at the top of your report
- Brief, new blocking rule report: In scope — Say at the top of your report if your change adds one
- Brief, forms of an issue: In scope — Where an issue names more than one form, list the forms and give each a test row or a row that says it is open
- Brief, plain names and comments: In scope — No project, client or person name and no local path in a test, the plan, a commit message or a fixture
- Brief, the wanted gain: In scope — remove about half of the time that Stop needs before its first gate
- Brief, repeat the numbers: In scope — The numbers are second-hand. Repeat them
- Brief, values from the rule: In scope — Take the expected values of a test table from the rule, never from the code's own output
- Brief, comments: In scope — No code comment unless one terse line
- Brief, file line counts: In scope — Before the first code commit, count the lines of each file that you will change
- Brief, no squeeze: In scope — Never squeeze code or delete tests to make room
- Brief, cost of other runs: In scope — every other run costs the same. Say in your report which fixes touch code that a hook runs
- Brief, stop when the scope must move: In scope — If the scope must open in another file, stop and report
- Brief, commit rules: In scope — a test commit that is red on the unchanged code, then a fix commit that makes it green; `Refs #1584` in commit messages; at most 30 commits; the commit order check prints `order: None`
- Brief, final checks: In scope — focused tests of each changed function, then static, quick and the rest shard, and each changed test file one time with `CI=true`
- Brief, report content: In scope — Report which stated faults are gone and which stay open, what you dropped and what you did not check
- Brief, safe assertions: In scope — A failing assertion must not print a mapping built from the process environment
- Brief, dead code: In scope — Remove dead old code only in the functions you touch, and only with proof that nothing calls it
- Coordinator ruling, 21 Dec 2026: not in this batch, the other rows of the profile in the issue (copied requirements): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- Coordinator ruling, 21 Dec 2026: not in this batch, the other rows of the profile in the issue (plan content): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- Coordinator ruling, 21 Dec 2026: not in this batch, the other rows of the profile in the issue (delivery fields): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- Coordinator ruling 1, tests in their own file: In scope — Move every test that this branch adds out of `tests/test_plan_parent.py` into a new file `tests/test_plan_parent_index.py`
- Coordinator ruling 1, old test file: In scope — The old file goes back to its base content, byte for byte
- Coordinator ruling 1, shared helpers: In scope — import them from the old test file or from the existing shared test helpers; do not copy them
- Coordinator ruling 1, own status test and three steps: In scope — the status test is its own test again, and the order row has three steps again
- Coordinator ruling 2, count test: In scope — the number of folder listings and of plan opens that the child-step searches of one run make does not grow with the number of searches
- Coordinator ruling 3, no other change: In scope — The fix in `plan_parent.py` stays as it is unless ruling 2 shows a fault. No new rule text

## Repository context

Owners: `.hooks/plan_parent.py` (`steps`, `close_problem`, `header`); the kept values are `keep` and `keeping` in `.hooks/project_files.py`; `plan_files` and `find_plan` stay as they are. The index is the list of plans under each folder, built one time from the plan files, plus the named parent of each step, kept after its first read. It is filled on demand, so the check opens no plan that the base does not open. A base profile on the tree of `2d71740f2` (373 plans) of the `close_problem` loop puts the time in the `is_relative_to` test that `steps` runs on every plan at every call: 139,419 calls. That loop reads plan text 386 times. The issue says 3,394 reads for a whole Stop run; this loop is a smaller part, and the difference is not checked.
Same cause: Fix → `89696f18e` kept the plan file list for one check call (helped: one Git listing). Searched: `steps` callers (`close_problem`, `may_ride_along`, `rides_on_steps`, `carried_by_steps`, `plan_progress._proofs`) get the index through `steps`. `plan_progress.progress_check` and `plan_order._parents` read the Parent line of changed plans only, one pass each. The copied requirement search is a separate row of the profile, put off above.
Single source: the child-step rule has one owner, `plan_parent.steps`, and it stays the only copy. `named_parents` answers another question from plan texts at a revision (it also takes a plan in the same folder), so it is not merged.

## Decisions + authorization

Blockers: None
Authority: Autonomous — the builder brief authorizes local checks and local commits; the coordinator reviews, pushes and opens the pull request.

## Acceptance + steps

- [x] Regression: the child-step search read each step's text twice and walked every plan at every call (#1584) → `tests/test_plan_parent_index.py::test_the_child_step_search_reads_each_plan_text_one_time` and `tests/test_plan_parent_index.py::test_more_searches_in_one_run_list_and_open_no_more_plans` fail before the fix in `.hooks/plan_parent.py` and pass after it.
- [x] Logic: One index (brief, part 1; #1584). Build one index of the plan snapshot per run and answer every child-step lookup from it. Build the list "parent, then its steps" one time from the plan files and answer each `steps` call from it. Use the kept values that exist: `keep` in the scope `keeping("listings")`. Outside such a scope, read again at each call, as on the base → `tests/test_plan_parent_index.py::test_the_child_steps_match_the_base_rule`: each row holds inside and outside the scope.
- [x] Logic: Read count (brief, part 1; #1584). A test counts the plan text reads for a tree with many completed parents: a tree with 50 Complete parents and 100 steps reads each plan text at most one time for this check; a red test counts these reads on the base code first → `tests/test_plan_parent_index.py::test_the_child_step_search_reads_each_plan_text_one_time`.
- [x] Logic: Equal results (brief, part 1 and limits; #1584). Prove equal results with one generated table: each result, each order of results and each error text equals the base. Keep the folder boundaries, the name resolution, the order and the invalid parent lines that the check reports now. Each expected value comes from a run of the base code. Take the expected values of a test table from the rule, never from the code's own output: the table is written from the rule below, and it must be green on the base code before the fix. Rows: no plan; one plan; a parent with no step; a step in a nested folder; a step beside its parent (not a step); a Parent line that names no plan; a Parent line that names two plans; a step named in `invalid`; two parents with the same short name; each status of parent and step. More rows: a parent with several steps; a name in another letter case; a bad line outside the parent's folder; a bad line in `invalid`; two bad lines; an empty line → `tests/test_plan_parent_index.py::test_the_child_steps_match_the_base_rule` and `tests/test_plan_parent_index.py::test_a_parent_closes_by_the_status_of_its_step` for each status of parent and step.
- [x] Logic: New run (brief, limits). A plan file that changes on disk between two runs in one process must give the new result. Pin it with a test → `tests/test_plan_parent_index.py::test_a_plan_changed_between_two_runs_gives_the_new_result`: it also changes a file between two calls outside the scope.
- [x] Logic: The old stops (brief, ends). The parent check itself stays. No check becomes weaker. Name the tests that prove the old stops still stop: `tests/test_plan_parent.py::test_a_parent_cannot_close_while_a_step_is_open`, `::test_two_parent_lines_fail` and `::test_a_step_cannot_be_open_while_its_parent_is_complete` pass unchanged. An existing test expectation never changes to fit new code → `tests/test_plan_parent.py` stays byte for byte as on the base and passes.
- [x] Logic: Scope (brief, limits). Show that Stop runs inside one of them: Stop's check is `gate_runner.check` under `keeping("references", "listings", "records")`, and the Stop hook itself is `agent_hooks.completion` under `keeping("listings")`. If the scope must open in another file, stop and report. `change_size.judged_stage` opens the scope only in a full check, not in Stop's quick check → N/A — a fact of the code; Verification cites it.
- [x] Logic: Measure (brief, part 2; #1584). Give launch to first gate for Stop on this repository, base and head, two runs each, in the report: time Stop from its start to the entry of the first gate with a function timer on `plan_parent.steps`. Count the calls. The numbers are second-hand. Repeat them. The wanted gain is to remove about half of the time that Stop needs before its first gate. This repository now holds 19 plan files, so the 373 plan tree of `2d71740f2` is measured too → N/A — a timing, not a test; Verification holds the numbers.
- [x] Logic: Hooks (brief, limits and ends). No hook becomes slower. Stop, pre-push and the session hook read this code. Process starts must stay equal; every other run costs the same. Say in your report which fixes touch code that a hook runs → N/A — `hook_work.py` output and the timings in Verification.
- [x] Logic: Change size (brief, limits and ends). The smallest change at the owner of the fault. No new check, no new option, no new dependency. Change that file and its test only (`tests/test_plan_parent.py`). If another file must change, stop and report. Coordinator ruling 1 moves the new tests to `tests/test_plan_parent_index.py`. no file passes 1,000 lines. No suppression, no skip marker, no ignore comment, no allowlist entry, no baseline. Remove dead old code only in the functions you touch, and only with proof that nothing calls it. No project, client or person name and no local path in a test, the plan, a commit message or a fixture. No code comment unless one terse line. Before the first code commit, count the lines of each file that you will change: `plan_parent.py` 403, `test_plan_parent.py` 864; the new `test_plan_parent_index.py` 199. Never squeeze code or delete tests to make room → N/A — the branch diff, the commit list and the line counts show it.
- [x] Logic: Closed rule (brief, ends). A rule is a closed table. When a fix decides between results, write the few facts that decide it and give every combination one stated result. Three facts decide whether a plan is a step of a parent. A: it is not in `invalid`. B: it sits in a folder below the parent's folder. C: what its `Parent:` line says. A or B false: no step and no error, for every C. A and B true: C names the parent (letter case ignored, as `find_plan` does) → a step; C is absent or names anything else → no step; C is bad (two lines, or empty) → the base error, for the first such plan in plan order. All else exactly as on the base. Where an issue names more than one form, list the forms and give each a test row or a row that says it is open: the forms of the line are the ones under C → `tests/test_plan_parent_index.py::test_the_child_steps_match_the_base_rule`.
- [x] Logic: No new words (brief, ends). Every line that a fix prints has a test of its words. The fix adds no printed line, no rule text and no blocking rule; say so at the top of your report. Say at the top of your report if your change adds one → `tests/test_plan_parent_index.py::test_the_child_steps_match_the_base_rule` asserts each base error text; the branch diff shows no new text.
- [x] Logic: Fault gone (brief, parts). If no red test can be made for a part because the fault is gone, change no code for it → N/A — the read count test must fail on the base code, and Verification holds its failing line.
- [x] Logic: Own test file (coordinator ruling 1). Move every test that this branch adds out of `tests/test_plan_parent.py` into a new file `tests/test_plan_parent_index.py`. The old file goes back to its base content, byte for byte. Shared helpers: import them from the old test file or from the existing shared test helpers; do not copy them. In the new file, the status test is its own test again, and the order row has three steps again → `tests/test_plan_parent_index.py::test_a_parent_closes_by_the_status_of_its_step` and `tests/test_plan_parent_index.py::test_the_child_steps_match_the_base_rule`.
- [x] Logic: Count of searches (coordinator ruling 2). For a tree of plans, the number of folder listings and of plan opens that the child-step searches of one run make does not grow with the number of searches. K searches and 3K searches on the same tree, each in one run scope, give equal counts. A folder listing here is one call of `plan_files`, which hands a search the whole plan list → `tests/test_plan_parent_index.py::test_more_searches_in_one_run_list_and_open_no_more_plans`.
- [x] Logic: No other change (coordinator ruling 3). The fix in `plan_parent.py` stays as it is unless ruling 2 shows a fault. No new rule text → N/A — the branch diff shows it.
- [x] Logic: Delivery steps (brief, flow and report). a test commit that is red on the unchanged code, then a fix commit that makes it green; `Refs #1584` in commit messages; at most 30 commits; the commit order check prints `order: None`; focused tests of each changed function, then static, quick and the rest shard, and each changed test file one time with `CI=true`; Report which stated faults are gone and which stay open, what you dropped and what you did not check; A failing assertion must not print a mapping built from the process environment → N/A — the commit list, the logs and the report show it.

## Baseline + execution

Result: Passed
Evidence: On the unchanged branch point `aa1445486`, `python3 .hooks/hard-eng.py check --base origin/develop --static --plan-stage Ready` ended with exit 0 and ran no gate, because nothing differed. `uv run pytest tests/test_plan_parent.py` ran 85 tests, all passed.
Execution: One builder. First slice: the red read count test and the table on base code, then the index.

## Risks + recovery

A kept answer could outlive a change to a plan file. The values live only while one `keeping("listings")` block is open, no code in such a block writes a plan, and the two-run test pins the new result. Recovery: revert the fix commit.

## ux_reference

N/A — no visual or printed change.

## Verification

Result: Passed
Evidence: Reviewed head `5ea5ddace`. Red on base code: the read count test fails with `assert (150, 2) == (150, 1)` and the count of searches test with `assert (66, 6) == (22, 2)` (`red-index.log`); the other 30 tests of the new file pass there. The coordinator's red proof has 2 RED lines and 0 bad (`l-red-proof-b40final.log`). After the fix, both test files run 117 tests, all passed, also with `CI=true` (`both.log`, `both-ci.log`, run at `3f4325ed3`; only this plan changed after it). The coordinator ran the 32 changed tests with `CI=true`, all passed, and the commit order check printed `order: None` (`light.log`). Static has 5, quick 7 and the rest shard 22 `PASS` lines, exit 0 (`static-final.log`, `quick-final.log`, `rest-final.log`); the rest shard owes the two regression proofs to the tests gate in CI. The test files of the callers ran in groups before the history was rebuilt, on the same `plan_parent.py`: 664, 699, 35 and 146 tests, all passed; the group of 664 included 22 tests that have since moved. `tests/test_shard_workflow.py`, which reads the shard weights, ran 66 tests, all passed; the new test file has no weight yet. `hot-paths .hooks/plan_parent.py` gives 0 findings. Stop's check runs `gate_runner.check`, which is under `keeping("references", "listings", "records")` (`.hooks/gate_runner.py` line 623); it judges the plans at line 705 and drops the listings at line 715, and the Stop hook opens `keeping("listings")` at `.hooks/agent_hooks.py` line 825. On the 373 plan tree of `2d71740f2`, with an added timer and an exit at the first gate, one Stop with no change judges every plan: 364 search calls on both sides. Base: 1,902 and 2,180 ms in the search, 3,770 and 4,178 ms from launch to first gate. Head: 11 and 14 ms, then 1,811 and 2,015 ms. Plan reads before the first gate: 2,275 on base and 1,894 on head; the issue's 3,394 was not reproduced. On this repository Stop made 0 search calls on both sides, and the cause was not checked. Launch to first gate there, base: 4,021, 1,982, 2,196, 964, 1,068 and 1,407 ms; head: 1,406, 1,220, 2,429, 1,665, 1,315 and 1,307 ms; no clear difference. The Stop numbers are in `stop-timing.log`, `stop-timing-now.log` and `stop-reads-all.log`. Hook work: `uv run python hook_work.py --base origin/develop` (`hook-work.log`, head `7087881`, a head from before the history was rebuilt; `.hooks` has not changed since): for stop, pre-push, session, guard and guard-sibling, head counts are no higher than base beyond run noise and CPU is inside the band; the background update start of the session hook was not measured. Review: 1 round by another model family (`agy`), record clean at `5ea5ddace`, 0 must fix (`review-5ea5.txt`); no findings, so there are no finding origins; only this plan changes after that head.
E2E: N/A — no user journey changes.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI or paid call.
Retro: Review correction 1 (coordinator ruling 1): the status test was joined into another test and the order row was cut from three steps to two, to stay under the HE-FILE-LENGTH cap → no repository rule forbids this; the only rule is the batch brief's line in the row "Brief, no squeeze", and the repair is a new test file, `tests/test_plan_parent_index.py`. Review correction 2 (ruling 2): no test held the speed gain, although `.agents/skills/he-build/SKILL.md` asks for a performance regression test → `tests/test_plan_parent_index.py::test_more_searches_in_one_run_list_and_open_no_more_plans`. Failed check, first plan check, 2 lines with no test name → `tests/test_plan_acceptance.py::test_each_acceptance_line_names_its_test_or_why_none_applies`. Failed check, order check, no `Regression:` row → `tests/test_plan_order.py::test_a_fix_plan_without_a_regression_row_fails`. Failed check, annotations and types in the new test code → the quick check (`check --quick`) caught both at its one run. The second reader found 33 points in the draft plan → HE-SOURCE-COVERAGE. Escaped slowness on the base branch: the two count tests are the prevention; no new rule text and no new check.

Delivery target: Merge
Delivery: Pending — required remote proof.
