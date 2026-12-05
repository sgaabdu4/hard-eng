# Error tracker per hosted environment

Status: Complete

## Outcome + scope

A project that declares environments (HE-ENV-CONFIG active) and has a hosted environment fails the full check until each hosted `environments/<name>.json` holds a Sentry DSN with a sibling `environment` equal to `<name>`, and `local.json` holds that key as null. Also: Hard Eng keeps its own copy of the theme path cases and moves both skill submodules to their plain public releases. Non-goals: any check at session start, any new hook module, a check of the app code that reads the DSN, other error trackers, projects with no `environments/` folder.

## Sources + coverage

Sources: maintainer message of 2026-12-04 "just realised in stagin prod and local env, sentry should also be set as well right, use a opus 5.5 subagent and maybe we need to update hard-eng, if not feel free to rehect me" read in full; maintainer message of 2026-12-04 "building -flutter-apps skill is our own skill so feel free to update that if you want" read in full; maintainer message of 2026-12-04 "Can we remove hard-eng completely wtf? Its just skills for people pls... but our hard-eng uses it..." read in full; maintainer message of 2026-12-04 "Also can we ensure we never add hard-eng specific stuf finto that skill anymore? Also remove all the unnecessary files etc thats not needed for that skill pls" read in full.
Reviewer: A second reader read only the messages and this plan, twice. Round 1 (two messages) found 1 missing item (the Opus subagent request), 1 unmarked addition (two review-only rule lines) and 1 contradiction (local partly declines the ask without saying so): a row was added, the two lines were removed, and the local row now says it declines that part. Round 2 (four messages) found 0 missing, 0 unmarked additions and 0 contradictions; it noted that the scheme, advice, local-only and self-hosted rows cite no message, so they now cite the decision that sets them.
Deliverables: None

- Sentry in staging: In scope — A staging or production file without a Sentry DSN fails the full check
- Sentry in production: In scope — A staging or production file without a Sentry DSN fails the full check
- Sentry in local: Proposal — this declines the local part of the ask, as the maintainer invited ("feel free to rehect me"): `local.json` holds the DSN key as null and sends no events, because local errors are noise in the shared project; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- Opus subagent: Proposal — met by the gap research, which ran on Opus; the build follows the model-roles rule (a Sonnet builder, the implementation role); yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- Flutter skill provider table: Proposal — not changed: the skill repositories stay plain public skills with no Hard Eng conventions (they were cleaned in their own PRs), and a project with a Sentry DSN already falls under the skill's "Sentry only" row; yes — user, message of 2026-12-04 "ensure we never add hard-eng specific stuf finto that skill anymore"
- Hard Eng's use of the skills (message 3: "but our hard-eng uses it"): In scope — The theme path cases load from Hard Eng's own fixtures
- Plain skill releases in Hard Eng: In scope — Both skill submodules point at their plain public releases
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
- The DSN is any value `_is_sentry_dsn` accepts: on a `sentry.io` host at any key path, or on any host under a key path that names `sentry` and `dsn`. It also counts inside objects in arrays. Its sibling `environment` is the key in the same object. A hosted DSN starts with `https://` or `http://` and has no trailing slash, because the SDKs need the scheme and read the last path part as the project id.
- `local.json`: every key path that holds a DSN in a hosted file must hold null in `local.json` (parity already requires the same key paths, and null is allowed only in `local.json`).
- One finding per file, at `<file>:1`, naming the fix: add the DSN and its `environment` at the path the other hosted files use, or `sentry.dsn` and `sentry.environment` when none has one; or set the local value to null.
- The check runs where `validate_env_files` runs today: the full check, `check --quick` when an environment file changes, and the `env-config` command. Session start and a quiet Stop load no new module and make no new call.
- Rule text: the Writing Great Skills Reader read the `env-config.md` change before the second independent review; it quoted 5 sentences, each reworded, and the bullet split into three. No `tests/agent_checks.py` case reads `env-config.md` (searched `tests/agent_*.py`), so the judged-case step has no case to run.
Review declined: features/sentry-per-environment/PLAN.md:70 the rule-text step needs one judged Claude and one judged Codex case before the first review :: no `tests/agent_checks.py` case reads `env-config.md`, so the step has no case to run; the full check enforces this rule with a finding that names the fix, so a new judged case would only test that agents read text the check already enforces; the Reader ran and its 5 sentences were reworded.
Review declined: features/sentry-per-environment/PLAN.md:3 the plan is Complete although the local full check timed out :: the user moved the full check to CI (2026-12-05: "Can we skip running on this mac and use CI"); CI's own check requires a Complete plan, and the merge waits for that CI check, so the plan cannot wait for it
Authority: Autonomous within the maintainer's request; commits, push and the rebase merge into `develop` are covered by the standing approval to merge task PRs when green. The release to `main` follows the release cadence rule, with a notice to each client coordinator first.

## Acceptance + steps

- [x] A staging or production file without a Sentry DSN fails the full check (maintainer message 1: "in stagin prod") → `tests/test_env_config_files.py::test_a_hosted_environment_without_a_sentry_dsn_fails`.
- [x] A DSN whose sibling environment differs from the file name fails (Proposal row: Events tagged by environment) → `tests/test_env_config_files.py::test_a_sentry_dsn_tagged_with_another_environment_fails`.
- [x] A DSN inside an array entry is checked with its own tag (Proposal row: Events tagged by environment) → `tests/test_env_config_files.py::test_a_sentry_dsn_inside_an_array_entry_is_checked_with_its_own_tag`.
- [x] A local file that sends errors fails, and a local null passes (Proposal row: Sentry in local) → `tests/test_env_config_files.py::test_local_must_hold_the_sentry_dsn_as_null`.
- [x] A DSN with a trailing slash or no scheme fails (Decisions: the DSN form) → `tests/test_env_config_files.py::test_a_sentry_dsn_with_a_trailing_slash_or_no_scheme_fails`.
- [x] The missing DSN advice names the path other environments use (Decisions: one finding per file) → `tests/test_env_config_files.py::test_the_missing_dsn_advice_names_the_path_other_environments_use`.
- [x] A project with only a local environment needs no DSN (Decisions: hosted environment) → `tests/test_env_config_files.py::test_a_local_only_project_needs_no_sentry_dsn`.
- [x] A self-hosted Sentry DSN under a `sentry` key passes (Decisions: the DSN form) → `tests/test_env_config_files.py::test_a_self_hosted_sentry_dsn_passes`.
- [x] The secret scans pass a DSN under `sentry.dsn` → N/A — a real `gitleaks` run of the `secrets-files` gate on a fixture with a hosted DSN, recorded in Verification.
- [x] The theme path cases load from Hard Eng's own fixtures → `tests/test_ui_rules.py::test_theme_path_cases_from_the_flutter_skill` (existing) passes, reading `tests/fixtures/theme_paths.json`.
- [x] Both skill submodules point at their plain public releases → N/A — `git submodule status` shows building-flutter-apps at b8e9f7f and appwrite-backend at 204dab1, and the tests that read skill files (`tests/test_submodules.py`, `tests/test_dart_config.py`, `tests/test_dart_nested_plugins.py`, `tests/test_ui_single_source.py`, `tests/test_ui_rules.py`, `tests/test_release_canary.py`, `tests/test_skill_links.py`, `tests/test_new_project.py`) pass; recorded in Verification.
- [x] A quiet Stop starts no more git commands → `tests/test_gate_speed.py::test_stop_with_nothing_changed_starts_no_more_git_commands_than_before` (existing) passes unchanged.
- [x] Session start compiles no more patterns → `tests/test_gate_speed.py::test_the_session_start_modules_compile_no_more_patterns_at_import` (existing) passes unchanged.

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --base origin/develop --plan-stage Draft --static` on `origin/develop` b8310e304 with this plan: exit 0 (secret scan only; no package reads the change). `develop` CI passed on b8310e304 (PR 866 merge).
Execution: One builder (Sonnet high, the implementation role) for the Hard Eng check, failing tests first, focused test files only; then the independent review through `challenge`, then the Complete check once.

## Risks + recovery

- Installed projects turn red on their next update. Evidence: a read-only scan of the 25 local projects found one with `environments/`, and it already has a tagged DSN in staging and null in local. Recovery: the release notice names the fix in one line.

## ux_reference

N/A — no visible change in Hard Eng.

## Verification

Result: Passed
Evidence: The 8 new tests, the existing theme case test, the eight test files that read skill files and the two named `tests/test_gate_speed.py` tests pass: 356 passed in `tests/test_submodules.py`, `tests/test_dart_config.py`, `tests/test_dart_nested_plugins.py`, `tests/test_ui_single_source.py`, `tests/test_ui_rules.py`, `tests/test_release_canary.py`, `tests/test_skill_links.py`, `tests/test_new_project.py`, `tests/test_env_config_files.py`, `tests/test_env_config.py` and those two tests, with the tests gate's pytest command, on 1d5ced48f, before the rebase onto the Semgrep pin (that commit is 5f7fe1ed3 after the rebase). The types (pyrefly 1.5.2), format and lint gates pass on 1d5ced48f. `gitleaks` 8.30.1 `dir` and `git --log-opts=--all` on a fixture whose staging and production files hold `sentry.dsn` and whose local file holds null: exit 0, no leaks found. `git submodule status` shows building-flutter-apps at b8e9f7f and appwrite-backend at 204dab1. Review rounds 1 and 2 fixes are in; round 3 at a0ac651f4: clean; round 4 fixes (DSN type narrowed at its filter, this proof, the retro) are in. The whole full check runs in CI on the PR: on this Mac its security and tests gates hit their time limits under load. CI run 47465684050 then failed shard 1 in `tests/test_hot_paths.py::test_exact_reported_inputs_keep_all_expected_findings`, which this branch does not touch: Semgrep 1.188.0 reached the check at the date cutoff and drops 22 findings. PR 872 pins Semgrep to 1.187.0 on `develop`, and this branch is rebased on it; CI on the PR is the proof for the rebased head.
Retro: Review round 1 found that the check skipped DSNs inside arrays and accepted DSNs that SDKs cannot read (a trailing slash, no scheme) → each value shape that the config format allows and each form an SDK reads now has its own test, and a new environment rule lists those shapes in its plan before the build. Round 1 also found the rule-text Reader missing and an acceptance line with no source place → the Reader now runs before the first review, by the source repository instructions. Round 1 also found that a self-hosted DSN at a path without `sentry` was refused, that the missing-DSN advice named a second path, that the reference gave the tag as the file name, and that two scans repeated work → each became a test (`test_a_self_hosted_sentry_dsn_passes`, `test_the_missing_dsn_advice_names_the_path_other_environments_use`), the reference names the tag value, and the hosted DSN paths are collected once; the self-hosted path without `sentry` stays refused by design (the DSN test needs the words `sentry` and `dsn` off `sentry.io`). Rounds 4 and 5 found ticked rows without recorded results, proof in a commit of its own, and a type check repeated after its filter → each ticked row now names the run that proves it, proof travels in the commit with the code, and the type is narrowed at the filter. The lint gate failed once and the types gate twice (an untyped fixture, then pyrefly 1.5.2 flagged the DSN value as `object`) → run the lint and types gates with their `@latest` tools before each commit, and type a value where its filter narrows it. The second reader found that the plan missed the Opus subagent request and declined the local part without saying so → each request in a source message gets its own row before Ready, and a row that declines part of an ask says so. The full check timed out twice on this Mac (security and tests gates, load average over 100 from other projects' checks) → the full check runs in CI on the PR, and the load cause is the next Hard Eng item. CI then failed a hot-path test this branch does not touch → the cause was an unpinned Semgrep release, not this change; PR 872 pins it, and issue 870 pins every tool Hard Eng starts. The skill repositories carried Hard Eng's own install, so a skill change waited on a Hard Eng update → both are plain public skills now, with a CI step that fails if Hard Eng files or text return.
E2E: N/A — no user-facing journey; the check is proven by tests on real files and a real secret scan.
Real service: N/A — no outside service is called; the check reads local files only.

Delivery target: Merge
Delivery: Pending — required remote proof.
