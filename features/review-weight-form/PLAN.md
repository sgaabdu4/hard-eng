# Review weight form: a must fix in marks after a place, and a diff command every reviewer may run

Status: Ready

## Outcome + scope

Two faults of the review rounds released for #1533 are fixed. A `must fix` right after a place that no finding line reads now counts also when the reviewer puts backticks, `*` or `_` around the weight, in the open round and in a later round (#1547). The diff command that a later round prints in its task line and in the cut-file notice holds only `--no-ext-diff --no-renames --diff-algorithm=myers`, which a Claude reviewer may run, while the counted lines and the shown patch keep all five options (#1546). Non-goals: no other text form (a link label or a full path, #1543); no change to which review points block other than #1547; no change to the reviewer prompt words; no new setting, flag, environment variable, module, process start or pattern compile.
Journeys: N/A — command-line review tool; no user-facing screen or message journey.

## Sources + coverage

Sources: GitHub issue #1547 (body, no comments), read in full; GitHub issue #1546 (body, no comments), read in full; the coordinator's builder brief of 19 Dec for #1547 and #1546, read in full.
Reviewer: Pending — the coordinator starts the second reader; this builder may start no subagent (brief of 19 Dec: "Start no subagent.").
Deliverables: None

- #1547 Problem, a `must fix` in backticks after a place that no finding line reads is stored as clean: In scope — A `must fix` in backticks right after a place that no finding line reads keeps a review that ended with findings at findings
- #1547 Reproduction, the later round with `(src/a.py:4)` and a changed line 4: In scope — A later round keeps findings for a `must fix` in backticks right after a bracketed changed place
- #1547 Suggestion, each line with and without a second parsed finding: In scope — A `must fix` in backticks right after a place that no finding line reads keeps a review that ended with findings at findings
- Brief Part 1, the marks `*` and `_` too, and the bare form keeps its result: In scope — Marks around the weight give the result of the bare line
- Brief Part 1, a quoted mention in prose, a label line, a `Not counted` line and a line that `FINDING_START` reads keep their result: In scope — Marks around the weight give the result of the bare line
- #1546 Problem and Suggestion, print only `--no-ext-diff --no-renames --diff-algorithm=myers` and record `--no-textconv` and `--indent-heuristic` as limits: In scope — The task line and the cut notice of a later round print the diff command with the three options
- #1546 Suggestion, keep all five options for the counted lines and the shown patch: In scope — The counted lines do not depend on a Git setting that the five options turn off
- Brief Part 2, one owner, the printed options a named part of the same tuple: In scope — Each option of the printed diff command is a counted option, and `--no-renames` is printed
- #1546 Suggestion, a test that runs each printed option through the reviewer's read-only rule, or a list of the allowed options with its source: Proposal — the table in #1546 (the coordinator's own run of 19 Dec) is the source for the allowed options; this change adds no test that runs a Claude session; yes — user, docs/adr/0003-the-codebase-is-the-agents-own.md ("This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it.")
- #1547 and #1546 Refs #1533, a link label or a full path: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the coordinator brief of 19 Dec leaves links and full paths to #1543

## Repository context

Owners: `.hooks/challenge.py` `_placeless_point` decides whether a line is a `must fix` with no place; `unplaced_must_fix` applies it for `challenge_bundle.blocking` (open round outcome), `challenge_bundle.closed` (later round outcome), `challenge_bundle.closing_scope` (round kind) and `challenge.unanswered_findings` (settle list). `.hooks/challenge_tree.py` `LINE_OPTIONS` holds the diff options for `ZERO_DIFF` (counted lines) and the shown patch in `challenge_bundle`; `challenge_bundle.SHOWN_DIFF` is the printed command, used in the later-round task line and in the cut notice.
Same cause: #1547 — the rule for a `must fix` after a place (plan `features/review-delta-rounds/PLAN.md`, review round 5) tested for one space directly before the words, while the reviewer prompt (`KINDS`) shows the weight in backticks; the marks were handled only for the start of a line and after the place. Searched `.hooks/challenge*.py` for other readers of the weight: `finding_lines` reads `must fix` anywhere on a parsed line, so marks do not matter there. #1546 — the printed command took all five options from one tuple (`features/review-delta-rounds/PLAN.md`, review round 7), which fixed renames but put in two options that a Claude reviewer's read-only rule refuses. Other `git diff` options in `.hooks` (`worktree_guard.py`, `ship_record.py`, `challenge_bundle.py` join patches) run inside Hard Eng, not by a reviewer, so they stay.
Single source: the printed options → `challenge_tree.PRINTED_OPTIONS`, a named part of `LINE_OPTIONS`, so a new counted option needs a choice of group; `SHOWN_DIFF` reads only it. Searched `.hooks`, `.agents/skills` and `docs` for `--indent-heuristic` and `--no-textconv`: no printed copy. The weight marks → the one strip in `_placeless_point`; no second reader.
Sizes at the start: `.hooks/challenge.py` 998 lines (limit 1,000; 999 after the fix), `.hooks/challenge_tree.py` 320 (316 after the fix), `.hooks/challenge_bundle.py` 915 (916 after the fix).

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief of 19 Dec for #1547 and #1546.
Decision: `_placeless_point` strips the opening marks (backtick, `*`, `_`) right before `must fix` before it tests for the one space after the place. The start of a line already passes through marks, because it compares with the first letter. Nothing else in the rule changes.
Decision: `challenge_tree.py` holds `PRINTED_OPTIONS` (`--no-ext-diff`, `--no-renames`, `--diff-algorithm=myers`) and `SETTING_OPTIONS` (`--no-textconv`, `--indent-heuristic`); `LINE_OPTIONS` is the two together. `SHOWN_DIFF` uses `PRINTED_OPTIONS`.
Limit: the printed command leaves out `--no-textconv` and `--indent-heuristic`, because a Claude reviewer's read-only rule refuses each (#1546, the coordinator's run of 19 Dec). Each changes the added lines only under a Git setting that is not the default: a text conversion driver for `--no-textconv`, and `diff.indentHeuristic=false` for `--indent-heuristic`. In a repository with such a setting, the printed command can show other lines than the lines that count; the prepared bundle still uses all five options.

## Acceptance + steps

Each fix follows its failing test, committed first. Commit order: this plan; the red tests for #1547; the fix in `.hooks/challenge.py`; the red tests for #1546; the fix in `.hooks/challenge_tree.py` and `.hooks/challenge_bundle.py`.

- [x] Regression: A `must fix` in backticks right after a place that no finding line reads keeps a review that ended with findings at findings, and the settle list holds the placeless point, for `src/my notes.py:1` and `(src/a.py:4)`, each with and without the second parsed finding `src/a.py:3 worth fixing redundant check` (#1547) → `tests/test_challenge_round_table.py::test_a_must_fix_in_marks_right_after_a_place_keeps_a_review_with_findings`, after the fix in `.hooks/challenge.py`.
- [x] Regression: A later round keeps findings for a `must fix` in backticks right after a bracketed changed place, `(src/a.py:4)` with line 4 changed, with and without a second parsed finding; the bare form keeps findings too (#1547) → `tests/test_challenge_delta_round.py::test_a_must_fix_in_backticks_after_a_bracketed_changed_place_keeps_the_delta_round_at_findings`, after the fix in `.hooks/challenge.py`.
- [x] Logic: Marks around the weight give the result of the bare line: with backticks, `*`, `**`, `_` or `__`, a `must fix` after a spaced file name, a bracketed place, a bold place or at the line start counts, and prose that quotes the weight mid-sentence, a label line, a `Not counted` line and a line that `FINDING_START` reads stay not counted → `tests/test_challenge_round_table.py::test_marks_around_the_weight_give_the_result_of_the_bare_line`; the existing tables `tests/test_challenge_round_table.py::test_only_a_findings_line_that_starts_with_must_fix_and_names_no_place_opens_the_round` and `tests/test_challenge_round_table.py::test_a_must_fix_right_after_a_place_that_no_finding_line_reads_is_a_placeless_point` pass unchanged.
- [x] Regression: The task line and the cut notice of a later round print the diff command with the three options `--no-ext-diff --no-renames --diff-algorithm=myers`; the `Limit:` line in Decisions states why `--no-textconv` and `--indent-heuristic` are left out (#1546) → `tests/test_challenge_delta_scope.py::test_a_round_after_a_manifest_and_lock_change_is_a_delta_round`, after the fix in `.hooks/challenge_tree.py` and `.hooks/challenge_bundle.py`.
- [x] Logic: Every other test that reads the printed command expects the three options → `tests/test_challenge_delta_scope.py::test_a_round_from_a_reviewed_base_that_is_no_ancestor_shows_the_lines_that_count`, `tests/test_challenge_delta_round.py::test_a_delta_round_names_only_the_diff_since_the_last_review`, `tests/test_challenge_delta_round.py::test_a_round_after_a_clean_review_and_new_code_is_a_delta_round`, `tests/test_challenge.py::test_a_later_run_gets_the_earlier_findings_and_focuses_on_the_new_commits`, `tests/test_challenge_delta.py::test_a_plain_run_after_a_clean_review_reviews_only_the_new_commits`, `tests/test_challenge_delta.py::test_the_clean_base_survives_a_rebase_that_leaves_the_branch_change_as_it_was`, `tests/test_challenge_delta.py::test_a_plain_run_after_a_review_with_findings_reviews_the_whole_branch`, `tests/test_challenge_host.py::test_asking_again_with_no_base_keeps_a_request_that_was_made_with_a_base` and `tests/test_join_review_workflow.py::test_cut_join_amendment_identifies_the_reviewed_range`.
- [x] Logic: Each option of the printed diff command is a counted option, and `--no-renames` is printed, read from the task line of a real later-round prompt → `tests/test_challenge_delta_scope.py::test_each_printed_diff_option_is_a_counted_option`.
- [x] Logic: The printed command of the cut notice still adds each counted line of a moved file → `tests/test_challenge_delta_scope.py::test_the_command_of_the_cut_notice_adds_each_counted_line_of_a_moved_file` passes unchanged.
- [x] Logic: The counted lines do not depend on a Git setting that the five options turn off (an external diff, a text conversion driver, the diff algorithm), and the shown patch adds only counted lines → `tests/test_challenge_delta_scope.py::test_the_changed_lines_do_not_depend_on_a_git_setting` and `tests/test_challenge_delta_scope.py::test_the_shown_delta_diff_adds_only_counted_lines_whatever_the_diff_algorithm`, and `tests/test_challenge_closing_scope.py::test_ordinary_closing_review_shows_a_changed_image_as_binary` (its `textconv` case fails when `--no-textconv` leaves `LINE_OPTIONS`) pass unchanged.
- [x] Logic: The counted lines and the shown patch keep the indent heuristic when Git turns it off (`diff.indentHeuristic=false`); the test fails when `--indent-heuristic` leaves `LINE_OPTIONS` → `tests/test_challenge_delta_scope.py::test_the_counted_and_shown_lines_keep_the_indent_heuristic_when_git_turns_it_off`.
- [ ] Logic: Hook timing shows no added work in any hook entry → N/A — the coordinator measures every entry with `hook_work.py`; pending.
- [ ] Independent review → N/A — the coordinator runs `challenge` on the committed change; pending.
- [ ] Complete check → N/A — the coordinator runs `check --plan-stage Complete` on the final head; pending.

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --quick` on develop fac133443 in a clean worktree: exit 0.
Execution: one builder, in the commit order above; focused tests (`tests/test_challenge*.py`, `tests/test_join_review_workflow.py`) after each fix; `check --base origin/develop --static` and `--quick` after each code commit; at the end the regression replay of each `Regression:` row on the tree before its fix with the head's tests laid over it, and the commit-order check `plan_order.order_problem(Path.cwd(), "origin/develop")`, which must give `None`. The coordinator runs the rest shard, `challenge`, `hook_work` and the Complete check, and pushes.

## Risks + recovery

Risk: a line that is no point counts after the fix and opens a round. Recovery: the fix changes only lines with marks right before `must fix` after a place; the case table pins every mark to its bare line. An extra open round loses no blocker.
Risk: a reviewer runs the printed command in a repository with a text conversion driver or `diff.indentHeuristic=false`. Recovery: the stated limit; the bundle patch keeps all five options.

## ux_reference

N/A — no screen; the change is review text and command-line output.

## Verification

Result: Pending
Evidence: Linux, Python 3.13, builder's head of 19 Dec (logs kept outside the repository). Red for #1547: 21 failed by assertion (every bare form and every near-miss passed); after the fix the focused run of `tests/test_challenge*.py` and `tests/test_join_review_workflow.py` passed 665. Red for #1546: the 10 tests that read the printed command failed by assertion, and the new option test passed; after the fix the same focused run passed 666. Mutation of `SETTING_OPTIONS`, one option at a time, focused run: without `--no-textconv` 1 test failed (the shown patch of a text conversion driver); without `--indent-heuristic` no test failed, so a test that holds it was added (passes at head; fails by assertion under that mutation, counted lines 4 and 5 for 3 and 4); the focused run then passed 667. `check --base origin/develop --static` and `--quick` after each fix commit: every gate passed (complexity, declarations, duplicates, dead-code, security, format, lint, types, annotations); each exit 1 came only from the second reader item, which the coordinator runs. `hot-paths` on the three changed hook files: 0 findings. The old and the new rule on the 2,509 stored review texts of this repository (32,428 lines): no line and no review changes its result. Regression replay on the tree before each fix with the head's tests laid over it: at 216c04ab7, 6 cases failed by assertion (the marked forms) and 2 passed (the bare forms); at f0b06f015, `test_a_round_after_a_manifest_and_lock_change_is_a_delta_round` failed by assertion. The gate that should have caught both faults is the round case table and the delta tests; the new rows sit there. Commit order: `plan_order.order_problem` gave `None`. Not checked: that a Claude reviewer may run each printed option; the source is the coordinator's table in #1546. Not run by the builder: the rest shard, the full suite, `challenge`, `hook_work` and the Complete check, which the coordinator runs.
E2E: N/A — no user journey; the tests run the real `challenge` rounds with a stand-in reviewer on a fixture repository.
Real service: N/A — no outside service is called.
AI calls: N/A — the change adds no AI call; the reviewer call itself is unchanged.
Retro: Pending — written at task end.

Delivery target: Merge
Delivery: Pending — required remote proof.
