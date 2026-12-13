# Sentry rule for a project that deploys from CI

Status: Complete
Hotfix: "make sure every hosted project gets sentry set up, if it's hosted it definitely needs Sentry" — the owner, 2026-12-12 session, relayed by the coordinator for issue #1192
Follow-up: features/sentry-hosted-sources/PLAN.md

## Outcome + scope

A project whose CI has a job that deploys to an environment named for production or staging gets HE-ENV-CONFIG and its Sentry DSN rule in every full check, and stays red until each such environment's file holds a Sentry DSN; setup prints the steps that create the Sentry project. The follow-up plan adds the other hosted sources (host config files and release builds) to the same signal. Non-goals: a GitLab file that uses `!reference` tags, the quick, edit, Stop, session, guard and pre-push hooks, and PRs into installed projects.
Journeys: N/A — Hard Eng has no app screens; the change is the full check and setup text.

## Sources + coverage

Sources: issue #1192, read in full; the coordinator's brief for #1192 of 12 Dec, read in full; the coordinator's hotfix note of 12 Dec, read in full; the coordinator's note of 12 Dec on the owner's rollout order, read in full; the coordinator's hosted survey note of 12 Dec, read in full; the coordinator's two CI notes of 12 Dec on PR #1200, read in full
Reviewer: Codex second reader, 12 Dec — 7 points; fixed: the repro runs the full check, the `["local"]` way out is gone, debt can no longer hide a missing file or DSN, a DSN test per hosted file, the recount; the rest are execution steps recorded under Baseline and Verification
Deliverables: None

- Issue #1192 problem, a project that deploys never turns HE-ENV-CONFIG on: In scope — Regression: a project with `.github/workflows/deploy.yml` whose job deploys to `production`, and no environments, fails the full check with the deploy finding, and HE-ENV-CONFIG lists the two missing files
- Issue #1192 suggestion 1, one signal Hard Eng already owns, no name lists: In scope — Near misses: job environments `release`, `pub-dev`, `github-pages` and `appwrite-ci`, and a `wrangler deploy` line with no job environment, stay inactive
- Issue #1192 suggestion 2, `local.json` and `production.json`, plus `staging.json` with a staging host, with the existing Sentry DSN rule: In scope — A job that deploys to `staging`, or to an expression that names both, also needs `environments/staging.json`
- Issue #1192 suggestion 2, the existing Sentry DSN rule in each hosted file: In scope — Each deployed environment's file needs its own DSN
- Issue #1192 suggestion 3, setup reports a missing DSN with the step that creates the Sentry project: In scope — Setup's plan run prints `Sentry setup pending:` for a deploying project whose deployed file holds no DSN, and nothing once it holds one
- Issue #1192 suggestion 4, each project fixes itself on its next update, no fan-out PRs: In scope — With an update's record pending, the full check still fails on the deploy finding, while the missing files pass as old debt
- Issue #1192 reproduction, `.github/workflows/deploy.yml` with no environments prints `inactive` and passes: In scope — The `env-config` command prints the deploy finding and exits 1 for the reproduction project
- Coordinator's brief, full check only, no new work in the Stop, session, guard or pre-push hooks: In scope — Logic: the quick check skips deploy detection, so the edit and Stop paths add no deploy finding and parse no workflow
- Coordinator's brief, hooks no slower: In scope — Logic: hook work reads "yes" on counts and CPU for every entry
- Coordinator's brief, count the hosted projects that turn red, with project kinds: In scope — Logic: 13 of 34 installed-project copies on this Mac turn red on their next update (4 Flutter, 3 Python, 3 Node, 2 Vite, 1 Next.js); 14 have such a job, and 1 already declares its environments and holds its DSN
- Coordinator's hotfix note, read each new-project flow of `release_canary.py`: In scope — Logic: no canary flow reaches the new finding: no scaffold has a deploy job, and the brownfield project's only job environment is `publish`
- Coordinator's CI note on PR #1200, the full check crashes in the gate job, which has no PyYAML: In scope — The full check reads the deployed environments line by line with no YAML library, as the CI gate job runs on bare Python
- Coordinator's CI note on PR #1200, setup crashes when its root is not a Git repository: In scope — Setup's notice reads the workflow files from disk, so setup outside a Git repository does not crash
- Review of the CI fix, the line reader must follow the workflow's own indentation and stay inside `jobs:`: In scope — The deploy reader finds jobs at any indentation, reads only the `jobs:` block of a `.yml` or `.yaml` workflow in the root `.github/workflows` folder, and skips GitLab's global `variables`, `default` and `workflow` blocks
- Coordinator's survey note, the signal also catches Vercel, Cloudflare, Appwrite functions and desktop or phone release builds: Proposal — these sources and the `opennext` canary step that a wrangler source needs ship in features/sentry-hosted-sources/PLAN.md, since they pass the hotfix limit of 6 files and 200 lines; yes — user, audit round 8 thread, 2026-11-11 ("This codebase is yours: what it's for and how it's built are your call")

## Repository context

Owners: `.hooks/env_config.py` (`env_config_findings`, `env_config_command`, the new `deploy_environments` and `sentry_notice`); `.hooks/env_config_parity.py` (`sentry_findings`, unchanged); `.hooks/local_stack_setup.py` (`plan_local_stack`, the env-config step that setup's plan run calls and an update shows); `.hooks/debt_rules.py` (`never_recorded`); `.agents/skills/he/references/env-config.md` (Activation, Sentry project).
Same cause: `activation_state` is the one activation; the quick check and `local_stack_backends` read it and stay as they are, since a project that adds its environment files turns them on. Searched `activation_state`, `env_config_findings` and `inactive` in `.hooks`; no other rule waits for declared environments. Hosted projects with no CI deploy job (Vercel and wrangler config, Appwrite functions, Codemagic, Inno Setup and notarized Mac builds) have the same cause; the follow-up plan owns them.
Single source: the environment names `production` and `staging` → HE-ENV-CONFIG's own names in `env_config.py`; the job reader → `env_config.deploy_environments`, a line reader, as the CI gate job has no YAML library; the DSN rule → `env_config_parity.sentry_findings`; the never-recorded phrases → `debt_rules.never_recorded`.

## Decisions + authorization

Blockers: None
Decision: this update turns hosted projects red on purpose, although an update usually records old findings as debt — the owner's order relayed on 12 Dec ("if it's hosted it definitely needs Sentry")
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
Hosts: the full check runs in every host and in CI; setup's notice reaches Claude Code, Codex and Antigravity through setup's output.

## Acceptance + steps

- [x] Regression: a project with `.github/workflows/deploy.yml` whose job deploys to `production`, and no environments, fails the full check with the deploy finding, and HE-ENV-CONFIG lists the two missing files → `tests/test_env_config.py::test_a_project_that_deploys_from_ci_needs_its_environments`, fixed in `.hooks/env_config.py`
- [x] A job that deploys to `staging`, or to an expression that names both, also needs `environments/staging.json`; a GitLab job with `environment: production` counts the same; a project that declares `["local"]` still needs each deployed environment → `tests/test_env_config.py::test_a_project_that_deploys_from_ci_needs_its_environments`
- [x] Each deployed environment's file needs its own DSN: with a DSN in `production.json` only, the deploy finding names staging alone; with both, it is gone → `tests/test_env_config.py::test_each_deployed_environment_needs_its_dsn`
- [x] Near misses: job environments `release`, `pub-dev`, `github-pages` and `appwrite-ci`, and a `wrangler deploy` line with no job environment, stay inactive → `tests/test_env_config.py::test_a_project_opts_in_by_declaring_environments_never_by_its_hosting_files`
- [x] Logic: the quick check skips deploy detection, so the edit and Stop paths add no deploy finding and parse no workflow → `tests/test_env_config.py::test_quick_check_skips_inactive_runs_full_on_config_and_added_lines_on_source`
- [x] The `env-config` command prints the deploy finding and exits 1 for the reproduction project → `tests/test_env_config.py::test_cli_command_reports_inactive_clean_and_findings`
- [x] With an update's record pending, the full check still fails on the deploy finding, while the missing files pass as old debt → `tests/test_env_config.py::test_a_project_that_deploys_from_ci_needs_its_environments`, in `.hooks/debt_rules.py`
- [x] Setup's plan run prints `Sentry setup pending:` for a deploying project whose deployed file holds no DSN, and nothing once it holds one → `tests/test_env_config.py::test_setup_prints_the_sentry_steps_for_a_deploying_project`, in `.hooks/local_stack_setup.py`
- [x] Rule text: the Activation section of `.agents/skills/he/references/env-config.md` names the deploy signal, and its Sentry project section holds the API steps → N/A — rule text; `tests/test_skill_links.py` and `biome ci` check its links and format
- [x] The full check reads the deployed environments line by line with no YAML library, as the CI gate job runs on bare Python → `tests/test_shards.py::test_the_gate_job_runs_with_bare_python`, `tests/test_env_config.py::test_a_project_that_deploys_from_ci_needs_its_environments`, in `.hooks/env_config.py`
- [x] Setup's notice reads the workflow files from disk, so setup outside a Git repository does not crash → `tests/test_ci_setup_pr_text.py::test_pr_text_check_is_installed_beside_any_workflow_of_the_project`, in `.hooks/env_config.py`
- [x] The deploy reader finds jobs at any indentation, reads only the `jobs:` block of a `.yml` or `.yaml` workflow in the root `.github/workflows` folder, and skips GitLab's global `variables`, `default` and `workflow` blocks; a four-space workflow, a workflow in a nested template folder, and a top-level `env:` block after a job's `environment:` block → `tests/test_env_config.py::test_a_project_that_deploys_from_ci_needs_its_environments`, `tests/test_env_config.py::test_a_project_opts_in_by_declaring_environments_never_by_its_hosting_files`, in `.hooks/env_config.py`
- [x] Logic: hook work reads "yes" on counts and CPU for every entry → N/A — measured with `hook_work.py --base origin/main`, recorded in Verification
- [x] Logic: 13 of 34 installed-project copies on this Mac turn red on their next update (4 Flutter, 3 Python, 3 Node, 2 Vite, 1 Next.js); 14 have such a job, and 1 already declares its environments and holds its DSN → N/A — counted read only with a script in the task's scratch folder over the copies' default branches
- [x] Logic: no canary flow reaches the new finding: no scaffold has a deploy job, and the brownfield project's only job environment is `publish` → N/A — read from `new_project.py` and `release_canary.py` `install_new`

## Baseline + execution

Result: Passed
Evidence: main b7fb44935 passed CI (Hard Eng run 48958142293, Canary run 48958142341); on main's code the new tests fail, 4 failed and 12 passed in `tests/test_env_config.py`
Execution: one builder in this worktree: plan rows, then the failing tests, then the fix; review through `challenge`, one first round and one closing round on the delta.

## Risks + recovery

- 13 installed projects turn red on their next update until they add their environment files with a Sentry DSN; the owner ordered that rollout, and setup prints the Sentry steps. Recovery: revert the hotfix.
- After the join, other branches cannot change this hotfix's named files until the follow-up plan is Complete; the follow-up is small and ships next.

Review declined: .hooks/env_config.py:329 an inline `environment: {name: release, url: https://staging...}` map counts the staging word in its URL :: the reader takes the inline text as the name; a job URL that names another hosted environment is rare, and reading inline maps would need a second parser in a hotfix at its line limit; the follow-up plan owns the reader.
Review declined: .hooks/env_config.py:330 a folded `name: >-` value on the next lines is missed :: GitHub environment names are short one-line values or expressions; a folded name is rare, and the follow-up plan owns the reader.
Review declined: .hooks/env_config.py:353 setup reads a Git-ignored local workflow under `.github/workflows/` :: setup now reads workflows with `_ci_texts`, the reader setup already uses for its CI job; a deploy job in an ignored local copy is rare, and the full check still judges only listed files.

Review declined: .hooks/env_config.py:331 an expression such as `github.ref == 'refs/heads/staging' && 'preview' || 'production'` makes the reader ask for a staging DSN :: the reader cannot tell a branch name from a result value without a GitHub expression parser, which does not fit a hotfix at its 200-line limit; a staging branch usually has a staging host, and the follow-up plan owns the reader.
Review declined: .hooks/env_config.py:328 the GitLab global names also skip a GitHub job named `default`, `include`, `stages`, `variables` or `workflow` :: a GitHub deploy job with one of these five ids is rare, and the cost is a missed reminder, never a false block; the scoped check does not fit one line, and the hotfix is at its line limit; the follow-up plan owns the reader.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: `tests/test_env_config.py` 16 passed; the 16 test files that read the changed files 485 passed; `tests/test_skill_links.py` 14 passed; `biome ci .agents/skills` passed
E2E: N/A — full check and setup text; the tests run the real check and setup functions.
Real service: N/A — the check reads local files; the notice names the Sentry API steps and calls no service.
AI calls: N/A — no AI or paid-media call.
Retro: the second reader found that old-debt recording could hide the missing files and DSN; the deploy finding now holds on the end state and is never recorded

Delivery target: Merge
Delivery: Pending — required remote proof.
