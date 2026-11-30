# Environment Configuration Gate (HE-ENV-CONFIG)

Status: Complete

## Outcome + scope

Add the `HE-ENV-CONFIG` gate to Hard Eng so a project that declares its environments keeps modular, single-owner environment configuration:

- A project opts in: the gate is active only when `environments/` holds a non-schema entry or `shipping.environments` is a non-empty list. Hosting manifests and deploy workflows never activate it, so every other project stays unaffected.
- When active, require `environments/local.json` and `environments/production.json`, and require `environments/staging.json` when staging is declared in `shipping.environments`, the file exists, or `trello.json` exists.
- Enforce key-path and JSON type parity across `environments/*.json`, reject blank/placeholder values and loopback hosts or Stripe test keys in hosted environments, reject live publishable keys in local/staging environments, and reject secret key names and secret value patterns/JWTs/embedded credentials in tracked `environments/*.json`.
- Keep production isolated: production cannot share a URL, an isolating ID or a per-project vendor host with another environment. Other environments may share values with each other, and account-level IDs (`accountId`, `zoneId`, `tenantId`) may be shared.
- Enforce `.env*` hygiene (never track `.env`, `.env.local`, or `.env.*.local`; `.gitignore` ignores root and nested local env files; refuse tracked `.env.<env>` files duplicating `environments/` while allowing `.env*.example`/`.sample`/`.template`/`.dist`).
- Enforce single-owner configuration in production source code (JS/TS/Deno, Python, Dart, Swift, Rust, Go) via `shipping.config_owners` or one canonical config owner per package, rejecting direct environment-variable reads (except read-only static bundler DCE flags) and hard-coded environment values from `environments/*.json` outside config owners, with anti-bypass validation on `shipping.config_owners`.
- Run in the whole-project full check (`validate_whole_project`), in quick checks (`validate_suppressions`), and via `python3 .hooks/hard-eng.py env-config`, and protect `environments/` in `change_size.py`.

Non-goals: no detection of hosting from manifests or workflows, no automatic rewrites of existing `hard-eng.gates.json` during scaffold updates, no modifications to external repositories, no runtime shell/workflow emulation, and no project-specific names, domains, identifiers, or personal data in Hard Eng files or tests.

## Sources + coverage

Sources: N/A — user requests in this thread are the only source.
Deliverables: None

## Repository context

Owners: `.hooks/env_config.py` (stdlib-only top-level policy validation, activation, `environments/` validation, full/quick checks, and `env-config` CLI), `.hooks/env_config_values.py` (strict JSON loading, stdlib URL/loopback parsing, secret key/value detection, and key classification), `.hooks/env_config_parity.py` (recursive parity, hosted value checks, and production isolation), `.hooks/env_config_dotenv.py` (tracked `.env*` hygiene and `git check-ignore` coverage), `.hooks/env_config_reads.py` (pattern-based multi-language env-read scanner and string-literal extractor), `.hooks/env_config_scan.py` (segment-strict `config_owners` validation, exempt path rules, and linear hard-coded value scanning), `.hooks/shipping.py` (`_OPTIONAL_KEYS` and lazy `_policy` validation), `.hooks/whole_project.py` (`validate_whole_project` call), `.hooks/comments.py` (`validate_suppressions` quick check), `.hooks/change_size.py` (`environments` protected directory and root path), `.hooks/ci_jobs.py` (`env-config` CLI registration), `.hooks/gate_runner.py` and `.hooks/deliver.py` (`env-config` dispatch), `pyproject.toml` (`known_first_party`), `.agents/skills/he/references/requirements.md` (`HE-ENV-CONFIG` definition), `.agents/skills/he/references/env-config.md` (full spec), `.agents/skills/he/references/integrations.md`, `.agents/skills/he/references/plan-checks.md`, `.agents/skills/he-ship/references/checks.md`, `README.md`, `tests/test_env_config.py`, `tests/test_env_config_files.py`, `tests/test_env_config_dotenv.py`, and `tests/test_env_config_scan.py`.
Same cause: N/A — new enforcement gate preventing scattered env-var reads, environment drift, leaked secrets, and production sharing a backend with another environment.
Single source: `HE-ENV-CONFIG` is defined once in `.agents/skills/he/references/requirements.md` (with detailed specification in `.agents/skills/he/references/env-config.md`); orchestration lives in `.hooks/env_config.py`; JSON/URL/secret rules live in `.hooks/env_config_values.py`; parity and production isolation live in `.hooks/env_config_parity.py`; dotenv and `.gitignore` hygiene live in `.hooks/env_config_dotenv.py`; env-read and literal extraction live in `.hooks/env_config_reads.py`; owner and hard-coded value scanning live in `.hooks/env_config_scan.py`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous within the maintainer's explicit request to build and simplify the `HE-ENV-CONFIG` gate in Hard Eng, keep it lean and maintainable without runtime emulation, verify with full Hard Eng checks, open the PR and merge it.

Review declined: .hooks/env_config_values.py:560 two URLs that differ only by a dot segment (`/a/../v1`) pass the production isolation check :: URLs are compared in the canonical form a project writes; resolving dot segments is outside the documented comparison, and a real config does not write them.
Review declined: .hooks/env_config_dotenv.py:144 a tracked `.hooks/.env` is not reported :: `.hooks/`, `.agents/` and `.claude/` are Hard Eng's installed folders and every Hard Eng rule exempts them; the secret scans still cover those files.
Review declined: .hooks/env_config_scan.py:224 a URL written with its default port (`:443`) in both the JSON file and the source passes the hard-coded value scan :: the scan matches the canonical URL; an explicit default port in both places is not a realistic config.
Review declined: .hooks/env_config_reads.py:77 a Rust grouped import alias (`use std::{env as name, ...}`) is not followed :: the documented scope follows the direct alias form one step; the full list of import shapes is outside a pattern scan.
Review declined: .hooks/env_config_scan.py:491 quick mode misses a read whose member name changes on a continuation line :: quick mode checks added lines by design; the full check in pre-push and CI reports the read.
Review declined: .hooks/env_config_values.py:346 a custom header value with an opaque token under `webhookCredentials.header` is not reported :: a key named `header` normally holds a header name, and the specification lists it as a setting; the value scan reports `Bearer`, `Basic`, `Token` and known secret prefixes, and a key-name rule cannot judge an opaque value.
Review declined: .hooks/env_config_values.py:337 a public `passwordReset.callbackUrl` is reported as a secret :: a URL inside a section whose name holds a secret word is refused because such a URL can carry a credential; the flat key `passwordResetUrl` passes, so a project change satisfies the rule.

## Acceptance + steps

- [x] A project opts in by declaring environments; hosting manifests, deploy workflows and an empty `shipping.environments` list leave the gate inactive → `tests/test_env_config.py::test_inactive_without_shipping_or_environments`, `tests/test_env_config.py::test_a_project_opts_in_by_declaring_environments_never_by_its_hosting_files` and `tests/test_env_config.py::test_empty_declared_environments_stays_inactive`
- [x] Always require `environments/local.json` and `environments/production.json` when active, and require `environments/staging.json` when staging is declared, present, or required by `trello.json` → `tests/test_env_config.py::test_a_project_opts_in_by_declaring_environments_never_by_its_hosting_files` and `tests/test_env_config.py::test_trello_board_requires_staging_file_and_policy_entry`
- [x] Enforce strict JSON objects, symlink refusal, key-path and type parity (allowing `null` only in `local.json` for scalar keys), placeholder/blank/malformed-URL/loopback refusal, Stripe test/live key hygiene, and secret key/value/JWT/credential rejection → `tests/test_env_config_files.py::test_strict_json_rejects_syntax_duplicates_constants_empty_and_depth`, `tests/test_env_config_files.py::test_parity_checks_missing_keys_types_null_rules_and_array_shapes`, `tests/test_env_config_files.py::test_loopback_hosts_allowed_in_local_and_refused_in_hosted_envs`, and `tests/test_env_config_files.py::test_secret_values_detected_across_prefixes_headers_jwts_and_urls`
- [x] Keep production isolated while other environments may share values and account-level IDs may be shared, with multi-tenant API root and Sentry DSN exemptions → `tests/test_env_config_files.py::test_collisions_detect_urls_ids_and_vendor_hosts_with_api_root_and_sentry_exemptions`, `tests/test_env_config_files.py::test_shared_api_root_fails_when_sibling_project_ids_match` and `tests/test_env_config_files.py::test_only_production_must_be_isolated_and_account_level_ids_may_be_shared`
- [x] Enforce `.env*` hygiene (refuse tracked `.env`/`.env.local`/`.env.*.local`, verify `.gitignore` via `git check-ignore` on root and nested paths, refuse tracked `.env.<env>` outside `environments/`, allow example suffixes) → `tests/test_env_config_dotenv.py::test_gitignore_coverage_accepts_repo_rules_and_refuses_root_only_or_local_exclude` and `tests/test_env_config_dotenv.py::test_tracked_local_dotenv_and_legacy_variants_are_reported`
- [x] Enforce single-owner config discipline across JS/TS/Deno, Python, Dart, Swift, Rust, and Go production files (rejecting scattered env reads outside config owners while exempting tests, build configs, scripts, generated files, comments/strings, and read-only bundler DCE flags; rejecting hard-coded environment values outside config owners; rejecting `**`, filename wildcards, unmatched, or all-encompassing `shipping.config_owners` globs) → `tests/test_env_config_scan.py::test_js_ts_env_reads_and_bundler_dce_allowlist`, `tests/test_env_config_scan.py::test_python_go_rust_dart_swift_env_reads`, `tests/test_env_config_scan.py::test_owner_validation_segment_matching_and_anti_bypass`, and `tests/test_env_config_scan.py::test_hardcoded_value_hits_detect_urls_domains_and_keys_without_leaking_values`
- [x] Wire `HE-ENV-CONFIG` cleanly into `validate_whole_project`, `validate_suppressions` (`--quick`), `python3 .hooks/hard-eng.py env-config`, `shipping.py` optional keys (lazy import), `change_size.py` protected directory (`environments`), and docs/registry with bare-stdlib `-B -S` importability and zero PyYAML dependency → `tests/test_env_config.py::test_quick_check_skips_inactive_runs_full_on_config_and_added_lines_on_source`, `tests/test_env_config.py::test_change_size_protects_environments_and_whole_project_enforces_gate`, and `tests/test_env_config.py::test_all_six_modules_import_with_bare_stdlib_and_shipping_stays_lazy`

## Baseline + execution

Result: Passed
Evidence: Rebased cleanly onto `origin/develop` (`8c0be0174`); shared modules (`gitlab_ci.py`, `workflow_blocking.py`, `source_scan.py`, `whole_project.py` `tracked_files`, `comments.py` diff parsing) match the base, so the diff stays minimal and acyclic.
Execution: Complete — implemented the 6 lean stdlib-only `HE-ENV-CONFIG` modules (`.hooks/env_config.py`, `env_config_values.py`, `env_config_parity.py`, `env_config_dotenv.py`, `env_config_reads.py`, `env_config_scan.py`), minimal call-site wiring in `shipping.py`, `whole_project.py`, `comments.py`, `change_size.py`, `ci_jobs.py`, `gate_runner.py`, and `deliver.py`, documentation and requirement-registry updates, and 4 focused test files.

## Risks + recovery

- Existing hook files (`shipping.py`, `comments.py`, `gate_runner.py`) sit near the `HE-FILE-LENGTH` 1,000-line cap. Recovery: keep all gate logic in the 6 dedicated `env_config*.py` modules (each `<= 650` lines) with minimal wiring in existing hooks.
- A new whole-project rule can fail installed projects on update. Recovery: the gate is opt-in. On 35 installed projects the first draft, which guessed hosting from manifests and workflows, failed 22, and 3 of those held no environment settings; the opt-in gate stays inactive on all 35.
- False positives on Vite/Next DCE flags (`import.meta.env.DEV`, `process.env.NODE_ENV`), shared multi-tenant backend URLs, account-level IDs, or a `local` environment that uses the staging backend. Recovery: exempt read-only DCE expressions, allow a shared API root when a sibling project ID keeps production apart, treat `accountId`/`zoneId`/`tenantId` as shareable, and require isolation for production only.
- Privacy risk of leaking private repository names, domains, or IDs into public `hard-eng`. Recovery: use only synthetic `example.com` fixtures in tests, docs, plans, commits, and PR text, give counts only for installed projects, and verify the full diff before pushing.

## ux_reference

N/A — non-visual harness, CLI, and static-check gate change.

## Verification

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --base origin/develop --plan-stage Complete --quick` and `--static` passed with 0 findings (format, lint, annotations, Pyrefly strict types, focused tests, secrets, complexity, jscpd duplicates, Deptry declarations, Vulture dead code, Semgrep security). The full check passed every gate except one run of `security`, where Semgrep ran out of time on 5 files this change does not touch while 9,409 tests ran beside it; `security` passed when run alone before and after. `tests` passed (9,409 passed) and the performance suite passed (4 passed). `.venv/bin/pytest tests/test_env_config.py tests/test_env_config_files.py tests/test_env_config_dotenv.py tests/test_env_config_scan.py` passed (32 passed). Bare `python3 -B -S` imports all 6 `.hooks/env_config*.py` modules without PyYAML and `import shipping` loads 0 `env_config*` modules. The gate ran read-only on fresh clones of 35 installed projects: 35 inactive, 0 findings.
E2E: Passed — `tests/test_env_config.py::test_cli_command_reports_inactive_clean_and_findings` runs the typed `python3 .hooks/hard-eng.py env-config` command as a child process, and runs the command function on inactive, clean opted-in, and violating synthetic repositories.
Real service: N/A — local static analysis and Git/policy verification gate that calls no outside network service.
Retro: Run a new whole-project rule on the installed projects before its first review. The first draft guessed which projects are hosted and grew a workflow emulator to defend the guess; one read-only run on 35 real projects showed the guess failed 22 of them. A declared opt-in removed the detector, one module and the review dispute at once.

Delivery target: Merge
Delivery: Pending — remote CI proof on the PR, then the guarded merge into `develop`.
