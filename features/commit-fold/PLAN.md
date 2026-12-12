# A fold command joins a branch's commits under the commit limit and keeps its tree

Status: Ready

## Outcome + scope

`python3 .hooks/hard-eng.py fold` joins commits of the checked-out branch, oldest first, until it holds at most `--max` commits over its base (default 79, under the 80-commit warning), so a branch past the 100-commit limit can ship with no hand-written fold script (#1029). A commit that changes no plan file joins the nearest earlier commit that already changed every file it changes; it may move back only over commits that share no file with it and change no plan file, so each file's changes keep their order. A commit that changes a plan file joins only the commit just before it, and only when both change plan files alone. So a plan's rows stay ahead of the tests they name, and a regression test stays ahead of its fix. The new commits are built from the old changes in a separate index; the work tree is not touched. It refuses a merge commit, a detached HEAD and a result whose tree differs from the old head, moves the branch with a `fold:` reflog entry, which keeps earlier review records, and prints the old and new counts and heads. It runs only on request; no hook gains work. The commit-limit messages name the command. Non-goals: rewriting commit IDs in plans (#1029's first comment), since no plan field holds a commit ID (see the Decision below); a plan-first mode that moves commits (#1029's second comment), which stays open; any change for #1098, whose reachable part #1210 already fixed (see the Decision below).
Journeys: N/A — a command-line command with printed output; no user screen.

## Sources + coverage

Sources: hard-eng issues #1029 and #1098 with all their comments, read in full; the coordinator's message of 2026-12-12 and the common builder brief, read in full.
Reviewer: [TODO: second reader result]
Deliverables: None
- #1029 a command brings a branch under the commit limit: In scope — `fold` joins each commit into the earlier commit that owns its files until the branch holds at most `--max` commits
- #1029 the fold proves the tree is the same: In scope — `fold` compares the new head's tree with the old head's tree and refuses a difference without moving the branch
- #1029 the fold prints the old and new counts and the new head: In scope — one line names both counts and both heads
- #1029 the fold keeps the plan order checks: In scope — a plan commit and a code commit never join, so `plan_order` gives the same result before and after
- #1029 plan commit IDs repointed after a fold: Later — user, the coordinator's message of 2026-12-12: "Read each issue and its comments first; build only what is still missing on develop."
- #1029 a plan-first mode that reorders commits: Later — user, the coordinator's message of 2026-12-12: "Read each issue and its comments first; build only what is still missing on develop."
- #1098 shared gates started through a shell or `bunx` get their package install: Later — user, the coordinator's message of 2026-12-12: "build only what is still missing on develop."

## Repository context

Owners: `.hooks/fold.py` (new: `fold`, the join rule, the rebuilt commits and the branch move), `.hooks/deliver.py` (registers `fold`), `.hooks/change_size.py` (`JOIN_COMMITS`, the text that names the command), `pyproject.toml` (`known_first_party`). Read only: `.hooks/plans.py` (`default_branch_point`, `is_plan_path`), `.hooks/challenge.py` (`branch_reflog`, `RESETS`), `.hooks/plan_order.py` (`order_problem`), `.hooks/gate_runner.py` (`main`, which answers `pre-push` before it builds the command parser).
Same cause: N/A — a new command; no existing behavior is wrong.
Single source: `fold.py` owns the join rule; `plans.is_plan_path` decides what a plan file is; `change_size.MAX_PR_COMMITS` and `WARN_PR_COMMITS` set the limits the default `--max` follows.
Decision: #1098 needs no code in this change; #1210 runs each package install whose first word names a tool that a shared gate starts directly, and every setup template's shared gates start their tool directly, so no template reaches the shell or `bunx` form — coordinator, "build only what is still missing on develop.", 2026-12-12
Decision: no plan ID repoint step; plans name tests and files, not commit IDs, and the rows commit is found from history — coordinator, "build only what is still missing on develop.", 2026-12-12
Decision: the fold is built now though the 12 Dec triage set it as Later — coordinator, "#1029 a fold command that joins commits under the 100-commit limit and proves the tree is the same.", 2026-12-12

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's message of 2026-12-12: "Next batch while you wait, on a new branch from origin/develop c6239c58c in a separate checkout, one PR into develop: 1. #1098 shared gates run with no package install when no package reads a change. 2. #1029 a fold command that joins commits under the 100-commit limit and proves the tree is the same."

## Acceptance + steps

- [ ] Logic: a branch of 120 small commits over 10 files folds to at most `--max` commits, keeps the old head's tree and each commit message, and prints both counts and both heads → `tests/test_fold.py::test_a_long_branch_folds_under_the_limit_with_the_same_tree`
- [ ] Logic: a plan commit and a code commit never join, and `plan_order` passes before and after the fold → `tests/test_fold.py::test_a_fold_keeps_plan_commits_apart_from_code_commits`
- [ ] Logic: a merge commit on the branch is refused and the branch does not move → `tests/test_fold.py::test_a_branch_with_a_merge_commit_is_refused`
- [ ] Logic: the fold moves the branch with a `fold:` reflog entry, so the review record of the old head still counts → `tests/test_fold.py::test_a_fold_keeps_the_branch_reflog_and_its_review`
- [ ] Logic: the commit-limit warning and refusal name the fold command → `tests/test_commit_cap.py::test_a_full_check_warns_from_80_commits_and_never_refuses`, `tests/test_ship_commits.py::test_ready_refuses_a_pr_over_the_commit_cap`

## Baseline + execution

Result: Passed
Evidence: On develop c6239c58c with the new test text: `tests/test_commit_cap.py` and `tests/test_ship_commits.py` 29 passed and 2 failed, the two cases that now expect the fold command in the commit-limit text; `tests/test_fold.py` fails to load, as no `fold` module exists.
Execution: One builder, this session; reviews through `challenge`.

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
