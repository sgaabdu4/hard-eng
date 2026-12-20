# A rebase that keeps the branch change starts no empty review round

Status: Ready

## Outcome + scope

After a rebase that leaves the branch change the same, file for file, blob for blob and message for message, a plain `challenge` gives the clean result of the last clean review with no reviewer session when the delta round that would open has no new branch line and no open point; the record says it was carried with the reason `same-change-rebase`. This holds whatever the base changed, in a dot folder such as `.hooks/` or not, and after an open or a closing round. Not in scope: `_base_carry_reason`, `_is_analyzable_base_code`, `_is_protected` and the import reach (they stay byte-equal to develop), `clean_start`, a chain check in `carried()`, a printed line for a refused carry, and the removal of the import reach (a follow-up issue that the coordinator files).
Journeys: N/A — `challenge` is a command-line step; no screen changes, and the carry line gains one reason text.

## Sources + coverage

Sources: [#1406](https://github.com/sgaabdu4/hard-eng/issues/1406) body and its comment of 20 Dec 2026 read in full; the coordinator's builder brief of 20 Dec 2026 read in full; the coordinator's two rulings of 20 Dec 2026 in this thread read in full.
Reviewer: A second reader (opus, given only the issue, the brief, the two rulings and the plan) found 15 points. Accepted: a row for R5 (i) (1); rows for proofs a and b (2); rows for ruling 2 points 1 to 4, the kept tests and the docstring (3); a row and a diff check for the byte-equal functions (4); the step 0 results in Baseline (5); the row of the 40 names the proof c rows (6); the reach count says files (7); the regression line says the shapes share no file with the branch (11); the delta-round test says which case proves which outcome (12); the line count and the no-field check name their proof (13, 14); the regression line says "at the rebased head itself" (15). The open-point row (9) now has a test: the only shape in which a clean last review leaves a point for the round. Partly accepted: the decided rows keep `yes — user`, as the plan check needs, and name the coordinator ruling as the place (8); the reason needs one text in each of the two existing reason tables, or the carry line falls back to the false Hard Eng update text, so the plan says so and asks no new sentence beyond that reason (10).
Deliverables: None.

- #1406 problem, a full review after a rebase whose base touches a file of the change: Proposal — a base change in a file of the branch stays a delta round; yes — user, Coordinator ruling, 20 Dec 2026: "a base change in a file of the branch stays a delta round; no check here proves that it does not meet the branch change." (ruling 1, this thread)
- #1406 suggestion 1, carry on a tree equal to Git's merge of the reviewed head and the new base: Proposal — no carry on an equal merge tree; yes — user, Coordinator ruling, 20 Dec 2026: "a base change in a file of the branch stays a delta round; no check here proves that it does not meet the branch change." (ruling 1, this thread)
- #1406 suggestion 2, review only the patches that changed: In scope — The #1406 title case, a base change in another part of a file of the change with a clean merge, still gets a delta round
- #1406 suggestion 3, near misses that still review (a merge with conflicts, a tree that differs by one byte): In scope — A rebase that changed one byte of the change, or that resolved a conflict, still gets a round
- #1406 comment cause 1, a base change of a Python file under `.hooks/` that the branch does not touch: In scope — Regression: A clean review, then a base change of one hook that the branch imports, one plan and three tests that share no file with the branch, then a rebase: `challenge` at the rebased head itself gives the clean result with no reviewer request, after an open round and after a closing round
- #1406 comment cause 2, a clean closing round that cannot carry across a rebase: In scope — Regression: A clean review, then a base change of one hook that the branch imports, one plan and three tests that share no file with the branch, then a rebase: `challenge` at the rebased head itself gives the clean result with no reviewer request, after an open round and after a closing round
- #1406 comment suggestion 1, judge a `.hooks/` file as analyzable code: Proposal — the protected rule stays and a `.hooks/` file is not base code that can carry; yes — user, Coordinator ruling, 20 Dec 2026: "The protected rule stays as it is. A file under `.hooks/` and the other protected folders is not base code that can carry. R1 is withdrawn" (ruling 1, this thread)
- #1406 comment suggestion 2, a clean closing round carries when the change is the same: In scope — Regression: A clean review, then a base change of one hook that the branch imports, one plan and three tests that share no file with the branch, then a rebase: `challenge` at the rebased head itself gives the clean result with no reviewer request, after an open round and after a closing round
- #1406 comment suggestion 3, one printed line when a carry is refused: Proposal — no new printed line; yes — user, Coordinator brief, 20 Dec 2026, R4: "No new printed line, no new option, no new module, no new stored field" (brief)
- Brief step 0 and ruling 1 proof a, the delta round of the real shape has nothing to read: In scope — The delta round after a same-change rebase onto a hook that the branch imports has no line and no point to read, and the base check gives nothing for that shape
- Brief R1, code under a dot folder: Proposal — withdrawn; yes — user, Coordinator ruling, 20 Dec 2026: "R1 is withdrawn: your proof shows it cannot reach the end here" (ruling 1, this thread)
- Brief R2, a closing round in `clean_start`: Proposal — withdrawn, `clean_start` and `carried()` keep their closing rules; yes — user, Coordinator ruling, 20 Dec 2026: "R2 is withdrawn: C is not a cause. Change nothing in `clean_start`. Add no chain check to `carried()`." (ruling 1, this thread)
- Ruling 1, the base check functions stay byte-equal: In scope — `_base_carry_reason`, `_is_analyzable_base_code`, `_is_protected`, the import reach and `clean_start` are byte-equal to develop
- Brief R3 and the 40 guard rows, what they protected, "a base change that reaches the branch starts a reviewer session": In scope — Each of the 40 shapes in which only the base moved and the change stayed the same gives the clean result with no reviewer request and the reason `same-change-rebase`; the delta round that opens today for each has an empty scope; and the rows of proof c still get a round
- Brief R4 and ruling 1, no new printed sentence beyond the reason value, no new field, option or module: In scope — The existing carry line names the reason `same-change-rebase` through one text in each of the two existing reason tables, and the diff adds no stored field, option or module
- Ruling 1 R5 (i), the last completed review is clean: In scope — A last review with findings, or not done, still gets a round
- Ruling 1 R5 (ii) and proof b, the same change at the rebased head itself: In scope — Regression: A clean review, then a base change of one hook that the branch imports, one plan and three tests that share no file with the branch, then a rebase: `challenge` at the rebased head itself gives the clean result with no reviewer request, after an open round and after a closing round
- Ruling 1 R5 (iii), a delta round with a new line still runs: In scope — A new branch line after a same-change rebase still gets a round
- Ruling 1 proof c, one commit message differs: In scope — A rebase that changed one commit message still gets a round
- Ruling 1 proof c, the last review is not clean: In scope — A last review with findings, or not done, still gets a round
- Ruling 1 proof c, a clean last review with an open point left: In scope — A clean last review that leaves an earlier open point for the round still gets a round
- Ruling 1 proof d, a plan-only commit on the carried head: In scope — A plan-only commit on top of a same-change carry still carries
- Ruling 2 points 1 to 3, the 40 tests are kept, renamed only where the name said a review is needed, outcome first: In scope — No test is deleted; each of the 40 rewritten rows asserts first that the new head has the clean result and that no reviewer request was made, then the reason `same-change-rebase`, and only names that said a review is needed change
- Ruling 2 point 4, the guard over the 40 shapes: In scope — The empty-scope test over the 40 shapes passes on develop before the fix, and its docstring says in one line that a later change that puts base lines into the delta round fails it and R5 must be read again
- Ruling 2 point 6, the removal of the import reach: Later — user, Coordinator ruling, 20 Dec 2026: "One follow-up, not built now: the import reach analysis of `_base_carry_reason` no longer decides whether a session starts. I file an issue for its removal. Do not remove it here." (ruling 2, this thread)
- Brief ends, the hooks that run the changed code and no file past 1,000 lines: In scope — No changed file passes 1,000 lines, and the hooks that reach the new step are named

## Repository context

Owners: `.hooks/challenge_carry.py` (`carried`, `_carry_clean`, `carry_to`, `CARRIED_MESSAGES`) decides a carry; `.hooks/challenge_bundle.py` (`review_closing`, `closing_scope`, `DELTA_ROUND`) computes the scope of a later round, the same call that `checked_verdict` makes; `.hooks/challenge_label.py` (`CARRIED_LABELS`) names a carry in the shipping line. `challenge_host.shown` calls `carried()` before both the local `challenge` run and `ask`, so a plain `challenge` at the rebased head reaches it first.
Same cause: #955 made a rebase carry only when the base change is disjoint (helped for plain folders; no effect in this repository, where the base almost always moves a protected `.hooks/` file and one hook reaches 305 of the 310 Python files under `.hooks/` by import). The delta round of #1093 and later already limits a later round to new branch lines and open points (helped: the real round 5 had nothing to read). Other places: `checked_review` (ship, the pre-push check) and `shown` are the only callers of `carried()`; both get the new carry.
Single source: The scope of a later round has one owner, `closing_scope`, reached through `review_closing`; this change calls it and adds no copy. The reason value lives in `challenge_carry.SAME_CHANGE`; its two texts sit in the two existing tables that key every reason (`CARRIED_MESSAGES`, `CARRIED_LABELS`), as the other reasons do.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the owner, as the brief quotes: "yes pls get #1406 fixed ASAP and released" (20 Dec 2026); the coordinator's rulings 1 and 2 of 20 Dec 2026 in this thread set the rule (R5) and the change of the 40 rows.

## Acceptance + steps

- [ ] Regression: A clean review, then a base change of one hook that the branch imports, one plan and three tests that share no file with the branch, then a rebase: `challenge` at the rebased head itself gives the clean result with no reviewer request, after an open round and after a closing round → `tests/test_equal_tree_carry.py::test_a_same_change_rebase_with_nothing_to_read_gives_the_clean_result_with_no_reviewer` fails on develop (a reviewer request) and passes after the change to `.hooks/challenge_carry.py`.
- [ ] The delta round after a same-change rebase onto a hook that the branch imports has no line and no point to read, and the base check gives nothing for that shape → `tests/test_equal_tree_carry.py::test_the_delta_round_after_a_same_change_rebase_onto_a_reached_hook_has_nothing_to_read`, passes on develop.
- [ ] Each of the 40 shapes in which only the base moved and the change stayed the same gives the clean result with no reviewer request and the reason `same-change-rebase`; the delta round that opens today for each has an empty scope; and the rows of proof c still get a round → `tests/test_equal_tree_carry.py::test_the_delta_round_after_each_base_only_rebase_shape_has_nothing_to_read` (passes on develop); the rewritten rows `tests/test_challenge_carry.py::test_a_rebase_onto_connected_code_or_config_carries_as_a_same_change_rebase`, `::test_a_base_change_of_a_review_input_carries_as_a_same_change_rebase`, `::test_a_base_change_of_a_ci_or_hook_file_carries_as_a_same_change_rebase`, `::test_a_base_that_gained_a_project_skill_carries_as_a_same_change_rebase`, `::test_a_base_that_moved_a_hidden_submodule_pin_carries_as_a_same_change_rebase`, `::test_a_base_change_of_a_file_only_the_override_links_carries_as_a_same_change_rebase`, `::test_a_rebase_on_unresolved_js_or_rust_import_forms_carries_as_a_same_change_rebase` and the `clean` case of `tests/test_challenge_delta_round.py::test_a_rebase_onto_base_files_hunts_no_base_line`; the proof c rows are the next six lines.
- [ ] The #1406 title case, a base change in another part of a file of the change with a clean merge, still gets a delta round → `tests/test_challenge_carry.py::test_a_review_does_not_carry_when_the_base_changed_another_part_of_a_file_of_the_change`.
- [ ] A rebase that changed one byte of the change, or that resolved a conflict, still gets a round → `tests/test_challenge_carry.py::test_a_review_does_not_carry_when_the_rebase_changed_one_line_of_the_change` and `tests/test_challenge_carry.py::test_a_review_does_not_carry_when_a_rebase_resolved_a_conflict_in_a_file_of_the_change`.
- [ ] A rebase that changed one commit message still gets a round → `tests/test_challenge_carry.py::test_a_review_does_not_carry_when_a_commit_message_changed`.
- [ ] A last review with findings, or not done, still gets a round → `tests/test_challenge_carry.py::test_a_findings_or_not_done_review_never_carries` and the `findings` case of `tests/test_challenge_delta_round.py::test_a_rebase_onto_base_files_hunts_no_base_line`.
- [ ] A clean last review that leaves an earlier open point for the round still gets a round → `tests/test_equal_tree_carry.py::test_a_same_change_rebase_with_an_open_point_left_still_gets_a_round` (the clean review's text is gone, so the round reads the earlier review's point).
- [ ] A new branch line after a same-change rebase still gets a round → `tests/test_equal_tree_carry.py::test_a_same_change_rebase_with_a_new_line_after_it_still_gets_a_round`.
- [ ] A plan-only commit on top of a same-change carry still carries → `tests/test_equal_tree_carry.py::test_a_plan_commit_after_a_same_change_carry_still_carries`.
- [ ] No test is deleted; each of the 40 rewritten rows asserts first that the new head has the clean result and that no reviewer request was made, then the reason `same-change-rebase`, and only names that said a review is needed change → `tests/test_challenge_carry.py::carries_as_a_same_change_rebase` (the shared assertion of the rewritten rows); the count of test functions in the two changed test files does not fall, read with `git diff --stat` and a count of `def test_` against develop.
- [ ] The empty-scope test over the 40 shapes passes on develop before the fix, and its docstring says in one line that a later change that puts base lines into the delta round fails it and R5 must be read again → `tests/test_equal_tree_carry.py::test_the_delta_round_after_each_base_only_rebase_shape_has_nothing_to_read`, committed and passing before the fix commit.
- [ ] The existing carry line names the reason `same-change-rebase` through one text in each of the two existing reason tables, and the diff adds no stored field, option or module → `tests/test_equal_tree_carry.py::test_a_same_change_rebase_with_nothing_to_read_gives_the_clean_result_with_no_reviewer` (the carry note and the shipping line), and a diff check in Verification: `git diff origin/develop --stat` lists no new `.hooks` module, and the diff of `.hooks/` adds no key to `carry_to` and no option.
- [ ] `_base_carry_reason`, `_is_analyzable_base_code`, `_is_protected`, the import reach and `clean_start` are byte-equal to develop → N/A — a diff check: `git diff origin/develop -- .hooks/change_size.py` is empty and the diff of `.hooks/challenge_carry.py` touches none of these functions.
- [ ] No changed file passes 1,000 lines, and the hooks that reach the new step are named → N/A — a count: `wc -l` of each changed file, in Verification; the new step runs only after every earlier carry gave nothing, in `challenge`, `ship` and the pre-push check.

## Baseline + execution

Result: Passed
Evidence: Step 0 on develop `f5a007a76`, no code change: (1) an unrelated `.hooks/` base change after a clean open round gave no carry (`AssertionError: assert False`); the base check refused in turn by the dot-folder test, the protected rule and the import reach. (2) A clean closing round with a plain-folder base change carried through `carried()`; only `clean_start` with a later commit refused it (`assert (None, ...) == (<rebased head>, ...)`). (3) The #1406 title case gave no carry and a delta round, a closing round; the fixture prompt held 4,552 bytes. (4) On the real commits the delta round's scope was empty: no new branch line, and the last review ended `VERDICT: clean`. Focused baseline on develop code: `tests/test_challenge_carry.py`, `tests/test_equal_tree_carry.py`, `tests/test_look_carry.py`, `tests/test_challenge_delta_round.py`, `tests/test_challenge_same_model.py`, `tests/test_challenge_host.py`, `tests/test_challenge.py`: 333 passed; the 3 failures were the new red tests of this plan.
Execution: One builder (this session), on branch `fix/review-carry-1406` from develop `f5a007a76`; the coordinator rebases. Order: this plan; the empty-scope guards (pass on develop); the red real-shape test; the fix with the 40 rewritten rows; focused tests, static, quick, order. One second reader on this plan. The branch review runs through `challenge` after the coordinator's rebase.

## Risks + recovery

- A rebase that keeps the branch change the same never starts a reviewer session, whatever the base changed, a review input, a rule file, CI or code that the branch imports included. Today's delta round shows the reviewer no base line either, so no review is lost; the gates still run on the rebased head, and the base's own change was reviewed in its own pull request. If a later change puts base lines into the delta round, `test_the_delta_round_after_each_base_only_rebase_shape_has_nothing_to_read` fails, and this rule must be read again. Recovery: revert the fix commit.
- `carried()` now computes the delta scope once more when no earlier carry applies, in `challenge`, `ship` and the pre-push check. Recovery: none needed unless the hook timing shows it; then the step moves after the record check that already exists.

## ux_reference

N/A — no screen changes; `challenge` is a command-line step.

## Verification

Result: Pending
Evidence: Pending.
E2E: N/A — no user journey; the tests drive `challenge` in fixture repositories.
Real service: N/A — no outside service is called.
AI calls: N/A — the change removes an AI call that had nothing to read; it adds none.
Retro: Pending.

Delivery target: Merge
Delivery: Pending — required remote proof.
