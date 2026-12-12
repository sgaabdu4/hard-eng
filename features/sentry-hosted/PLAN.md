# Sentry rule for a project that deploys from CI

Status: Ready
Hotfix: "make sure every hosted project gets sentry set up, if it's hosted it definitely needs Sentry" — the owner, 2026-12-12 session, relayed by the coordinator for issue #1192
Follow-up: features/sentry-hosted-sources/PLAN.md

## Outcome + scope

A project whose CI has a job that deploys to an environment named for production or staging gets HE-ENV-CONFIG and its Sentry DSN rule in every full check, and stays red until each such environment's file holds a Sentry DSN; setup prints the steps that create the Sentry project. The follow-up plan adds the other hosted sources (host config files and release builds) to the same signal. Non-goals: a GitLab file that uses `!reference` tags, the quick, edit, Stop, session, guard and pre-push hooks, and PRs into installed projects.
Journeys: N/A — Hard Eng has no app screens; the change is the full check and setup text.

## Sources + coverage

Sources: issue #1192, read in full; the coordinator's brief for #1192 of 12 Dec, read in full; the coordinator's hotfix note of 12 Dec, read in full; the coordinator's note of 12 Dec on the owner's rollout order, read in full; the coordinator's hosted survey note of 12 Dec, read in full
Reviewer: Codex second reader, 12 Dec — 7 points; fixed: the repro runs the full check, the `["local"]` way out is gone, debt can no longer hide a missing file or DSN, a DSN test per hosted file, the recount; the rest are execution steps recorded under Baseline and Verification
Deliverables: None

- Issue #1192 problem, a project that deploys never turns HE-ENV-CONFIG on: In scope — A project with a CI job that deploys to `production` and no environments fails the full check with the deploy finding and the missing `environments/local.json` and `environments/production.json`
- Issue #1192 suggestion 1, one signal Hard Eng already owns, no name lists: In scope — Logic: the signal is a CI job's `environment` whose name holds the word `production` or `staging`, the environment names HE-ENV-CONFIG already uses
- Issue #1192 suggestion 2, `local.json` and `production.json`, plus `staging.json` with a staging host, with the existing Sentry DSN rule: In scope — A job that deploys to `staging` also needs `environments/staging.json`, and each hosted file needs its Sentry DSN by the existing rule
- Issue #1192 suggestion 3, setup reports a missing DSN with the step that creates the Sentry project: In scope — Setup prints `Sentry setup pending:` with the Sentry API steps that create the project and read its DSN, for a deploying project whose hosted files hold no DSN
- Issue #1192 suggestion 4, each project fixes itself on its next update, no fan-out PRs: In scope — The deploy finding holds while a deployed environment's file is missing or holds no Sentry DSN, and it is never recorded as old debt, so a pending update record still fails the full check
- Issue #1192 reproduction, `.github/workflows/deploy.yml` with no environments prints `inactive` and passes: In scope — The full check fails that project with the deploy finding, and the `env-config` command prints it and exits 1
- Issue #1192 suggestion 1, one signal, no name lists: In scope — Logic: a job environment that holds neither word (`release`, `pub-dev`, `github-pages`, `appwrite-ci`) and a `wrangler deploy` line with no job environment leave the project as it is
- Coordinator's brief, full check only, no new work in the Stop, session, guard or pre-push hooks: In scope — Logic: the quick check reads no workflow; hook work reads "yes" on every entry
- Coordinator's brief, count the hosted projects that turn red, with project kinds: In scope — Logic: of 34 installed-project copies on this Mac, 14 have such a job; 1 already declares its environments and holds its DSN, and 13 turn red on their next update (4 Flutter, 3 Python, 3 Node, 2 Vite, 1 Next.js); the issue's "13, 1 active" counted deploy workflows by file name
- Coordinator's hotfix note, read each new-project flow of `release_canary.py`: In scope — Logic: no scaffold has a deploy job, and the brownfield project's only job environment is `publish`, so no canary flow reaches the new finding
- Coordinator's survey note, the signal also catches Vercel, Cloudflare, Appwrite functions and desktop or phone release builds: Later — features/sentry-hosted-sources/PLAN.md — Authority: the hotfix limit of 6 files and 200 lines, and the `opennext` canary flow that a wrangler source reaches

## Repository context

Owners: `.hooks/env_config.py` (`env_config_findings`, `env_config_command`, the new `deploy_environments` and `sentry_notice`); `.hooks/env_config_parity.py` (`sentry_findings`, unchanged); `.hooks/ci_jobs.py` (`parse_workflows`, `workflow_jobs`, reused); `.hooks/local_stack_setup.py` (`plan_local_stack`, the env-config step that setup's plan run calls and an update shows); `.hooks/debt_rules.py` (`never_recorded`); `.agents/skills/he/references/env-config.md` (Activation, Sentry project).
Same cause: `activation_state` is the one activation; the quick check and `local_stack_backends` read it and stay as they are, since a project that adds its environment files turns them on. Searched `activation_state`, `env_config_findings` and `inactive` in `.hooks`; no other rule waits for declared environments. Hosted projects with no CI deploy job (Vercel and wrangler config, Appwrite functions, Codemagic, Inno Setup and notarized Mac builds) have the same cause; the follow-up plan owns them.
Single source: the environment names `production` and `staging` → HE-ENV-CONFIG's own names in `env_config.py`; the job reader → `ci_jobs.parse_workflows` and `workflow_jobs`; the DSN rule → `env_config_parity.sentry_findings`; the never-recorded phrases → `debt_rules.never_recorded`.

## Decisions + authorization

Blockers: None
Decision: this update turns hosted projects red on purpose, although an update usually records old findings as debt — the owner's order relayed on 12 Dec ("if it's hosted it definitely needs Sentry")
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
Hosts: the full check runs in every host and in CI; setup's notice reaches Claude Code, Codex and Antigravity through setup's output.

## Acceptance + steps

- [ ] Regression: a project with `.github/workflows/deploy.yml` whose job deploys to `production`, and no environments, fails the full check with the deploy finding, and HE-ENV-CONFIG lists the two missing files → `tests/test_env_config.py::test_a_project_that_deploys_from_ci_needs_its_environments`, fixed in `.hooks/env_config.py`
- [ ] A job that deploys to `staging`, or to an expression that names both, also needs `environments/staging.json`; a GitLab job with `environment: production` counts the same; a project that declares `["local"]` still needs each deployed environment → `tests/test_env_config.py::test_a_project_that_deploys_from_ci_needs_its_environments`
- [ ] Each deployed environment's file needs its own DSN: with a DSN in `production.json` only, the deploy finding names staging alone; with both, it is gone → `tests/test_env_config.py::test_each_deployed_environment_needs_its_dsn`
- [ ] Near misses: job environments `release`, `pub-dev`, `github-pages` and `appwrite-ci`, and a `wrangler deploy` line with no job environment, stay inactive → `tests/test_env_config.py::test_a_project_opts_in_by_declaring_environments_never_by_its_hosting_files`
- [ ] Logic: the quick check reads no workflow, so the edit and Stop paths do no new work → `tests/test_env_config.py::test_quick_check_skips_inactive_runs_full_on_config_and_added_lines_on_source`
- [ ] The `env-config` command prints the deploy finding and exits 1 for the reproduction project → `tests/test_env_config.py::test_cli_command_reports_inactive_clean_and_findings`
- [ ] With an update's record pending, the full check still fails on the deploy finding, while the missing files pass as old debt → `tests/test_env_config.py::test_a_project_that_deploys_from_ci_needs_its_environments`, in `.hooks/debt_rules.py`
- [ ] Setup's plan run prints `Sentry setup pending:` for a deploying project whose deployed file holds no DSN, and nothing once it holds one → `tests/test_env_config.py::test_setup_prints_the_sentry_steps_for_a_deploying_project`, in `.hooks/local_stack_setup.py`
- [ ] Rule text: the Activation section of `.agents/skills/he/references/env-config.md` names the deploy signal, and its Sentry project section holds the API steps → `tests/test_skill_links.py`
- [ ] Logic: hook work reads "yes" on counts and CPU for every entry → N/A — measured with `hook_work.py --base origin/main`, recorded in Verification

## Baseline + execution

Result: Passed
Evidence: main b7fb44935 passed CI (Hard Eng run 48958142293, Canary run 48958142341); on main's code the new tests fail, 5 failed and 12 passed in `tests/test_env_config.py`
Execution: one builder in this worktree: plan rows, then the failing tests, then the fix; review through `challenge`, one first round and one closing round on the delta.

## Risks + recovery

- 13 installed projects turn red on their next update until they add their environment files with a Sentry DSN; the owner ordered that rollout, and setup prints the Sentry steps. Recovery: revert the hotfix.
- After the join, other branches cannot change this hotfix's named files until the follow-up plan is Complete; the follow-up is small and ships next.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: [TODO: evidence]
E2E: N/A — full check and setup text; the tests run the real check and setup functions.
Real service: N/A — the check reads local files; the notice names the Sentry API steps and calls no service.
AI calls: N/A — no AI or paid-media call.
Retro: [TODO: retro]

Delivery target: Merge
Delivery: Pending — required remote proof.
