# Check code before independent review

Status: Complete

## Outcome + scope

Refuse a new review until code gates pass. A refusal prints every finding of the stage that failed (rules first, then gates) and one rerun command. Keep review scope, findings, screen proof and shipping rules unchanged.
Journeys: N/A — local command with no screen or message journey.

## Sources + coverage

Sources: Issue #1533, read in full (body, no comments).
Reviewer: N/A — one short issue.
Deliverables: None

- #1533 late complexity failure and repeated rounds: In scope — A refusal prints every finding of the stage that failed (rules first, then gates) and one rerun command
- #1533 no weaker checks: In scope — Quick, static and scan gates run together
- #1533 no extra hook work: In scope — Hook entries retain their module and process budgets
- #1533 trace, review scope, helper edits, missed or repeated findings, screen evidence and release size: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md), part A covers late gates only

## Repository context

Owners: `.hooks/challenge_host.py` dispatches both review routes. It is the only changed review input. `.hooks/gate_runner.py` runs the check. `.hooks/reports.py` selects its gates.
Same cause: Searched review entry points in deliver, challenge, challenge_host and ship_actions. #1093 narrowed some review rounds but had no effect on late code failures. Both new host requests and local reviewers need this check.
Single source: Searched gate_schedule, reports and gate_runner. Use the existing quick, static and scan role sets in quick_groups with its install and coverage rules. Use the current request and finished record for HEAD.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous local implementation and commits for #1533 part A. The coordinator owns review and delivery.
Run the combined check at Ready before a new host task or local review, including outside a host session. Reading a pending or completed round starts none. The reviewing session takes and answers an existing task, so neither `--task` nor `--answer` checks code again.

Review declined: .hooks/gate_runner.py:735 A rule failure hides gate findings :: On develop every check runs rules first. Fix the rule and the printed command shows gate findings. Either failure blocks review. Changing that order would affect every hook.

## Acceptance + steps

- [x] Regression: A refusal prints every finding of the stage that failed (rules first, then gates) and one rerun command. The command starts no reviewer, opens no task and writes no review record. After repair that command passes and review starts. Fix `.hooks/challenge_host.py`, `.hooks/gate_runner.py` and `.hooks/reports.py` → `tests/test_challenge_host.py::test_code_gates_before_review`.
- [x] Without the default branch, both routes and the printed rerun check the resolved explicit base → `tests/test_challenge_host.py::test_code_gates_use_the_explicit_base_without_a_default_branch`.
- [x] A passing gate that changes a tracked file or creates an unignored file leaves no host request. Commit the file to proceed → `tests/test_challenge_host.py::test_host_reports_files_written_by_passing_gates`.
- [x] Local review protects tracked edits before gates and allows untracked files → `tests/test_challenge_host.py::test_local_refuses_tracked_edits_before_gates_can_overwrite_them`.
- [x] Quick, static and scan gates run together even with CI checks, without suites or measured coverage. A Ready plan suffices → `tests/test_challenge_host.py::test_code_gates_before_review`.
- [x] Reading a running or finished round and taking or answering a task start no gate → `tests/test_challenge_host.py::test_code_gates_before_review`.
- [x] Hook entries retain their module and process budgets → `tests/test_gate_speed.py::test_stop_after_a_source_edit_starts_few_git_processes`, `tests/test_gate_speed.py::test_the_session_start_modules_compile_no_more_patterns_at_import`, `tests/test_pre_push_challenge_and_speed.py::test_enforce_push_challenge_excludes_refs_and_empty_remote_with_zero_git_calls`, `tests/test_worktree_guards.py::test_a_sibling_command_does_not_load_its_hook`.
- [x] Hook timing → N/A — the coordinator measured all five entries with `hook_work.py` at `b0938258b`. Each gave counts head <= base: yes and CPU inside the control band: yes. The later fix changed function bodies of `.hooks/challenge_host.py` only. The Stop hook loads that module only for a marked reviewer, and its module set is equal on develop, `b0938258b` and the head. Session start, pre-push and the command guard do not load it.
- [x] Independent review → N/A — the coordinator ran `challenge`. Round 1 gave 4 required points: 3 were fixed with a failing test first and 1 is declined above. Round 2, a new session, was clean at `5068390d6`.
- [x] Complete → N/A — the coordinator verified the integrated change and closed the plan.

## Baseline + execution

Result: Passed
Evidence: `check --plan-stage Draft` reused [passing checks](https://github.com/sgaabdu4/hard-eng/actions/runs/50488513111) on develop 4c1d78ca1. Both secret scans passed.
Execution: One builder. First reproduce the refusal gap with stand-in reviewers, then run focused tests, regression replay, order, quick and rest checks.

## Risks + recovery

Keep the existing refusal of tracked edits. If HEAD moves during a check, run the command again on the new commit.

## ux_reference

N/A — command output only.

## Verification

Result: Passed
Evidence: 434 focused tests passed at `5068390d6`, including the CLI cases that failed before each fix. The 22 gates of the rest shard, the five static gates and the seven quick gates passed there. The hot path scan and 12 performance rules found no issue in the three changed hook files.
Retro: Late complexity failure → `tests/test_challenge_host.py::test_code_gates_before_review`. Fixture setup errors → use distinct gate commands, the shipped model file and real scan gates. Review-only fixtures use a passing check. Type and file size findings → existing type and file length gates.
E2E: N/A — no application journey. Tests drive the command with local fixtures.
Real service: N/A — no change to an outside call. Tests use stand-in reviewers.
AI calls: N/A — no new model call.
Delivery target: Merge
Delivery: Pending — coordinator owns remote checks and merge.
