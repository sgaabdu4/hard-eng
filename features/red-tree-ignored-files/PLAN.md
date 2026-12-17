# Ignored files that a pre-fix run needs, in every language

Status: Draft

## Outcome + scope

The pre-fix tree of a regression test gets each ignored file that its test run needs, in each language of `prepare_deps`, or runs the project's own code generation when a copy cannot match the pre-fix source. Non-goals: committed generated code, and the `#1474` hotfix scope (`features/dart-red-tree/PLAN.md`).
Journeys: N/A — Hard Eng has no app screens.

## Sources + coverage

Sources: features/dart-red-tree/PLAN.md; [Issue #1474](https://github.com/sgaabdu4/hard-eng/issues/1474)
Reviewer: Pending — one second reader when this plan is built
Deliverables: None

- The hotfix's `Same cause:` line, a part whose own source the fix changes: In scope — the tree runs the project's code generation for that package when a needed part's source differs
- The hotfix's `Same cause:` line, ignored Dart files that no generator writes: In scope — the tree gets each ignored Dart file that a tracked Dart file imports, as `link_local_files` gives a new task worktree
- The hotfix's `Same cause:` line, the other languages: In scope — each of Python, JavaScript and Swift gets its ignored generated sources, or the refusal names them

## Repository context

Owners: `.hooks/regression_red.py` (`prepare_deps`); `.hooks/ship_actions.py` (`link_local_files`, `written_by_generator`).
Same cause: features/dart-red-tree/PLAN.md

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
Hosts: the full check runs in every host and in CI.

## Acceptance + steps

- [ ] A part whose source the fix changes is made by the project's code generation in the tree → `tests/test_regression_red_dart_tree.py`, in `.hooks/regression_red.py`
- [ ] An ignored Dart file that a tracked Dart file imports is copied into the tree → `tests/test_regression_red_dart_tree.py`, in `.hooks/regression_red.py`
- [ ] Python, JavaScript and Swift ignored generated sources reach the tree, or the refusal names them → `tests/test_regression_red.py`, in `.hooks/regression_red.py`

## Baseline + execution

Result: Pending
Evidence: Pending — recorded when this plan is built
Execution: one builder after the #1474 hotfix merges; the coordinator picks a hotfix or a develop PR

## Risks + recovery

- Code generation in each pre-fix tree adds seconds to the full check of a bug fix branch. Recovery: run it only when a needed part's source differs.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending — the build records it
E2E: N/A — full check logic.
Real service: N/A — the proof reads local files and calls no service.
AI calls: N/A — no AI or paid-media call.
Retro: Pending — the build runs it
