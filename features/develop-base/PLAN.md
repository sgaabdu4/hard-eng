# Every project that releases ships through develop

Status: Ready

## Outcome + scope

The develop flow of the hosting rule applies to every project that deploys to production or releases to an app store, not only to a project with `trello.json`: task PRs and Hard Eng update PRs merge into `develop`, and only the release merge into `main` (or a hotfix) deploys to production (#1204). `check` fails a production deploy job that a push to another branch than the release branch starts (the `CI production deploy` finding), and a project with a production deploy job whose `shipping.base` is its default branch, with the steps to move to `develop`. Non-goals: store signals outside CI job environments (the hosted-sources plan owns them), a generated PR check on `main`, PRs in other projects.
Journeys: N/A — Hard Eng has no app screens.

## Sources + coverage

Sources: issue #1204, read in full; the coordinator's brief for this builder in this session (order of work, check 1 waits for the join, no PRs in other projects), read in full; `~/hard-eng-wt/builder-brief-common-1212.md`, read in full
Reviewer: a fresh Opus reader (sources and plan only, 2026-12-12) found 13 gaps, each repaired here: check 1, check 2 and check 3 are marked partial with their open parts; rule 3 is rule text, with the reason; rows for reader tests, text size, the new module's static gates and `hook_work`; the reasons for the PyYAML comparison, the reader merge and the release branch decision; the check 2 message's way out.
Deliverables: None

- #1204 Rule 1, `shipping.base` = `develop` for every project that deploys to production or releases to a store: In scope — Logic: the hosting rule's release flow applies to every project with `trello.json` or that deploys to production or releases to a store, with the hotfix route
- #1204 Rule 2, `main` moves only through a release PR from `develop`: In scope — Logic: the hosting rule's release flow applies to every project with `trello.json` or that deploys to production or releases to a store, with the hotfix route
- #1204 Rule 3, a PR check on `main` fails a head other than `develop`, with the hotfix route as its one exception: In scope — Logic: the hosting rule's release flow applies to every project with `trello.json` or that deploys to production or releases to a store, with the hotfix route
- #1204 Rule 4, a release config outside the repo cannot be checked, so the project keeps it in the repo: In scope — Logic: the hosting rule's release flow applies to every project with `trello.json` or that deploys to production or releases to a store, with the hotfix route
- #1204 Check 2, a production deploy or store release job that a push to another branch starts fails: In scope — Logic: a production deploy job that a push to another branch than the release branch starts fails
- #1204 Check 3, `update-pr` targets `shipping.base`: In scope — Logic: `update-pr` opens its PR into the shipping base that the default branch's gates file names
- #1204 Check 1, a production signal with `shipping.base` on the default branch fails with the move steps: In scope — Logic: a project with a production deploy job whose shipping base is its default branch fails with the move steps
- #1204 Checks 1 and 2, host config and store build signals such as `codemagic.yaml`: Later — client, the coordinator's hosted-sources plan (`features/sentry-hosted-sources/PLAN.md` on `main`) owns these signals
- Brief, installed projects get a way out, no PRs in other projects: In scope — Logic: the failure message gives each step
- Brief, keep the rule text short and run every reader test of the edited files: In scope — Logic: every test that names an edited file passes, with `tests/test_skill_links.py` and biome on `.agents/skills`

## Repository context

Owners: `.agents/skills/he/references/integrations.md` (Hosting bullets); `.hooks/release_deploys.py` (new: the release-branch reader); `.hooks/whole_project.py` (`workflow_kinds`); `.hooks/debt.py` (`NEVER_RULES`); `.hooks/update_runner.py` (`update_base`, unchanged); `tests/agent_checks.py` (`judge_hosted_plan`).
Same cause: the trello-only condition sits on three Hosting lines of `integrations.md` (the deploy, release-flow and production-run lines); all three change together. Two plan edits in this build broke the plan's own form and only the Stop hook caught them (a not-applicable mark with no reason; a dropped `E2E:` line in c251ad827); the shared cause is a plan edit with no plan check after it, so each plan edit here is followed by `check --quick --plan-stage Ready` before the commit.
Single source: check 1 and check 2 share the job reader in `release_deploys.py`. `env_config.deploy_environments` (the #1192 hotfix, on `main`) reads job environments too; this branch does not hold it, so the branch that holds both after the join of `main` into `develop` merges them (AGENTS.md: merge copies in changed code). Both read by indent, as the CI gate job has no YAML library; the reader copies how PyYAML reads a file, so `AGENTS.override.md` asks for a comparison on real inputs.

## Decisions + authorization

Blockers: None.
Decision: check 1 reads production jobs with this branch's own job reader, not with `env_config.deploy_environments`, so it does not wait for the join of `main` (PR #1219 was still open).
Handoff: Approval
Authority: Autonomous — the coordinator's brief in this session: build #1204 on `fix/develop-base`, plan first, failing test first, one PR into develop; do not merge or watch.

Decision: the new finding is never recorded as old debt, as the #1192 deploy finding is not: a production deploy from a work branch is the harm the owner named, and a debt record would leave it live for 10 PRs.
Decision: a job condition that the check cannot read passes; only no condition, or one that names only other branches, fails. A false finding blocks an installed project.
Decision: a staging-only app keeps the base-branch flow; the move to `develop` comes with its first production job.
Decision: the release branch is the remote's default branch (`forge.release_branch`), else `main`: `ship` already treats the default branch as the release branch (`ship_record.route`), and a project with a default branch other than `main` keeps one meaning for both.
Decision: the PR check on `main` stays rule text: the issue names it "the existing `trello.json` rule", and `ship` already refuses a task PR into the default branch of a develop-based project.
Decision: until check 1 lands, a project still on a `main` base gets update PRs into `main`; check 1 moves it.
Decision: the check 2 message is its own way out: it names the job and the release branch, and says to gate the job on that branch or move it to a workflow that only that branch starts; the move to `develop` is check 1's message.
Decision: no `HE-` ID: `requirements.md` had 39 bytes left of the 36,000 that Codex reads, so the finding uses a plain header, as `CI secret upload` and `CI mise token` do.
Decision: a condition the reader cannot see passes: a GitLab job with `extends` or a pipeline with `workflow` rules, and a GitHub job whose needed job has an `if`.

## Acceptance + steps

- [x] Regression: a production deploy job that a push to `develop` starts → `.hooks/release_deploys.py` → `tests/test_release_deploys.py::test_check_fails_the_project_and_the_finding_is_never_old_debt` fails before the change: `check` reads no deploy trigger
- [x] Logic: a production deploy job that a push to another branch than the release branch starts fails → `tests/test_release_deploys.py::test_a_production_job_that_another_branch_starts_fails`
- [x] Logic: the release flow's own layout passes: one workflow on pushes to `main` and `develop`, the production job gated on `refs/heads/main` → `tests/test_release_deploys.py::test_the_release_flow_workflow_passes_with_staging_on_develop`
- [x] Logic: a push trigger with no branch filter, or a pull request trigger, reaches other branches → `tests/test_release_deploys.py::test_a_production_job_that_another_branch_starts_fails`
- [x] Logic: a GitLab production job with no rules or only `changes` rules fails, and one whose rule names the default branch passes → `tests/test_release_deploys.py::test_a_gitlab_production_job_runs_only_on_the_release_branch`
- [x] Logic: a condition the reader cannot see passes → `tests/test_release_deploys.py::test_a_condition_the_reader_cannot_see_passes`
- [x] Logic: the reader needs no YAML library, and reads what PyYAML reads → `tests/test_release_deploys.py::test_the_reader_needs_no_yaml_library`; a one-off comparison on every CI file on this Mac, recorded in Verification
- [x] Logic: a `CI production deploy` finding fails the full check and is never recorded as old debt → `tests/test_release_deploys.py::test_check_fails_the_project_and_the_finding_is_never_old_debt`
- [x] Logic: the hosting rule's release flow applies to every project with `trello.json` or that deploys to production or releases to a store, with the hotfix route → `tests/test_agent_checks.py::test_hosted_plan_needs_both_environments_on_workers` (the hosted plan names the release flow or `develop`); the Writing Great Skills Reader, then Claude and Codex `agent_checks.py --judge --case hosted-greenfield`
- [x] Logic: `update-pr` opens its PR into the shipping base that the default branch's gates file names → `tests/test_update_base.py::test_the_update_base_follows_a_default_branch_whose_policy_ships_elsewhere` (already passes: `update_pr` and the prepare step both call `update_runner.update_base`)
- [x] Logic: a project with a production deploy job whose shipping base is its default branch fails with the move steps → `tests/test_release_deploys.py::test_a_production_project_based_on_its_default_branch_fails`
- [x] Logic: the failure message gives each step: push `develop` from the release branch, set `shipping.base` to `develop` on a branch from it, gate production jobs on the release branch, add the PR check on it, merge into `develop`, then release with `ship --stage merge` → `tests/test_release_deploys.py::test_a_production_project_based_on_its_default_branch_fails`
- [x] Logic: each `release_canary.py` `install_new` flow that reaches the new failure gets the step a real project takes → N/A — no scaffold, template or new-project flow in `release_canary.py`, `new_project.py`, `setup.py` or the skill templates writes a job with a production environment
- [x] Logic: `hook_work.py --base origin/develop` prints "counts head <= base: yes" for every entry → N/A — a measured run on an installed project whose CI names production, recorded in Verification
- [ ] Logic: every test that names an edited file passes, with `tests/test_skill_links.py` and biome on `.agents/skills` → N/A — a run of existing tests, recorded in Verification
- [x] Logic: the rule text stays short: `integrations.md` replaces words in its three Hosting lines and adds no bullet; it grows from 17,713 to 18,064 bytes (store, `trello.json`, hotfix and join, the check) and keeps 17,936 bytes of room under the 36,000 that Codex reads → N/A — a size count with `wc -c` on origin/develop and HEAD
- [x] Logic: `release_deploys` joins `known_first_party`, and ruff, ruff format, pyrefly and Semgrep `performance.yaml` pass on the changed hook files → N/A — static gate runs, recorded in Verification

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
Evidence: `tests/test_release_deploys.py` failed at 3dcf9afff (no module) and passes 48 of 48 at 19cae6440; with `tests/test_ci_setup.py`, `tests/test_gitlab_ci.py`, `tests/test_skill_links.py` and `tests/test_update_base.py`, 176 passed. The 55 test files that name an edited file ran at 63a3c1ea6 and earlier: all pass except `tests/test_shards.py::test_a_worker_count_in_the_pytest_settings_leaves_the_shard_files_exact`, which also fails on 9ee369adf here and passes in the Hard Eng CI run of 9ee369adf, so it is local to this Mac. The indent reader agrees with PyYAML on 86 of 86 GitHub workflows and 151 of 151 GitLab jobs on this Mac; `forge.seen_default` agrees with `git symbolic-ref` on 48 of 48 local clones. On the 106 CI files on this Mac, 18 name production and the check finds 1, a true one (a test fixture with a production job and no rules). Ruff, ruff format, pyrefly and Semgrep `performance.yaml` (timeout 120 s) pass on the changed hook files; biome passes on `.agents/skills`. Agent case `hosted-greenfield`, three runs each: Claude at f78e881f0 passes 3 of 3; Codex at f78e881f0 names the release flow in 3 of 3 and drops `Delivery target: Deploy` in 3 of 3, as Codex at 9ee369adf does in 3 of 3 (which also never names the release flow). `hook_work.py --base origin/develop` on an installed project whose CI names production, after the rebase onto 6e3f195a8: stop, pre-push, session and guard each read "counts head <= base: yes" and "CPU difference inside the control band: yes"; process starts and regex compiles are equal to base in each entry. A run before the rebase compared the old branch point and showed 6 and 3 more regex compiles, which came from develop's newer commits. Review round 1 (63a3c1ea6): 21 findings, 14 fixed, 7 declined below; closing round (81b143054): 8 findings, all fixed in b15a2c5b0, 4be01a5bc and 19cae6440. Check 1 round (85c278761): 16 findings, 12 fixed in 0abd01f34 and 78741b111, 4 declined below; the fixes favour no false finding, as a false finding blocks an installed project. Check 1 on the 33 installed projects on this Mac: 6 get the move steps, none gets a check 2 finding; `tests/test_release_deploys.py` passes 61 of 61. Round 4 (c251ad827): 9 findings; 8 new rows failed first and pass in 8c0e965a2 and c7f41dfc9 (function calls, quoted job names, branch globs and GitLab regexes, first-match GitLab rules, a default-branch guard when `develop` is the default, an either-or push condition, a reftable clone), 3 declined below. The release branch starts a git process only in a reftable clone, which keeps no origin/HEAD file; else it reads files only. After round 4 the readers still agree with PyYAML on 86 of 86 workflows and 151 of 151 GitLab jobs, the installed-project counts are unchanged, and `tests/test_release_deploys.py` passes 70 of 70. Closing round 5 (b20d8c7d8): 8 findings; 5 fixed in a9f6d0aec with rows that failed first (the move steps now gate production on `hotfix/release-flow` before `develop` is pushed, as a pushed `main` would fail its own pre-push check; a branch test needs a quoted name; each `||` arm must rule out a pull request; a GitLab `when: never` rule with `changes` stays open; a GitHub `+` or `!` filter may admit a branch), 4 declined below. The rounds gave 21, 8, 16, 9 and 8 findings, so round 5 is the last; its fixes are small and each has a row. `tests/test_release_deploys.py` passes 74 of 74; the installed-project counts are unchanged; Semgrep `performance.yaml` finds nothing.
Review declined: .hooks/release_deploys.py:198 a local `workflow_call` workflow with a production job that a `develop` workflow calls gives no finding :: a stated reader limit, a miss and not a false finding; a called deploy workflow names its environment from an input in common use, which no file reader can name
Review declined: .hooks/release_deploys.py:100 a flow-map trigger `on: {push: {branches: [develop]}}` loses the push :: a stated reader limit; none of the 86 workflows on this Mac uses it, and it is a miss, not a false finding
Review declined: .hooks/release_deploys.py:90 `pre-production` counts as production :: `env_config.deploy_environments` on `main` uses the same word rule; the reader merge after the join decides it once for both
Review declined: .hooks/whole_project.py:528 .hooks/gate_runner.py:730 a verified update skips the new finding :: every whole-project rule takes that early return, `CI secret upload` too, by design: an update does not change what blocks a PR, and the next PR fails with the steps
Review declined: .agents/skills/he/references/integrations.md:35 a store-only app has no staging URL for its delivery check :: store delivery proof waits for the store signals of the hosted-sources plan, which owns store builds
Review declined: tests/agent_checks.py:235 the hosted plan judge passes a plan that deploys production on every `develop` push :: the judge is a word judge like its sibling rows; the three Claude runs and the Codex runs named the release flow correctly, and a role parser for free plan text would be a new judge
Review declined: .hooks/release_deploys.py:118 `github.ref == 'refs/heads/main'` passes on `pull_request_target` into `main` :: a production deploy on `pull_request_target` needs a workflow that no normal project writes
Review declined: .agents/skills/he/references/integrations.md:33 .agents/skills/he/references/integrations.md:35 the rule text names `main`, not a `trunk` default branch :: the release flow names `main` as Hard Eng's other rules do; the check 1 message names the project's own release branch in every step
Review declined: .hooks/forge.py:492 a GitLab job variable can shadow `CI_DEFAULT_BRANCH` :: a project that overrides GitLab's own variable in the check job is a coincidence that normal work does not produce
Review declined: .hooks/release_deploys.py:155 .hooks/release_deploys.py:178 `||` between a branch test and an event test, and a `$CI_PIPELINE_SOURCE == "push"` pipeline rule, are not read :: both are misses, not false findings; a condition the reader cannot follow passes by design, and the common forms (`event_name == 'push'`, `!= 'pull_request'`, branch tests) are read
Review declined: .hooks/release_deploys.py:325 a GitLab child that sets only `environment.url` loses the inherited `environment.name` :: a miss for a rare form, not a false finding; the reader merges whole keys as `extends` does for every other key
Review declined: .hooks/release_deploys.py:360 GitLab `workflow` rules that deny `develop` and then admit every branch still count a job's `only: [main, develop]` as a `develop` deploy :: the project's way out is in the finding: the job never runs on `develop`, so taking `develop` out of its `only` list passes; no pipeline on this Mac has that form
Review declined: .hooks/release_deploys.py:433 .hooks/whole_project.py:438 the deploy reader parses the gates text a second time :: `load_policy` reads the file from disk again and raises on a bad file, while the text is already in hand; the policy check reports a bad file
Review declined: .hooks/release_deploys.py:270 a glob or `/regex/` filter that admits the release branch and not `develop` counts as the release branch, and a glob `*` crosses `/` :: a miss only, for filters such as `ma*`, which no workflow or pipeline on this Mac uses; the common forms (`release/**`, `/^main$/`) are read
Review declined: .hooks/release_deploys.py:472 .hooks/ship_record.py:159 a project whose default branch is `develop` passes `check` but `ship` refuses its release PR into `main` :: `ship` owns the release route and refuses it at once with its own message; the check treats `main` as the release branch so that it gives no false finding there
Review declined: .hooks/release_deploys.py:235 a job on a closed `pull_request` with `github.event.pull_request.merged && github.ref == 'refs/heads/develop'` gives no finding :: a miss, not a false finding; reading a merged close as a push to its target needs the event types, more matching code than this check carries
Review declined: .hooks/forge.py:500 a reftable clone with no CI values starts one `git symbolic-ref` in a local full check :: only a reftable clone, which keeps no origin/HEAD file, reaches it; the base branch started that process on every call, and no installed project on this Mac is a reftable clone
Review declined: .hooks/release_deploys.py:259 a GitLab `/regex/` ref compiles a regex in the full check :: only a pipeline that writes such a ref compiles one, once for each ref; none of the 20 pipelines on this Mac does, and the hook timing case reads none
E2E: N/A — full check text.
Real service: N/A — the check reads local files.
AI calls: N/A — no AI or paid-media call.
Retro: Pending — the build runs it

Delivery target: Merge
Delivery: Pending — required remote proof.
