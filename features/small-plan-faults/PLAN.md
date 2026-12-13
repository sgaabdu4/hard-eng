# Five small plan and check faults: coverage text, delivery target, env debt, not-applicable rules, Surface routes

Status: Ready

## Outcome + scope

Five open issues, each verified on develop `b2a40d454bde` (and originally checked on `d19b6aa21`) before its fix.
1. #1063: a `Later` row with no decider gets a message that offers only `client` and `user`. The message and `FORMS` now also name the two forms for a choice by the task owner or coordinator: a `Proposal` row whose `yes — user|client` cites the standing authority, and `Later — coordinator — Authority: "<quote>" (<place>)` when a standing record holds the quote. What the check accepts does not change.
2. #1174: `check --plan-stage Complete` passes an edited plan whose Verification has no `Delivery target:` line in a shipping repo, and `ship` then refuses it. An edited post-update Complete plan in a shipping repo now requires that line through the shared target reader that `ship` uses, while non-shipping repos, untouched old plans, and pre-update Complete plans keep today's result.
3. #1215: the quick check (Stop and pre-push) refuses HE-ENV-CONFIG findings that `hard-eng.debt.json` records, while the full check passes them. The quick check now sends its findings through the full check's `recorded_rules` filter with `check_fixed=False` so unrelated debt keys do not run `fixed_lines` or import `whole_project`. A new finding still fails.
4. #1013: a Usability rule line passes as not applicable with any reason text, even for rules that apply to every screen change. Those seven rules (`Hierarchy`, `Alignment`, `Spacing`, `Design system`, `Craft`, `Accessibility`, `Widths`) now refuse a not-applicable line in a post-update visual plan and point to Pass or Fail, or `Status: Draft` with a Blocker; pre-update Complete plans keep today's result for `N/A` while still refusing `Fail`.
5. #946: the `Surface:` line reader drops routes after a description, inside backticks, or with trailing punctuation, and `look prepare` captures `/` (or misreports native) when a visual web plan's Surface line names no route. The reader now takes the leading route of each comma-, semicolon-, or `and`-separated item with or without backticks or trailing punctuation, using no extra module-level regexes. `look prepare` stops on any unread web visual plan Surface line before the native check or missing-group filter, quotes it, and names the accepted route form.
Journeys: N/A — no product user journey; these are agent tool checks and commands.

## Sources + coverage

Sources: issue #1063 with its 8 Dec comment, read in full; issue #1174, read in full; issue #1215, read in full; issue #1013, read in full; issue #946 with its 12 Dec comment, read in full; the coordinator's batch message and 13 Dec handoff message, read in full; the common builder rules file that the batch binds (`builder-brief-common-1212.md`), read in full; the triage notes for these issues (two files), read in full
Reviewer: one second reader (subagent fdbe180f, 13 Dec 2026), read only the five issues, triage notes, common builder rules and this plan; 12 gaps found, all 12 folded into this plan and code before Ready and Complete
Deliverables: None

- Issue #1063, `FORMS` and the Later message name the Proposal form with standing authority: In scope — A Later row with no decider and FORMS name the Proposal and coordinator forms, while accepted row forms stay unchanged
- Issue #1063, `FORMS` and the Later message name the coordinator form: In scope — A Later row with no decider and FORMS name the Proposal and coordinator forms, while accepted row forms stay unchanged
- Issue #1063, what the check accepts does not change: In scope — A Later row with no decider and FORMS name the Proposal and coordinator forms, while accepted row forms stay unchanged
- Issue #1174, an edited Complete plan with no Delivery target fails in a shipping repo: In scope — An edited Complete plan with no Delivery target fails in a shipping repo via ship's shared target reader, while non-shipping repos, untouched old plans, and pre-update Complete plans keep their old result
- Issue #1174, the plan check uses ship's reader: In scope — An edited Complete plan with no Delivery target fails in a shipping repo via ship's shared target reader, while non-shipping repos, untouched old plans, and pre-update Complete plans keep their old result
- Issue #1174, non-shipping repos, untouched old plans, and pre-update Complete plans stay preserved: In scope — An edited Complete plan with no Delivery target fails in a shipping repo via ship's shared target reader, while non-shipping repos, untouched old plans, and pre-update Complete plans keep their old result
- Issue #1215, the quick check passes recorded HE-ENV-CONFIG findings and refuses new ones: In scope — The quick check passes recorded env config findings without running fixed_lines on other debt rules and refuses new ones
- Issue #1215, reuse the full check's debt filter with no second filter and no added hook work: In scope — The quick check passes recorded env config findings without running fixed_lines on other debt rules and refuses new ones
- Issue #1013, refuse not applicable for the Usability rules that apply to every screen change: In scope — Each rule in the proposal item which rules apply to every screen change (Hierarchy, Alignment, Spacing, Design system, Craft, Accessibility, Widths) refuses a not-applicable line and points to Status: Draft with a Blocker, while pre-update Complete plans keep not-applicable lines
- Issue #1013, point to Draft with a Blocker: In scope — Each rule in the proposal item which rules apply to every screen change (Hierarchy, Alignment, Spacing, Design system, Craft, Accessibility, Widths) refuses a not-applicable line and points to Status: Draft with a Blocker, while pre-update Complete plans keep not-applicable lines
- Issue #1013, which rules apply to every screen change: Proposal — Hierarchy, Alignment, Spacing, Design system, Craft, Accessibility and Widths, the rules that any picture of a screen shows; No clutter, Mistake-proof, Least effort, Observe, Undo, Messages, States, Time, Audit and Performance may stay not applicable, because a change can add no element and have no such journey, state or load; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Issue #946, routes after a description, inside backticks, or with trailing punctuation, and single plain route near miss: In scope — A Surface line gives every route after a description, inside backticks, and without trailing punctuation, while prose returns empty
- Issue #946, words with no route give a clear message and look prepare never captures `/`: In scope — Look prepare stops on any web visual plan Surface line that names no route, quotes it with the route form, and never captures `/` or misreports native
- Coordinator batch and common builder rules, red test first per issue, one commit per fix, under 100 commits, hook files <= 1,000 lines, and no added hook work: In scope — Branch checks: red tests precede every fix, each hook file stays at most 1,000 lines, commit count stays under 100, and hook work counts do not grow
- Common builder rules and AGENTS.override.md, public-repo privacy, repo-agnostic rules, Complete check, `capture_fresh.TAKING_FILES` check, `release_canary.py` `install_new` check, and PR Closes lines: In scope — Release hygiene: Complete check passes with no private names or paths, `capture_fresh.TAKING_FILES` and `release_canary.py` `install_new` stay unaffected, and PR text carries Closes lines for all five issues

## Repository context

Owners: `.hooks/plan_coverage.py` (`OWNER_FORMS`, `FORMS`, `row_error`); `.hooks/plans.py` (`_validate_shipping`, `plan_stage`, `ALWAYS_USABILITY_RULES`, `ux_rules`, `judged_rules`) with callers `.hooks/change_size.py` (`fails_todays_rules`), `.hooks/plan_parent.py` (`waits_on_design_only`), and `.hooks/plan_runs.py` (`ux_proof_errors`), plus `.hooks/ship_scope.py` (`_verification_target`, `plan_target`, `plan_target_problem`); `.hooks/env_config.py` (`env_config_quick_check`), its caller `.hooks/comments.py` (`validate_suppressions`), and `.hooks/debt_rules.py` (`recorded_rules`, shared with `.hooks/whole_project.py` `whole_blocks`); `.hooks/ui_proof.py` (`SURFACE_LINE`, `SURFACE_ITEM`, `surface_routes`), `.hooks/ui_needs.py` (`UiEvidence`, `_route_groups`, `ui_evidence`, `group_page`), and `.hooks/look_prepare.py` (`_surface_line`, `_evidence`, `prepare`). Sibling readers checked: `.hooks/plan_runs.py` (`DEPLOY_TARGET` checks Deploy-target verification prose separately from delivery-target line parsing) and `.hooks/local_ui_proof.py` (`_unchanged_routes` / `PLAN_ROUTE_TOKEN` parses `Unchanged —` lines separately from `Surface:` lines).
Same cause: five separate escaped faults on develop: the Later message and `FORMS` hide coordinator and standing-authority Proposal forms; `_validate_shipping` skips a Complete plan with no `Delivery target:` line; `env_config_quick_check` raises all hits without `recorded_rules`; `ux_rules` judges only `Pass` and `Fail`; `surface_routes` stops at the first space and fails on backticks or trailing punctuation, while `ui_needs._route_groups` falls back to `[()]` (mapping to `/` in `group_page`) and `look_prepare._evidence` hits the native error or skips capture-present groups when a web visual plan has no parsable route.
Single source: `ship_scope._verification_target` (`DELIVERY_TARGET_LINE` and `ONE_TARGET`) is the one delivery-target line parser shared by `ship_scope.plan_target` and `ship_scope.plan_target_problem`; `debt_rules.recorded_rules` is the one debt filter for both `whole_project.whole_blocks` (full check) and `env_config.env_config_quick_check` (quick check); `ui_proof.surface_routes` is the one `Surface:` route reader for `ui_needs` and `look_prepare`; `plans.ux_rules` (via `judged_rules`) is the one Usability rule judge.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's batch message: "Plan first (features/small-plan-faults/PLAN.md, Proposal yes form per docs/adr/0003), then build."

## Acceptance + steps

- [ ] A Later row with no decider and FORMS name the Proposal and coordinator forms, while accepted row forms stay unchanged → `tests/test_plan_coverage.py::test_a_later_row_with_no_decider_names_the_proposal_and_coordinator_forms`
- [ ] An edited Complete plan with no Delivery target fails in a shipping repo via ship's shared target reader, while non-shipping repos, untouched old plans, and pre-update Complete plans keep their old result → `tests/test_shipping_plan.py::test_an_edited_complete_plan_with_no_delivery_target_fails_the_plan_check`
- [ ] The quick check passes recorded env config findings without running fixed_lines on other debt rules and refuses new ones → `tests/test_env_config.py::test_the_quick_check_passes_recorded_env_config_findings_and_refuses_new_ones`
- [ ] Each rule in the proposal item which rules apply to every screen change (Hierarchy, Alignment, Spacing, Design system, Craft, Accessibility, Widths) refuses a not-applicable line and points to Status: Draft with a Blocker, while pre-update Complete plans keep not-applicable lines → `tests/test_planning_handoffs.py::test_a_rule_that_every_screen_change_shows_refuses_na`
- [ ] A Surface line gives every route after a description, inside backticks, and without trailing punctuation, while prose returns empty → `tests/test_ui_capture_match.py::test_a_surface_line_gives_every_route_after_a_description_and_inside_backticks`
- [ ] Look prepare stops on any web visual plan Surface line that names no route, quotes it with the route form, and never captures `/` or misreports native → `tests/test_look_prepare.py::test_look_prepare_stops_on_a_surface_line_that_names_no_route`
- [ ] Branch checks: red tests precede every fix, each hook file stays at most 1,000 lines, commit count stays under 100, and hook work counts do not grow → N/A — branch metadata and performance measurement proved by `plan_order`, `HE-FILE-LENGTH`, `HE-PR-COMMITS`, and `hook_work.py` against `origin/develop`
- [ ] Release hygiene: Complete check passes with no private names or paths, `capture_fresh.TAKING_FILES` and `release_canary.py` `install_new` stay unaffected, and PR text carries Closes lines for all five issues → N/A — verified by `check --plan-stage Complete`, code inspection of `capture_fresh.TAKING_FILES` (none of our changed files take or measure captures) and `release_canary.py` `install_new` (creates only `PRODUCT.md` and `DESIGN.md`), and `pr-text`
- [ ] Regression: the Later message and FORMS hide the coordinator forms; `tests/test_plan_coverage.py::test_a_later_row_with_no_decider_names_the_proposal_and_coordinator_forms` fails before the fix in `.hooks/plan_coverage.py` and passes after it
- [ ] Regression: an edited Complete plan with no Delivery target passes Complete in a shipping repo; `tests/test_shipping_plan.py::test_an_edited_complete_plan_with_no_delivery_target_fails_the_plan_check` fails before the fix in `.hooks/plans.py` and `.hooks/ship_scope.py` and passes after it
- [ ] Regression: the quick check refuses recorded env findings or triggers fixed_lines on other debt rules; `tests/test_env_config.py::test_the_quick_check_passes_recorded_env_config_findings_and_refuses_new_ones` fails before the fix in `.hooks/env_config.py`, `.hooks/comments.py`, and `.hooks/debt_rules.py` and passes after it
- [ ] Regression: a rule that every screen shows passes as not applicable; `tests/test_planning_handoffs.py::test_a_rule_that_every_screen_change_shows_refuses_na` fails before the fix in `.hooks/plans.py` and passes after it
- [ ] Regression: the Surface reader drops routes or glues trailing punctuation; `tests/test_ui_capture_match.py::test_a_surface_line_gives_every_route_after_a_description_and_inside_backticks` fails before the fix in `.hooks/ui_proof.py` and passes after it
- [ ] Regression: look prepare captures the home page or misreports native for a Surface line with no route; `tests/test_look_prepare.py::test_look_prepare_stops_on_a_surface_line_that_names_no_route` fails before the fix in `.hooks/ui_needs.py` and `.hooks/look_prepare.py` and passes after it

Estimated commits: 15 (plan drafts and Ready revision, red tests before each fix, five fixes including second-reader repairs, Complete evidence).

## Baseline + execution

Result: Passed
Evidence: 2026-12-13, origin/develop `b2a40d454bde` (merged PR #1209 after CI green on `develop`) and initial red-test baseline on `d19b6aa21`: all six new regression tests failed for their stated bugs before their fixes (`red-1.log`, `red-1215.log`, `red-946.log`, `red-1013.log`).
Execution: one implementation agent in this worktree; red test commit before each fix commit; focused pytest per fix, static gates, `hook_work.py` across all four entries against `origin/develop`, `check --base origin/develop --plan-stage Complete`, and `challenge --local` (per `builder-brief-common-1212.md:27` and coordinator 13 Dec handoff) until clean.

## Risks + recovery

An edited post-update Complete plan with no `Delivery target:` in a shipping repo now fails Complete, and a post-update visual plan that marks one of the seven always-applicable Usability rules as `N/A` now fails. Pre-update Complete plans and non-shipping repos keep their prior behavior. Recovery: revert the matching fix commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — Hard Eng checks and commands with no user journey; the tests run the real plan, quick check and look prepare code on fixture repositories.
Real service: N/A — the change calls no outside service.
AI calls: N/A — the change adds no AI call.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
