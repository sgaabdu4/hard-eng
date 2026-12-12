# Shared gates started through a shell get their install, and a fold command joins commits under the limit

Status: Ready

## Outcome + scope

(1) When no package reads a change and the full shared group runs, a shared gate that starts a package tool through `sh -c` or `bash -c` (the script's first word), `bunx` or `bun x` (the `bun` tool) gets the install gate whose first word names that tool, as a shared gate that starts the tool directly already does since #1210 (#1098). An install gate that itself starts through a shell, such as `pod install`, still matches nothing. (2) `python3 .hooks/hard-eng.py fold [--base <ref>] [--max <n>]` joins commits of the checked-out branch, oldest first, until it holds at most `--max` commits over the merge base with `--base` (default: the branch point that the commit count uses; default `--max` 79, under the 80-commit warning), so a branch past the 100-commit limit can ship with no hand-written fold script (#1029). A commit that changes no plan file joins the nearest earlier commit that already changed every file it changes; it may move back only over commits that share no file with it and change no plan file, no test file and no file a plan's Regression row names, so each file's changes keep their order and a fix never moves ahead of its failing test. A commit that changes a plan file joins only the commit just before it, and only when both change plan files alone. After the fold, `fold` runs the branch history rules that the full check runs (`change_size._history`: plan order with regression first, hotfix and parent progress); when a rule that passed on the old head fails on the new one, it moves the branch back and refuses. The new commits are built from the old changes in a separate index; the work tree is not touched. Each new commit keeps the first joined commit's author, and its message is the joined commits' messages in order. It refuses a merge commit, a detached HEAD and a result whose tree differs from the old head, and leaves the branch where it was. When the join rule cannot bring the branch to `--max`, it prints the count it can reach and the way out (a PR of the oldest finished commits), exits 1 and leaves the branch where it was. It moves the branch with a `fold:` reflog entry, not a reset entry, so earlier review records and `look` pictures of the old head still count, and prints the old and new counts and heads. It runs only on request; `pre-push`, `session` and `stop` answer before the command parser is built, so no hook gains work. The commit-limit warning and refusal name the command. Non-goals: rewriting commit IDs in plans (#1029's first comment); a plan-first mode that moves commits (#1029's second comment). Both are Later rows below.
Journeys: N/A — a command-line command with printed output; no user screen.

## Sources + coverage

Sources: hard-eng issues #1029 and #1098 with all their comments, read in full; the coordinator's messages of 2026-12-12 and the common builder brief, read in full.
Reviewer: A second reader read only the issues, the coordinator's messages and this plan at 3d02ab389. It found 9 gaps. Repaired: the Later rows take the ADR 0003 form; #1098 is built for hand-added shell, `bunx` and `bun x` shared gates, with an In scope row and a new Decision (5 templates, Swift has no shared list); the join method is a row with its reason, plus a line for a branch the fold cannot bring under `--max`; `--base` is built; lines for a forced tree difference and for `look` keeping the old head's pictures; rows for joined messages, no hook work, the warning text and the 12 Dec triage override; the plan-first row names the order fault message; Execution and Verification name the update-code boundary, failing tests first, Complete against origin/develop, a clean review and hook work. Declined: none.
Deliverables: None
- #1098 a shared gate with no package selected gets the install of the package tool it runs: In scope — a shared gate that starts a package tool through `sh -c`, `bash -c`, `bunx` or `bun x` runs after that package's install
- #1029 a command brings a branch under the commit limit: In scope — a branch of 120 small commits over 10 files folds to at most `--max` commits
- #1029 the join method keeps the history checks: In scope — a fix commit that shares no file with the test commit before it never moves ahead of that test
- #1029 the fold proves the tree is the same: In scope — a fold whose new tree differs from the old head's is refused and the branch does not move
- #1029 the fold prints the old and new counts and the new head: In scope — prints both counts and both heads
- #1029 commit messages stay: In scope — keeps the old head's tree and each commit message
- #1029 the fold runs only on request, so no hook gets slower: In scope — `fold` runs only on request: `pre-push`, `session` and `stop` answer before the command parser is built, so no hook gains work
- #1029 the 80-commit warning and the 101-commit refusal name the fold: In scope — the commit-limit warning and refusal name the fold command
- #1029 the 12 Dec triage set the fold as Later: In scope — a branch of 120 small commits over 10 files folds to at most `--max` commits
- #1029 plan commit IDs repointed after a fold: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12); plans name tests and files, not commit IDs, and the check finds the rows commit from history, so a fold leaves no ID to repoint
- #1029 a plan-first mode that reorders commits, and the order fault message that names it: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12); moving commits ahead of others is a second rewrite with its own order proofs, and this change keeps to joins that leave each file's order as it was

## Repository context

Owners: `.hooks/dependency_graph.py` (`shared_for`, the tool each shared gate starts), `.hooks/fold.py` (new: `fold`, the join rule, the rebuilt commits, the history guard and the branch move), `.hooks/gate_runner.py` (routes `fold` and its `--base` and `--max` to `fold.fold_command` before the command parser is built, as it routes `problem`), `.hooks/change_size.py` (`JOIN_COMMITS`, the text that names the command), `pyproject.toml` (`known_first_party`). Read only: `.hooks/plans.py` (`default_branch_point`, `is_plan_path`, `_is_test`), `.hooks/challenge.py` (`branch_reflog`, `RESETS`), `.hooks/look_branch.py` (`branch_heads`), `.hooks/plan_order.py` (`order_problem`, `_judged`), `.hooks/change_size.py` (`_history`), `.hooks/gate_runner.py` (`main`, which answers `pre-push` before it builds the command parser). Out of bounds: the update code (`update.py`, `update_pr.py`, `stale_updates.py` and their helpers), which another builder owns.
Same cause: `shared_for` matches an install gate only to the first word of each shared gate's command, so a shared gate that starts `uv`, `flutter` or `bun` through `sh -c`, `bash -c` or `bunx` names `sh`, `bash` or `bunx`, which no install gate starts with, and runs on a clean checkout with no install (#1098).
Single source: `dependency_graph.shared_for` owns the tool each shared gate starts; `fold.py` owns the join rule; `plans.is_plan_path` and `plans._is_test` decide what a plan file and a test file are; `change_size._history` names the history rules the full check runs; `change_size.MAX_PR_COMMITS` and `WARN_PR_COMMITS` set the limits the default `--max` follows.
Decision: #1098 is built in this change: the setup templates (5, and the Swift one has no shared list) start every shared gate's tool directly, which #1210 covers, while a hand-added shared gate, as in #1098 itself, may start a package tool through `sh -c`, `bash -c`, `bunx` or `bun x`; the PR closes #1098 — coordinator, "Decision: build it in this PR: read the tool word after `sh -c` / `bash -c` / `bunx` / `bun x` and match it the same way.", 2026-12-12
Decision: no plan ID repoint step; plans name tests and files, not commit IDs, and the rows commit is found from history — coordinator, "build only what is still missing on develop.", 2026-12-12
Decision: the fold never moves a commit past a test commit or a commit a Regression row names, and it refuses a fold that breaks a history rule that passed — coordinator, "Never move a commit past a commit that adds or changes a test file, or past a commit a plan's Regression row names." and "refuse the fold, leaving the branch as it was, if any rule that passed before now fails.", 2026-12-12
Review: the first review at 91fc99786 found 8 points, all repaired. A Rust test that lives in the file it fixes could join its fix, and the history check skips that case, so a file a Regression row names now never joins and is never passed. Regression rows came only from plans the branch changes, so they now come from every plan. Git quoted non-ASCII paths, so the fold reads paths with `core.quotePath` off. The `features/` prefix was a second plan-file rule, so `is_plan_path` and `is_plan_capture` decide. A `sh -c` script's first word is now read with shell quoting and comments. The 80-commit warning now names `fold`. The `fold` subparser was built in every `check` that pre-push starts, so `fold` is routed before the parser. Unused defaults went.
Decision: the join method moves a commit back to the earlier commit that already changed all its files, only over commits that share no file with it and change no plan file, no test file and no Regression-row file, and plan commits join only plan commits next to them; the issue's own case, 120 commits over 10 files in turn, has no two neighbour commits on one file, so neighbour joins alone fold nothing, while a free move can put a fix ahead of its failing test or a test ahead of its plan — coordinator, "Record the join method of your current design (move back to the earlier commit that changed all its files, plus my two guards from the last message) as a row with its reason", 2026-12-12
Decision: the fold is built now though the 12 Dec triage set it as Later — coordinator, "#1029 a fold command that joins commits under the 100-commit limit and proves the tree is the same.", 2026-12-12

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's message of 2026-12-12: "Next batch while you wait, on a new branch from origin/develop c6239c58c in a separate checkout, one PR into develop: 1. #1098 shared gates run with no package install when no package reads a change. 2. #1029 a fold command that joins commits under the 100-commit limit and proves the tree is the same."

## Acceptance + steps

- [ ] Logic: a branch of 120 small commits over 10 files folds to at most `--max` commits, keeps the old head's tree and each commit message, and prints both counts and both heads → `tests/test_fold.py::test_a_long_branch_folds_under_the_limit_with_the_same_tree`
- [ ] Regression: with no package selected, a shared gate that starts a package tool through `sh -c`, `bash -c`, `bunx` or `bun x` runs after that package's install, also when the script's first word is quoted or follows a comment, and an install that starts through a shell still matches nothing; develop already runs it for a shared gate that starts the tool directly → `tests/test_affected_selection.py::test_a_shared_gate_started_through_a_launcher_runs_after_its_install`, `tests/test_affected_selection.py::test_shared_checks_with_no_package_selected_run_each_package_install`, fixing `.hooks/dependency_graph.py`
- [ ] Logic: a test commit never moves back over a plan commit, plan commits join only each other, and `plan_order` passes before and after the fold → `tests/test_fold.py::test_a_fold_keeps_plan_commits_apart_from_code_commits`
- [ ] Logic: when the join rule cannot reach `--max`, the fold prints the count it can reach and the way out, exits 1 and leaves the branch where it was → `tests/test_fold.py::test_a_fold_that_cannot_reach_the_limit_leaves_the_branch`
- [ ] Logic: a fold whose new tree differs from the old head's is refused and the branch does not move → `tests/test_fold.py::test_a_different_tree_is_refused`
- [ ] Logic: the command line takes `--base` and `--max`, and folds over the merge base with that ref → `tests/test_fold.py::test_the_command_line_takes_a_base_and_a_max`
- [ ] Logic: after a fold, `look` still counts the old head as a head of the branch, so its pictures carry → `tests/test_fold.py::test_a_fold_keeps_the_old_head_for_look`
- [ ] Logic: a fix commit that shares no file with the test commit before it never moves ahead of that test → `tests/test_fold.py::test_a_fix_never_moves_ahead_of_its_test_commit`
- [ ] Logic: a commit that changes a file a Regression row names, in a plan the branch changes or one already on the base, is never joined and never passed, also when the test lives in the file it fixes → `tests/test_fold.py::test_a_regression_row_file_never_joins_or_lets_a_commit_pass`
- [ ] Logic: only plan files and their pictures, read from Git's unquoted paths, count as plan commits → `tests/test_fold.py::test_only_plan_files_and_their_pictures_count_as_plan_commits`
- [ ] Logic: a fold after which a history rule that passed now fails is refused, and the branch stays at the old head → `tests/test_fold.py::test_a_fold_that_breaks_a_passing_history_rule_is_refused`
- [ ] Logic: a merge commit on the branch is refused and the branch does not move → `tests/test_fold.py::test_a_branch_with_a_merge_commit_is_refused`
- [ ] Logic: the fold moves the branch with a `fold:` reflog entry, so the review record of the old head still counts → `tests/test_fold.py::test_a_fold_keeps_the_branch_reflog_and_its_review`
- [ ] Logic: `fold` runs only on request: `pre-push`, `session` and `stop` answer before the command parser is built, so no hook gains work → N/A — counted, not a test: `hook_work.py --base origin/develop`; result in Verification
- [ ] Logic: the commit-limit warning and refusal name the fold command → `tests/test_commit_cap.py::test_a_full_check_warns_from_80_commits_and_never_refuses`, `tests/test_ship_commits.py::test_ready_refuses_a_pr_over_the_commit_cap`

## Baseline + execution

Result: Passed
Evidence: On develop c6239c58c with the new test text: `tests/test_commit_cap.py` and `tests/test_ship_commits.py` 29 passed and 2 failed, the two cases that now expect the fold command in the commit-limit text; `tests/test_fold.py` fails to load, as no `fold` module exists; `tests/test_affected_selection.py` 72 passed and 4 failed: the `sh -c`, `bash -c` and `bunx` launcher cases and the shell `flutter analyze` case of the install test get no install, while `bun x` already passes, as its first word is `bun`.
Execution: One builder, this session, in its own checkout; it stays out of the update code. Each change starts with its failing test. At the end: focused tests, ruff, ruff format, pyrefly and Semgrep `performance.yaml` on the changed hooks; then, together, `challenge --local` until the review is clean, `check --base origin/develop --plan-stage Complete`, and `hook_work.py --base origin/develop`, where each hook must read "counts head <= base: yes".

## Risks + recovery

A fold rewrites the branch history. Recovery: the printed old head restores it with `git update-ref`, and the branch reflog keeps it.

## ux_reference

N/A — no visible UI.

## Verification

Result: Pending
Evidence: Pending
Retro: Pending
E2E: N/A — no user journey changes.
Real service: N/A — the command calls no outside service.
AI calls: N/A — no AI call.

Delivery target: Merge
Delivery: Pending — required remote proof.
