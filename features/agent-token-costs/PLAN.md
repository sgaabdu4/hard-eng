# Agent token costs: the Stop hook stops refusing plans it should not judge, a Draft plan shows its Ready errors, and the old-model harness items are settled

Status: Draft

## Outcome + scope

Agents spend fewer turns on refusals that no edit can fix. At Stop, a Ready plan that waits on an outside issue or PR, or that a helper branch inherited from its fork point, is judged at the Ready stage, not Complete. A Stop passes with a notice while a check that started after the session's last edit holds the lock. A Draft plan's Ready check lists every Ready error in one run, so the second reader is not spent on errors a check can name. For #1133, each item that develop already settles is tied to its test, and each open item is put to the coordinator. Non-goals: GitHub calls from the Stop hook, a per-session edit record, a review round cap, source IDs in plans, and rule text changes.
Journeys: N/A — no user-facing journey; Hard Eng's Stop hook and plan check change.

## Sources + coverage

Sources: issue #962, read in full; issue #999, read in full; issue #1094, read in full; issue #1133 with its two comments, read in full; the coordinator's task message of 12 Dec 2026, read in full
Reviewer: Pending — the coordinator starts the second reader on this plan's first commit
Deliverables: None

- #962 Fix 1, a Ready plan whose open lines each name an outside blocker is reported, not refused every turn: In scope — A Ready plan whose open acceptance lines each name an outside issue or PR counts as mid-build at Stop
- #962 Fix 1, the named issue or PR is still open: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "#962: the Stop hook reads only the plan text and makes no GitHub call."; the Stop hook judges the plan text only and does not ask GitHub whether the named issue or PR is still open, since that adds a network call to every Stop
- #962 Fix 2, a session with no changes is not refused for another session's plan: In scope — A recorded session with no changes passes Stop with no check
- #962 Fix 2, judge only plans that the session's own changes touch: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "#962 part 2: a session's changes stay files changed since it started; no per-session edit record."; a session's changes stay the files that changed since it started, so another session's edits in the same checkout still count; telling them apart needs a record of each session's own edits, which this branch does not add
- #962 Acceptance, the near misses: In scope — A Ready plan whose open acceptance lines each name an outside issue or PR counts as mid-build at Stop
- #999 Problem 1 and Suggestion 1, a helper branch is judged by plans that its fork point held: In scope — A Ready plan that the branch's creation commit already held, unchanged, counts as mid-build at Stop
- #999 Suggestion 1, do not judge those plans at all: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "#999: an inherited Ready plan is judged at the Ready stage, not skipped."; judge an inherited Ready plan at the Ready stage instead of not at all, since a big change with no judging plan fails as needing an applicable PLAN.md
- #999 Problem 2 and Suggestion 2, the Stop hook blocks while the agent's own check holds the lock: In scope — A Stop passes with a notice while a check that started after the last edit holds the lock
- #999 Suggestion 3, no hook gets slower: In scope — hook_work on an installed project shows head at or under base for each entry
- #1094 Problem and Suggestion 1, a Draft plan shows every Ready error with the missing reader as one of them: In scope — A Draft plan's Ready check lists every Ready error, the missing second reader among them
- #1094 Suggestion 2, a separate plan-check command: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "#1094: no separate plan-check command."; no separate command, since the Ready check of a Draft plan already lists the Ready errors
- #1094 Suggestion 3, the reproduction and the near miss: In scope — A Draft plan's Ready check lists every Ready error, the missing second reader among them
- #1133 item 1, review only the delta since the last clean round: In scope — Settled on develop: a later review round focuses on the commits since the last review
- #1133 item 1, stop after N rounds with a report of the remaining findings: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "For #1133: no round cap"; no round cap, since each finding must still be fixed or declined before ship, and #1234 asks the necessity question from the second round with findings
- #1133 item 1, a recurring finding class becomes a deterministic check: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "recurring findings become checks through HE Learn"; no code change, since the HE Learn repeat-failure step already turns a repeated failure into a check case by case
- #1133 item 2, source IDs so the second reader runs once: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "no source IDs"; not in this branch, since source IDs change the plan format of every project and need their own plan
- #1133 item 3, long commands print their elapsed time against their limit: In scope — Settled on develop: gate lines and challenge reviewer runs name their elapsed time and limit
- #1133 item 3, builder briefs carry the real deadline: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "no deadline line"; no change in this repository, since the builder brief is the coordinator's file outside it
- #1133 item 4, one problem file that any agent can write and that Stop and check print: In scope — Settled on develop: problem add and problem close, and the Stop hook and check show open problems
- #1133 item 5, an instruction-file text check on changed lines: In scope — Settled on develop: check fails added instruction lines in each refused form, and near misses pass
- #1133 item 6, audit the other skills and the harness: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "no model audit"; no audit in this branch, since it is a model audit, not a deterministic check
- #1133 audit rows `AGENTS.md:9` and `AGENTS.override.md:6`: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "no rule-text removals until measured agent runs"; no rule text change in this branch, since the issue's own acceptance asks for a measured agent case run before and after each removal
- #1133 audit rows HE-COMMENT-LINES and the numeric output caps: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "keep the comment rule and output caps"; keep both, as the issue proposes, with no measure in this branch
- Coordinator, the #1240 slot: In scope — hook_work on an installed project shows head at or under base for each entry

## Repository context

Owners: `.hooks/plans.py` (`build_in_progress`, `validate_plan`, `validate_plans`), `.hooks/plan_coverage.py` (`source_errors`), `.hooks/agent_hooks.py` (`checked_changes`), `.hooks/process_group.py` (`lock_and_pass`, `lock_time`).
Same cause: `build_in_progress` lowers the Stop check to the Ready stage only for a Ready plan whose Verification is Pending, so every other Ready plan, one that waits on an outside fix or one that a helper branch inherited, is asked to be Complete at each Stop (#962, #999 part 1; probed on c6239c58c: both a helper branch and the plan's own branch get "plan is Ready; this check requires Complete"). `validate_plan` runs no active-plan check on a Draft plan, and `source_errors` returns the reader error before the row errors (#1094). `checked_changes` blocks whenever another check holds the lock, even one that started after the last edit (#999 part 2).
Single source: the mid-build test stays `build_in_progress`, the only Stop caller; the lock's change time stays `lock_time`; the Ready errors of a Draft plan come from `active_plan_errors`, the same function that judges a Ready plan.

## Decisions + authorization

Blockers: Second reader — the coordinator starts it on this plan's first commit; its findings come back to this builder.
Handoff: Clarification
Authority: Autonomous — the coordinator's task message: "For each: confirm it is still real on develop with a failing test first; if part is done, say which part and build the rest."

## Acceptance + steps

- [ ] Regression: A Ready plan whose open acceptance lines each name an outside issue or PR counts as mid-build at Stop, so Stop runs the Ready check; an open line that names none still asks for Complete → `tests/test_stop_waits.py::test_a_ready_plan_that_waits_on_an_outside_issue_counts_as_mid_build_at_stop` (fails before the fix in `.hooks/plans.py`)
- [ ] Regression: A Ready plan that the branch's creation commit already held, unchanged, counts as mid-build at Stop; on the branch that added the plan, it still asks for Complete → `tests/test_stop_waits.py::test_a_ready_plan_inherited_from_the_fork_point_counts_as_mid_build_at_stop` (fails before the fix in `.hooks/plans.py`)
- [ ] Logic: A recorded session with no changes passes Stop with no check, with a Ready plan on the branch → `tests/test_stop_waits.py::test_a_recorded_session_with_no_changes_passes_stop_with_no_check`
- [ ] Regression: A Stop passes with a notice while a check that started after the last edit holds the lock; one that started before the last edit still blocks → `tests/test_stop_waits.py::test_a_stop_passes_while_a_check_that_started_after_the_last_edit_holds_the_lock` (fails before the fix in `.hooks/agent_hooks.py`)
- [ ] Regression: A Draft plan's Ready check lists every Ready error, the missing second reader among them; a Draft plan with no other error lists only the reader → `tests/test_plan_coverage.py::test_a_draft_plan_lists_every_ready_error_with_the_missing_reader` (fails before the fix in `.hooks/plans.py`)
- [ ] Logic: Settled on develop: a later review round focuses on the commits since the last review → `tests/test_challenge.py::test_a_later_run_gets_the_earlier_findings_and_focuses_on_the_new_commits`
- [ ] Logic: Settled on develop: gate lines and challenge reviewer runs name their elapsed time and limit → `tests/test_time_signal.py::test_a_challenge_reviewer_run_names_its_limit`
- [ ] Logic: Settled on develop: problem add and problem close, and the Stop hook and check show open problems → `tests/test_problems.py::test_the_stop_hook_shows_open_problems_for_each_agent`
- [ ] Logic: Settled on develop: check fails added instruction lines in each refused form, and near misses pass → `tests/test_instruction_text.py::test_forms_fail`
- [ ] Logic: hook_work on an installed project shows head at or under base for each entry → N/A — a measure; result in Verification

## Baseline + execution

Result: Pending
Evidence: Pending
Execution: One builder, this session. Slices: the Stop mid-build test (#962, #999 part 1), the lock notice (#999 part 2), the Draft plan's Ready errors (#1094), and the #1133 settled rows. Reviews run through `challenge`.

## Risks + recovery

A Stop that passes at the Ready stage for a plan that should be Complete. Recovery: pre-push, CI and `ship` still require Complete; only the Stop hook lowers the stage, and only for a plan whose open lines name an outside issue or PR, or one that the branch inherited unchanged from its fork point. A Stop that passes while a running check later fails. Recovery: the notice tells the agent to read that check's exit notice before it claims done, and the next Stop runs the check again.

## ux_reference

N/A — Hard Eng internals; no visible UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey changes.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI call is added.

Delivery target: Merge
Delivery: Pending — required remote proof.
