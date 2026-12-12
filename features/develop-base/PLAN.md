# Every project that releases ships through develop

Status: Draft

## Outcome + scope

The develop flow of the hosting rule applies to every project that deploys to production or releases to an app store, not only to a project with `trello.json`: task PRs and Hard Eng update PRs merge into `develop`, and only the release merge into `main` (or a hotfix) deploys to production (#1204). `check` fails a production deploy job that a push to another branch than the release branch starts (the `CI production deploy` finding), and, once the #1192 deploy signals reach develop, a project with a production deploy whose `shipping.base` is its default branch, with the steps to move to `develop`. Non-goals: store signals outside CI job environments (the hosted-sources plan owns them), a generated PR check on `main`, PRs in other projects.
Journeys: N/A — Hard Eng has no app screens.

## Sources + coverage

Sources: issue #1204, read in full; the coordinator's brief for this builder in this session (order of work, check 1 waits for the join, no PRs in other projects), read in full; `~/hard-eng-wt/builder-brief-common-1212.md`, read in full
Reviewer: Pending — the coordinator starts the second reader and forwards its list
Deliverables: None

- #1204 Rule 1, `shipping.base` = `develop` for every project that deploys to production or releases to a store: In scope — Logic: the hosting rule's release flow applies to every such project
- #1204 Rule 2, `main` moves only through a release PR from `develop`: In scope — Logic: the hosting rule's release flow applies to every such project
- #1204 Rule 3, a PR check on `main` fails a head other than `develop`, with the hotfix route as its one exception: In scope — Logic: the hosting rule's release flow applies to every such project
- #1204 Rule 4, a release config outside the repo cannot be checked, so the project keeps it in the repo: In scope — Logic: the hosting rule's release flow applies to every such project
- #1204 Check 2, a production deploy or store release job that a push to another branch starts fails: In scope — Regression row below; store release jobs outside CI job environments wait for the hosted-sources plan
- #1204 Check 3, `update-pr` targets `shipping.base`: In scope — Logic: `update-pr` opens its PR into the shipping base that the default branch's gates file names
- #1204 Check 1, a production signal with `shipping.base` on the default branch fails with the move steps: In scope — Logic: a project with a production deploy job whose shipping base is its default branch fails with the move steps
- Brief, installed projects get a way out, no PRs in other projects: In scope — Logic: the failure message gives each step

## Repository context

Owners: `.agents/skills/he/references/integrations.md` (Hosting bullets); `.hooks/release_deploys.py` (new: the release-branch reader); `.hooks/whole_project.py` (`workflow_kinds`); `.hooks/debt.py` (`NEVER_RULES`); `.hooks/update_runner.py` (`update_base`, unchanged); `tests/agent_checks.py` (`judge_hosted_plan`).
Same cause: the trello-only condition sits on three Hosting lines of `integrations.md` (the deploy, release-flow and production-run lines); all three change together.
Single source: after the join, `env_config.deploy_environments` and the job reader in `release_deploys.py` read job environments one way; the join step merges them into one reader. Both read by indent, as the CI gate job has no YAML library.

## Decisions + authorization

Blockers: Check 1 needs `env_config.deploy_environments` from the #1192 hotfix, which reaches develop only after the hotfix merges and `main` joins `develop`; the coordinator says when.
Handoff: Clarification
Authority: Autonomous — the coordinator's brief in this session: build #1204 on `fix/develop-base`, plan first, failing test first, one PR into develop; do not merge or watch.

Decision: the new finding is never recorded as old debt, as the #1192 deploy finding is not: a production deploy from a work branch is the harm the owner named, and a debt record would leave it live for 10 PRs.
Decision: a job condition that the check cannot read passes; only no condition, or one that names only other branches, fails. A false finding blocks an installed project.
Decision: a staging-only app keeps the base-branch flow; the move to `develop` comes with its first production job.
Decision: the release branch is the remote's default branch (`forge.release_branch`), else `main`.
Decision: no `HE-` ID: `requirements.md` had 39 bytes left of the 36,000 that Codex reads, so the finding uses a plain header, as `CI secret upload` and `CI mise token` do.
Decision: a condition the reader cannot see passes: a GitLab job with `extends` or a pipeline with `workflow` rules, and a GitHub job whose needed job has an `if`.

## Acceptance + steps

- [x] Regression: a production deploy job that a push to `develop` starts → `.hooks/release_deploys.py` → `tests/test_release_deploys.py` fails before the change: `check` reads no deploy trigger
- [x] Logic: a production deploy job that a push to another branch than the release branch starts fails → `tests/test_release_deploys.py::test_a_production_job_that_another_branch_starts_fails`
- [x] Logic: the release flow's own layout passes: one workflow on pushes to `main` and `develop`, the production job gated on `refs/heads/main` → `tests/test_release_deploys.py::test_the_release_flow_workflow_passes_with_staging_on_develop`
- [x] Logic: a push trigger with no branch filter, or a pull request trigger, reaches other branches → `tests/test_release_deploys.py::test_a_production_job_that_another_branch_starts_fails`
- [x] Logic: a GitLab production job with no rules or only `changes` rules fails, and one whose rule names the default branch passes → `tests/test_release_deploys.py::test_a_gitlab_production_job_runs_only_on_the_release_branch`
- [x] Logic: a condition the reader cannot see passes → `tests/test_release_deploys.py::test_a_condition_the_reader_cannot_see_passes`
- [x] Logic: the reader needs no YAML library, and reads what PyYAML reads → `tests/test_release_deploys.py::test_the_reader_needs_no_yaml_library`; a one-off comparison on every CI file on this Mac, recorded in Verification
- [x] Logic: a `CI production deploy` finding fails the full check and is never recorded as old debt → `tests/test_release_deploys.py::test_check_fails_the_project_and_the_finding_is_never_old_debt`
- [ ] Logic: the hosting rule's release flow applies to every project with `trello.json` or that deploys to production or releases to a store, with the hotfix route → `tests/test_agent_checks.py::test_hosted_plan_needs_both_environments_on_workers` (the hosted plan names the release flow or `develop`); the Writing Great Skills Reader, then Claude and Codex `agent_checks.py --judge --case hosted-greenfield`
- [x] Logic: `update-pr` opens its PR into the shipping base that the default branch's gates file names → `tests/test_update_base.py::test_the_update_base_follows_a_default_branch_whose_policy_ships_elsewhere` (already passes: `update_pr` and the prepare step both call `update_runner.update_base`)
- [ ] Logic: a project with a production deploy job whose shipping base is its default branch fails with the move steps → `tests/test_release_deploys.py` — Pending, after the join
- [ ] Logic: the failure message gives each step: set `shipping.base` to `develop` on the default branch, create `develop` from it, add the PR check on `main` → `tests/test_release_deploys.py` — Pending, after the join
- [ ] Logic: after the join, `deploy_environments` and the release reader share one job reader → `tests/test_env_config.py`, `tests/test_release_deploys.py` — Pending, after the join
- [ ] Logic: each `release_canary.py` `install_new` flow that reaches the new failure gets the step a real project takes → N/A — no scaffold or new-project flow has a production deploy job today; recheck after the join
- [ ] Logic: `hook_work.py --base origin/develop` prints "counts head <= base: yes" for every entry → N/A — a measured run, recorded in Verification

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --quick` on 9ee369adf (the branch point): 8 gates pass, exit 0.
Execution: one builder (this thread); check 2, check 3 and the rule text now; check 1 after the coordinator reports the join.

## Risks + recovery

- Installed projects with a production job on a work-branch push turn red on their next update. Recovery: the finding names the job and the release branch; revert the change if it gives a false finding.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending — the build records it
E2E: N/A — full check text.
Real service: N/A — the check reads local files.
AI calls: N/A — no AI or paid-media call.
Retro: Pending — the build runs it

Delivery target: Merge
Delivery: Pending — required remote proof.
