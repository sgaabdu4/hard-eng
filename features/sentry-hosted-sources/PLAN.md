# Hosted sources beyond a CI deploy job

Status: Draft

## Outcome + scope

The hosted signal of HE-ENV-CONFIG, `env_config.deploy_environments` from the #1192 hotfix, also marks a project as hosted in production when it tracks a `vercel.json`, a wrangler config, an Appwrite config with functions or sites, a `codemagic.yaml`, an Inno Setup `.iss` script, or a workflow that runs `notarytool`. The `opennext` canary flow gives its new project the step a real project takes. Non-goals: GitHub Pages sites, a `.vercel/project.json` link that only the local disk holds, `firebase.json`.
Journeys: N/A — Hard Eng has no app screens.

## Sources + coverage

Sources: the coordinator's hosted survey note of 12 Dec, read in full; features/sentry-hosted/PLAN.md, read in full
Reviewer: Pending
Deliverables: None

- Coordinator's survey note, the signal catches Vercel, Cloudflare, Appwrite functions and desktop or phone release builds: In scope — Logic: on the survey's 16 repos with Hard Eng, the sources above mark 15; the 2 left are a GitHub Pages docs site and a phone app with no release path in its repo
- Coordinator's hotfix note, a canary flow that reaches the refusal gets the real step: In scope — the `opennext` starter ships a wrangler config, so its flow adds `environments/` files with a Sentry DSN

## Repository context

Owners: `.hooks/env_config.py` (`deploy_environments`); `release_canary.py` (`install_new`); `.agents/skills/he/references/env-config.md` (Activation).
Same cause: features/sentry-hosted/PLAN.md

## Decisions + authorization

Blockers: the second reader runs when this plan is built, after the #1192 hotfix merges; the coordinator picks its route
Handoff: Clarification
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
Hosts: the full check runs in every host and in CI.

## Acceptance + steps

- [ ] Regression: a project that tracks a `vercel.json` and has no CI deploy job is hosted in production → `tests/test_env_config.py::test_a_tracked_host_config_marks_production`, fixed in `.hooks/env_config.py`
- [ ] Each source marks the project as hosted in production: a `vercel.json`, a wrangler config, an Appwrite config with functions or sites, a `codemagic.yaml`, an `.iss` script and a workflow that runs `notarytool` → `tests/test_env_config.py`, in `.hooks/env_config.py`
- [ ] The `opennext` canary flow adds `environments/` files with a Sentry DSN before its check → `tests/test_release_canary.py`, in `release_canary.py`
- [ ] Rule text: the Activation section of `.agents/skills/he/references/env-config.md` names each source → `tests/test_skill_links.py`

## Baseline + execution

Result: Passed
Evidence: the base is the #1192 hotfix branch, where `tests/test_env_config.py` passes 16 of 16 and the 16 test files that read its changed files pass 485 of 485
Execution: one builder after the #1192 hotfix merges; the coordinator picks a hotfix or a develop PR

## Risks + recovery

- More installed projects turn red on their next update, each hosted one until its files hold a Sentry DSN. Recovery: revert the change.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending — the build records it
E2E: N/A — full check text.
Real service: N/A — the check reads local files.
AI calls: N/A — no AI or paid-media call.
Retro: Pending — the build runs it
