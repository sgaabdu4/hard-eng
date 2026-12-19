# A later review round reads the fix openly and never reopens the whole change

Status: Ready

## Outcome + scope

After the first review of a branch, each `challenge` round is a delta round (#1533). It checks each point of the last review again (none after a clean review), and it hunts openly in the lines that changed since the head of that review, in any file, also tool code under `tests/`. A new finding counts when one of the `file:line` places on its line lies on a changed line at the reviewed head; any other new finding is marked as not counted. No changed file makes such a round an open hunt over the whole change. After a rebase or a merge of the base, the hunt set holds only the lines of the branch's own change that the change at the last review did not hold, so no line that only the base changed is hunted; a base change in a review input still blocks the carry, and the round that follows is such a delta round. With no new branch line the round is still a model run that checks the last review's open points only, and no new point with a place can count there. A round is an open round over the whole change only for the first review of a branch (also of a branch that was reset or made again), when the last review ended with findings that name no place, when Git cannot give the diff, or when a changed file has a name that no finding line can cite. A finding line blocks unless it says `worth fixing` and not `must fix`: in every kind of round, a round whose open points are all `worth fixing` is recorded and printed as clean, and those points are printed under one line that says they do not block and are follow-ups after the merge. Non-goals: join rounds and closing rounds after a join, which stay as today; a round cap, a hold state or a stop rule; two reviewers on the first round; the gates at the fix (part A).
Journeys: N/A — command-line review tool; no user-facing screen or message journey.

## Sources + coverage

Sources: GitHub issue #1533 (body, no comments), read in full; GitHub issue #1093 with its 2 comments, read in full; the coordinator's builder brief of 19 Dec for part B, read in full; the trace report of 19 Dec (parts A1 and C), read in full, each cited line opened again on develop 4c1d78ca1; the coordinator's addition (f) of 19 Dec, by the owner's order of that day, read in full; the coordinator's addition (g) of 19 Dec, read in full; the coordinator's later messages to the builder of 19 Dec (rulings on the builder's open notes and on both readers' lists, and the freeze of scope), read in full.
Reviewer: A second reader of another model family read the plan and its sources. It listed 10 missing items, 8 rows with a wrong status, 5 acceptance lines with no source and 5 statements that a source did not support. Four became tests with their rows, the items outside part B became Later rows, and the rules that no source stated became coordinator decisions below. A Writing Great Skills reader of that family gave 6 required points on the rule text; each is repaired in the text.
Deliverables: None

- Outcome (a), a later round checks each point of the last review again: In scope — An old point that is still open counts under its old file:line
- Outcome (b), a later round hunts openly only in the lines changed since the last review, in any file: In scope — A fix in a new file that the last review did not cite gets a delta round with the last points and the diff since that review, and no whole-change hunt text
- Outcome (b), a new fault on a changed line counts: In scope — A must fix on a line that the fix added ends the round with findings, with the fix in a cited file and in an uncited file
- Outcome (b), tool code under `tests/`: In scope — A new finding on a changed line of tool code under tests/ counts
- Outcome (c), an older line counts only with the delta line that makes it reachable: In scope — A new finding that names an older line and a changed line counts
- Outcome (d), a new finding with no place in the delta is not counted: In scope — A new finding on an unchanged line is not counted, and the round is clean when nothing else is open
- Outcome (e), no changed file makes the round an open hunt over the whole change: In scope — A fix in a new file that the last review did not cite gets a delta round with the last points and the diff since that review, and no whole-change hunt text
- Keep the fallback to an open round when Git cannot give the diff: In scope — A round whose diff Git cannot give is an open round
- Keep the #1093 guards (`open_head`, `clean_start`); a delta record does not move the open-round focus: In scope — An open round after a clean delta round starts its focus at the last open round
- Line numbers on the head side of the diff: In scope — A finding on a line that an insertion moved is not counted, and a finding on the inserted line counts
- Lines that a fix deletes: In scope — A finding beside lines that the fix deleted counts
- Outcome (g), a round after findings and a rebase is a delta round: In scope — A round after findings and a rebase is a delta round over the diff from the last reviewed head
- Outcome (g), the recorded shape: a clean review, a conflict-free rebase that no carry covers, then a delta round; the coordinator's later point of 19 Dec replaces its first wording: no line that only the base changed is hunted, so a finding on a base-changed line and one on an unchanged branch line do not count: In scope — After a clean review and a conflict-free rebase that no carry covers, the next round is a delta round that hunts no base line
- Outcome (g), a rebase with a resolved conflict: In scope — After a rebase with a resolved conflict, a finding on a resolved line counts
- Outcome (g), a base that gains a review input and a code file that the branch does not touch: the carry stays refused, and the round is a delta round with an empty hunt set (the coordinator's point of 19 Dec replaces the earlier "keep today's open round"): In scope — After a rebase onto a base that gains a review input and a code file, the round is a delta round that hunts no base line
- Outcome (g), the review-input carry guard stays: In scope — The review-input carry guard test passes unchanged
- Outcome (g), never an open hunt over the whole change after a rebase: In scope — New code after a clean delta round on a rebased branch gets a delta round
- Findings that name no place: In scope — After findings that name no place and a rebase, the round is an open round
- Outcome (b), a delta diff too long for the bundle: In scope — A cut delta diff needs the line that says each cut file was read before a clean verdict counts
- Plan-file and Markdown lines: In scope — A fix in a new file that the last review did not cite gets a delta round with the last points and the diff since that review, and no whole-change hunt text
- The reference text that states the closing-round rule: In scope — The challenge reference states the delta round rule
- Outcome (f), only a `must fix` point blocks; a round whose open points are all `worth fixing` ends as clean, prints them under one line, keeps them in the record, and `ship` and pre-push accept it: In scope — A round with only worth fixing points is clean, prints them under the line that says they do not block, and ship and pre-push accept it
- Outcome (f), a round with a `must fix` and a `worth fixing` point has findings: In scope — A round with a must fix and a worth fixing point has findings, and only the must fix places need an answer
- Outcome (f), every kind of round (first, delta, join): In scope — A delta round and a join closing round whose open points are all worth fixing are clean
- Outcome (f), a `must fix` written on a line with no place keeps the round at findings: In scope — A must fix on a line with no place keeps the round at findings
- Outcome (f), a finding line with no weight blocks, also after a `worth fixing` line: In scope — A finding line with no weight blocks
- Outcome (f), the reviewer's definitions stay; `FIX_RULES` and the texts that say a `worth fixing` point needs a fix or a decline change: In scope — The fix rules and the challenge reference say that only a must fix point blocks
- The first review still reads the whole change; no gate, setting, flag or environment variable changes: In scope — The first open round keeps its whole-change hunt text and counts every finding
- Outcome (e), a round after a clean review and new code, with no rebase: In scope — A round after a clean review and new code is a delta round that counts only changed lines
- Outcome (g), a branch that merges its base: In scope — A branch that merges its base hunts no line that only the base brought in
- A changed file whose name Git quotes or no finding line can cite: In scope — A must fix in a changed file with a non-ASCII name counts, and a changed file whose name no finding line can cite gives an open round
- Outcome (g), a base review input with a new branch commit or a conflict: In scope — A base review input with a new branch commit or a resolved conflict hunts only branch lines, and a finding on a base line does not count
- The reflog reset rule: In scope — A branch that was reset or created again gets a first open round
- Markdown and rule-text lines: In scope — A must fix on a changed Markdown or rule-text line counts in a delta round
- Outcome (f), the record, the printed line and the join verdict: In scope — The worth fixing points stay in the record under the follow-up line word for word, and a real join closing round with only them is clean
- #1533 acceptance, one scenario with a repeated finding, a real regression and unrelated work together: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md), each part has its own test here; the joined case is measured on recorded rounds after the release
- #1533 acceptance, a count of rounds, time and repeated work before and after, from recorded rounds: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md), it needs rounds of real projects on the released code
- #1533 suggestion, callers, tests and earlier findings with their state in the bundle: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md), part B keeps the parts of the bundle and changes only which lines it shows
- #1533 suggestion, a wider round states its reason: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md), part B changes when a round is wide, not what it prints about that
- #1533 suggestion and trace part C, reuse of screen evidence, a review of each task before it joins a bundle, generated sweeps and the second-reader practice: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md), each is its own change after parts A and B
- No hook entry loads a new module or does more work: In scope — Hook timing shows no added work in any hook entry

## Repository context

Owners: `challenge_bundle.closing_scope` decides the kind of a later round and the places that count; `challenge.closed` marks findings outside them, for `challenge.save` (own and host reviews) and `challenge_bundle.checked_verdict`; `challenge_bundle.closing_prompt` writes the later round's prompt; `.agents/skills/code-review/references/challenge.md` states the rule.
Same cause: #1093 (plan `features/closing-round-new-code/PLAN.md`) made an uncited code file reopen the whole change, which helped against code that no round read and hurt by a full open round for a 3-line call-site change (trace of 19 Dec); the same rule left `tests/` tool code always closing. Other places that count new findings by place: `challenge_host.answer` goes through `checked_verdict` and `save`, so it gets the same rule. Join closing rounds keep `closing_files` (non-goal).
Single source: the counted places come from `closing_scope` only; `closed` is the one function that marks findings; searched `.hooks/challenge*.py`, `.hooks/look_ends.py` and the trello scripts for other users of `closing`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief of 19 Dec for #1533 part B; the owner wants it released today.
Coordinator decision of 19 Dec: after a rebase or a merge of the base, a line that only the base changed is never in the hunt set, in every case. This replaces the words "a finding on a base-changed line counts" of the first text of outcome (g). With a clean last review, no conflict and no new branch commit, no finding with a place can count, so the result of that round is fixed and a rebase alone brings no real new review, also when the base changed a review input. Authority: the owner's table of 19 Dec 2026, "Rechecking unchanged work: reuse valid results and review only affected changes".
Coordinator decision of 19 Dec: a finding on a line beside lines that a fix deleted counts, because a deletion can cause a fault and the reviewer needs a place to cite. Develop's closing round counts no new finding, so this refuses more than develop.
Coordinator decision of 19 Dec: a cut delta bundle needs the line `CUT FILES: all read` before a clean verdict counts, as every cut bundle does on develop.
Coordinator decision of 19 Dec: a finding line with no weight word blocks. On develop every finding line blocks, so this keeps develop's refusal for that line.
Coordinator decision of 19 Dec: after findings that name no place, the next round is an open round, because no place can be checked again.
Coordinator decision of 19 Dec: the round after a clean review and a new code commit, with no rebase, is a delta round. The builder brief says "Each round after the first open round of a branch is a delta round".
Outcome (f), authority: the owner's table of 19 Dec 2026, "Optional improvements blocking releases: separate genuine regressions from future improvements". The use of the reviewer's weight word (`must fix`, `worth fixing`) for it is the coordinator's choice.
`--base` no longer widens a later round: the diff of a delta round starts at the last review.

## Acceptance + steps

- [x] Regression: A must fix on a line that the fix added ends the round with findings, with the fix in a cited file and in an uncited file → `tests/test_challenge_delta_round.py::test_a_must_fix_on_a_line_the_fix_added_ends_the_round_with_findings` fails on develop 4c1d78ca1 for the cited file (the closing round marks it not counted) and passes after the fix in `.hooks/challenge.py` and `.hooks/challenge_bundle.py`.
- [x] Logic: A fix in a new file that the last review did not cite gets a delta round with the last points and the diff since that review, and no whole-change hunt text → `tests/test_challenge_delta_round.py::test_a_fix_in_an_uncited_new_file_gets_a_delta_round`
- [x] Logic: A new finding on an unchanged line is not counted, and the round is clean when nothing else is open → `tests/test_challenge_delta_round.py::test_a_new_finding_on_an_unchanged_line_is_not_counted`
- [x] Logic: An old point that is still open counts under its old file:line → `tests/test_challenge_delta_round.py::test_an_old_point_that_is_still_open_counts`
- [x] Logic: A new finding on a changed line of tool code under tests/ counts → `tests/test_challenge_delta_round.py::test_a_new_finding_on_changed_tool_code_under_tests_counts`
- [x] Logic: A new finding that names an older line and a changed line counts → `tests/test_challenge_delta_round.py::test_a_finding_that_names_an_older_line_and_a_changed_line_counts`
- [x] Logic: A round whose diff Git cannot give is an open round → `tests/test_challenge_delta_round.py::test_a_round_whose_diff_git_cannot_give_is_open`
- [x] Logic: A round after findings and a rebase is a delta round over the diff from the last reviewed head → `tests/test_challenge_delta_round.py::test_a_round_after_findings_and_a_rebase_is_a_delta_round`. Three tests of `tests/test_challenge_delta.py` change for the same reason and keep their names, which older plans cite: `test_a_plain_run_after_a_review_with_findings_reviews_the_whole_branch`, `test_a_rebase_that_changes_a_blob_of_the_branch_change_reviews_the_whole_branch` and `test_a_rebase_with_no_new_commit_onto_a_base_with_a_project_file_runs_a_full_review` now prove a delta round from the last reviewed head that holds the base change
- [x] Logic: After a clean review and a conflict-free rebase that no carry covers, the next round is a delta round that hunts no base line → `tests/test_challenge_delta_round.py::test_a_round_after_a_clean_review_and_a_rebase_is_a_delta_round`
- [x] Logic: After a rebase with a resolved conflict, a finding on a resolved line counts → `tests/test_challenge_delta_round.py::test_a_finding_on_a_resolved_conflict_line_counts`
- [x] Logic: After a rebase onto a base that gains a review input and a code file, the round is a delta round that hunts no base line → `tests/test_challenge_delta_round.py::test_a_rebase_onto_base_files_hunts_no_base_line`
- [x] Logic: The review-input carry guard test passes unchanged → `tests/test_challenge_carry.py::test_a_review_does_not_carry_when_the_base_changed_a_review_input`
- [x] Logic: New code after a clean delta round on a rebased branch gets a delta round → `tests/test_challenge_delta_round.py::test_new_code_after_a_clean_delta_round_on_a_rebased_branch_gets_a_delta_round`
- [x] Logic: After findings that name no place and a rebase, the round is an open round → `tests/test_challenge_delta_round.py::test_a_rebase_after_findings_with_no_place_gives_an_open_round`
- [x] Logic: An open round after a clean delta round starts its focus at the last open round → `tests/test_challenge_delta_round.py::test_an_open_round_after_a_delta_round_focuses_from_the_last_open_round`
- [x] Logic: A finding on a line that an insertion moved is not counted, and a finding on the inserted line counts → `tests/test_challenge_delta_round.py::test_line_numbers_are_read_on_the_head_side`
- [x] Logic: A finding beside lines that the fix deleted counts → `tests/test_challenge_delta_round.py::test_a_finding_beside_deleted_lines_counts`
- [x] Logic: A delta round's task names only the diff since the last review, not the whole change → `tests/test_challenge_delta_round.py::test_a_delta_round_names_only_the_diff_since_the_last_review`
- [x] Logic: A cut delta diff needs the line that says each cut file was read before a clean verdict counts → `tests/test_challenge_delta_round.py::test_a_cut_delta_diff_needs_the_cut_read_line`
- [x] Logic: The first open round keeps its whole-change hunt text and counts every finding → `tests/test_challenge_rules.py::test_the_reviewer_sorts_each_point_and_leaves_out_the_remote_and_the_unneeded` and `tests/test_challenge_rules.py::test_the_reviewer_reads_the_whole_change_and_reports_one_mistake_in_several_places_once` pass unchanged.
- [x] Logic: The #1093 focus tests pass → `tests/test_challenge_closing_scope.py::test_an_open_round_after_a_closing_round_focuses_from_the_last_open_round` and `tests/test_challenge_closing_scope.py::test_a_plain_round_after_a_clean_closing_round_lists_the_fixed_files` pass; since a round after a clean review is a delta round, they, `test_an_open_round_after_long_closing_rounds_focuses_from_the_last_open_round` and the focus test of `tests/test_challenge_delta_round.py` reach the open round by removing the tree object of the last delta head, so Git cannot give the diff. Three tests of that file change, each because a round after findings is now a delta round: `test_an_open_round_after_long_closing_rounds_focuses_from_the_last_open_round` adds one clean round before the new code, so the round it checks is still open; `test_a_round_after_new_code_is_open` and `test_a_round_after_moving_uncited_code_into_tests_is_open` now prove that the new code is in the delta round and that a finding on it counts.
- [x] Logic: A round with only worth fixing points is clean, prints them under the line that says they do not block, and ship and pre-push accept it → `tests/test_challenge_worth_fixing.py::test_a_round_with_only_worth_fixing_points_is_clean_and_prints_them`
- [x] Logic: A round with a must fix and a worth fixing point has findings, and only the must fix places need an answer → `tests/test_challenge_worth_fixing.py::test_a_round_with_a_must_fix_and_a_worth_fixing_point_has_findings`
- [x] Logic: A delta round and a join closing round whose open points are all worth fixing are clean → `tests/test_challenge_worth_fixing.py::test_a_delta_round_whose_new_point_is_worth_fixing_is_clean` and `tests/test_challenge_worth_fixing.py::test_a_join_closing_round_whose_open_point_is_worth_fixing_is_clean`
- [x] Logic: A must fix on a line with no place keeps the round at findings → `tests/test_challenge_worth_fixing.py::test_a_must_fix_with_no_place_keeps_the_round_at_findings`
- [x] Logic: A finding line with no weight blocks → `tests/test_challenge_worth_fixing.py::test_a_finding_line_with_no_weight_blocks`. `tests/test_challenge_rules.py::test_each_place_of_a_weighted_finding_needs_its_own_answer_before_ship` changes: its `worth fixing` place no longer needs an answer. Rule: only a finding line that says `worth fixing` and not `must fix` does not block, and a round turns clean only when no other line says `must fix`.
- [x] Logic: The fix rules and the challenge reference say that only a must fix point blocks → `tests/test_challenge_rules.py::test_findings_tell_the_working_session_to_fix_every_place_and_add_no_machinery` and `tests/test_skill_links.py::test_distributed_skill_links_resolve`
- [x] Logic: The challenge reference states the delta round rule → `tests/test_agent_doc_cases.py::test_a_look_rule_answer_that_read_its_rule_is_left_to_the_judge` and `tests/test_agent_results.py::test_a_rule_text_case_fails_a_run_that_never_read_its_rule_file` pass with the `closing-round-scope` case changed to the delta rule; the model-judged run of that case is not run here.
- [x] Logic: A round after a clean review and new code is a delta round that counts only changed lines → `tests/test_challenge_delta_round.py::test_a_round_after_a_clean_review_and_new_code_is_a_delta_round`. Old tests that expected an open round after a clean review change and keep their names: the #1093 focus tests and `test_challenge_rules.py::test_the_third_round_with_findings_asks_whether_the_part_is_needed` cite a changed line; `test_challenge_rules.py::test_the_round_after_a_clean_review_or_after_points_with_no_place_is_open` keeps only its no-place case; two `test_challenge_delta.py` tests and `test_challenge.py::test_a_narrow_rerun_after_a_full_review_covers_the_branch` expect the delta task and the `closing round` label; `test_challenge.py::test_a_rerun_from_a_review_of_an_older_branch_point_keeps_the_current_review` and `test_challenge_host.py::test_an_open_request_is_reported_and_not_an_older_review_of_the_revision` cite a branch line
- [x] Logic: A branch that merges its base hunts no line that only the base brought in → `tests/test_challenge_delta_round.py::test_a_branch_that_merges_its_base_hunts_no_base_line`
- [x] Logic: A must fix in a changed file with a non-ASCII name counts, and a changed file whose name no finding line can cite gives an open round → `tests/test_challenge_delta_round.py::test_a_must_fix_in_a_file_with_a_non_ascii_name_counts` (a guard: it passed before the fix) and `tests/test_challenge_delta_round.py::test_a_changed_file_whose_name_no_finding_can_cite_gives_an_open_round`
- [x] Logic: A base review input with a new branch commit or a resolved conflict hunts only branch lines, and a finding on a base line does not count → `tests/test_challenge_delta_round.py::test_a_base_review_input_and_a_new_branch_commit_hunt_only_the_branch_line` and `tests/test_challenge_delta_round.py::test_a_base_review_input_and_a_conflict_hunt_only_the_resolved_branch_line`
- [x] Logic: A branch that was reset or created again gets a first open round → `tests/test_challenge_delta_round.py::test_a_branch_made_again_gets_a_first_open_round`
- [x] Logic: A must fix on a changed Markdown or rule-text line counts in a delta round → `tests/test_challenge_delta_round.py::test_a_must_fix_on_a_changed_markdown_or_rule_line_counts`
- [x] Logic: The worth fixing points stay in the record under the follow-up line word for word, and a real join closing round with only them is clean → `tests/test_challenge_worth_fixing.py::test_a_round_with_only_worth_fixing_points_is_clean_and_prints_them` and `tests/test_challenge_worth_fixing.py::test_a_join_closing_round_whose_open_point_is_worth_fixing_is_clean`, which now builds a real closing join; before, its round was an open one
- [ ] Logic: Hook timing shows no added work in any hook entry → N/A — the coordinator measures every entry with `hook_work.py` at the final head.
- [ ] Independent review → N/A — the coordinator runs `challenge` on the committed change.
- [ ] Complete → N/A — the coordinator verifies the integrated change and closes the plan.

## Baseline + execution

Result: Passed
Evidence: develop 4c1d78ca1, the branch point: its [Hard Eng run](https://github.com/sgaabdu4/hard-eng/actions/runs/50488513111) and [Canary run](https://github.com/sgaabdu4/hard-eng/actions/runs/50488513160) passed. A local run of the focused tests was stopped before it started, because it would have read the edited worktree.
Execution: one builder in its own worktree: this plan first, then each red test as its own commit before its fix; focused tests after each fix; `check --shard rest` after each code commit; `check --quick` before handback. The coordinator joins part A, runs `challenge` for the independent review and the Complete check, and pushes. Before hand-back the builder also ran the regression replay, the commit-order check, each test that names the edited rule file, the static checks and the performance gate of the rest shard.

## Risks + recovery

A later round no longer counts a fault in code that the delta did not change and does not make reachable. On 19 Dec, later open reads found 13 such faults on record; 11 were in a design that was dropped. The first open round still reads the whole change.
A real fault that the reviewer marks `worth fixing` no longer blocks a merge. See the authority line for outcome (f) above.
After a rebase or a merge of the base, the reviewer gets no line that only the base changed. Review does not find a fault that only the base change and unchanged branch code cause together; the gates and CI on the rebased head must find it. The carry guard for a review input still refuses the carry, but the round that follows cannot end with a placed finding when the branch has no new line.
A delta round reads more than a closing round did, so it can find more new faults in a fix. The place of a finding does not prove that the fix caused the fault. Recovery: revert the commits.

## ux_reference

N/A — no visible UI; the kind of a review round and its prompt text.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — a command's round choice, proved by tests on real Git repositories with a stand-in reviewer program.
Real service: N/A — no outside service is called.
AI calls: N/A — the tests use a stand-in reviewer program; no model runs.
Retro: Pending

Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to develop.
