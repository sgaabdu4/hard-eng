# Small faults from #948: noisy submodule updates, ship text on another checkout, silent needs labels

Status: Complete

## Outcome + scope

Issue #948 names four faults. Each was checked on develop `6e3f195a8` before any change.
1. A plan's `Controls:` line can name a part or mockup that Git ignores: the local check passes, because the file is on disk, and pre-push refuses it, because its clean snapshot holds only committed files. This stays open (see Sources): pre-push already keeps the bad state off the remote, and each fix tried added work on the hook path or a second plan selection.
2. The scaffold check printed each `git submodule update` line of the two source trees. Both updates now run with `--quiet`, so only the check's result and real errors print.
3. Ship from a detached HEAD said only "git query failed"; from another branch it said "local task branch or HEAD does not match PR". Both now say `git switch <PR branch>`; a stale local head says to pull or push. GitHub and GitLab share the one check.
4. The Trello `comment` and `move` commands skipped a needs label that the board lacks with no message. The label is now looked up before any write, and a missing one fails with its name. List names with brackets already match exactly on develop when `trello.json` sets `lists`, so that half is not changed.
Journeys: N/A — no product user journey; these are agent tool commands and gates.

## Sources + coverage

Sources: issue #948 (no comments), read in full
Reviewer: N/A — one short issue of four items, read in full
Deliverables: None
Review declined: tests/test_adoption.py:854 the added check that each tree's skill submodule sits at the commit that tree pins repeats what the revision contents already show :: the coordinator asked for this proof by state when CI showed the old assert read git's progress text; it costs two git calls in one test
Review declined: .hooks/shipping.py:935 .hooks/gitlab_ship.py:705 ship ready reads the local plan before it checks the checkout, so a stale checkout with a Ready plan or a branch without the plan gets a plan error, not the switch or pull hint :: the delivery-target refusal runs before any network call on purpose (`tests/test_shipping.py::test_configured_delivery_checks_refuse_merge_target` asserts no GitHub call); a missing plan already says to check out the PR's head branch, and the issue's case, a release PR with no plan from a detached HEAD, now names the branch

- Issue #948 item 1, a gitignored Controls path is refused locally too: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator's task allows Refs if an item stays open. Three review rounds refused each placement: a check in the Controls judge starts one Git process for each entry on the Stop path, which AGENTS.override.md forbids; a separate full-check pass picks other plans than the validator, re-reads look records and can block a version-only bump; passing the validator's plan list to a full-only pass needs new stored state. Pre-push already refuses the ignored path, so no bad state reaches the remote; the red test and fix were removed from this branch
- Issue #948 item 2, the Stop hook prints only the scaffold check's result: In scope — A submodule update that works prints nothing
- Issue #948 item 2, the skill submodules are cloned twice: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator's task allows Refs if an item stays open. One check run fetches each source pair once (`source_trees.shared`), and the previous tree takes its skill submodules from the first tree when the pins match; a second fetch for a second base point was not proven or ruled out without a real update branch, so the PR says Refs
- Issue #948 item 3, ship on a detached HEAD names the fix: In scope — Ship from a detached HEAD or another branch names the branch to check out
- Issue #948 item 4, a missing label is a failure with the label name: In scope — A needs label missing from the board fails with its name before any write
- Issue #948 item 4, list names with brackets match exactly: In scope — A configured list name with brackets matches exactly

## Repository context

Owners: `.hooks/submodules.py` (`update_submodules`) and `.hooks/update.py` (`fetch_sources`); `.hooks/shipping.py` (`require_checkout`, `_root_and_branch`) and `.hooks/gitlab_ship.py`; `.agents/skills/trello-coordinator/scripts/trello_board/commands.py` (`asked_people`, `ask_people`, `add_needs`).
Same cause: three separate escaped faults on develop: submodule updates printed git's progress lines; ship re-raised a bare git error and one joined message; the Trello needs label lookup skipped a missing label after the comment was already posted.
Single source: `shipping.require_checkout` is the one open-and-checkout check for GitHub and GitLab.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's task: "Before building each item, check that it still happens on develop; for one that no longer happens, say so with the proof and skip it. Failing test first for each real one. Smallest fix, no new mode or option."

## Acceptance + steps

- [x] A submodule update that works prints nothing → `tests/test_submodules.py::test_a_submodule_update_that_works_prints_nothing`
- [x] Ship from a detached HEAD or another branch names the branch to check out → `tests/test_shipping.py::test_ready_from_another_checkout_names_the_branch_to_check_out`, `tests/test_gitlab_ship.py::test_gitlab_ship_from_a_detached_head_names_the_branch_to_check_out`
- [x] A needs label missing from the board fails with its name before any write → `tests/test_trello_coordinator.py::test_a_needs_label_missing_from_the_board_fails_before_any_write`
- [x] A configured list name with brackets matches exactly → N/A — already true on develop `6e3f195a8`: a throwaway test with lists "Doing [Dev]" and "Testing (Staging)" moved two cards to the right list ids; no change, see Evidence
- [x] Regression: a submodule update prints git's lines; `tests/test_submodules.py::test_a_submodule_update_that_works_prints_nothing` fails before the fix in `.hooks/submodules.py` and passes after it
- [x] Regression: ship from another checkout gives no fix; `tests/test_shipping.py::test_ready_from_another_checkout_names_the_branch_to_check_out` fails before the fix in `.hooks/shipping.py` and `.hooks/gitlab_ship.py` and passes after it
- [x] Regression: a missing needs label is skipped silently; `tests/test_trello_coordinator.py::test_a_needs_label_missing_from_the_board_fails_before_any_write` fails before the fix in `.agents/skills/trello-coordinator/scripts/trello_board/commands.py` and passes after it

Estimated commits: 5 (the plan, the red tests, three fixes).

## Baseline + execution

Result: Passed
Evidence: Base develop `6e3f195a8`. On the code before each fix, every new test fails for the stated reason (scratch logs): item 2, both cases print "Submodule path ... checked out" lines (`red-2.log`); item 3, the detached case says "git query failed" and the branch case says "local task branch or HEAD does not match PR" (`red-3.log`), and the GitLab detached case says "git query failed" (`red-1b-gitlab.log`); item 4, both the comment and the testing move exit 0 with no label added (`red-4.log`). Item 4's bracket half: with `lists` set, "Doing [Dev]" and "Testing (Staging)" moved cards to `l-doing` and `l-testing` (`proof-4a.log`); with no `lists`, the guess refuses "Testing (Staging)" with "The board has no list for testing; ... or set lists in trello.json", which `references/commands.md` documents (`proof-4a-nolists.log`).
Execution: the task owner builds it alone; a red test commit, then one commit per fix; focused tests, static checks, `hook_work.py`, `challenge --local` and the Complete check run at the end.

## Risks + recovery

A Trello comment that asks a person whose needs label is missing now fails before posting. Recovery: revert the matching fix commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: With all fixes: `tests/test_shipping.py` and `tests/test_gitlab_ship.py`, 72 passed; `tests/test_submodules.py`, `tests/test_source_trees.py` and `tests/test_update_proof.py`, 72 passed; `tests/test_trello_board.py`, `tests/test_trello_coordinator.py` and the other Trello files passed in the review-round runs (661 and 244 passed, with the plan and stage files). The added check that a comment asking nobody reads no board members fails on the code before that fix (`red-4b.log`). ruff, ruff format, the complexity limits and pyrefly (0 diagnostics) pass on the changed files; Semgrep `performance.yaml` on the changed hook files: 0 findings. The closing review, hook work and the Complete check run on the head of this plan; their results are in the PR.
E2E: N/A — Hard Eng commands with no user journey; the tests run the real ship, plan and Trello command code on fixture repositories and a fake board.
Real service: N/A — the change adds no Trello call: the labels read that ran after the post now runs before it, and the new refusal makes no call.
AI calls: N/A — the change adds no AI call.
Retro: (1) Escaped bug on develop, submodule updates printed git's progress lines into the Stop hook → `tests/test_submodules.py::test_a_submodule_update_that_works_prints_nothing`. (2) Escaped bug on develop, ship from another checkout gave no fix → `tests/test_shipping.py::test_ready_from_another_checkout_names_the_branch_to_check_out`. (3) Escaped bug on develop, a missing needs label was skipped silently → `tests/test_trello_coordinator.py::test_a_needs_label_missing_from_the_board_fails_before_any_write`.

Delivery target: Merge
Delivery: Pending — required remote proof.
