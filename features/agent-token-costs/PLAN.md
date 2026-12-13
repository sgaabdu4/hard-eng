# Agent token costs: the Stop hook stops refusing plans it should not judge, a Draft plan shows its Ready errors, and the old-model harness items are settled

Status: Complete

## Outcome + scope

Agents spend fewer turns on refusals that no edit can fix. At Stop, a Ready plan whose open lines each wait on an outside issue or PR is judged at the Ready stage, not Complete; Stop stays quiet about the wait, and pre-push, CI and `ship` still need Complete. A plan that the branch's creation commit already held, unchanged, Draft or Ready, is judged at its own stage. A Stop passes with a notice while a check that started after the last edit holds the lock. `check` also fails an added instruction line with a token budget or a countdown (#1133 item 5). The PR closes #962 and #999, uses `Refs #1133`, and leaves #1094 to PR #1209, which builds it. Non-goals: GitHub calls from the Stop hook, a per-session edit record, a review round cap, source IDs in plans, and rule text removals.
Journeys: N/A — no user-facing journey; Hard Eng's Stop hook and plan check change.

## Sources + coverage

Sources: issue #962, read in full; issue #999, read in full; issue #1094, read in full; issue #1133 with its two comments, read in full; the coordinator's task message of 12 Dec 2026, read in full; the coordinator's three decision messages of 12 Dec 2026 (the proposal answers, the second reader's ten gaps, and the note that PR #1209 builds #1094), read in full
Reviewer: the coordinator's second reader on add6282cf found ten gaps, each folded in: the token-budget and countdown form was not on develop; the #1133 delta-only part is #1096, not settled; the owner's #1133 comment decides the round cap, source IDs and the audit; #962's once-per-head report; the no-change session is settled on develop and the unrecorded read-only child is named; the near miss of a session that changed the plan; inherited Draft plans; the wider lock condition; the hook work and #1240 rows; the decision sources and the closing lines
Deliverables: None

- #962 Fix 1, a Ready plan whose open lines each name an outside blocker is reported, not refused every turn: In scope — A Ready plan whose open acceptance lines each name an outside issue or PR counts as mid-build at Stop
- #962 Fix 1, the named issue or PR is still open: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "#962: the Stop hook reads only the plan text and makes no GitHub call."
- #962 Fix 1, reported once per head: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "no report and no stored marker. Stop is quiet for a waiting plan; pre-push, CI and ship still need Complete, so the wait still shows there."
- #962 Fix 2, a session with no changes is not refused for another session's plan: In scope — Settled on develop: a recorded session with no changes passes Stop with no check
- #962 Fix 2, judge only plans that the session's own changes touch: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "#962 part 2: a session's changes stay files changed since it started; no per-session edit record."; so a read-only child that the hook never recorded, in a checkout with another session's edits, is still judged by those edits
- #962 Acceptance, the near misses: In scope — once the branch changes it, or on the branch that added it
- #999 Problem 1 and Suggestion 1, a helper branch is judged by plans that its fork point held: In scope — A plan that the branch's creation commit already held, unchanged, is judged at its own stage at Stop
- #999 Suggestion 1, do not judge those plans at all: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "#999: an inherited Ready plan is judged at the Ready stage, not skipped." and "build it for any plan the branch point held unchanged, Draft or Ready: Stop judges it at its own stage and never asks Complete for it."
- #999 Problem 2 and Suggestion 2, the Stop hook blocks while the agent's own check holds the lock: In scope — A Stop passes with a notice while a check that started after the last edit holds the lock
- #999 Suggestion 2, a check that this session started: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "the wider condition (any check that started after the last edit) is accepted, since such a check judges the current code whoever started it."
- #999 Suggestion 3, no hook gets slower: In scope — A Stop that passes today reads no branch history
- #1094 Problem and Suggestion 1, a Draft plan shows every Ready error with the missing reader as one of them: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "If #1209 covers all of it, change your #1094 row to Later"; built in PR #1209, whose diff holds the same Ready preview and the same collected coverage errors
- #1094 Suggestion 2, a separate plan-check command: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "#1094: no separate plan-check command."
- #1094 Suggestion 3, the reproduction and the near miss: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "If #1209 covers all of it, change your #1094 row to Later"; built in PR #1209, whose diff holds the same Ready preview and the same collected coverage errors
- #1133 item 1, review only the delta since the last clean round: Later — user, #1133 comment of 12 Dec 2026 ("its delta-only part is #1096")
- #1133 item 1, stop after N rounds with a report of the remaining findings: Later — user, #1133 comment of 12 Dec 2026 ("Item 1's round cap would ship unanswered findings, so it is not planned"); the necessity question from the second round with findings comes with #1240, which is not merged yet
- #1133 item 1, a recurring finding class becomes a deterministic check: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "recurring findings become checks through HE Learn"
- #1133 item 2, source IDs so the second reader runs once: Later — user, #1133 comment of 12 Dec 2026 ("Item 2, source IDs, is a large plan-format change and waits")
- #1133 item 3, long commands print their elapsed time against their limit: In scope — Settled on develop: gate lines and challenge reviewer runs name their elapsed time and limit
- #1133 item 3, builder briefs carry the real deadline: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "no deadline line"
- #1133 item 4, one problem file that any agent can write and that Stop and check print: In scope — Settled on develop: problem add and problem close, and the Stop hook and check show open problems
- #1133 item 5, an instruction-file text check on changed lines: In scope — check fails added instruction lines in each refused form
- #1133 item 5, token budgets and countdowns written into prompts: In scope — a token budget or a countdown
- #1133 item 6, audit the other skills and the harness: Later — user, #1133 comment of 12 Dec 2026 ("Item 6 is a model audit, not a check")
- #1133 audit rows `AGENTS.md:9` and `AGENTS.override.md:6`: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "no rule-text removals until measured agent runs"
- #1133 audit rows HE-COMMENT-LINES and the numeric output caps: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "keep the comment rule and output caps"
- Coordinator, hook work: In scope — hook_work on an installed project shows head at or under base for each entry
- Coordinator, the #1240 rebase at its develop slot: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 12 Dec 2026: "#1240 has develop slot 4 (after #1209, #1235, #1239)."; that rebase is the work of branch `fix/review-thin-slice`, not of this plan

## Repository context

Owners: `.hooks/plan_parent.py` (`stop_stage`, moved there from `build_in_progress` in `.hooks/plans.py`, which the hook already loads), `.hooks/plan_waits.py` (`inherited`, loaded only after a Complete check refuses a plan's stage), `.hooks/plans.py` (`validate_plan`, `validate_plans`, `planning_feedback`), `.hooks/agent_hooks.py` (`checked_changes`), `.hooks/process_group.py` (`lock_and_pass`, `lock_time`).
Same cause: `build_in_progress` lowers the Stop check to the Ready stage only for a Ready plan whose Verification is Pending, so every other Ready plan, one that waits on an outside fix or one that a helper branch inherited, is asked to be Complete at each Stop (#962, #999 part 1; probed on c6239c58c: both a helper branch and the plan's own branch get "plan is Ready; this check requires Complete"). `checked_changes` blocks whenever another check holds the lock, even one that started after the last edit (#999 part 2).
Single source: the mid-build test stays one function, `stop_stage`, the only Stop caller; the lock's change time stays `lock_time`; the Ready errors of a Draft plan come from `active_plan_errors`, the same function that judges a Ready plan.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's task message: "For each: confirm it is still real on develop with a failing test first; if part is done, say which part and build the rest."

## Acceptance + steps

- [x] Regression: A Ready plan whose open acceptance lines each name an outside issue or PR counts as mid-build at Stop, so Stop runs the Ready check; a plan with an open line that names none still asks for Complete → `tests/test_stop_waits.py::test_a_ready_plan_that_waits_on_an_outside_issue_counts_as_mid_build_at_stop` (fails before the fix in `.hooks/plans.py`, `.hooks/plan_parent.py`, `.hooks/plan_waits.py` and `.hooks/agent_hooks.py`)
- [x] Regression: A Ready plan that the branch's creation commit already held, unchanged, counts as mid-build at Stop; once the branch changes it, or on the branch that added it, also when that branch is made again from its pushed copy, it still asks for Complete → `tests/test_stop_waits.py::test_a_ready_plan_inherited_from_the_fork_point_counts_as_mid_build_at_stop` (fails before the fix in `.hooks/plans.py`, `.hooks/plan_parent.py`, `.hooks/plan_waits.py` and `.hooks/agent_hooks.py`)
- [x] Regression: A plan that the branch's creation commit already held, unchanged, is judged at its own stage at Stop, so an inherited Draft plan passes at Draft; the branch's own Draft plan still blocks, also when the branch is made again from its pushed copy → `tests/test_stop_waits.py::test_a_draft_plan_inherited_from_the_fork_point_is_judged_at_draft_at_stop` (fails before the fix in `.hooks/plans.py`, `.hooks/plan_parent.py`, `.hooks/plan_waits.py` and `.hooks/agent_hooks.py`)
- [x] Logic: A Stop that passes today reads no branch history, so that path starts no new git process; the history is read only after the Complete check fails on a plan's stage → `tests/test_stop_waits.py::test_a_stop_that_passes_reads_no_branch_history`
- [x] Logic: A plan that the branch inherited still runs the code checks at Stop, so a failing gate blocks under an inherited Draft or Ready plan → `tests/test_stop_waits.py::test_an_inherited_plan_still_runs_the_code_checks_at_stop`
- [x] Logic: Settled on develop: a recorded session with no changes passes Stop with no check → `tests/test_gate_speed.py::test_stop_with_nothing_changed_loads_no_network_module`
- [x] Regression: A Stop passes with a notice while a check that started after the last edit holds the lock; one that started before the last edit still blocks, at each Stop → `tests/test_stop_waits.py::test_a_stop_passes_while_a_check_that_started_after_the_last_edit_holds_the_lock` (fails before the fix in `.hooks/agent_hooks.py` and `.hooks/process_group.py`)
- [x] Regression: check fails added instruction lines in each refused form, now also a token budget or a countdown, and near misses pass → `tests/test_instruction_text.py::test_forms_fail` and `tests/test_instruction_text.py::test_near_misses_pass` (fails before the fix in `.hooks/rule_files.py`)
- [x] Logic: Settled on develop: gate lines and challenge reviewer runs name their elapsed time and limit → `tests/test_time_signal.py::test_a_challenge_reviewer_run_names_its_limit`
- [x] Logic: Settled on develop: problem add and problem close, and the Stop hook and check show open problems → `tests/test_problems.py::test_the_stop_hook_shows_open_problems_for_each_agent`
- [x] Logic: hook_work on an installed project shows head at or under base for each entry → N/A — a measure; result in Verification

## Baseline + execution

Result: Passed
Evidence: On c6239c58c, before any edit, `uv run pytest -q tests/test_stop_checks.py tests/test_stop_reuse.py tests/test_plan_parent.py tests/test_plan_coverage.py` and the four settled tests of #1133 items 1, 3, 4 and 5: 202 passed in 442 s.
Execution: One builder, this session. All red tests are committed first, then the fixes: the Stop stage of waiting and inherited plans (#962, #999 part 1), the lock notice (#999 part 2), and the token-budget and countdown form (#1133 item 5). Reviews run through `challenge`.

## Risks + recovery

A Stop that passes at a lower stage for a plan that should be Complete. Recovery: pre-push, CI and `ship` still require Complete; only the Stop hook lowers the stage, and only for a plan whose open lines each name an outside issue or PR, or one that the branch took unchanged from its creation commit. A Stop that passes while a running check later fails. Recovery: the notice tells the agent to read that check's exit notice before it claims done, and the next Stop runs the check again. An open line that names the issue it builds, not one it waits on, also counts as waiting. Accepted: the Stop hook reads only the plan text, as the coordinator decided, and pre-push, CI and `ship` still need Complete.

## ux_reference

N/A — Hard Eng internals; no visible UI.

## Verification

Result: Passed
Evidence: Each Regression test failed before its fix commit (efb8b31ea, then 063ce0b7b for the made-again branch, the gate and the no-history cases). Focused runs after the last fixes: `tests/test_stop_waits.py` and `tests/test_instruction_text.py` 160 passed; `tests/test_stop_waits.py` and `tests/test_plan_parent.py` 79 passed; earlier `test_stop_checks`, `test_stop_reuse`, `test_plans`, `test_plan_coverage`, `test_skill_links` 430 passed, and `test_agent_hooks`, `test_debt`, `test_runner` 299 passed after one lock-test repair. ruff, ruff format, pyrefly and Semgrep `performance.yaml` clean on the changed files. `hook_work.py --base origin/develop` at 3fabe245b: pre-push, session and guard each "counts head <= base: yes", CPU inside the control band; the stop entry found nothing to check, so `test_a_stop_that_passes_reads_no_branch_history` and `test_a_draft_parent_whose_steps_go_on_reads_no_branch_history` prove that a passing Stop starts no new git process. `challenge` rounds: 19, 6, 8 and 5 points, each fixed or declined below, then clean at 44e996596.
E2E: N/A — no user journey changes.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI call is added.
Review declined: .hooks/agent_hooks.py:897 .hooks/plan_parent.py:390 .hooks/plans.py:830 tests/test_plan_parent.py:126 a helper that adds a new Ready parent with its first Complete step keeps the inherited plan's Complete refusal :: the Stop then asks for Complete, as develop does today; the second run lowers the stage only when every plan the check picks qualifies
Review declined: .hooks/rule_files.py:306 `the final 2 steps remain manual` fails as a countdown :: the same limit of a text form as the round-four declines; the phrase in a code span passes
Review declined: .hooks/rule_files.py:296 a bullet `- Token budget: 16,000` in an API settings list fails :: a deterministic form cannot tell an API setting from a prompt allocation; the check skips code spans, so write the setting as `Token budget: 16,000`, as the Wording passes row says
Review declined: .hooks/rule_files.py:305 `Once you have 5 messages remaining in the queue` fails :: the same limit of a text form; a count in a code span passes, and four rounds of narrower forms each drew a new near miss
Review declined: .hooks/process_group.py:456 .hooks/agent_hooks.py:433 a tracked folder moved during a check keeps its files' change times :: a folder move while a check runs is rare, and Stop records no pass on this path, so the next Stop, with the lock free, checks the change in full
Review declined: .hooks/process_group.py:458 .hooks/gate_runner.py:262 hard-eng.gates.json:26 a check that makes its report folder moves the root folder's time after a root file is deleted :: the Stop then blocks, as develop does today for every held lock
Review declined: .hooks/process_group.py:450 `git rm --cached` after a check starts leaves the file's change time older than the check :: an index-only change while a check runs is rare, and the next Stop, with the lock free, checks the change in full
Review declined: .hooks/plan_waits.py:82 after a rebase the history step may judge a plan that the check leaves out :: needs a rebase that brings in an unrelated Ready parent plan with a Complete step; the Stop then asks for Complete, as develop does today
Review declined: .hooks/agent_hooks.py:904 .hooks/gate_runner.py:754 a newer lock holder may run a narrower check, such as one language or the Draft stage :: the coordinator accepted any check that started after the last edit ("such a check judges the current code whoever started it"); Stop records no pass on this path, so the next Stop judges the changes in full
Review declined: .hooks/agent_hooks.py:896 .hooks/agent_hooks.py:928 a pass at an inherited plan's stage is reused after a switch to the owning branch :: needs a branch switch at the same commit with the same uncommitted edits in one session; pre-push, CI and `ship` still need Complete
Review declined: .hooks/plan_waits.py:63 a branch made again from a detached HEAD at its own pushed copy counts as inherited :: git records only `HEAD` there; the usual ways to make a branch again (`switch -c x origin/x`, `worktree add -b`, a PR checkout) name the copy and are caught; pre-push, CI and `ship` still need Complete
Review declined: .hooks/plan_waits.py:40 an all-digit colour such as `#123456` on an open line counts as an issue :: such a colour on an open acceptance line is rare, and the line still waits for Complete at pre-push, CI and `ship`; GitLab links now count
Review declined: .hooks/agent_hooks.py:917 .hooks/gate_runner.py:777 .tests/test_stop_waits.py:117 the second check run repeats the quick gates :: it runs only on a Stop that develop refuses, which costs a whole agent turn; a plan-only run needs a new check mode; the inherited tests pass only through the second run
Review declined: .hooks/rule_files.py:294 .hooks/rule_files.py:301 `Keep the response under 500 tokens` and `Keep a budget of 2,000 tokens` pass :: the coordinator decided to "keep the comment rule and output caps"; the form names only budgets and countdowns addressed to the agent (`your token budget`, `Token budget:` at the start of a line, `5 turns left`, `you have 5 turns to finish`), so API settings and setup steps pass

Delivery target: Merge
Delivery: Pending — required remote proof.
Retro: (1) the Stop hook refused "plan is Draft" while the second reader was pending → None, the coordinator starts the reader and the Blockers line names the wait. (2) four review rounds narrowed the budget and countdown text forms, each fix drawing a near miss → None, the forms are now exact phrases and the rest are declined; a text form cannot tell an API setting from a prompt. (3) my #1094 part duplicated PR #1209 → None, the coordinator caught it; the plan rows point to #1209.
