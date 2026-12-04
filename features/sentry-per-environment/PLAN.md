# Error tracker per hosted environment

Status: Ready

## Outcome + scope

A project that declares environments (HE-ENV-CONFIG active) and has a hosted environment fails the full check until each hosted `environments/<name>.json` holds a Sentry DSN with a sibling `environment` equal to `<name>`, and `local.json` holds that key as null. Non-goals: any check at session start, any new hook module, a check of the app code that reads the DSN, other error trackers, projects with no `environments/` folder.

## Sources + coverage

Sources: maintainer message of 2026-12-04 "just realised in stagin prod and local env, sentry should also be set as well right, use a opus 5.5 subagent and maybe we need to update hard-eng, if not feel free to rehect me" read in full; maintainer message of 2026-12-04 "building -flutter-apps skill is our own skill so feel free to update that if you want" read in full.
Reviewer: A second reader read only the two messages and this plan. It found 1 missing item (the Opus subagent request), 1 unmarked addition (two review-only rule lines) and 1 contradiction (local partly declines the ask without saying so): a row was added, the two lines were removed, and the local row now says it declines that part.
Deliverables: None

- Sentry in staging: In scope — A hosted environment file without a Sentry DSN fails the full check
- Sentry in production: In scope — A hosted environment file without a Sentry DSN fails the full check
- Sentry in local: Proposal — this declines the local part of the ask, as the maintainer invited ("feel free to rehect me"): `local.json` holds the DSN key as null and sends no events, because local errors are noise in the shared project; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- Opus subagent: Proposal — met by the gap research, which ran on Opus; the build follows the model-roles rule (a Sonnet builder, the implementation role); yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- Flutter skill provider table: In scope — A hosted Hard Eng Flutter app is told to report to Sentry
- Events tagged by environment: Proposal — the DSN's sibling `environment` must equal the file name, so staging and production events stay apart in one Sentry project; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call

## Repository context

Owners: `.hooks/env_config.py` `validate_env_files` (parses each environment file into flat leaves, then runs `value_findings`, `parity_findings` and `collision_findings`); `.hooks/env_config_parity.py` `_is_sentry_dsn` (line 164, the one DSN test) and the parity checks; `.agents/skills/he/references/env-config.md` "Required environments" and "Environment JSON rules"; `tests/test_env_config.py` and `tests/test_env_config_files.py`.
Same cause: N/A — a new rule; no earlier fix. Search: `sentry` across `.hooks` finds only the DSN test in `env_config_parity.py` and the shared-DSN exemption in collision checks.
Single source: the DSN test stays `_is_sentry_dsn`; the new check calls it and adds no second DSN pattern. Searched `.hooks`, `.agents/skills` and `tests` for `dsn` and `sentry`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Decisions:
- Hosted environment = every required or present environment except `local`.
- The DSN may sit at any key path; the check reads the flat leaves and asks `_is_sentry_dsn`. Its sibling `environment` is the leaf at the same parent path with the last part `environment`.
- `local.json`: every key path that holds a DSN in a hosted file must hold null in `local.json` (parity already requires the same key paths, and null is allowed only in `local.json`).
- One finding per file, at `<file>:1`, naming the fix: add `sentry.dsn` and `sentry.environment` with the file name; or set the local value to null.
- The check runs where `validate_env_files` runs today: the full check, `check --quick` when an environment file changes, and the `env-config` command. Session start and a quiet Stop load no new module and make no new call.
- Flutter skill: its provider table lets a Crashlytics-only app skip Sentry. In its own repository and its own PR (owned skill repositories change through their own PRs), a project with hosted `environments/` files reports to Sentry: Sentry only, or accepted dual reporting when Crashlytics stays. The repository's own checks prove it.
Authority: Autonomous within the maintainer's request; commits, push and the rebase merge into `develop` are covered by the standing approval to merge task PRs when green. The release to `main` follows the release cadence rule, with a notice to each client coordinator first.

## Acceptance + steps

- [ ] A hosted environment file without a Sentry DSN fails the full check → `tests/test_env_config_files.py::test_a_hosted_environment_without_a_sentry_dsn_fails`.
- [ ] A DSN whose sibling environment differs from the file name fails → `tests/test_env_config_files.py::test_a_sentry_dsn_tagged_with_another_environment_fails`.
- [ ] A local file that sends errors fails, and a local null passes → `tests/test_env_config_files.py::test_local_must_hold_the_sentry_dsn_as_null`.
- [ ] A project with only a local environment needs no DSN → `tests/test_env_config_files.py::test_a_local_only_project_needs_no_sentry_dsn`.
- [ ] A self-hosted Sentry DSN under a `sentry` key passes → `tests/test_env_config_files.py::test_a_self_hosted_sentry_dsn_passes`.
- [ ] The secret scans pass a DSN under `sentry.dsn` → N/A — a real `gitleaks` run of the `secrets-files` gate on a fixture with a hosted DSN, recorded in Verification.
- [ ] A hosted Hard Eng Flutter app is told to report to Sentry → N/A — a rule text change in the building-flutter-apps repository, merged through its own PR with its checks passing; recorded in Verification.
- [ ] A quiet Stop starts no more git commands → `tests/test_gate_speed.py::test_stop_with_nothing_changed_starts_no_more_git_commands_than_before` (existing) passes unchanged.
- [ ] Session start compiles no more patterns → `tests/test_gate_speed.py::test_the_session_start_modules_compile_no_more_patterns_at_import` (existing) passes unchanged.

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --base origin/develop --plan-stage Draft --static` on `origin/develop` b8310e304 with this plan: exit 0 (secret scan only; no package reads the change). `develop` CI passed on b8310e304 (PR 866 merge).
Execution: One builder (Sonnet high, the implementation role) for the Hard Eng check, failing tests first, focused test files only; then the independent review through `challenge`, then the Complete check once. I make the small Flutter skill text change myself in a fresh clone of its repository.

## Risks + recovery

- Installed projects turn red on their next update. Evidence: a read-only scan of the 25 local projects found one with `environments/`, and it already has a tagged DSN in staging and null in local. Recovery: the release notice names the fix in one line.

## ux_reference

N/A — no visible change in Hard Eng.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user-facing journey; the check is proven by tests on real files and a real secret scan.
Real service: N/A — no outside service is called; the check reads local files only.

Delivery target: Merge
Delivery: Pending — required remote proof.
