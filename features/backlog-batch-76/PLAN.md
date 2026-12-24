# Backlog batch 76: proof at a later date, and no second CI run before merge

Status: Complete

## Outcome + scope

Finished code with one dated real-service run still open can be pushed and get a green PR. `ship` refuses its merge before the run. A merge in the web page can still pass by that check, and then the push run on the base is red and no release PR is green. The Ready check names a delivery target that does not fit, and the ship stages say where later delivery facts go. The full local check refuses a Usability Pass line that cites a missing capture file or look record. Non-goals: a new option, a new file format, a new dependency, any change of the Stop hook, and #1486.
Journeys: N/A — no person uses a screen or a message here; agents run commands.

## Sources + coverage

Sources: issue #1389 (`issue-1389.md`), read in full; issue #1405 with its comment (`issue-1405.md`), read in full; issue #1451 (`issue-1451.md`), read in full; the coordinator's builder brief of 23 December 2026 (`builder-brief.md`), read in full; the shared builder rules of 23 December 2026 (`shared-rules.md`), read in full; the batch plan part (`batch-plan-part.md`), read in full; the coordinator's rulings after the second read (`rulings-2.md`), read in full; the coordinator's rulings after the third read (`rulings-3.md`), read in full
Reviewer: a second reader read the sources, this plan and the built code. It found seven faults: a dated parent plan passed while its steps were open; a local push to the shipping base passed; ship delivered did not see the plans of a merged request; words that cite nothing counted as citations; a GitLab merge train passed; a look record of another plan counted for a plan with no route; and three texts of this plan were not true (the table for a parent beside a Complete step, the word Push, and the Outcome sentence on a merge in the web page). It also missed three rows: the comment of #1405, the held PR of #1389, and a source for the row on the reason text. The rows, tables and texts below are repaired, and each fault in the code has a test commit and a fix commit. A third, independent reader ran probes on the base and on this branch. It found that a plan path with a letter outside ASCII let an open run through, that `delivered` was refused after a squash merge even when the run had passed, that three correct branches were refused for their citations, that a commit which renames the shipping base opened the old base, that a dated push said ready for ship, and that some guards had no test. Each one is repaired below
Deliverables: None

- #1389 suggestion 1, "Pre-push and PR creation accept a Ready plan when its only open rows are dated Real service proofs": In scope — a Ready plan whose only open row is a dated Real service row passes at a push and in the CI of a PR into the shipping base
- #1389 suggestion 2, "Merge and delivery still refuse until those proofs pass": In scope — ship ready, merge and delivered refuse a branch that holds a plan with a dated run still open, with and without `--plan`
- Brief #1389, "No date, a past date, an unreadable date or any other open row: refused as today": In scope — no date, a past date, an unreadable date or any other open row is refused
- Brief #1389, "a check with `--plan-stage Complete` outside push and PR, still refuse": In scope — a check outside a push and a PR refuses the dated plan
- Brief #1389, "Find every place where CI on the PR asks for Complete, or the PR stays red": In scope — Risks lists each place that asks for Complete at a push or in CI
- Brief #1389, "If the release from develop to main could carry such an open plan, say what stops it": In scope — a release PR, a hotfix PR and a push to the base refuse the dated plan, and no earlier CI pass covers it
- Brief #1389, "Reuse a date form that plan-checks.md already has if there is one": In scope — The due date has one exact form, `, due YYYY-MM-DD` at the end of the line, and plan-checks.md names it
- Shared rules, "No check becomes weaker beyond the stated fixed case": In scope — the push review and the look proof judge a dated plan as they judge a Complete plan
- #1405 suggestion 1, "The Ready check prints the delivery target next to the repo's standing merge authority": In scope — the Ready check prints a target of `PR` beside the target that the shipping settings give, and refuses nothing
- #1405 suggestion 2 and brief part 2, "a commit that changes only the Delivery and Authority lines keeps the CI result and the review": In scope — a commit that changes only the delivery lines keeps the CI result unless the base moved, and a plan-only commit keeps the review
- #1389 problem, "a held PR's plan also stayed Draft because the session had no staging access": In scope — a plan with a Blocker, such as no staging access, is refused at each place, dated run or not
- #1405 comment, "`ship --stage delivered` writes delivery facts to a record": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); a record needs a new file format, and the brief says not to build one that needs a format; Decision (delivery facts) gives the reason
- #1405 comment, "outside the plan", and brief part 3, "the smallest way to keep them outside the plan": In scope — after the merge, ship says that later delivery facts go in a comment on the PR and not in the plan
- #1405 comment, "a delivery-only plan commit keeps the CI result and the review": In scope — a commit that changes only the delivery lines keeps the CI result unless the base moved, and a plan-only commit keeps the review
- #1451, "The plan check refuses a Pass line whose cited look record, capture or test run is missing at the head", capture part: In scope — a Usability Pass line that cites a capture file which does not exist is refused, and the line names the file
- #1451, look record part: In scope — a Usability Pass line that cites a look record is refused when no clean record of this plan's screens backs the head
- #1451, test run part: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the brief limits this batch to a capture file and a look record
- Brief #1451, "judge only plans that the branch changes": In scope — only a changed Complete plan is judged, in the full local check
- Project count for #1451, 23 December 2026: 59 of 2,392 Complete plans hold a citation that a fresh clone does not back, and 124 of 143 missing pictures are bare names; the coordinator's ruling, "limit the #1451 rule to lines the branch adds": In scope — a Pass line that the plan already holds at the branch point keeps its result
- Brief #1451, "compare verdicts on ALL tracked plans before and after": In scope — The verdict on each tracked plan is the same before and after
- Brief #1451, "Free text with no citation keeps today's result; say that limit in the plan": In scope — a Pass line with no citation keeps its result
- Brief #1451, "Issue #1486 point 2 belongs to another batch: leave it": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the brief gives it to another batch
- Brief, "plans.py has 986 lines: add no code there": In scope — plans.py has fewer lines than before
- Brief, "The change to `.agents/skills/he/references/plan-checks.md` is the LAST commit, alone": In scope — Each plan-checks.md change is a commit that changes no other file
- Rulings after the second read, 1, "A plan that has steps (a parent) never passes by a date": In scope — a plan that has steps never passes by a date
- Rulings after the second read, 2, "A push to the shipping base is refused locally too" and "No remote ref known: refused": In scope — a local push passes a dated plan only when the known remote ref is a branch other than the shipping base
- Rulings after the second read, 3, "if the merged PR's plans can be read in a few lines, refuse": In scope — ship delivered refuses a merged request whose plan still leaves a dated run open on the base branch
- Rulings after the second read, 4, "Citation forms are closed": In scope — only the closed forms are citations, and all other words keep their result
- Rulings after the second read, 5, "A GitLab merge train run is refused, as a GitHub merge queue is": In scope — a GitLab merge train run refuses the dated plan
- Rulings after the second read, 6, "With no route on the `Surface:` line, the record must name this plan": In scope — with no route on the `Surface:` line, only a look record that names this plan counts
- Rulings after the second read, "Isolate #1451": In scope — The commits of #1451 hold no code of #1389 or #1405
- Rulings after the third read, 1, "a plan path with a non-ASCII letter lets an open run through": In scope — an open run counts in a plan with any letter in its path, at ship and in the reuse of a CI pass
- Rulings after the third read, 2, "Refuse there only for ready and merge; `deferred_problem` owns delivered": In scope — ship delivered passes when the run passed later, also after a squash merge, and refuses an open run
- Rulings after the third read, 4, "also refuse the base that the remote base tip's policy names": In scope — a push to a branch that its own remote settings name as the shipping base refuses the dated plan
- Rulings after the third read, 5, "say that the run is open and that `ship` waits for it": In scope — a passed check of a dated plan says that the run is open and that ship waits for it
- Rulings after the third read, 6, "Tests for code that can be removed with no failing test": In scope — each place that asks for an open run has a test, on GitHub and on GitLab
- Rulings after the third read, 6, second part, "the `outcome != "clean"` and the `image["read"]` tests": In scope — only a clean look record that read the picture backs a Pass line
- Rulings after the third read, 7, "for a small change delivered must not report "no problem" when the commits are missing": In scope — ship delivered refuses when this clone lacks the commits of the request and the base branch holds a dated run still open
- Rulings after the third read, 3a, "a plan folder that moved with the same words": In scope — a Pass line of a plan that moved with the same words keeps its result
- Rulings after the third read, 3b and 3c, "a word that starts with `/` is a served address": In scope — a served address and a file that the branch replaces are no missing capture
- Rulings after the third read, 8, "treat as "no old lines" or give a clear message": In scope — a repository with no commit and an old plan that is not UTF-8 give no raw error
- Shared rules, "No hook gets slower": In scope — The change adds no import, file read, process start or regex compile to a hook run outside the fixed case

## Repository context

Owners: `.hooks/plan_runs.py` (`refuse_stage`, `dated_run_may_wait`: the stage refusal, the place of a run and the full check's plan rules); `.hooks/push_text.py` (`_edited_complete_plan`: which push needs a review); `.hooks/local_ui_proof.py` (`_active_plan_texts`); `.hooks/ship_scope.py` (`plan_scope`, `resolve_scope`, `deferred_problem`, delivery targets); `.hooks/ci_usage.py` (`reused_pull_request`); `.hooks/change_size.py` (`deferred_stage`); `.hooks/ship_actions.py` (`run`, `check_pushes`)
Same cause: #902 refuses delivery until the run passes and stays as it is; #873 let a delivery-line commit reuse the CI pass (`ci_usage.py`), which helped and stays. Other places that ask for Complete: listed in Risks.
Single source: the due date is read in `plan_runs.due_date` alone; `gate_cache.today` gives the UTC day; the checks of a Complete plan's named tests move from `plans.plan_stage` to `plan_tests.named_test_problem`, and both callers use it. Paths searched for other copies: `.hooks`, `.agents`, `tests`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the maintainer's instruction of 23 December 2026 to fix all open issues; the coordinator owns review, push and delivery.
Decision (form): plan-checks.md has no date form for a plan row, so the form is `Real service: Required — <service>: <the calls that will run>, due 2027-01-15`. The date is the last thing on the line. "Today" is the UTC day, so this machine and CI agree.
Decision (rest done): the decider judges the plan with every rule of a Complete plan, as if the dated row were Passed. `Result: Pending` in Verification is allowed, because the Stop hook reads a Ready plan with that line as a build in progress. `Evidence:` still needs real text.
Decision (push stage): a push from this machine to a branch that is not `shipping.base`. The pre-push hook gets the remote ref from git and passes it on, because the local ref does not say where the commit goes. A tag, the shipping base and an unknown remote ref keep Complete. When the remote tip of the target branch is known, its own settings count too, so a commit that renames `shipping.base` does not open the old base.
Decision (PR stage): the CI run of a PR or merge request into `shipping.base`. A release PR, a hotfix PR, a push to a branch in CI, a merge queue and a merge train keep Complete.
Decision (parent): a parent plan holds the open steps, so a date never closes it. It rides along with a Complete step or a step that passes by its date, as on the base.
Decision (reason text): a refused dated plan names the date or the open row that stops it. The issue asks only for the refusal; without the reason, the writer of a wrong date form cannot see what to change.
Decision (merged request): `ship --stage delivered` reads the plans that the request changed from its base commit and head commit, and judges their text on the fetched base branch. A run that passed later in another PR so counts. For that reason the refusal by the branch's own plans applies only while the request is not merged. When this clone lacks one of the two commits, each dated run that is open on the base branch refuses, because ship cannot tell which request brought it. `ship --stage ready` says that a PR can merge, so it keeps Complete too.
Decision (merge authority): the shipping settings are the only merge authority that code can read. With them the target is `Merge`, or `Deploy` when `delivery` has checks. `Merge` and `Deploy` in the wrong repository are refused today, so only `PR` prints a line.
Decision (delivery facts): `ship --stage delivered` reads the merge, the checks and the configured delivery checks live, and writes no facts. A comment on the merged PR is an existing place outside the plan, so no format and no option is needed.
Decision (citations): the forms are closed. A capture citation is one word in backticks with no space, with at least one `/`, that ends in a picture, PDF or video suffix. A web address, a served address that starts with `/` and a name pattern are no path. A file that the branch point holds was there, so a line on a replaced file is not refused. The No clutter line names removed things, so a capture there is no citation. A look citation is `judged in the look run`, with `in`, `by` or `from`, with at most one word before `look`, and with `run` or `record`. #1451 quotes this form.

### Closed table, #1389

"Rest done" means that the plan has no fault as a Complete plan but this row. "Task push" is a push from this machine to a branch that is not the shipping base. "Base request" is the CI run of a request into the shipping base, not a merge queue or merge train. All else is exactly as on the base.

| Place | Changed plan | Has steps | Rest done | Real service row | Result |
| --- | --- | --- | --- | --- | --- |
| Task push or base request | yes | no | yes | Required, due today or later | passes |
| Task push or base request | yes | no | yes | Required with no date, a past date or an unreadable date | refused |
| Task push or base request | yes | no | no | any | refused |
| Task push or base request | yes | yes, none in the change is Complete or passes by its date | any | any | refused |
| Task push or base request | yes | yes, one in the change is Complete or passes by its date | any | any | rides along, as on the base |
| Task push or base request | no | any | any | any | refused |
| Push to the shipping base, a branch that its remote settings name as the base, or a tag, or with no known remote ref | any | any | any | Required | refused |
| Merge queue, merge train, other request, push in CI, other check for Complete | any | any | any | Required | refused |
| ship ready, merge | in the branch | not a parent that rides along | any | Required with a due date | refused |
| ship delivered | in the merged request, or any plan when its commits are not in this clone; open on the base branch now | not a parent of another plan in it | any | Required with a due date | refused |

### Closed table, #1405

| Shipping settings | Target in a changed plan | Ready check, not quick |
| --- | --- | --- |
| none | any | prints nothing |
| no delivery checks | `PR` | prints the target beside `Merge` |
| delivery checks | `PR` | prints the target beside `Deploy` |
| any | `Merge` or `Deploy` | as on the base |

### Closed table, #1451

Only a changed Complete plan, in a full check that is not in CI and not at a push. Only a line that the plan did not hold, word for word, at the branch point.

| Usability line | Text | On this machine | Result |
| --- | --- | --- | --- |
| any that the plan holds at the branch point | any | any | as on the base |
| any that a plan which the branch removes or moves holds there | any | any | as on the base |
| Pass, not No clutter | `shots/new.png` in backticks | the file exists under the root or the plan's folder | as on the base |
| Pass, not No clutter | `shots/new.png` in backticks | the file does not exist, but the branch point holds it | as on the base |
| Pass, not No clutter | `shots/new.png` in backticks | the file does not exist | refused, with the path |
| Pass on No clutter | any path | any | as on the base |
| Pass | judged in, by or from the look run or record | a clean record backs the head and names this plan | as on the base |
| Pass | judged in, by or from the look run or record | the plan has routes, and a clean record that backs the head shows one of them | as on the base |
| Pass | judged in, by or from the look run or record | neither, also when a plan with no route has a record of another plan | refused, with the head |
| Pass | a name with no `/`, a command, a web address, a path that starts with `/`, a pattern, other words on a look | any | as on the base |
| Fail or N/A | any | any | as on the base |

## Acceptance + steps

- [x] Regression: a Ready plan whose only open row is a dated Real service row passes at a push and in the CI of a PR into the shipping base (#1389) → `tests/test_dated_proof.py::test_a_dated_run_as_the_only_open_row_passes_at_a_push_and_in_a_pr`; fixed files `.hooks/plan_runs.py`, `.hooks/plan_tests.py` and `.hooks/plans.py`
- [x] Logic: no date, a past date, an unreadable date or any other open row is refused (brief, #1389) → `tests/test_dated_proof.py::test_any_other_open_row_or_date_is_refused`
- [x] Logic: a check outside a push and a PR refuses the dated plan (brief, #1389) → `tests/test_dated_proof.py::test_the_dated_plan_is_refused_at_every_other_place`
- [x] Logic: a release PR, a hotfix PR and a push to the base refuse the dated plan, and no earlier CI pass covers it (brief, #1389) → `tests/test_dated_proof.py::test_the_dated_plan_is_refused_at_every_other_place` and `tests/test_dated_proof.py::test_no_earlier_pass_covers_a_dated_run`
- [x] Logic: ship ready, merge and delivered refuse a branch that holds a plan with a dated run still open, with and without `--plan` (brief, #1389) → `tests/test_dated_proof.py::test_ship_refuses_a_branch_with_a_dated_run_still_open`
- [x] Logic: the push review and the look proof judge a dated plan as they judge a Complete plan (shared rules) → `tests/test_dated_proof.py::test_the_push_review_and_the_look_proof_read_a_dated_plan`
- [x] Logic: a refused plan with a date in its row says why the date does not help (Decision, reason text) → `tests/test_dated_proof.py::test_any_other_open_row_or_date_is_refused`
- [x] Logic: a plan with a Blocker, such as no staging access, is refused at each place, dated run or not (#1389 problem) → `tests/test_dated_proof.py::test_any_other_open_row_or_date_is_refused`
- [x] Logic: a plan that has steps never passes by a date (rulings, 1; the fault was only in this branch, so no Regression row) → `tests/test_dated_proof.py::test_a_dated_plan_with_steps_never_passes_by_its_date`
- [x] Logic: a local push passes a dated plan only when the known remote ref is a branch other than the shipping base (rulings, 2; the fault was only in this branch, so no Regression row) → `tests/test_dated_proof.py::test_a_local_push_reads_where_the_commit_goes` and `tests/test_dated_proof.py::test_the_checks_of_a_push_know_the_remote_ref`
- [x] Logic: a GitLab merge train run refuses the dated plan (rulings, 5; the fault was only in this branch, so no Regression row) → `tests/test_dated_proof.py::test_the_dated_plan_is_refused_at_every_other_place`
- [x] Logic: ship delivered refuses a merged request whose plan still leaves a dated run open on the base branch (rulings, 3; the fault was only in this branch, so no Regression row) → `tests/test_dated_proof.py::test_ship_delivered_reads_the_plans_of_the_merged_request`
- [x] Logic: ship on GitLab refuses a branch with a dated run still open, as on GitHub (same rule, the other forge) → `tests/test_dated_proof.py::test_ship_on_gitlab_refuses_a_branch_with_a_dated_run_still_open`
- [x] The due date has one exact form, `, due YYYY-MM-DD` at the end of the line, and plan-checks.md names it → `tests/test_dated_proof.py::test_the_guide_names_the_form_that_the_check_reads`
- [x] Risks lists each place that asks for Complete at a push or in CI → N/A — a list from code reading
- [x] Regression: the Ready check prints a target of `PR` beside the target that the shipping settings give, and refuses nothing (#1405) → `tests/test_ship_scope.py::test_the_ready_check_prints_a_target_that_stops_before_the_merge`; fixed file `.hooks/change_size.py`, which asks for the notes of ship_scope
- [x] Logic: a commit that changes only the delivery lines keeps the CI result unless the base moved, and a plan-only commit keeps the review (brief, #1405) → `tests/test_ci_reuse_delivery.py::test_a_delivery_line_commit_reuses_the_passed_parent`, `tests/test_ci_reuse_delivery.py::test_any_other_change_runs_the_checks_again` and `tests/test_challenge_same_model.py::test_a_same_model_clean_review_of_a_big_change_carries_across_plan_only_commits` (all exist, no change)
- [x] Regression: after the merge, ship says that later delivery facts go in a comment on the PR and not in the plan (#1405) → `tests/test_ship_scope.py::test_ship_names_the_place_of_later_delivery_facts`; fixed file `.hooks/ship_actions.py`
- [x] Regression: a Usability Pass line that cites a capture file which does not exist is refused, and the line names the file (#1451) → `tests/test_plan_runs.py::test_a_pass_line_that_cites_a_missing_capture_is_refused`; fixed file `.hooks/gate_runner.py`, which calls the new rule of plan_runs
- [x] Regression: a Usability Pass line that cites a look record is refused when no clean record of this plan's screens backs the head (#1451) → `tests/test_plan_runs.py::test_a_pass_line_that_cites_a_missing_look_record_is_refused`; fixed file `.hooks/gate_runner.py`, which calls the new rule of plan_runs
- [x] Logic: only the closed forms are citations, and all other words keep their result (rulings, 4; the fault was only in this branch, so no Regression row) → `tests/test_plan_runs.py::test_only_the_closed_forms_are_citations`
- [x] Logic: with no route on the `Surface:` line, only a look record that names this plan counts (rulings, 6; the fault was only in this branch, so no Regression row) → `tests/test_plan_runs.py::test_a_plan_with_no_route_needs_a_look_record_that_names_it`
- [x] The commits of #1451 hold no code of #1389 or #1405 → N/A — the log shows it
- [x] Logic: only a changed Complete plan is judged, in the full local check (brief, #1451) → `tests/test_plan_runs.py::test_only_a_changed_complete_plan_is_judged_outside_ci_and_a_push`
- [x] Logic: a Pass line that the plan already holds at the branch point keeps its result (project count, #1451) → `tests/test_plan_cited_base.py::test_a_pass_line_of_the_branch_point_keeps_its_result`
- [x] Logic: a Pass line with no citation keeps its result (brief, #1451) → `tests/test_plan_runs.py::test_a_pass_line_that_cites_a_missing_capture_is_refused`
- [x] Logic: a changed file whose name is not UTF-8 does not stop the search for changed plans (fourth read, #1389; new in this branch, so no Regression row) → `tests/test_dated_proof.py::test_a_file_name_that_is_not_utf_8_does_not_stop_the_search_for_plans`
- [x] Logic: an open run counts in a plan with any letter in its path, at ship and in the reuse of a CI pass (third read, 1, #1389; new in this branch, so no Regression row) → `tests/test_dated_proof.py::test_an_open_run_counts_in_a_plan_with_any_letter_in_its_path`
- [x] Logic: ship delivered passes when the run passed later, also after a squash merge, and refuses an open run (third read, 2, #1389; new in this branch, so no Regression row) → `tests/test_dated_proof.py::test_ship_delivered_passes_after_a_squash_when_the_run_passed_later` and `tests/test_dated_proof.py::test_ship_delivered_reads_the_plans_of_the_merged_request`
- [x] Logic: a push to a branch that its own remote settings name as the shipping base refuses the dated plan (third read, 4, #1389; new in this branch, so no Regression row) → `tests/test_dated_proof.py::test_a_commit_that_renames_the_shipping_base_does_not_open_the_old_one`
- [x] Logic: a passed check of a dated plan says that the run is open and that ship waits for it (third read, 5, #1389; new in this branch, so no Regression row) → `tests/test_dated_proof.py::test_a_passed_check_of_a_dated_plan_does_not_say_ready_for_ship`
- [x] Logic: each place that asks for an open run has a test, on GitHub and on GitLab (third read, 6, #1389; new in this branch, so no Regression row) → `tests/test_dated_proof.py::test_no_earlier_pass_covers_a_dated_run_on_gitlab` and `tests/test_dated_proof.py::test_each_delivered_check_asks_for_an_open_run`
- [x] Logic: only a clean look record that read the picture backs a Pass line (third read, 6, second part, #1451; new in this branch, so no Regression row) → `tests/test_plan_cited_base.py::test_only_a_clean_record_that_read_the_picture_backs_a_line`
- [x] Logic: ship delivered refuses when this clone lacks the commits of the request and the base branch holds a dated run still open (third read, 7, #1389; new in this branch, so no Regression row) → `tests/test_dated_proof.py::test_ship_delivered_reads_the_plans_of_the_merged_request`
- [x] Logic: a Pass line of a plan that moved with the same words keeps its result (third read, 3a, #1451; new in this branch, so no Regression row) → `tests/test_plan_cited_base.py::test_a_pass_line_of_a_moved_plan_keeps_its_result`
- [x] Logic: a served address and a file that the branch replaces are no missing capture (third read, 3b and 3c, #1451; new in this branch, so no Regression row) → `tests/test_plan_cited_base.py::test_a_served_address_or_a_replaced_file_is_no_missing_capture`
- [x] Logic: a repository with no commit and an old plan that is not UTF-8 give no raw error (third read, 8, #1451; new in this branch, so no Regression row) → `tests/test_plan_cited_base.py::test_no_commit_and_an_old_plan_that_is_not_utf_8_give_no_raw_error`
- [x] The verdict on each tracked plan is the same before and after → N/A — a comparison run of both trees; the count is in Verification
- [x] plans.py has fewer lines than before → N/A — the diff shows it
- [x] Each plan-checks.md change is a commit that changes no other file → N/A — the log shows it
- [x] The change adds no import, file read, process start or regex compile to a hook run outside the fixed case → N/A — `hook_work.py` measures it

## Baseline + execution

Result: Passed
Evidence: The base is 6f4e47b32. Code reading confirms each fault there: `push_text_checks` asks `judged_stage` for Complete, and `refuse_stage` has no case for a dated row; `resolve_scope` reads no plan for a small change; `run` prints no place for delivery facts; `_ux_verdict_errors` reads only the form of a Pass line. The red tests show each one before its fix.
Execution: One builder, then the second reader, a repair round, the third reader and a last repair round, with a test commit and a fix commit for each fault. Order: this plan, #1389, #1405, #1451, the repairs in the same order, the record of the results, then the text of plan-checks.md, and the last repairs after it. The commits of #1451 are separate, so they can be dropped. The coordinator runs the review.

## Risks + recovery

- Places that ask for Complete: `push_text_checks` (push, CI-owned), `check --base` from pre-push (push, local gates), the `check --base` job of a PR, its `rest` shard and its `merge` shard. Each one ends in `validate_plans` and `refuse_stage`, so the one decider serves them all. The impact step and the PR text check read no plan status.
- Release: `ship` refuses the merge into the shipping base, on GitHub and on GitLab. A merge in the web page passes that by. Then the push run on the base finds no covering pass, runs the plan check and is red. A release PR needs each push run green or runs the check itself, with a target that is not the shipping base, so it is red too.
- Green after the date: a PR that passed before the date stays green until its next run. `ship` refuses it in both cases.
- Limit: a merge in the web page is not stopped, only the push run and the release after it.
- Limit: a local push to another protected branch, such as the release branch, reads only the shipping base of the commit and of the target's known remote tip. The rules of the forge and the CI of the release refuse it.
- Limit: `ship --stage delivered` reads the merged request's plans only when this clone holds its base commit and head commit. Without them it refuses each dated run that is open on the base branch, also one of another request, and names the commits to fetch. With no such run it passes.
- Limit: `ship --stage delivered` reads plans by path. When a later commit moves an open plan, it finds nothing. When it moves the Complete step of a dated parent, it refuses that parent.
- Limit: a repeated push of a commit whose full pass is saved on this machine does not read the date again. CI does.
- Limit: the check cannot judge whether a far date is honest.
- Limit: bare file names and free text cite nothing. A count over 34 projects found 145 bare picture names and 6 free sentences on a look, and the check reads none of them.
- Limit: only added lines are judged. In the same count, 9 plans of one project would be refused if their old lines were added today.
- Limit: the capture must be in the worktree where the full check runs. A second worktree has no ignored captures, so a Pass line that the branch adds is refused there.
- Limit: a line that cites a file which the branch point holds and the branch removes passes, also when the file was a capture.
- Limit: free text such as `judged at the end` cites nothing and keeps today's result. So do a capture with no backticks or no folder, and `the look record shows it`. A sentence such as `not judged in the look run` has the closed form, so it counts.
- Limit: a line whose words change counts as added. A plan that moved is compared with each plan that the branch removed, so a line copied from a removed plan counts as old. With no branch point, each line counts as added.
- Limit: CI, the hooks and `ship` do not read the citations, because ignored captures and look records exist only on the machine that made them.
- Limit: a Pass line that names a look record made only for the mockup is refused at Complete, because the head needs its own look.
- Existing tests: no expected value changes. The fake request of one case in `tests/test_real_service.py` now says that it is not merged, because ship reads that. Callers by test search: `staging_skip_check`, `deferred_stage`, `delivery_scope`, `resolve_scope`, `reused_pull_request`, `enforce_push_challenge`, `_active_plan_texts` and `plan_stage`; `refuse_stage` has no direct test.
- Cost: the new code in `refuse_stage` runs only for a Ready plan where Complete is asked, which failed before. The review gate reads one more string only for a Ready plan. At module level it adds only constants and names from modules that are loaded there already.
- Paths outside the project: none. The look check reads the records in the project's Git folder.
- Open: the review through `challenge`, and CI.
- Recovery: revert the fix commits. No saved file changes its form.

## ux_reference

N/A — hook code and check output; no screen changes.

## Verification

Result: Passed
Evidence: On the final code, against `origin/develop` 5b263c2ec: the static and quick checks pass. The red proof is red for each of the 5 Regression rows, and `check_regressions` in the form that CI runs proves all 5. The changed test files pass. `hook_work.py` shows no more imports, file opens, process starts or regex compiles than the base. On the develop of the night before, 60ac003be, the 200 test files that name a changed module gave 9,923 passed and 131 failed. 130 of them fail on plain develop on this machine too. The last one was a fault of this branch and is repaired: a plan that is not UTF-8 stopped the Ready note on its target. The verdict on each of the 50 other tracked plans, judged as changed, at a local check and at a push, is the same on the base tree and on this tree: 50 Complete, 0 changed. None of them has a Usability Pass line, so this comparison does not test the citation rule. A count on 34 projects judged each old Pass line as if a branch had just added it: 9 plans of one project are refused, and each names a picture or a look that a new clone does not have.
E2E: N/A — no user journey; the tests run the real check entries on fixture repositories.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI call.
Judged agent case: Claude, a new Sonnet session that got only the rule text, judged by a new Opus session against a fixed list. The old text gave 1 of 5 points and the new text 5 of 5; the last wording gave 5 of 5 again.
Codex: not tested. The maintainer decided on 24 December 2026 that changed rule text needs the Claude case only.
Owed: the review through `challenge`, and CI with the whole test suite.
Retro: None — no check failed two times for one cause; a merge outside `ship` would have carried an open run into a release, and the reuse rule now stops it.

Delivery target: Merge
Delivery: Pending — the coordinator owns review, push, CI and the merge.
