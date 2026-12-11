# A release from the base branch into the default branch finishes through ship

Status: Complete

## Outcome + scope

In a project whose base branch differs from its default branch, the release PR finishes through `ship`. The ruleset command that the merge stage prints passes Hard Eng's command guard. The generated workflow runs on a push to the default branch as well as the base branch, so the delivered stage finds the `hard-eng` run of the release merge. An update adds the default branch to an installed generated trigger. Non-goals: editing an existing ruleset, and projects whose default branch is the base branch.

## Sources + coverage

Sources: hard-eng issue #1134 (no comments), read in full
Reviewer: N/A — one source.
Deliverables: None

- Print a ruleset command that the guard accepts: In scope — The printed ruleset command passes the command guard
- Use `-f` and `-F` fields instead of `--input -`: Proposal — keep `--input -`, since gh's nested field form splits a list of check objects into separate rules and cannot hold more than one required check; the guard reads the REST endpoint in the open instead; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- When an existing ruleset already requires the checks on another branch, print the command that adds this branch to it: Proposal — print a new ruleset for the default branch, which gives the same result with no read of the old one; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- Add a test that passes each printed command through `merge_guard`: In scope — The printed ruleset command passes the command guard
- Setup writes both branches in the push trigger when the default branch differs: In scope — Setup and update add the default branch to the push trigger
- An update adds the missing branch to an installed generated trigger block: In scope — Setup and update add the default branch to the push trigger
- The push run on the default branch reuses the release PR's checks, since the workflow's merged-PR path already proves a base push by its PR and Hard Eng's own release pushes to main pass through it: In scope — Setup and update add the default branch to the push trigger
- The delivered stage passes for a release once that push run passes: In scope — Setup and update add the default branch to the push trigger
- The release route must not skip the delivered wait, which is unchanged and now finds a run: In scope — Setup and update add the default branch to the push trigger

## Repository context

Owners: `merge_guard.gh_problem` refuses a `gh api` call whose body it cannot read; `review_bypass._ruleset_command` prints the ruleset fix; `ci_setup.workflow_triggers` writes the push branches; `adapt_ci` migrates an installed workflow.
Same cause: `workflow_triggers` keeps only the base branch, from the comment "Only this source repository releases from develop", which no longer holds.
Single source: `plans.origin_default` reads `refs/remotes/origin/HEAD`; `debt_change` now uses it instead of its own copy.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the owner's standing goal of 10 Dec: fix the open faults; a release must finish through ship.

## Acceptance + steps

- [x] The printed ruleset command passes the command guard → `tests/test_release_push_trigger.py::test_the_printed_ruleset_command_passes_the_command_guard`: failed before the fix, passes after it.
- [x] A body for GraphQL or a merge endpoint is still refused → `tests/test_release_push_trigger.py::test_a_hidden_body_for_graphql_or_a_merge_endpoint_is_refused`: passes, with the endpoint before or after `--input`.
- [x] Setup and update add the default branch to the push trigger → `tests/test_release_push_trigger.py::test_setup_and_update_add_the_default_branch_to_the_push_trigger`: failed before the fix, passes after it; `tests/test_ci_setup.py::test_generated_triggers_migrate_with_customizations` keeps a project note and leaves a custom trigger alone.

## Baseline + execution

Result: Passed
Evidence: 2026-12-11, origin/develop fce86eb42: release PR 1155 passed all its CI checks, and the Complete check passed on its branch.
Execution: The task owner, this session.

## Risks + recovery

A clone with no `refs/remotes/origin/HEAD` keeps only the base branch, as now. The trigger migration of September 2026 (`branches-ignore: feature/**`) is removed from the touched function: none of the 34 projects in the real-projects set holds that form, and a project that still did would keep running CI on more branches, not fail. A push to the default branch starts one more workflow run, which the merged-PR path ends early when the release PR proved the same tree. Undo: revert the commits.

## ux_reference

N/A — no visible UI; a guard verdict and a workflow trigger.

## Verification

Result: Passed
Evidence: 2026-12-11, head dfb33708b: `tests/test_release_push_trigger.py`, `tests/test_key_literals.py`, `tests/test_ci_setup.py` and the two other test files that name the command guard or the secret text rules: 338 passed. The 46 setup, adopt and update test files: 1,706 passed after the September trigger setup left `tests/test_updates.py`.
E2E: N/A — a guard verdict and a generated file, proved by tests of the guard and of setup on a real Git repository.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: no repeat failure; a client release could not finish through ship.
Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to develop.
