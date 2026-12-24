# Backlog batch 71: the commit order rules judge repairs, moved tests and release requests right (#1614, #1586, #1549, #1735)

Status: Complete

## Outcome + scope

A repair after a review, a moved test, a release request and a commit ID in a row each get the verdict of the closed tables below. Non-goals: a change of the pin rule, of the replay itself, or of any verdict that no table row names.
Journeys: N/A — no person uses a screen or a message here; agents and CI run a check.

## Sources + coverage

Sources: issue #1614, read in full; issue #1586, read in full; issue #1549, read in full; issue #1735, read in full; the coordinator's brief for this batch (`builder-brief.md`), read in full; the batch plan part (`batch-plan-part.md`), read in full; the shared builder rules (`shared-rules.md`), read in full; the coordinator's rulings after the second read (`rulings-2.md`), read in full; the coordinator's rulings after the third read (`rulings-3.md`), read in full
Reviewer: a second reader read the sources, this plan and the code. It found two faults in the code. The repair rule made a replay for a row that a base already holds, and a copied test counted as moved. Both got red tests and a fix. It also found gaps here, all repaired: one forge missing in a coverage row, `fold` with no decision or owner, two results of a moved test with no source, a condition missing in the acceptance words, and old sentences on the base and the code. A third reader proved five more faults with runs on the base and on the head: four in the moved-test rule and one in the push path. It also found three sentences of the rule text that read in two ways. Each fault got a red test and a fix, and each sentence is clear now. The points that stay are Limits. A fourth reader read only those repairs, with 65 probes on the base and on the head. It found nothing that must stop the change and four small faults, all repaired.
Deliverables: None

- #1614, "Judge a `Regression:` row against the first commit that changes a file of the row **after the test was added**, when the row itself was added to the plan after an earlier fix commit": In scope — a Regression row that came after the first change of its files, into a plan that was there at that change, is judged against the first change after its test, and is replayed on the parent of that commit
- #1614, "a repair stays append-only, so the next review round reads only the repair": In scope — a Regression row that came after the first change of its files, into a plan that was there at that change, is judged against the first change after its test, and is replayed on the parent of that commit
- #1614, "a repair stays append-only", for a branch over the commit limit: In scope — `fold` keeps the fix of a repair row apart, so a branch with a repair still folds
- #1614, "Or let the row name its fix commit": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the brief chooses the other way
- Brief, #1614, "No such later commit: refused as today.": In scope — a late row with no later change of its files is refused with the same words as on the base
- Brief, #1614, "A row that was in the plan before the first change keeps today's rule.": In scope — a row that the plan held at or before the first change keeps the rule of the base, also when the row is ticked, edited, or removed and added again
- Brief, #1614, the misuse "write the fix, then add test plus row, then touch the file with a trivial commit": In scope — the replay refuses a fix, then a test with its row, then a trivial touch of the file
- #1586, "treat the test as moved and do not replay it": In scope — a test that an own commit moved to another file, with every fact of the moved-test table, is no new test: no replay, and by the decision on moved tests no late refusal and no refusal for a file that the branch does not change
- #1586, "A branch that splits a test file at the 1,000-line limit cannot move a test that an old Regression row names.": In scope — a test that an own commit moved to another file, with every fact of the moved-test table, is no new test: no replay, and by the decision on moved tests no late refusal and no refusal for a file that the branch does not change
- Brief, #1586, "All else is a new test.": In scope — a test whose body changed, that the old path did not hold, or that the old plan did not name stays a new test and is replayed
- Brief, #1586, "State what happens when the test body also changed in the move, and choose the strict side if the body is cheap to compare.": In scope — a test whose body changed, that the old path did not hold, or that the old plan did not name stays a new test and is replayed
- #1549, "Decide whether plan first and mock first read `Branch.unshipped` as the other two rules do" (the brief decides: yes): In scope — a release request on GitHub is not refused for a test or a screen change that the shipping base holds, in both order paths
- #1549, "This is the same on GitHub and on GitLab.": In scope — a release request on GitLab is not refused for a test or a screen change that the shipping base holds, in both order paths
- #1549, "This is the same on GitHub and on GitLab.", the first forge: In scope — a release request on GitHub is not refused for a test or a screen change that the shipping base holds, in both order paths
- Brief, #1549, "A commit that the shipping base does not hold is still judged.": In scope — on each forge, a late test or a screen change that the shipping base lacks is still refused
- #1549, "a red test on each forge with two judged requests into the shipping base and then the release request": In scope — a release request on GitHub is not refused for a test or a screen change that the shipping base holds, in both order paths
- #1549, "a red test on each forge with two judged requests into the shipping base and then the release request", the second forge: In scope — a release request on GitLab is not refused for a test or a screen change that the shipping base holds, in both order paths
- Brief, #1735, "a backticked word of 7 to 40 hex digits with no slash or dot is no file when it names no file of the repository": In scope — a word of 7 to 40 hex digits that names no repository file is no file of a Regression row; every other word stays as on the base
- #1735, "Keep a backticked word as a file only when it names a file that the repository holds at the judged commit" (the `Pin:` rule for every word): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the batch plan part says that the full rule can change old plans
- Brief, #1735, "Compare the verdicts of the order rule on ALL tracked plans before and after, and give the count.": In scope — the order rule gives the same verdict on each tracked plan before and after, and the report gives the count
- Brief, "plan_order.py has 982 lines: new code goes in plan_order_full.py.": In scope — new rule code goes in `.hooks/plan_order_full.py`, `.hooks/plan_order.py` gets the range helpers and the calls, and no file passes 1,000 lines
- Brief, "Keep your edits small and local so the rebase is easy.": In scope — new rule code goes in `.hooks/plan_order_full.py`, `.hooks/plan_order.py` gets the range helpers and the calls, and no file passes 1,000 lines
- Rulings, ruling 1, "The repair rule must never touch a row that the shipping-base or default-branch filter excuses.": In scope — a release request on GitHub or GitLab makes no repair, and so no replay, of a row whose test the shipping base holds
- Rulings, ruling 1, "A row is a repair only when a commit that both bases lack (own commits) adds its test.": In scope — a repair row whose test an own commit adds after landed work still passes, and is replayed, in a release request and in a join
- Rulings, ruling 1, "A landed row keeps the base's result and candidate in a release request and in a join": In scope — a join makes no repair of a row whose test the default branch holds
- Rulings, ruling 1, "for each row whose test landed, verdict and replay candidates equal the base's": In scope — a moved test that landed keeps the replay candidate of the base code
- Rulings, ruling 2, "A test counts as moved only when all hold": In scope — a test that misses one fact of the moved-test table is a new test, in both order paths
- Rulings, ruling 2, "The reader's `test_copy` becomes a test.": In scope — a copy of a test for another file is a new test
- Rulings, ruling 2, the old file in a language with titles: In scope — a JavaScript test that the old file keeps is a new test
- Rulings, ruling 4, "the test leaves the old file, and the row keeps its fixed files": In scope — the rule text of Regression first says the new rule, and a Reader reads it
- Rulings, ruling 5, the result of the judged agent case: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the ruling says that the coordinator adds it
- Rulings 3, point 1, "Match the full title (`node`), not the name cut at `[`, for JS, TS and Dart.": In scope — a JavaScript, TypeScript or Dart test with a square bracket in its title that the old file keeps is a new test
- Rulings 3, point 2, "Start at the call.": In scope — a JavaScript, TypeScript or Dart test whose call changes on the line before its title is a new test
- Rulings 3, point 3, "end the body at the closing parenthesis of the call": In scope — a JavaScript, TypeScript or Dart test that moves without the comment, helper or hook after it is no new test
- Rulings 3, point 3, "When the call's end cannot be found, the test counts as new.": In scope — a JavaScript, TypeScript or Dart test whose call has no end that the check can find is a new test
- Rulings 3, point 4, "Apply `all()` only to rows that are late under the full rule": In scope — the push path passes a repair that the full check passes, also beside a row in order or a row whose test the branch does not add
- Rulings 3, point 5, "a name defined twice in the new or old file is no move": In scope — a Python test whose name the old or the new file binds twice is a new test
- Rulings 3, point 6, "repair it so all are proved": In scope — static, quick, the rest shard, the gate commands that `check` skips and the red proof give the results that the report lists
- Rulings 3, point 7, the three sentences that read in two ways: In scope — the rule text of Regression first says the new rule, and a Reader reads it
- Shared rules, "No hook gets slower": In scope — a run outside the fixed cases has no more imports, file opens, process starts or regex compiles than the base
- Shared rules, changed rule text gets one Reader read: In scope — the rule text of Regression first says the new rule, and a Reader reads it
- Shared rules, the judged agent case "cannot run on this machine; list it as owed": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the shared rules list it as owed
- Shared rules, the end checks, the red proof and the report: In scope — static, quick, the rest shard, the gate commands that `check` skips and the red proof give the results that the report lists

## Repository context

Owners: `.hooks/plan_order_full.py` (the full order path, the row reader, the replay candidates, the repair rule and the moved-test rule); `.hooks/plan_order.py` (the push path, plan first, mock first, the ranges of a branch); `.hooks/plan_features.py` (the check of new routes and screens, moved here to make room); `.hooks/fold.py` (which commits a fold keeps apart); `.hooks/test_boundaries.py` and `.hooks/py_test_boundaries.py` (what a test is in a file); `.agents/skills/he-plan/references/branch-checks.md` (the rule text)
Same cause: #1542 gave regression first and pin first `Branch.unshipped` and left plan first and mock first, which is #1549; #1611 added the rule for a ticked row, which also refuses a moved test. The order rules have two paths, `check` and pre-push, and each fix holds in both. Searched: every caller of `first_test_commit`, `row_first_change` and `full_ordered_rows` in `.hooks`. `fold` reads `row_first_change` too; see its decision.
Single source: one helper in `.hooks/plan_order_full.py` for each rule, which both paths call. Searched `.hooks`, `.agents` and `tests` for other copies: none.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the maintainer's instruction of 23 December 2026 to fix all open issues; the coordinator owns review, push and delivery.
Decision: "the row was in the plan" means that a Regression row of the plan named the same test (same name, class and case). It is read at the branch point, at each earlier commit that changes the plan, and at the first change itself. The path does not count, so a new path makes no old row new.
Decision: a repair needs a plan that was there at the first change of the row's files. A plan that is written after the fix keeps the rule of the base. Eight existing tests expect that refusal, and they stay as they are.
Decision: `fold` keeps two changes of a row's files apart: the first one, and the first one after its test. A run showed that `fold` joined the fix of a repair row with a neighbour and then refused its own result.
Decision: an own commit is one that both the default branch and the shipping base lack. Invariant: for each row whose test landed, verdict and replay candidates equal the base's. So the rules of the base run first and unchanged. A repair or a moved test only clears a refusal that is left after them, and only when an own commit adds the test. A moved test in order also loses its replay under that condition.
Decision: a moved test counts as a test that the base holds, as it does at its old path. This also ends the late refusal and the refusal of #1611 for it. The brief names only the replay. Without this, a branch that only moves the test of a ticked row is still refused; a run on the base showed that.
Decision: the test body is compared in Python by its syntax tree with decorators, and in JavaScript, TypeScript and Dart by the text of its call, from the test word to the closing parenthesis. A call with no end that the scan finds, and a name that a file binds twice, make a new test. In all other languages a moved test stays a new test, as on the base.
Decision: the Regression rows of the repair and of the commit ID also name `.hooks/test_boundaries.py`. The proof in CI copies each file whose name starts with `test_` from the head to the old tree, unless the row names it. The head's copy imports a name that the old `.hooks/py_test_boundaries.py` lacks, so no test file loaded there.
Decision: plan first and mock first judge again only the own commits. The rows and the mock lines still come from the whole range. Rows that already landed would be invisible in the filtered range, and that would refuse good commits.

### Closed tables

Repair (#1614), for a Regression row that the rules of the base refuse, as the branch adds its test in or after the first change of a file of the row:

| An own commit adds the test | Plan at the first change | A later commit changes a file of the row | Result |
| --- | --- | --- | --- |
| no | any | any | the verdict and the replay of the base |
| yes | absent, or it names the test in a Regression row then or before | any | refused, as on the base |
| yes | there, and never named the test in a Regression row | no | refused, as on the base |
| yes | there, and never named the test in a Regression row | yes | passes when the replay can run the test, and the replay runs on the parent of that later commit; else refused, as on the base |

Moved test (#1586), for a Regression row whose test an own commit adds at the path of the row. Each fact alone decides when it is missing:

| Fact | Missing | All hold |
| --- | --- | --- |
| The plan at the branch point names the test at another path, the old path, in a Regression row | new test, as on the base | no new test: no replay, no order refusal |
| The old path held the test at the branch point | new test, as on the base | the same |
| The body at the head equals the old body, in a language that is compared | new test, as on the base | the same |
| The old path at the head no longer holds the test, by its full title or name | new test, as on the base | the same |
| No acceptance row of the head's plan names the test at the old path | new test, as on the base | the same |
| The row names the same fixed files as the old row | new test, as on the base | the same |

A moved test that no own commit adds keeps the verdict and the replay of the base.

Release request (#1549), for a problem of plan first or mock first:

| CI names a shipping base that is not the target, or the branch joins the default branch | A base holds the commit that adds the test or changes the screen | Result |
| --- | --- | --- |
| no | any | refused, as on the base |
| yes | yes | not refused for this commit |
| yes | no | refused, as on the base |

Commit ID (#1735), for a backticked word on a Regression row:

| 7 to 40 hex digits only | Names a file of the work tree or a file that the branch changes | Result |
| --- | --- | --- |
| no | any | as on the base |
| yes | yes | a file of the row, as on the base |
| yes | no | no file of the row |

All else is exactly as on the base.

## Acceptance + steps

- [x] Regression: a Regression row that came after the first change of its files, into a plan that was there at that change, is judged against the first change after its test, and is replayed on the parent of that commit (#1614) → `tests/test_plan_order_repairs.py::test_a_repair_row_is_judged_against_the_first_change_after_its_test`; fixed files `.hooks/plan_order_full.py`, `.hooks/plan_order.py` and `.hooks/test_boundaries.py`
- [x] Logic: a late row with no later change of its files is refused with the same words as on the base (brief, #1614) → `tests/test_plan_order_repairs.py::test_a_late_row_that_is_no_repair_is_refused_as_before`
- [x] Logic: a row that the plan held at or before the first change keeps the rule of the base, also when the row is ticked, edited, or removed and added again (brief, #1614) → `tests/test_plan_order_repairs.py::test_a_late_row_that_is_no_repair_is_refused_as_before`
- [x] Logic: the replay refuses a fix, then a test with its row, then a trivial touch of the file (brief, #1614) → `tests/test_plan_order_repairs.py::test_the_replay_refuses_a_fix_that_came_before_its_repair_row`
- [x] Regression: a test that an own commit moved to another file, with every fact of the moved-test table, is no new test: no replay, and by the decision on moved tests no late refusal and no refusal for a file that the branch does not change (#1586) → `tests/test_plan_order_repairs.py::test_a_moved_test_is_no_new_test`; fixed files `.hooks/plan_order_full.py`, `.hooks/test_boundaries.py` and `.hooks/py_test_boundaries.py`
- [x] Regression: a release request on GitHub or GitLab makes no repair, and so no replay, of a row whose test the shipping base holds (rulings, ruling 1) → `tests/test_plan_order_repairs.py::test_a_release_request_makes_no_repair_of_a_landed_row`; fixed files `.hooks/plan_order_full.py` and `.hooks/plan_order.py`
- [x] Logic: a join makes no repair of a row whose test the default branch holds (rulings, ruling 1) → `tests/test_plan_order_repairs.py::test_a_join_makes_no_repair_of_a_landed_row`
- [x] Logic: a repair row whose test an own commit adds after landed work still passes, and is replayed, in a release request and in a join (rulings, ruling 1) → `tests/test_plan_order_repairs.py::test_an_own_repair_row_after_landed_work_is_still_a_repair`
- [x] Logic: a moved test that landed keeps the replay candidate of the base code (rulings, ruling 1) → `tests/test_plan_order_repairs.py::test_a_moved_test_that_landed_keeps_its_replay`
- [x] Regression: a test that misses one fact of the moved-test table is a new test, in both order paths (rulings, ruling 2) → `tests/test_plan_order_repairs.py::test_a_test_that_misses_one_fact_of_a_move_is_a_new_test`; fixed files `.hooks/plan_order_full.py` and `.hooks/test_boundaries.py`
- [x] Logic: a copy of a test for another file is a new test (rulings, ruling 2) → `tests/test_plan_order_repairs.py::test_a_copy_of_a_test_for_another_file_is_a_new_test`
- [x] Logic: a JavaScript test that the old file keeps is a new test (rulings, ruling 2) → `tests/test_plan_order_repairs.py::test_a_javascript_test_that_the_old_file_keeps_is_a_new_test`
- [x] Logic: a test whose body changed, that the old path did not hold, or that the old plan did not name stays a new test and is replayed (brief, #1586) → `tests/test_plan_order_repairs.py::test_a_test_that_did_not_only_move_is_a_new_test`
- [x] Regression: a release request on GitHub is not refused for a test or a screen change that the shipping base holds, in both order paths (#1549) → `tests/test_plan_order_release.py::test_a_release_request_does_not_judge_again_a_landed_test_or_screen`; fixed files `.hooks/plan_order.py` and `.hooks/plan_order_full.py`
- [x] Regression: a release request on GitLab is not refused for a test or a screen change that the shipping base holds, in both order paths (#1549) → `tests/test_plan_order_gitlab_release.py::test_a_gitlab_release_request_does_not_judge_again_a_landed_test_or_screen`; fixed files `.hooks/plan_order.py` and `.hooks/plan_order_full.py`
- [x] Logic: on each forge, a late test or a screen change that the shipping base lacks is still refused (brief, #1549) → `tests/test_plan_order_release.py::test_a_release_request_still_judges_a_test_or_screen_that_the_shipping_base_lacks` and `tests/test_plan_order_gitlab_release.py::test_a_gitlab_release_request_still_judges_a_test_or_screen_that_the_shipping_base_lacks`
- [x] Regression: a word of 7 to 40 hex digits that names no repository file is no file of a Regression row; every other word stays as on the base (brief, #1735) → `tests/test_plan_order_repairs.py::test_a_commit_id_on_a_regression_row_is_no_file`; fixed files `.hooks/plan_order_full.py` and `.hooks/test_boundaries.py`
- [x] Regression: `fold` keeps the fix of a repair row apart, so a branch with a repair still folds (found in this batch, #1614) → `tests/test_fold.py::test_a_fold_keeps_the_fix_of_a_repair_row_apart`; fixed file `.hooks/fold.py`
- [x] Regression: a JavaScript, TypeScript or Dart test with a square bracket in its title that the old file keeps is a new test (rulings 3, point 1) → `tests/test_plan_order_repairs.py::test_a_test_with_a_bracket_in_its_title_that_the_old_file_keeps_is_a_new_test`; fixed files `.hooks/plan_order_full.py` and `.hooks/test_boundaries.py`
- [x] Regression: a JavaScript, TypeScript or Dart test whose call changes on the line before its title is a new test (rulings 3, point 2) → `tests/test_plan_order_repairs.py::test_a_test_whose_call_changes_before_its_title_is_a_new_test`; fixed file `.hooks/test_boundaries.py`
- [x] Regression: a JavaScript, TypeScript or Dart test that moves without the comment, helper or hook after it is no new test (rulings 3, point 3) → `tests/test_plan_order_repairs.py::test_a_test_that_moves_without_the_code_after_it_is_no_new_test`; fixed file `.hooks/test_boundaries.py`
- [x] Logic: a JavaScript, TypeScript or Dart test whose call has no end that the check can find is a new test (rulings 3, point 3) → `tests/test_plan_order_repairs.py::test_a_test_whose_call_has_no_clear_end_is_a_new_test` and `tests/test_plan_order_repairs.py::test_a_moved_test_is_compared_to_the_end_of_its_call`
- [x] Regression: the push path passes a repair that the full check passes, also beside a row in order or a row whose test the branch does not add (rulings 3, point 4) → `tests/test_plan_order_repairs.py::test_the_push_path_judges_only_the_late_rows_of_a_repaired_test`; fixed file `.hooks/plan_order_full.py`
- [x] Regression: a Python test whose name the old or the new file binds twice is a new test (rulings 3, point 5) → `tests/test_plan_order_repairs.py::test_a_python_test_that_a_file_defines_twice_is_a_new_test`; fixed file `.hooks/py_test_boundaries.py`
- [x] Logic: a moved test whose text changes inside a string of several lines, or whose call goes on after its closing parenthesis, is a new test (fourth read, 1 and 2, #1586; the code is new in this branch, so no Regression row) → `tests/test_plan_order_repairs.py::test_a_changed_string_or_an_unread_call_is_a_new_test`
- [x] Logic: an old Python file that keeps the test below an `if`, or that cannot be parsed, still holds it (fourth read, 3, #1586; no Regression row, as above) → `tests/test_plan_order_repairs.py::test_a_python_test_that_the_old_file_still_binds_is_a_new_test`
- [x] Logic: the push path clears no repaired test beside a row whose test does not exist or whose case cannot be read (fourth read, 4, #1614; no Regression row, as above) → `tests/test_plan_order_repairs.py::test_the_push_path_refuses_a_row_that_the_full_check_cannot_read`
- [x] Regression: a late row whose test no replay can run, such as a Deno or Vitest test, is no repair, in both order paths (review of the joined work, #1614) → `tests/test_plan_order_repairs.py::test_a_late_row_is_a_repair_only_when_the_replay_can_run_its_test`; fixed file `.hooks/plan_order_full.py`
- [x] Compare: the order rule gives the same verdict on each tracked plan before and after, and the report gives the count → N/A — one comparison run of two trees; its count is in Verification
- [x] new rule code goes in `.hooks/plan_order_full.py`, `.hooks/plan_order.py` gets the range helpers and the calls, and no file passes 1,000 lines → N/A — a line count and the file length check show it
- [x] Cost: a run outside the fixed cases has no more imports, file opens, process starts or regex compiles than the base → N/A — `hook_work.py --base origin/develop` measures it
- [x] Text: the rule text of Regression first says the new rule, and a Reader reads it → N/A — a fresh reader judges words; no test can
- [x] End: static, quick, the rest shard, the gate commands that `check` skips and the red proof give the results that the report lists → N/A — the commands are the proof

## Baseline + execution

Result: Passed
Evidence: On the first base of this branch a scratch run of `order_problem` in fixture projects shows #1614 in both paths, #1586 as a replay candidate and as a refusal of #1611, and the ID `3a9b1c2` as a file of a row. The branch is now rebased on `origin/develop` `6f4e47b32`. The two faults of the second read have red tests on the code before their fix.
Execution: One builder. Order: this plan, all red tests, then one fix commit for each issue, then the rule text and the record. All red tests come first because the rows name the same files. The repairs after the second and the third read each add red tests first and then one commit for each fix. The coordinator runs the review.

## Risks + recovery

- Existing tests: `tests/test_plan_order.py`, `tests/test_plan_order_pin.py`, `tests/test_plan_order_join.py`, `tests/test_plan_order_release.py`, `tests/test_plan_order_gitlab_release.py`, `tests/test_independent_failures.py`, `tests/test_row_rule_invariants.py`, `tests/test_format_only_ui.py`, `tests/test_fold.py` and the `tests/test_regression_red*.py` files reach the changed functions. No expected value changes.
- Other callers: `fold` calls `row_first_change` and `first_test_commit`; its decision says what it keeps apart.
- Cost: the repair reads run only after a refusal. The moved-test rule reads the old plan text for a row whose test the branch adds; it reads files and commits only when the old plan names that test at another path.
- Size: `.hooks/plan_order.py` has 991 lines, `.hooks/plan_order_full.py` 699, `.hooks/plan_features.py` 243, `.hooks/test_boundaries.py` 986 and `.hooks/py_test_boundaries.py` 735.
- Shared reach: the work on #1807 landed first; this branch is rebased on it, and the fix of #1549 was written again on its code.
- Paths outside the project: none.
- Limit: a late row whose tests gate has no replay, such as Deno or Vitest, is no repair, so that branch needs rebuilt history. The same holds when the package of the test has a second tests gate with no replay.
- Limit: when a replayed language cannot run on the machine that checks, such as Swift without Xcode, the proof of a repair row is "owed", as for each row. The misuse is then caught only where the replay runs.
- Limit: a JavaScript copy that the old file keeps as `test.skip`, with other title quotes or below a renamed `describe`, counts as gone from the old file.
- Limit: a moved test with a template string or another string of several lines keeps its indentation, else it counts as new.
- Limit: a moved test is compared by its own body. A changed fixture, helper, module constant or group around it does not make it new.
- Limit: a moved test that landed keeps the replay of the base. So a release request can still refuse it when a later landed commit changes a fixed file of its row.
- Limit: a file named as a commit ID that the branch adds and also deletes is no file of the row.
- Limit: a row whose only backticked name is a commit ID still counts as a row with a file in words, so it names no file and is not refused. The base gives the same result, and a change would judge old plans anew.
- Limit: a release request is still refused for a landed route or screen whose plan a later commit deleted. The base gives the same result; no table row covers the check of new routes.
- Limit: the push path reads only the last part of a test name. When no row of that name is late under the full rule, it still refuses as on the base.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On the final code, against `origin/develop` 5b263c2ec: the static and quick checks pass. The red proof is red for each of the 13 Regression rows, and `check_regressions` in the form that CI runs proves all 13. `hook_work.py` shows no more imports, file opens, process starts or regex compiles than the base. The changed test files pass. On the develop of the same morning the 41 test files that name a changed module gave 1,670 passed and 50 failed; all 50 are in `tests/test_reuse_evidence.py`, which fails on plain develop on this machine too.
Base code: the new tests of a landed row and of a missed fact of a move also ran on the hooks of the base. They pass there, so their expected values are those of the base. The one exception is the own repair row, which the base refuses.
Compare: each of the 50 tracked plans was judged alone on its own commits, with the hooks of the base and of the head. All 50 pass on both, the 100 replays are the same, and no plan has a commit ID as a file.
Known: `tests/test_gate_speed.py::test_stop_with_nothing_changed_starts_no_more_git_commands_than_before` fails here with 22 Git starts, and the base fails with the same number.
Rule text: a Reader read the whole changed text and named three sentences that read in two ways; each is clear now.
Judged agent case: Claude, a new Sonnet session that got only the rule text, judged by a new Opus session against a fixed list. The old text gave 2 of 4 points and the new text 4 of 4; the last wording gave 4 of 4 again.
Codex: not tested. The maintainer decided on 24 December 2026 that changed rule text needs the Claude case only.
Owed: the review through `challenge`, and CI with the whole test suite.
E2E: N/A — no user journey; the tests run the real order check on real Git histories.
Real service: N/A — no outside service called.
AI calls: N/A — no AI or paid-media call.
Retro: The repair rule made a replay for landed rows → `tests/test_plan_order_repairs.py::test_a_release_request_makes_no_repair_of_a_landed_row`, red before the fix. A copied test counted as moved → `tests/test_plan_order_repairs.py::test_a_test_that_misses_one_fact_of_a_move_is_a_new_test`, red before the fix. More Git starts in a refused run → None — two old test files count them and found it.

Delivery target: Merge
Delivery: Pending — required remote proof.
