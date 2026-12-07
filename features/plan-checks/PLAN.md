# Plans before code, mocks before screens, the parent as the checklist, and a capped Hotfix plan form

Status: Complete

## Outcome + scope

Issues #900 and #903 are fixed on one branch. The full check reads the branch history once. A plan's acceptance rows must come before the tests they name. An approved mock must come before screen code. A proven parent row must be ticked when its steps are Complete. A new route, screen or message file needs a plan row. A `Hotfix:` plan quotes the person and changes only the files its steps name. It stays under 6 files and 200 lines. An open follow-up plan holds those files for later branches. The hooks' quick check skips all of this. Non-goals: a delegation hook, since no delegation reader exists in `.hooks`. Also the `Step plans` text in `plan-checks.md`, which still says the last step's PR ticks the parent.
Journeys: N/A — Hard Eng has no app screens; the change is a plan check.

## Sources + coverage

Sources: issue #900 body, read in full; issue #903 body, read in full
Reviewer: A second reader read only the two issues and this plan. It found 6 source items with no row, 6 rows whose line did not fully prove the item, and 5 acceptance lines that showed a plan limit as a source rule. Repaired: rows for "ticked passes", "within its files and cap it passes", the quoted authority, the same-change rule, the trace rule and the he-learn step; Proposal rows for the plan's own limits (tests in place of all code, the grace date, native screens, the unchanged exemption, the stale `Step plans` text, the trace rule, the cap size, the he-learn text, the delegation hook); the refusal line now says it asks to plan first. Declined: roles named only in the problem text, since they ask for no outcome; "once per check" as its own row, since Verification counts 17 Git calls with base and new hooks; the follow-up's edit of a landed Hotfix plan, since a follow-up is not a Hotfix.
Deliverables: None

- #900 plan before code: a plan that first appears after its code fails and says to plan first: In scope — A plan written after its test fails
- #900 the order is judged against the code the rows cover: Proposal — the check judges a plan against the tests its rows name, not against every code file; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #900 code from before the rule: Proposal — code written before the rule landed in a project is not judged (the grace date); yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #900 plan first passes: In scope — a plan committed before its test passes
- #900 mock before screen code under `ui_paths`: In scope — Screen code before the mock fails
- #900 mock recorded before the first UI commit passes: In scope — screen code after an approved mock passes
- #900 Human-loop needs the person's answer recorded, and Autonomous needs the quoted authority: In scope — A mock with no quoted answer fails
- #900 Autonomous needs a passing measured design check and `look` on the mock: In scope — An Autonomous mock with no records fails
- #900 a native screen's Autonomous mock: Proposal — it needs only its look record, since the measure tool reads web pages only; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #900 a plan that proves the screen unchanged: Proposal — a plan whose `ux_reference` is `N/A — unchanged:` needs no mock, since ship proves the captures equal; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #900 the mock itself is never skipped: In scope — a plan with no mock cannot skip it
- #900 parent progress: a Complete step with an unticked covered parent row fails, and ticked passes: In scope — A Complete step with its parent row unticked fails
- #900 the parent rows are ticked in the same change: In scope — A Complete step with its parent row unticked fails
- #900 a Ready parent with Complete steps and unticked covered rows fails: In scope — A Ready parent judged alone fails with an unticked proven row
- #900 no unplanned features: a new route, screen or message flow with no row fails: In scope — A new route, screen or message with no plan row fails
- #900 a Complete step lists only rows that trace to the parent or a recorded user decision: Proposal — only new routes, screens and message files are checked; other step rows are not traced; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #900 checks read git history and plan files only, once per check, with no added hook time: In scope — The quick check of the hooks leaves the history to the full check
- #903 `Hotfix:` plan form that quotes the person: In scope — A Hotfix that does not quote the person fails
- #903 the plan check fails a diff that touches a file the steps do not name: In scope — A Hotfix that touches a file no step names fails
- #903 the plan check fails a diff over a size cap: In scope — A Hotfix over the size cap fails
- #903 the size of the cap: Proposal — the cap is 6 files or 200 lines of net diff, plan files left out; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #903 acceptance: within its files and cap it passes: In scope — A Hotfix inside its named files and cap passes
- #903 prevention and same-cause work go in a linked follow-up plan: In scope — A Hotfix needs a `Follow-up:` line
- #903 an open follow-up refuses the next PR that touches those files: In scope — An open follow-up holds the next change to the Hotfix files
- #903 the he-learn `Same cause:` step pushes a hotfix to grow: Proposal — the he-learn text is unchanged; the `Follow-up:` line is where same-cause work goes; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #903 reviews run only through `challenge`; a brief that asks for a separate loop is a rule breach: In scope — The one-review-path rule is in the branch checks reference
- #903 where the host offers a hook on delegation, refuse the separate review loop there: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); not built in this PR; the issue stays open for the next PR

## Repository context

Owners: `.hooks/plan_order.py` (plan first and mock first, one `git log` per check), `.hooks/plan_progress.py` (parent progress; `plan_parent.py` equals its base), `.hooks/plan_features.py` (new routes, screens and messages), `.hooks/plan_hotfix.py` (#903). Entry: `change_size.judged_stage`, which runs them only with `quick=False`. Rule text: `.agents/skills/he-plan/references/branch-checks.md`, one pointer in he-plan `SKILL.md` Sequencing, the `Mock approval:` line in `templates/PLAN.md` and `references/ux.md`.
Same cause: N/A — new checks; no earlier fix of these causes. `plans.py` is 999 lines, so new code goes to new modules.
Single source: the grace date has one owner: the commit that added `.hooks/plan_order.py` in a project that tracks its hooks, else the `.hooks/hard-eng-source.json` commit. Visible screen changes come from `ui_proof.is_visible`. Look records come from `plan_controls.looked_hashes`. The Hotfix check reads only plan header bytes.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: "feel free to use opsu 5.5 as subagents etc and then let's get this all done and fixed in parallel and released asap pls" (the person, this session)

## Acceptance + steps

- [x] A plan written after its test fails, a plan in the same commit fails, and a plan committed before its test passes (red: ModuleNotFoundError, then 13 passed) → `tests/test_plan_order.py::test_a_plan_written_after_its_test_fails` + `tests/test_plan_order.py::test_a_plan_in_the_same_commit_as_its_test_fails` + `tests/test_plan_order.py::test_a_plan_committed_before_its_test_passes`
- [x] Near misses: a row added after its test passes when the plan came first; an edit to the name line of a base test passes; a later plan may name a test an earlier plan added (the last two red on the old version; real false hits) → `tests/test_plan_order.py::test_a_row_added_after_its_test_passes_when_the_plan_came_first` + `tests/test_plan_order.py::test_an_edit_to_the_name_line_of_a_test_that_the_base_holds_passes` + `tests/test_plan_order.py::test_a_later_plan_may_name_a_test_that_an_earlier_plan_added`
- [x] A copied template row is not an acceptance row (Reader find, red first) → `tests/test_plan_order.py::test_a_copied_template_row_is_not_an_acceptance_row`
- [x] Grace: code written before the installed update is not judged; the source repository judges only code after the rule landed; a later update does not move the grace date (red: DID NOT RAISE) → `tests/test_plan_order.py::test_code_written_before_the_installed_update_is_not_judged` + `tests/test_plan_order.py::test_the_source_repository_judges_only_code_written_after_the_rule_landed` + `tests/test_plan_order.py::test_a_later_update_does_not_move_the_grace_date`
- [x] An older test or screen change does not excuse a newer one (Reader finds, red first) → `tests/test_plan_order.py::test_an_older_test_does_not_excuse_a_newer_one` + `tests/test_plan_order.py::test_an_older_screen_change_does_not_excuse_a_newer_one`
- [x] Screen code before the mock fails; screen code after an approved mock passes → `tests/test_plan_order.py::test_screen_code_before_the_mock_fails` + `tests/test_plan_order.py::test_screen_code_after_an_approved_mock_passes`
- [x] A mock with no quoted answer fails; a plan with no mock cannot skip it; a change users cannot see needs no mock → `tests/test_plan_order.py::test_a_mock_with_no_quoted_answer_fails` + `tests/test_plan_order.py::test_a_plan_with_no_mock_cannot_skip_it` + `tests/test_plan_order.py::test_a_change_that_users_cannot_see_needs_no_mock`
- [x] A plan that proves the screen unchanged needs no mock and no Autonomous records (red on the old version; a real borderline hit) → `tests/test_plan_order.py::test_a_plan_that_proves_the_screen_unchanged_needs_no_mock` + `tests/test_plan_order.py::test_a_plan_that_proves_the_screen_unchanged_needs_no_autonomous_records`
- [x] An Autonomous mock with no records fails; with look and measure records it passes; a native screen needs only its look record; a look record with a Fail does not count → `tests/test_plan_order.py::test_an_autonomous_mock_with_no_records_fails` + `tests/test_plan_order.py::test_an_autonomous_mock_with_look_and_measure_records_passes` + `tests/test_plan_order.py::test_an_autonomous_mock_of_a_native_screen_needs_only_its_look_record` + `tests/test_plan_order.py::test_an_autonomous_mock_needs_a_look_record_with_no_fail_on_it`
- [x] Autonomous records follow the mock: one the branch point holds needs none here; a new one, one turned Autonomous later, and a step's own mock need their own (each red first) → `tests/test_plan_order.py::test_an_autonomous_mock_that_the_branch_point_holds_needs_no_records_here` + `tests/test_plan_order.py::test_a_new_autonomous_mock_on_a_branch_needs_its_own_records` + `tests/test_plan_order.py::test_a_plan_that_turns_autonomous_later_needs_the_records` + `tests/test_plan_order.py::test_a_step_with_its_own_autonomous_mock_needs_its_records`
- [x] The quick check of the hooks leaves the history to the full check; a repeat full check at the same state reads no history; a failing full check is not kept → `tests/test_plan_order.py::test_the_quick_check_of_the_hooks_leaves_the_history_to_the_full_check` + `tests/test_plan_order.py::test_a_repeat_full_check_at_the_same_state_reads_no_history` + `tests/test_plan_order.py::test_a_failing_full_check_is_not_kept`
- [x] The plan check refuses a branch whose plan came after its code, and the refusal says to plan first (red without wiring: DID NOT RAISE) → `tests/test_plan_order.py::test_the_plan_check_refuses_a_branch_whose_plan_came_after_its_code`
- [x] A Complete step with its parent row unticked fails (red: DID NOT RAISE); ticked passes; a row only an open step names stays open → `tests/test_plan_parent.py::test_a_complete_step_with_its_parent_row_unticked_fails` + `tests/test_plan_parent.py::test_a_complete_step_with_its_parent_row_ticked_passes` + `tests/test_plan_parent.py::test_a_parent_row_that_only_an_open_step_names_stays_open`
- [x] A Ready parent judged alone fails with an unticked proven row (red: DID NOT RAISE); a row that asks for more than the step proves stays open (a real false hit, now a near miss) → `tests/test_plan_parent.py::test_a_ready_parent_judged_alone_fails_with_an_unticked_proven_row` + `tests/test_plan_parent.py::test_a_parent_row_that_asks_for_more_than_the_step_proves_stays_open`
- [x] The quick check of the hooks leaves parent progress to the full check → `tests/test_plan_parent.py::test_the_quick_check_of_the_hooks_leaves_parent_progress_to_the_full_check`
- [x] A new route, screen or message with no plan row fails (7 fail cases red without wiring), and one a row names passes → `tests/test_plan_features.py::test_a_new_route_screen_or_message_with_no_plan_row_fails` + `tests/test_plan_features.py::test_a_new_route_screen_or_message_that_a_row_names_passes`
- [x] Near misses: a part that is no route, screen or message; a part in the pages folder of an app that does not route by file (6 real false hits before); a screen the branch only moves → `tests/test_plan_features.py::test_a_new_part_that_is_no_route_screen_or_message_needs_no_row` + `tests/test_plan_features.py::test_a_part_in_the_pages_folder_of_an_app_that_does_not_route_by_file_needs_no_row` + `tests/test_plan_features.py::test_a_screen_that_the_branch_only_moves_needs_no_row`
- [x] A new screen that the router imports from a screens folder fails; one a plan names passes → `tests/test_plan_features.py::test_a_new_screen_that_the_router_imports_from_a_screens_folder_fails` + `tests/test_plan_features.py::test_a_screens_folder_screen_that_a_plan_names_passes`
- [x] A Hotfix inside its named files and cap passes → `tests/test_plan_hotfix.py::test_a_hotfix_inside_its_named_files_and_cap_passes`
- [x] A Hotfix that touches a file no step names fails (#903 acceptance) → `tests/test_plan_hotfix.py::test_a_hotfix_that_touches_a_file_no_step_names_fails`
- [x] A Hotfix over the size cap fails (6 files or 200 lines, plan files left out) → `tests/test_plan_hotfix.py::test_a_hotfix_over_the_size_cap_fails`
- [x] A Hotfix that does not quote the person fails → `tests/test_plan_hotfix.py::test_a_hotfix_that_does_not_quote_the_person_fails`
- [x] A Hotfix needs a `Follow-up:` line → `tests/test_plan_hotfix.py::test_a_hotfix_needs_a_follow_up_line`
- [x] An open follow-up holds the next change to the Hotfix files (#903 acceptance), also a small change through the plan check → `tests/test_plan_hotfix.py::test_an_open_follow_up_holds_the_next_change_to_the_hotfix_files` + `tests/test_plan_hotfix.py::test_the_plan_check_refuses_a_small_change_to_the_files_of_an_open_follow_up`
- [x] Near misses: other files pass while the follow-up is open; the follow-up itself may change the files; it may edit the landed Hotfix plan beyond the cap (red: limits applied); a landed follow-up frees the files → `tests/test_plan_hotfix.py::test_a_change_to_other_files_passes_while_the_follow_up_is_open` + `tests/test_plan_hotfix.py::test_the_follow_up_itself_may_change_the_hotfix_files` + `tests/test_plan_hotfix.py::test_the_follow_up_may_edit_the_landed_hotfix_plan_beyond_the_hotfix_cap` + `tests/test_plan_hotfix.py::test_a_landed_follow_up_frees_the_hotfix_files`
- [x] A Hotfix line added to an existing plan gets the Hotfix limits (red: DID NOT RAISE) → `tests/test_plan_hotfix.py::test_a_hotfix_line_added_to_an_existing_plan_gets_the_hotfix_limits`
- [x] The one-review-path rule is in the branch checks reference: reviews run only through `challenge`, and a brief that asks for a separate loop breaks the rule → N/A — rule text in `he-plan/references/branch-checks.md`; no delegation reader exists in `.hooks`; Reader rounds in Verification

## Baseline + execution

Result: Passed
Evidence: Base CI: the Hard Eng push run on develop 04746196d passed (https://github.com/sgaabdu4/hard-eng/actions/runs/47731115506). Per-commit clean worktrees on the builder's base: 457, 299 and 807 passed at the three feature commits. The builder's fallow settings table repair is on develop (4395d4081), so the join dropped it.
Execution: one builder; plan first and mock first, then parent progress and new features, then the Hotfix form.

## Risks + recovery

- With `Mock approval:` required, every UI branch of a real project fails until its plan has the new line. The grace date keeps current branches passing after an update.
- The new-feature check cannot see screens in a `screens/` folder with no Screen suffix unless the router imports them.
- Recovery: revert the commits; the quick check never runs these rules.

Rule text checks before review: recorded once for all rule text of this branch in `features/agent-turns/PLAN.md` (Risks + recovery).

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Real projects (scratch copies, read-only, grace off; 3 projects, 12 recent branches each, 36 branches), final code: plan first 18, mock first 23, new features 0 (router screens found on 1 + 11 branches, all named by plans), Hotfix 0, progress 11 (one project; true: two Complete steps repeat or cover the parent rows, parent unticked). Two false-hit kinds found earlier and fixed (name-line edit of a base test; a later plan reusing an earlier plan's test). End to end: removing the fixture's plan commit makes the real `hard-eng.py check --plan-stage Complete` subprocess fail "plan first"; restored, 7 passed. The shipped CI workflow uses fetch-depth 0 and a non-quick check. Per-commit clean worktrees: 14, 457, 299 and 807 passed. Rule-text reader tests on the tip: 355 passed. Static gates 16 of 16 pass; hot-paths 0 and Semgrep performance 0 on the 7 changed hook files. Timing, compiled, 30 interleaved runs x 2 rounds, 7 fixtures including failing and step-plan fixtures: quick path CPU equal to base in every fixture; the full check adds about 10 to 70 ms CPU, wall about the same. Passing runs make 17 git calls with base and new hooks. Reader rounds: 41 fresh rounds on the moved text; no round reached zero. The last round quoted 5: 3 fixed, 2 declined (a copy of the capture with the same bytes passes; replaced lines still count from their first commit), because the stricter reading never gives a wrong check result. Not checked: the full suite locally (one earlier full run: 10,770 passed, 1 failed, the fallow table test, since repaired); the judge cases; `challenge`; the screens of an app in a `screens/` folder with no Screen suffix when no router imports them.
E2E: N/A — plan check behavior, proved by focused tests and one real `check` subprocess run.
Real service: N/A — the checks read Git history and plan files only; no outside service is called.
AI calls: N/A — no AI or paid-media call.
Retro: The scan rule flagged f-strings inside `subprocess.run` calls and commit 1 left that test red → `tests/test_updates.py` command-input rule, fixed in commits 3 and 4. The first Complete gate failed "plan first" on 5 plans of earlier merged work → `tests/test_plan_order.py::test_the_source_repository_judges_only_code_written_after_the_rule_landed`. The grace date slid forward on each update (advisor correction) → `tests/test_plan_order.py::test_a_later_update_does_not_move_the_grace_date`. Format and types gates failed on the second gate run → fixed in their commits; run the types gate on new tests before the gate. Fixture names and one layout copied a client project (privacy correction) → replaced with neutral names; publication privacy step.

Delivery target: Merge
Delivery: Pending — required remote proof.
