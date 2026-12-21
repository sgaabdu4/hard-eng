# Show open review findings and stop the working command

Status: Complete

## Outcome + scope

Show each blocking point before follow-ups and return failure while the review has findings. Preserve reviewer hand-in and shipping checks.
Journeys: N/A — command output and exit status only.

## Sources + coverage

Sources: Issue #1642 (`issue-1642.md`), read in full; batch 23 builder brief of 21 Dec 2026 (`builder-brief.md`), read in full; review round 1 and the coordinator's repair 1 ruling of 21 Dec 2026, read in full.
Reviewer: A second reader of the original two sources and this plan found no wrong statuses or unsupported rules. Added the issue exit reference, separate return rows, the conditional file and removal rules, handover, Learn, order and partial-fix reporting.
Deliverables: None

- #1642 suggestion 3: In scope — a record with one blocking line and one line that does not block prints both lines, each under its own head line, and ends with a nonzero code.
- #1642 suggestion 2 and brief rule 1, working agent and scripts: In scope — For the working session, a plain `challenge` ends with 0 only when the outcome of the head's review is `clean`, or when there is nothing to review.
- Brief rule 1, working session: In scope — Find every return point of the command for the working session and give each a test row.
- Brief rule 1, local and retained reviews: In scope — An outcome `findings` ends with a nonzero code, also when its `must fix` point names no place.
- Brief rule 1, reviewing session: In scope — The reviewing session (the `--task` path) keeps its codes: say what they are and prove it with a test.
- Brief rule 2 and #1642 suggestion 1: In scope — When the review holds lines that block, print one head line with their count, then each blocking line word for word, before the "Not blocking" part.
- Brief tests, plural: In scope — Two blocking lines: the plural head line.
- Repair 1, replacing brief rule 2 for points without a place: In scope — two placeless `must fix` lines and `VERDICT: findings` print the plural head line and both lines
- Repair 1, order: In scope — one placed and one placeless print "2 must fix points are open" and both lines, placed first
- Repair 1, single point: In scope — one placeless prints the singular line and that line
- Repair 1, excluded point: In scope — a placeless line marked `Not counted` is not printed and not counted
- Repair 1, one reader: In scope — `unplaced_must_fix` and the new list use the same function, with no second copy of the rule.
- Brief tests and #1642 suggestion 3: In scope — A record with only lines that do not block: today's output word for word, code 0.
- Brief tests, carry: In scope — A carried record (`carried`) with outcome `clean` after a plan-only commit: code 0, as today.
- Brief rule 3: In scope — `finding_lines` already decides which lines block. Use it; write no second parser.
- Brief rule 4: In scope — List every caller that reads the return value or the output of a plain `challenge`
- Brief rule 4, skills: In scope — A skill line that states the exit code or the output is corrected in the same batch, with the smallest edit.
- Brief rule 5: In scope — No added process, Git call or file read on a run with a clean outcome.
- Brief rule 5 and commit count: In scope — it stays at or under 1,000 with no folding of code to fit.
- Brief ends, scope: In scope — The smallest change at the owner of the fault.
- Brief ends, stops: In scope — No check becomes weaker. Name the tests that prove the old stops still stop.
- Brief ends, hook work: In scope — No hook becomes slower. Added work is allowed only when it is the fix itself and runs only in the fixed case; every other run costs the same.
- Brief ends, proof: In scope — Every line that a fix prints has a test of its words.
- Brief ends, privacy: In scope — No project, client or person name and no local path in a test, the plan, a commit message or a fixture.
- Brief flow 1 to 3: In scope — Run the plan check, then commit the plan alone as the first commit.
- Brief flow 3 to 4: In scope — One issue, one test commit, one fix commit.
- Brief flow 5 to 6: In scope — After each fix run only its focused tests
- Brief flow 7, coordinator: In scope — Stop and report. Do not push. Do not open a pull request. Do not run `challenge` on your own branch. Do not set the plan to Complete: leave `Status: Ready`.
- Brief Where and Commands: In scope — Work only there.
- Brief report: In scope — The return points and their codes before and after; each printed line word for word; the callers and what changes for each; the skill lines you changed; the line count of `challenge.py`.

- Brief rule 5: In scope — If you need room, move one whole block to its owner in its own commit first.
- Brief commit count: In scope — move a test to a file with room before you squeeze one.
- Brief ends: In scope — No new module unless a file would pass 1,000 lines; if you add one, the plan has a row that says why.
- Brief Commands: In scope — A new `.hooks` module, if one is truly needed, must join `known_first_party` in the import sort settings.
- Brief ends: In scope — Remove dead old code only in the functions you touch, and only with proof that nothing calls it.
- Brief Where, handover: In scope — Keep it current after each part.
- Brief flow 3, escaped bug: In scope — If the skill asks for more than a test, name what it asks in your report and do not build it.
- Brief Commands, commit order: In scope — must print `order: None`.
- Brief report: In scope — Say "partly fixed" where a part stays open.

## Repository context

Owners: `.hooks/challenge.py` saves and prints results. `.hooks/challenge_host.py` shows records in both working routes and accepts reviewer answers.
Same cause: #1533 separated follow-ups but left blocking output and status unchanged. Searched both modules and their callers. Fix fresh, replayed and retained findings together.
Single source: Searched `.hooks/` and the shipping and planning skills. Keep `finding_lines` for placed lines and `_placeless_point` for each unplaced line. Use the recorded outcome for the working result.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the batch brief assigns local commits and checks to the builder. The coordinator owns delivery.

## Acceptance + steps

- [x] Regression: a record with one blocking line and one line that does not block prints both lines, each under its own head line, and ends with a nonzero code. (#1642 suggestion 3) → `tests/test_challenge_worth_fixing.py::test_finished_review_shows_blockers_before_follow_ups` checks the reproduction in both routes, including the header, path and fix rules. Fixed files `.hooks/challenge.py` and `.hooks/challenge_host.py`.
- [x] Logic: For the working session, a plain `challenge` ends with 0 only when the outcome of the head's review is `clean`, or when there is nothing to review. (#1642 suggestion 2 and brief rule 1, working agent and scripts) → `tests/test_challenge_nothing_to_review.py::test_a_branch_with_no_change_past_its_branch_point_gets_no_review_and_no_record` and `tests/test_challenge_host.py::test_code_gates_before_review` cover both routes.
- [x] Logic: Find every return point of the command for the working session and give each a test row. (Brief rule 1, working session) → `tests/test_challenge_host.py::test_code_gates_before_review` covers gate failure, request, wait and clean. `tests/test_challenge_host.py::test_a_checkout_with_changed_or_new_files_gets_no_request` and `tests/test_challenge_host.py::test_local_refuses_tracked_edits_before_gates_can_overwrite_them` cover refusal.
- [x] Logic: An outcome `findings` ends with a nonzero code, also when its `must fix` point names no place. (Brief rule 1, local and retained reviews) → `tests/test_challenge.py::test_a_failed_rerun_keeps_the_completed_review_of_the_same_revision` covers fresh and retained outcomes. `tests/test_challenge.py::test_a_rejected_narrow_rerun_keeps_the_full_review_of_the_same_revision` covers retained findings. `tests/test_challenge.py::test_unavailable_reviewer_records_not_done` covers failure.
- [x] Logic: The reviewing session (the `--task` path) keeps its codes: say what they are and prove it with a test. (Brief rule 1, reviewing session) → `tests/test_challenge_host.py::test_a_host_session_takes_the_task_and_its_answer_is_the_record` and `tests/test_challenge_host.py::test_code_gates_before_review` prove successful task and hand-in for findings and clean. `tests/test_challenge_host.py::test_an_answer_without_an_exact_verdict_is_handed_in_again` covers refusal.
- [x] Logic: When the review holds lines that block, print one head line with their count, then each blocking line word for word, before the "Not blocking" part. (Brief rule 2 and #1642 suggestion 1) → `tests/test_challenge_worth_fixing.py::test_finished_review_shows_blockers_before_follow_ups` checks `Blocking: 1 must fix point is open. Fix or decline each one:`.
- [x] Logic: Two blocking lines: the plural head line. (Brief tests, plural) → `tests/test_challenge_worth_fixing.py::test_a_round_with_a_must_fix_and_a_worth_fixing_point_has_findings` checks `Blocking: 2 must fix points are open. Fix or decline each one:` and both lines.
- [x] Logic: two placeless `must fix` lines and `VERDICT: findings` print the plural head line and both lines (repair 1, case 1) → `tests/test_challenge_worth_fixing.py::test_blocking_lines_without_a_place` checks the exact text and count.
- [x] Logic: one placed and one placeless print "2 must fix points are open" and both lines, placed first (repair 1, case 2) → `tests/test_challenge_worth_fixing.py::test_blocking_lines_without_a_place` checks the order.
- [x] Logic: one placeless prints the singular line and that line (repair 1, case 3) → `tests/test_challenge_worth_fixing.py::test_a_must_fix_with_no_place_keeps_the_round_at_findings` checks the line, the path only in the reviewer header and the nonzero code.
- [x] Logic: a placeless line marked `Not counted` is not printed and not counted (repair 1, case 4) → `tests/test_challenge_worth_fixing.py::test_blocking_lines_without_a_place` checks the remaining point.
- [x] Logic: `unplaced_must_fix` and the new list use the same function, with no second copy of the rule. (repair 1, one reader) → `tests/test_challenge_worth_fixing.py::test_blocking_lines_without_a_place` checks the saved review and output.
- [x] Logic: A record with only lines that do not block: today's output word for word, code 0. (Brief tests and #1642 suggestion 3) → `tests/test_challenge_worth_fixing.py::test_a_round_with_only_worth_fixing_points_is_clean_and_prints_them` compares the text.
- [x] Logic: A carried record (`carried`) with outcome `clean` after a plan-only commit: code 0, as today. (Brief tests, carry) → `tests/test_challenge_carry.py::test_plan_or_doc_only_commits_after_a_clean_review_carry_without_a_model_call` checks both routes.
- [x] Logic: `finding_lines` already decides which lines block. Use it; write no second parser. (Brief rule 3) → `tests/test_challenge_worth_fixing.py::test_a_finding_line_with_no_weight_blocks` and diff inspection.
- [x] Logic: List every caller that reads the return value or the output of a plain `challenge` (Brief rule 4) → N/A — Inspect `deliver.py`, `ship_status.py`, pre-push, hooks, `he-ship` and `he-plan`. Report each effect.
- [x] Logic: A skill line that states the exit code or the output is corrected in the same batch, with the smallest edit. (Brief rule 4, skills) → N/A — Inspect the skill lines. After a skill edit run `tests/test_skill_links.py` and `biome ci` on `.agents/skills`.
- [x] Logic: No added process, Git call or file read on a run with a clean outcome. (Brief rule 5) → N/A — Inspect the clean path. The reviewer file is already read once in `say_fix`: do not read it again.
- [x] Logic: it stays at or under 1,000 with no folding of code to fit. (Brief rule 5 and commit count) → N/A — Count `.hooks/challenge.py` and every changed file. Move a whole block first only if needed.
- [x] Logic: The smallest change at the owner of the fault. (Brief ends, scope) → N/A — Inspect for new modules, checks, options, dependencies, comments, dead code removal and unrelated edits.
- [x] Logic: No check becomes weaker. Name the tests that prove the old stops still stop. (Brief ends, stops) → `tests/test_ship_review_findings.py::test_ship_refuses_a_review_with_findings_that_nothing_answers` and diff inspection for suppressions.
- [x] Logic: No hook becomes slower. Added work is allowed only when it is the fix itself and runs only in the fixed case; every other run costs the same. (Brief ends, hook work) → N/A — Trace Stop, pre-push, session and guard. The coordinator times them.
- [x] Logic: Every line that a fix prints has a test of its words. (Brief ends, proof) → `tests/test_challenge_worth_fixing.py::test_finished_review_shows_blockers_before_follow_ups` and the plural and unplaced cases above.
- [x] Logic: No project, client or person name and no local path in a test, the plan, a commit message or a fixture. (Brief ends, privacy) → N/A — Inspect the patch and history. A failing assertion must not print a mapping built from the process environment: assert on the one value.
- [x] Logic: Run the plan check, then commit the plan alone as the first commit. (Brief flow 1 to 3) → N/A — Check this plan, source rows, second reader repairs, Retro and delivery target before code.
- [x] Logic: One issue, one test commit, one fix commit. (Brief flow 3 to 4) → N/A — Keep the failing output on unchanged code. The regression test is the prevention.
- [x] Logic: After each fix run only its focused tests (Brief flow 5 to 6) → N/A — Find callers in tests and guard the file list. Run static then quick once. Repair each finding in its own commit and check order and the 12-commit limit.
- [x] Logic: Stop and report. Do not push. Do not open a pull request. Do not run `challenge` on your own branch. Do not set the plan to Complete: leave `Status: Ready`. (Brief flow 7, coordinator) → N/A — Check branch and plan state. The coordinator owns review, the rest shard, push and delivery.
- [x] Logic: Work only there. (Brief Where and Commands) → N/A — Check the isolated worktree, source copies, handover and timed logs. Follow the brief's command, Git, process and contact limits. No whole suite or full check.
- [x] Logic: The return points and their codes before and after; each printed line word for word; the callers and what changes for each; the skill lines you changed; the line count of `challenge.py`. (Brief report) → N/A — Check the final message against the report list, including head, count, red line, fix, files, passes, hook reach, issue result, reader repairs, logs, exit codes, order, omissions and limits.

- [x] Logic: If you need room, move one whole block to its owner in its own commit first. (Brief rule 5) → N/A — inspect the diff, log and handover.
- [x] Logic: move a test to a file with room before you squeeze one. (Brief commit count) → N/A — inspect the diff, log and handover.
- [x] Logic: No new module unless a file would pass 1,000 lines; if you add one, the plan has a row that says why. (Brief ends) → N/A — inspect the diff, log and handover.
- [x] Logic: A new `.hooks` module, if one is truly needed, must join `known_first_party` in the import sort settings. (Brief Commands) → N/A — inspect the diff, log and handover.
- [x] Logic: Remove dead old code only in the functions you touch, and only with proof that nothing calls it. (Brief ends) → N/A — inspect the diff, log and handover.
- [x] Logic: Keep it current after each part. (Brief Where, handover) → N/A — inspect the diff, log and handover.
- [x] Logic: If the skill asks for more than a test, name what it asks in your report and do not build it. (Brief flow 3, escaped bug) → N/A — inspect the diff, log and handover.
- [x] Logic: must print `order: None`. (Brief Commands, commit order) → N/A — inspect the diff, log and handover.
- [x] Logic: Say "partly fixed" where a part stays open. (Brief report) → N/A — inspect the diff, log and handover.
- [x] Logic: ask, empty, 0 (brief rule 1) → `tests/test_challenge_nothing_to_review.py::test_an_added_and_reverted_change_gets_the_one_line_answer_in_the_asking_route`
- [x] Logic: ask, shown, 1 for findings and 0 for clean (brief rule 1) → `tests/test_challenge_worth_fixing.py::test_finished_review_shows_blockers_before_follow_ups` and `tests/test_challenge_worth_fixing.py::test_a_round_with_only_worth_fixing_points_is_clean_and_prints_them`
- [x] Logic: ask, not ready, 1 (brief rule 1) → `tests/test_challenge_host.py::test_a_checkout_with_changed_or_new_files_gets_no_request`
- [x] Logic: ask, no request after failed gates, 1 (brief rule 1) → `tests/test_challenge_host.py::test_code_gates_before_review`
- [x] Logic: ask, open request, 1 (brief rule 1) → `tests/test_challenge_host.py::test_challenge_asks_the_working_session_before_any_local_program_runs`
- [x] Logic: ask, waiting, 1 (brief rule 1) → `tests/test_challenge_host.py::test_asking_again_keeps_the_running_review_and_says_where_it_stands`
- [x] Logic: local, empty, 0 (brief rule 1) → `tests/test_challenge_nothing_to_review.py::test_an_added_and_reverted_change_gets_the_one_line_answer_in_the_local_route`
- [x] Logic: local, shown, 1 for findings and 0 for clean (brief rule 1) → `tests/test_challenge_rules.py::test_a_second_run_at_the_same_commit_shows_its_review_and_starts_no_reviewer`
- [x] Logic: local, dirty, 1 (brief rule 1) → `tests/test_challenge_host.py::test_local_refuses_tracked_edits_before_gates_can_overwrite_them`
- [x] Logic: local, failed gates, 1 (brief rule 1) → `tests/test_challenge_host.py::test_code_gates_before_review`
- [x] Logic: local, saved clean, 0 (brief rule 1) → `tests/test_challenge_worth_fixing.py::test_a_round_with_only_worth_fixing_points_is_clean_and_prints_them`
- [x] Logic: local, saved findings, 1 (brief rule 1) → `tests/test_challenge_worth_fixing.py::test_a_round_with_a_must_fix_and_a_worth_fixing_point_has_findings`
- [x] Logic: local, not done, 1 (brief rule 1) → `tests/test_challenge.py::test_unavailable_reviewer_records_not_done`
- [x] Logic: local, retained clean, 0 (brief rule 1) → `tests/test_challenge.py::test_challenge_falls_back_to_a_fresh_host_session_when_every_other_agent_fails`
- [x] Logic: local, retained findings, 1 (brief rule 1) → `tests/test_challenge.py::test_a_rejected_narrow_rerun_keeps_the_full_review_of_the_same_revision`
- [x] Logic: reviewer cannot request its own task, refusal, 1 (brief rule 1) → `tests/test_challenge_host.py::test_the_reviewing_session_cannot_ask_and_end_its_own_task`
- [x] Logic: reviewer cannot switch to local, refusal, 1 (brief rule 1) → `tests/test_challenge_host.py::test_the_reviewing_session_cannot_drop_its_task_for_the_local_programs`

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --plan-stage Draft` passed both secret scans. The plan alone selected no package. The worth-fixing, empty-branch and reviewer hand-in baseline passed 22 tests.
Execution: One builder reproduces #1642 first. The coordinator runs the independent review through `challenge`.

## Risks + recovery

A working failure could make a valid hand-in look rejected. Test each role separately and keep the saved review.

## ux_reference

N/A — no visual surface changes.

## Verification

Result: Passed
Evidence: Coordinator's runs: at `cb0343778` the rest shard exit 0 with 22 gates, and hook timing, head against base, for the stop, pre-push, session, guard and guard-sibling hooks: the counts at the head are not above the base and each CPU difference is inside the control band; at `040919b06` on `origin/develop` `c058d9ee6`: the 9 changed test files gave 306 passed, static and quick exit 0 with 5 and 7 gates, the order check gives `order: None`, the red proof gives 1 red candidate and `bad: 0`, no local path in the diff, `.hooks/challenge.py` has 997 lines. Review by the other model family: round 1 gave one must fix (two points with no place printed the singular line), repaired; round 2 at `040919b06` is clean. Builder's runs: On unchanged code the mixed review omitted the blocking line in both routes. With the fix, 731 tests in 22 files passed. Hot paths found no issues. The clean route still reads the review text once. No shipping or planning skill states the old status or output. Repair 1 failed all five cases before the change. The fix passed 327 tests of finding lines and review rounds, plus 294 tests in the other eight changed test files.
E2E: N/A — local command with no interactive journey.
Real service: N/A — tests use stand-in reviewers and local records.
AI calls: N/A — no change to model calls.
Retro: Escaped bug #1642 belongs at the test gate. `tests/test_challenge_worth_fixing.py::test_finished_review_shows_blockers_before_follow_ups` failed on the missing blocking line before the fix. The working session also returned zero with findings. The regression tests cover both faults. Review 1 found an undercount when two points had no place. `tests/test_challenge_worth_fixing.py::test_blocking_lines_without_a_place` now checks their count and text.
Delivery target: Merge
Delivery: Pending — required remote proof.
