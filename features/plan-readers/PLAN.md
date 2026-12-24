# Plan readers agree and report what they refuse

Status: Complete

## Outcome + scope

Eight plan-reader faults are repaired: #1758, #1757, #1754, #1669, #1829, #1466, #1486 and #1382. Non-goals: the rows marked Later below.
Journeys: N/A — a command-line check; no user-facing screen or channel changes.

## Sources + coverage

Sources: the eight issues with their comments and batch notes, read in full; the builder brief and the shared builder rules, read in full.
Reviewer: An independent reader ran probes on the built branch and found nine faults; they are repaired in the commits after the first Complete plan, and nobody read those repairs again.
Deliverables: None

- #1758 one reader of plan text turns a bad byte into one finding with the plan path: In scope — A plan with a byte that is not UTF-8 gives one finding that names the plan, at Ready and at Complete
- #1758 a whole-check test with a bad byte expects the finding and no traceback: In scope — A plan with a byte that is not UTF-8 gives one finding that names the plan, at Ready and at Complete
- #1757 one owner decides where a code block starts and ends: In scope — A table of fence forms gives the lines outside code blocks
- #1757 every plan line reader takes its lines from that owner: In scope — Decision, Review declined, Controls and section readers skip the lines of a code block
- #1757 one test fails when another module holds a fence pattern of its own: In scope — No other plan reader holds a fence mark of its own
- #1754 a row mark inside the text of another row is a plan fault: In scope — A row mark inside another row is refused in a changed plan
- #1754 a row mark inside a code span is not refused: In scope — A row mark inside another row is refused in a changed plan
- #1754 count the plans that hold a row mark inside a row before it blocks: In scope — A row mark inside another row is refused in a changed plan
- #1669 a Ready parent is also checked when a step leaves it: In scope — A Ready parent is checked when a step that named it at the base is gone or no longer names it
- #1669 the stale test reference and the missing tick are printed in one run: In scope — A stale test reference of an unchanged plan and a missing parent tick are both printed in one run
- #1829 point 1 an example route is refused with a text that says how to write it: In scope — The refusal of an example of a read route says how to write the example
- #1829 point 2 a query or fragment of a read page is accepted: In scope — A read page with a query or a fragment is accepted
- #1829 point 3 the brace refusal names the file that it misses: In scope — A mixed brace form is refused with the file that it misses
- #1829 point 4 a word that starts with a group is no longer dropped with no message: In scope — A brace word that starts with a group is refused
- #1466 a Draft check prints the problems and keeps exit 0: In scope — A Draft check prints the problems of the Draft plan and passes
- #1466 the Stop notice shows the whole Blockers list: In scope — The Draft notice shows each item of a Blockers list
- #1466 two faulty plans are both reported: In scope — A Draft check prints the problems of the Draft plan and passes
- #1466 a draft with a missing section hides coverage faults: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1486 fault 1 a look record with counted Fails does not satisfy the mockup rule: In scope — A mockup whose newest look verdict has a counted Fail is refused
- #1486 fault 3 look records survive a removed worktree: In scope — A look record that a removed worktree wrote still counts
- #1486 fault 5 Regression: Logic: is a logic row: In scope — A row that starts Regression: Logic: is a logic row and a regression row
- #1486 fault 2 a usability Pass line needs a look of this plan's screens: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1486 fault 4 a test rename does not force a new judgement of an old Complete plan: In scope — An old Complete plan that only repoints a test name is not judged again
- #1486 fault 6 the UI evidence that Complete asks for is printed at Ready: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1382 a UI plan lists each role, job and proof row: In scope — A changed Ready plan with a screen change needs the role and job table
- #1382 the Ready check refuses a UI plan with no table or a job with no proof row: In scope — A changed Ready plan with a screen change needs the role and job table
- #1382 the template holds the table: In scope — The plan template holds the role and job table

## Repository context

Owners: `.hooks/plan_parent.py` (plan text reader, code blocks), `.hooks/plan_texts.py`, `.hooks/decision_lines.py`, `.hooks/plan_controls.py`, `.hooks/plans.py`, `.hooks/plan_tests.py`, `.hooks/plan_progress.py`, `.hooks/plan_runs.py`, `.hooks/plan_e2e.py`, `.hooks/ui_plan_owner.py`.
Same cause: each plan reader read lines in its own way (#1492, #1459, #1467 earlier repairs of single readers; helped, but left other readers). Searched `.hooks/*.py` for fence marks and plan reads; `turn_rules.py` and `nightly_e2e_repair.py` read other text than plans.
Single source: code block lines are decided in one function of `.hooks/plan_parent.py`; plan text is read by one function there.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner gave full authority for this backlog on 23 Dec 2026; commits on this branch only, the coordinator owns review, push and delivery.
Codex case: not run, so Codex is not tested. The owner decided on 24 Dec 2026: "No, test with Claude only". Judged Claude case, 24 Dec 2026, one run each: a new agent answered from the new text, another from the old text, and a third graded both without knowing which was which: 5 of 5 points with the new text, 1 of 5 with the old. The tasks were answered on paper, not in a project, and this is not the run of `tests/agent_checks.py --judge`.

Rule table of the screen-job rule (#1382), for a plan that the branch adds or changes, in a full check:

| Status | `ux_reference` | Table | Result |
| --- | --- | --- | --- |
| Draft or Complete | any | any | no finding |
| Ready | `N/A — reason` | any | no finding |
| Ready | screen change | no table | refused: needs the table |
| Ready | screen change | header with no row | refused: needs a row |
| Ready | screen change | row with an empty role or job | refused |
| Ready | screen change | row whose proof is not two or more whole words of one acceptance line, in any role table | refused |
| Ready | screen change | every row filled and proved | no finding |

Rule table of the row mark rule (#1754), for a checkbox line of a plan that the branch adds or changes: a list mark with an empty, `x`, `X` or `~` box, outside a code span, after the line's own mark or on a line that wraps from the row, is refused, in a code block too; inside a code span, or on its own line, it is not.

Rule table of the mockup look rule (#1486 fault 1): newest verdict `clean` counts; newest verdict `findings` counts when the image owns no Fail item; newest verdict `findings` with a Fail item of the image, or with a Fail that names no image, does not count; no verdict record keeps the result of today.

Rule table of the code block rule (#1757); it reads fewer lines than before, so the near-miss inputs are the rows of the fence-form test (16 run):

| Line | Result |
| --- | --- |
| Mark of 3 or more backticks or tildes, at most 3 spaces after the margin or the list item | opens a block |
| Same mark 4 or more spaces after the margin, or after a tab, outside a list | plain line |
| Backtick mark with a backtick after it on the line | plain line |
| Same mark, at least as long, nothing after it | closes the block |
| Shorter mark, other mark, or words after the mark | stays in the block |
| Block with no end | hides lines from the line readers to the end of the text or list item; takes no section out of a plan |

Near-miss inputs for the two other rules that refuse less, each a row of its test and each run: the query or fragment rule (#1829, 14 inputs) and the `Regression: Logic:` rule (#1486, 13 inputs).

Counts on the 66 tracked plans of this repository: row mark inside a row 0; screen-job rule 0 (no tracked plan has a screen change); sections read differently 0; brace words on scope lines 0; mockups named 0. The two skill submodules track no plan. A count on installed private projects is owed.

Pinned results that changed, old then new:

- `tests/test_plan_readers.py`: a second row mark inside a closed code block, old: passed; new: refused.
- `tests/test_plan_readers.py`: the second-row message now also says that a mark that is only text goes in backticks.
- `tests/test_plan_readers.py`: the job row message, old `exact words of an Acceptance + steps line`, new `two or more exact words of one Acceptance + steps line`.
- `tests/test_design_plan_reads.py`: bad byte, old `'utf-8' codec can't decode byte 0xff`, new `<plan>: is not valid UTF-8 (byte N); save the plan as UTF-8`.
- `tests/test_design_plan_reads.py`: 8 block forms with a yes line after them, old: the yes counted for neither check; new: it counts. A block with no end still hides it.
- `tests/test_design_yes.py`: a `Controls:` entry in a code block, old: counted; new: counts in neither check.
- Fixtures of plans with a screen change now hold the role and job table; no expected result changed with that.

Limits: open — with a code block that has no end in an earlier section, the Decision line below it is hidden while the `Controls:` entry still counts; a finding that names the block was tried and taken out, not proven safe in time; checkbox rows and field lines such as `Blockers:` are still read inside code blocks; `.hooks/challenge_bundle.py` still splits sections itself; a plan added as Complete is not checked for the job table; `hook_work.py` was not run here and is owed, because the changed files load on Stop.

## Acceptance + steps

- [x] Regression: A plan with a byte that is not UTF-8 gives one finding that names the plan, at Ready and at Complete → `tests/test_plan_readers.py::test_a_plan_with_a_bad_byte_gives_one_finding_that_names_it`; fixes `.hooks/plan_parent.py`, `.hooks/plans.py`, `.hooks/change_size.py`, `.hooks/plan_runs.py`, `.hooks/plan_tests.py`, `.hooks/plan_progress.py`
- [x] A table of fence forms gives the lines outside code blocks → `tests/test_plan_readers.py::test_each_fence_form_gives_the_lines_outside_code`
- [x] Decision, Review declined, Controls and section readers skip the lines of a code block → `tests/test_plan_readers.py::test_every_plan_line_reader_skips_code_blocks`
- [x] No other plan reader holds a fence mark of its own → `tests/test_plan_readers.py::test_no_other_plan_reader_holds_a_fence_mark`
- [x] A row mark inside another row is refused in a changed plan → `tests/test_plan_readers.py::test_a_row_inside_a_row_is_refused`
- [x] A Ready parent is checked when a step that named it at the base is gone or no longer names it → `tests/test_plan_readers.py::test_a_parent_is_checked_when_a_step_leaves_it`
- [x] A stale test reference of an unchanged plan and a missing parent tick are both printed in one run → `tests/test_plan_readers.py::test_a_stale_reference_and_a_missing_tick_are_printed_together`
- [x] Regression: The refusal of an example of a read route says how to write the example → `tests/test_plan_readers.py::test_an_example_of_a_read_route_says_how_to_write_it`; fixes `.hooks/ui_plan_owner.py`
- [x] Regression: A read page with a query or a fragment is accepted → `tests/test_plan_readers.py::test_a_query_or_fragment_of_a_read_page_is_read`; fixes `.hooks/ui_plan_owner.py`
- [x] Regression: A mixed brace form is refused with the file that it misses → `tests/test_plan_readers.py::test_a_mixed_brace_form_names_the_missed_file`; fixes `.hooks/ui_plan_owner.py`
- [x] Regression: A brace word that starts with a group is refused → `tests/test_plan_readers.py::test_a_brace_word_that_starts_with_a_group_is_refused`; fixes `.hooks/ui_plan_owner.py`
- [x] A Draft check prints the problems of the Draft plan and passes → `tests/test_plan_readers.py::test_a_draft_check_prints_the_problems_and_passes`
- [x] The Draft notice shows each item of a Blockers list → `tests/test_plan_readers.py::test_the_draft_notice_shows_each_blocker`
- [x] A mockup whose newest look verdict has a counted Fail is refused → `tests/test_plan_readers.py::test_a_mockup_with_a_counted_fail_is_not_looked_at`
- [x] A look record that a removed worktree wrote still counts → `tests/test_plan_readers.py::test_a_look_record_outlives_its_worktree`
- [x] Regression: A row that starts Regression: Logic: is a logic row and a regression row → `tests/test_plan_readers.py::test_regression_logic_is_a_logic_row`; fixes `.hooks/plan_e2e.py`
- [x] A changed Ready plan with a screen change needs the role and job table → `tests/test_plan_readers.py::test_a_screen_plan_needs_each_role_job_and_proof_row`
- [x] The plan template holds the role and job table → `tests/test_plan_readers.py::test_the_template_holds_the_role_job_table`
- [x] Each form of a row inside a row is refused → `tests/test_plan_reader_probes.py::test_each_form_of_a_row_inside_a_row_is_refused`
- [x] A proof cell needs two whole words → `tests/test_plan_reader_probes.py::test_a_proof_cell_needs_two_whole_words`
- [x] Each role table is read → `tests/test_plan_reader_probes.py::test_each_role_table_is_read`
- [x] A correct role table in another form passes → `tests/test_plan_reader_probes.py::test_a_correct_role_table_in_another_form_passes`
- [x] The tick of a parent is enough when a step is deleted → `tests/test_plan_reader_probes.py::test_the_tick_of_a_parent_is_enough_when_a_step_is_deleted`
- [x] A brace form with punctuation names the missed file → `tests/test_plan_reader_probes.py::test_a_brace_form_with_punctuation_names_the_missed_file`
- [x] An old Complete plan that only repoints a test name is not judged again → `tests/test_old_plan_test_ref_repair.py::test_repairing_only_acceptance_test_refs_in_an_old_complete_plan_counts_as_unchanged`

## Baseline + execution

Result: Passed
Evidence: base `origin/develop` e983fbaba; `check --static --plan-stage Ready` on this plan before the first code change passed.
Execution: one builder; one test commit and one fix commit for each issue; the coordinator runs review and the judged case.

## Risks + recovery

A new refusal could stop an old plan: new refusals read only plans that the branch changes, and each was replayed on the tracked plans. Each issue has its own commits, so one can be reverted.

## ux_reference

N/A — command-line checks and plan rules; no visual interface.

## Verification

Result: Passed
Evidence: focused test files passed; the static, quick and rest runs of the check are reported by the builder to the coordinator.
E2E: N/A — no user journey; the whole-check tests run the real check on temporary repositories.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI or paid call is added.
Retro: None — the builder ran focused tests; existing pinned results showed two faults before commit of the last issue (a section hidden by an open block, a base plan with a bad byte), both repaired with the same tests.

Delivery target: Merge
Delivery: Pending — required remote proof.
