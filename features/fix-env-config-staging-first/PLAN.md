# Let a staging-first project declare its environments without production

Status: Complete

## Outcome + scope

A project that sets `shipping.environments` to `["local", "staging"]` passes HE-ENV-CONFIG with no `environments/production.json`. The declared list names the project's environments; only `"local"` is always required in it. Non-goals: changing the production rules (isolation, Stripe key kind) for a project that has a production file, changing what switches the check on, and changing the default for a project that has environment files and no declared list.

## Sources + coverage

Sources: N/A — the maintainer's request in session is the only source; checked directly against `.hooks/env_config.py`, `.hooks/env_config_parity.py` and `.agents/skills/he/references/env-config.md`.
Deliverables: None

## Repository context

Owners:
- `.hooks/env_config.py` (`validate_shipping_env_keys`, `required_environments`, `validate_env_files`) owns which environment names a project must declare and which files it must have.
- `.agents/skills/he/references/env-config.md` owns the written rule; `.agents/skills/he/references/integrations.md` points at it.

Same cause: The first release of the check fixed `local` and `production` as required in two places: the policy rule in `validate_shipping_env_keys` and the start list in `required_environments`. Searched `.hooks/` for every other use of the name `production`: `.hooks/env_config_parity.py` applies the production rules only to a `production` file that exists, `.hooks/env_config_dotenv.py` and `.hooks/env_config_scan.py` use the name only in fixed lists of dotenv names and words. None of them needs a production file, so they need no change.
Single source: The required-name rule lives only in `.hooks/env_config.py` (`required_environments`); `validate_env_files` reads its result and holds no copy.

## Decisions + authorization

Blockers: None
Handoff: None
Authority: Autonomous: the maintainer said in session that a project must not be asked for production on day one, and asked for the fix and its release.

## Acceptance + steps

- [x] A project that declares `["local", "staging"]` has no finding without a production file; a production file that is added later must be listed, and once listed it must stay apart from staging → `tests/test_env_config.py::test_a_staging_first_project_passes_without_a_production_environment`.
- [x] A project with environment files and no declared list still needs `environments/production.json`, and the finding names the declared list as the other answer → `tests/test_env_config.py::test_environment_files_without_a_declared_list_still_need_production`.
- [x] A declared list without `"local"` is refused, and `["local", "staging"]` is accepted → `tests/test_env_config.py::test_shipping_policy_rejects_bad_environments_and_owner_globs`.

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`bd7ac99e5`), the `Hard Eng` and `Canary` workflows passed.
Execution: One session in one worktree: wrote the failing tests first, then changed `validate_shipping_env_keys`, `required_environments` and the missing-file finding, then the two reference files, then ran the focused suites, the quick and static checks, the Complete check and `challenge`.

## Risks + recovery

A project could leave `"production"` out of its list and still deploy to production. The check cannot see deploys, and it did not see them before this change either. What it can see stays strict: a `production.json` file that is not listed fails, and a listed production keeps every production rule. Recovery: revert the merge commit on `develop`.

## ux_reference

N/A — Python hook logic in `.hooks/` has no user interface.

## Verification

Result: Passed
Evidence: Red proof before the fix on `origin/develop` (`bd7ac99e5`): `pytest tests/test_env_config.py -k "staging_first or without_a_declared_list or rejects_bad_environments"` failed 3 of 3; the staging-first project got `shipping environments must include both "local" and "production"`. After the fix: `pytest tests/test_env_config.py tests/test_env_config_*.py tests/test_shipping*.py` passed 241 of 241.
E2E: N/A — CLI and hook logic with no interactive journey; the tests run `env_config_findings` on real git repositories.
Real service: N/A — the change calls no outside service.
Retro: The first release took "a hosted app has production" as a fixed fact. A project that builds staging first was then told to add a production file with real values on its first day. The declared list is now the one statement of what a project has. Round 1 of `challenge` showed two gaps, both fixed: the hosting rule in `.agents/skills/he/references/integrations.md` still asked for production before the first deploy and did not show the declaration, and the missing-file finding offered the declared list also for a missing `local.json`, where it does not help. Round 2 showed that the same guide still sent every base-branch push to a production job; it now says that an app with no production yet deploys staging from the base branch. Round 3 showed that a PR deploy to the same staging URL could replace the merged build before the delivery check; the guide now gives each PR its own preview, as the `trello.json` rule already does.

Delivery target: Merge
Delivery: Pending — quick, static and Complete checks, local `challenge`, PR to `develop`, CI, then a release to `main`.
