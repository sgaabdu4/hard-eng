# The rules of Hard Eng

Hard Eng is for any repository. It is fast, efficient and strict, it enforces good practice and good design, and it can be trusted to run a whole system without a person. Everything that can be known at the start is found at the start.

## The 15 questions

Every feature, change and version answers each of them with a number or a named test. One "no" means that it is not finished. An issue names the one that it serves.

1. fast: no slower than the last version?
2. efficient: only what the change touches, nothing run twice?
3. deterministic: code checks, a model only where judgement is needed?
4. few tokens: no more than before?
5. strict: every planted fault caught today still caught?
6. relevant: past good changes still go through?
7. secure: no new way around a check, security nowhere weaker?
8. early: caught at the earliest place it can be known?
9. no regressions: compared with the last version?
10. autonomous: only the worst cases reach a person?
11. learns: each fault found becomes a check, not a text?
12. up to date: newest docs and changelogs, with version, date and link?
13. every client: works with Claude, Codex and Gemini?
14. any repository: no assumed language, database, host or folders?
15. best design: database, caching and atomic design system thought through first, by the big model?

Nobody writes these numbers down. `ci.yml` runs the last public version and the changed one on the same cases and refuses a worse number, and the check `gate` of the exact commit holds the result. The judge and its cases come from the last public version, so a change can add cases and alter none. No line in a commit message excuses a worse number. `evals/README.md` tells how. Question 15 has no number: `push::a_big_change_with_no_plan_is_told_before_its_pull_request` and the reader hold it.

## The rules

Each rule names the tests that stop a break, or the question for the reader. `reader` means that no test decides it alone: the review asks the question with that number in `.agents/review.md`. `./gate.sh lint` holds this table to the tests. A rule goes only with a line `Gone: rule <number>: <reason>` in a commit message.

| # | Rule | Held by |
| --- | --- | --- |
| 1 | Shift left: a problem is caught at the earliest place where it can be known | `push::the_first_refused_push_names_each_answer_that_a_merge_still_needs`, `push::a_big_change_with_no_plan_is_told_before_its_pull_request`, reader |
| 2 | No regressions: what was caught stays caught | `gate::the_lint_part_refuses_a_test_a_check_or_a_rule_that_goes_with_no_reason`, `rule_variants::grammar_variants`, `eval_runner::a_version_that_got_worse_is_refused`, reader |
| 3 | No version is slower than the last | `eval_runner::a_version_that_got_worse_is_refused`, `work_counts::check_and_verify_start_only_the_programs_of_their_limit_after_each_kind_of_change`, `hook_work::each_hook_event_does_the_work_of_its_limit_and_equal_runs_count_the_same`, `push::a_push_with_stored_passes_does_the_work_of_its_limit_and_equal_runs_count_the_same`, reader |
| 4 | Strict and relevant: a new check catches real harm, leaves good past changes alone and is fast | `eval_runner::a_version_that_got_worse_is_refused`, reader |
| 5 | What passed is not run again while nothing that it depends on changed | `push::stored_passes_let_the_push_go_and_no_test_starts`, `work_counts::check_and_verify_start_only_the_programs_of_their_limit_after_each_kind_of_change` |
| 6 | A change is live in about 10 minutes, in 20 for shared parts or payments | reader |
| 7 | A file that cannot reach the app starts no test and no deploy | reader |
| 8 | A fixed check first, a model only where judgement is needed | reader |
| 9 | Few tokens, short output, texts that do not grow | `install::the_marked_block_is_under_two_kilobytes`, `guides::each_guide_keeps_its_byte_limit`, `short_output::each_own_rule_has_words_that_fit_on_a_line`, `gate::the_lint_part_keeps_the_text_for_building_hard_eng_apart_from_the_block_for_projects` |
| 10 | The strong model plans, designs, reviews and decides; a small one does settled work | reader |
| 11 | A lesson becomes a check, not a text | reader |
| 12 | A project's own check has a reason, a time and what it caught, and repeats none of Hard Eng | reader |
| 13 | An old rule goes only with proof that it is useless or covered | `gate::the_lint_part_refuses_a_test_a_check_or_a_rule_that_goes_with_no_reason`, reader |
| 14 | All faults are found first, repaired in one go and then tested once | `push::no_review_starts_before_the_checks_of_the_commit_passed`, reader |
| 15 | A project changes to pass Hard Eng, never the other way round | reader |
| 16 | A change to Hard Eng is measured and stays only when it is better | `gate::the_lint_part_refuses_dead_or_repeated_code`, `eval_runner::a_version_that_got_worse_is_refused`, `gate::the_gate_job_needs_every_part_and_the_parts_are_all_of_them`, reader |
| 17 | Done means live and working, not merged | `delivered::a_merge_is_delivered_only_when_the_live_version_holds_it` |
| 18 | A change merges without a person when all is proved; a person decides on money, live data, deletion and releases | `guard::a_write_to_a_live_database_through_the_command_of_the_host_is_refused`, `decide::a_change_to_a_workflow_file_is_left_to_a_person_and_names_the_file`, reader |
