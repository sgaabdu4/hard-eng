# E2E audit protocol, CORS error checks, and opt-in nightly staging E2E

Status: Complete

## Outcome + scope

Add opt-in nightly staging E2E support (`.hooks/nightly_e2e.py`, `hard-eng.gates.json` `nightly_e2e` config, `nightly-e2e` CLI command, deterministic CORS-on-error-response checker, deduplicated cap-limited scrubbed issue filing, session surfacing, and repair-first plan gate with zero work when unconfigured) plus compact E2E skill updates (`.agents/skills/e2e/references/audit-nightly.md`, `.agents/skills/e2e/SKILL.md`, and `.agents/skills/e2e/references/web-resilience.md`) covering delete-reload tombstones, CORS on 4xx/429/5xx, duplicate-call quota accounting, edge inputs, auth-email deliverability, and fast opt-in `/e2e` full-app audits (#1285). Non-goals: running nightly E2E on repos that do not opt in; touching `e2e_ports`/`e2e_accounts` (PR #1266); modifying unrelated hook startup paths.
Journeys: N/A — Hard Eng CLI commands, hooks, and agent skill docs; no product app UI journey.

## Sources + coverage

Sources: hard-eng issue #1285 (problem, suggestion, and both owner comments), read in full
Reviewer: N/A — single GitHub issue source (#1285 with 2 short comments) scoped by the task assignment
Deliverables: None

- #1285 delete + reload cache resurrection and tombstones: In scope — Compact E2E rules and references cover delete-reload tombstones, CORS on 4xx/429/5xx, duplicate-call quota and double-tap safety, edge inputs, auth-email deliverability, fast opt-in `/e2e` full-app audit, and nightly staging setup
- #1285 missing CORS headers on 4xx/429/5xx responses (deterministic API/contract check + web resilience rule): In scope — Deterministic CORS-on-error-response checker fails 4xx/429/5xx responses missing valid `Access-Control-Allow-Origin` when the endpoint serves CORS and passes valid or non-CORS responses
- #1285 duplicate mutation calls, quota double-charging, and double-tap freezes: In scope — Compact E2E rules and references cover delete-reload tombstones, CORS on 4xx/429/5xx, duplicate-call quota and double-tap safety, edge inputs, auth-email deliverability, fast opt-in `/e2e` full-app audit, and nightly staging setup
- #1285 edge-input matrix and auth-email deliverability (SPF/DKIM/DMARC): In scope — Compact E2E rules and references cover delete-reload tombstones, CORS on 4xx/429/5xx, duplicate-call quota and double-tap safety, edge inputs, auth-email deliverability, fast opt-in `/e2e` full-app audit, and nightly staging setup
- #1285 fast opt-in `/e2e` full-app audit mode (shared persistent browser, parallel route sweep, zero-token listeners, targeted edge probes, red-bordered screenshots only on real findings): In scope — Compact E2E rules and references cover delete-reload tombstones, CORS on 4xx/429/5xx, duplicate-call quota and double-tap safety, edge inputs, auth-email deliverability, fast opt-in `/e2e` full-app audit, and nightly staging setup
- #1285 comment 1 opt-in `hard-eng.gates.json` config (disabled by default for libraries, CLIs, and repos without a hosted staging target): In scope — Opt-in `nightly_e2e` config schema in `hard-eng.gates.json` validates hosted staging settings and stays disabled with zero work when absent
- #1285 comment 1 scheduled deterministic GitHub Actions workflow template with `e2e-cleanup` and CLI render/validate: In scope — CLI `nightly-e2e` renders and validates the opt-in nightly workflow template with pinned checkout, minimal permissions, `e2e-cleanup`, and deduplicated issue filing
- #1285 comment 1 one confirm retry filtering transient blips and separating timeout/infra failures from product bugs: In scope — Deterministic failure fingerprinting, confirm-retry transient filtering, open-issue deduplication, and `HE-SEND-LIMIT` per-run issue cap
- #1285 comment 1 fingerprint deduplication and `HE-SEND-LIMIT` per-night cap (default max 5/run): In scope — Deterministic failure fingerprinting, confirm-retry transient filtering, open-issue deduplication, and `HE-SEND-LIMIT` per-run issue cap
- #1285 comment 1 scrubbed evidence (URL, HTTP status/CORS headers, console/network duplicate-call summary, red-bordered screenshot on confirmed findings only, zero secrets/PII): In scope — Scrubbed evidence formatter attaches URL, HTTP status/CORS headers, console/network duplicate-call summary, and confirmed-only screenshots with zero secrets or PII
- #1285 comment 2 surface open `nightly-e2e` issues at `session` and planning and repair-first gate refusing new feature work unless `Closes #<n>` or explicit user deferral (`N/A — user, this session: ...`): In scope — Repair-first gate and session surfacing list open `nightly-e2e` issues and refuse new feature work unless `Closes #<n>` or explicit user deferral, adding zero work when unconfigured
- #1285 suggestion 1 pairing delete + reload tombstone assertions with offline-first gate: Proposal — captured in `.agents/skills/e2e/references/web-resilience.md` and `.agents/skills/e2e/references/audit-nightly.md` rather than a static source gate because local-storage/IndexedDB/SQLite tombstone contracts cannot be proved statically without false positives; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)

## Repository context

Owners: `.hooks/nightly_e2e.py` (new owner for nightly E2E config, fingerprinting, confirm retry, scrubbing, CORS error checks, workflow template, issue filing, session notice, and repair-first gate); `.hooks/project_files.py` (`NIGHTLY_CONFIGS` runtime map); `.hooks/gate_config.py` (`GateConfig` under `TYPE_CHECKING` + lazy `nightly_e2e` validation in `load_groups`); `.hooks/agent_hooks.py` (lazy `session` notice in `gate_status`); `.hooks/plans.py` and `.hooks/plan_runs.py` (lazy repair-first gate in `validate_plans` + extracted `refuse_stage`); `.hooks/deliver.py` (lazy `nightly-e2e` CLI dispatch); `pyproject.toml` (`known_first_party`); `.agents/skills/e2e/SKILL.md`, `.agents/skills/e2e/references/web-resilience.md`, `.agents/skills/e2e/references/audit-nightly.md`; `tests/test_nightly_e2e.py`, `tests/agent_doc_text.py`, `tests/test_agent_doc_cases.py`.
Same cause: N/A — new E2E audit, nightly workflow, and repair-first gate feature (#1285); no broken existing code fixed.
Single source: Secret patterns reuse `.hooks/secret_text.py` (`SECRET_VALUE_RE`, `SECRET_WEBHOOK_URL_RE`, `GOOGLE_API_KEY_RE`, `URL_CREDENTIAL_PARAM_KEYS`, `is_jwt_token`, `parse_url_safe`, `is_secret_value`); forge detection/CLI reuse `.hooks/forge.py` and `.hooks/shipping.py`; hosted E2E cleanup reuses `.hooks/e2e_cleanup.py`; user-skip quoting reuses `.hooks/plan_runs.py` (`PERSON_QUOTE`); pinned `actions/checkout` SHA matches `.hooks/ci_setup.py` and `.github/workflows/tool-pins.yml`; nightly config state lives once in `project_files.NIGHTLY_CONFIGS`. Searched `.hooks/` and `.agents/skills/e2e/` for duplicate nightly/CORS helpers; none exist.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — coordinator assignment for Hard Eng issue #1285, backed by standing authority in `docs/adr/0003-the-codebase-is-the-agents-own.md` ("This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it."); hold locally without pushing, opening PR, merging, or watching.

## Acceptance + steps

- [x] Opt-in `nightly_e2e` config schema in `hard-eng.gates.json` validates hosted staging settings and stays disabled with zero work when absent (#1285 comment 1) → `tests/test_nightly_e2e.py::test_nightly_config_opt_in_and_validation` passes for absent/disabled, valid hosted config with defaults, and invalid config rejections (localhost URL, embedded secret, unknown key, cap out of range, bad cron/workflow path).
- [x] Deterministic failure fingerprinting, confirm-retry transient filtering, open-issue deduplication, and `HE-SEND-LIMIT` per-run issue cap (#1285 comment 1) → `tests/test_nightly_e2e.py::test_fingerprint_dedup_confirm_retry_and_send_limit_cap` verifies stable fingerprints, 1 confirm retry filtering blips and separating infra failures from product bugs, open-issue and within-run deduplication, and default max-5 per-run cap.
- [x] Scrubbed evidence formatter attaches URL, HTTP status/CORS headers, console/network duplicate-call summary, and confirmed-only screenshots with zero secrets or PII (#1285 comment 1) → `tests/test_nightly_e2e.py::test_scrubbed_evidence_strips_secrets_pii_and_keeps_confirmed_screenshot` verifies every required field is present, screenshots appear only on confirmed findings, and emails, phones, JWTs, auth headers, provider keys, query tokens, and local home paths are stripped.
- [x] Deterministic CORS-on-error-response checker fails 4xx/429/5xx responses missing valid `Access-Control-Allow-Origin` when the endpoint serves CORS and passes valid or non-CORS responses (#1285 problem 2 + suggestion 1) → `tests/test_nightly_e2e.py::test_cors_error_response_check_live_and_offline` passes for both live HTTP error probes and offline `--responses` JSON input via `hard-eng.py nightly-e2e cors-check`.
- [x] CLI `nightly-e2e` renders and validates the opt-in nightly workflow template with pinned checkout, minimal permissions, `e2e-cleanup`, and deduplicated issue filing (#1285 comment 1) → `tests/test_nightly_e2e.py::test_workflow_template_render_validate_and_cli_filing` verifies `render-workflow`, `validate-workflow`, `e2e_cleanup.e2e_cleanup_hits`, and `file-issues` across GitHub and GitLab stubs.
- [x] Repair-first gate and session surfacing list open `nightly-e2e` issues and refuse new feature work unless `Closes #<n>` or explicit user deferral, adding zero work when unconfigured (#1285 comment 2) → `tests/test_nightly_e2e.py::test_repair_first_gate_and_session_surfacing_zero_overhead_when_unconfigured` proves zero imports/subprocesses when unconfigured, session surfacing when enabled, refusal on unaddressed open issues at Ready/Complete, and pass on `Closes #<n>`, quoted `Nightly E2E: N/A — user, this session: ...`, or Draft planning.
- [x] Compact E2E rules and references cover delete-reload tombstones, CORS on 4xx/429/5xx, duplicate-call quota and double-tap safety, edge inputs, auth-email deliverability, fast opt-in `/e2e` full-app audit, and nightly staging setup (#1285 problem 1-5 + suggestion 2-3 + comment 1-2) → `tests/test_skill_links.py::test_distributed_skill_links_resolve`, `tests/test_skill_links.py::test_documented_commands_and_flags_exist`, `tests/test_skill_links.py::test_distributed_skills_fit_the_codex_skill_limit`, `tests/test_instruction_text.py::test_hard_eng_instruction_files_are_clean`, and `tests/test_agent_doc_cases.py::test_each_question_reference_names_a_question_case` pass with `SKILL.md` at 7,318/8,000 bytes and minimal diff.
- [x] Logic: unconfigured hook work stays at or below base counts and every modified file stays at or below 1,000 lines → N/A — measured by `hook_work.py --base origin/develop` (`counts head <= base: yes` on `pre-push`, `session`, and `guard`), `wc -l` (max 1,000 lines), `check --base origin/develop --plan-stage Complete`, and `challenge --local`.

## Baseline + execution

Result: Passed
Evidence: Base `origin/develop` (`d99b930fcd2ab6bc9d663cd00d0eb581a515cd46`); after initializing worktree submodules (`git submodule update --init --recursive`) and `uv sync --locked`, `uv run --no-sync pytest -q -p no:cacheprovider -n 4 tests/test_e2e_cleanup.py tests/test_skill_links.py tests/test_instruction_text.py tests/test_plan_controls.py` passed (130 passed in 14.18s).
Execution: Single builder. Order: (1) commit Ready plan; (2) commit failing red-first tests in `tests/test_nightly_e2e.py`; (3) implement `.hooks/nightly_e2e.py`, hook wiring, CLI dispatch, and `pyproject.toml`; (4) update E2E skill and references + Writing Great Skills Reader pass (max 2 passes); (5) verify focused pytest with branch coverage, static gates, `hot-paths`, `hook_work.py`, `Complete` check, and closing `challenge --local`.

## Risks + recovery

- Hook startup latency / `hook_work.py` regression: mitigated by keeping `nightly_e2e` strictly lazy-imported behind pure bytecode guards (`"nightly_e2e" in config` and `if NIGHTLY_CONFIGS:`), adding zero calls, imports, file opens, process starts, git starts, or regex compiles when unconfigured.
- File length (`HE-FILE-LENGTH`, 1,000-line cap): `.hooks/gate_config.py` is near 1,000 lines; keep shared `NIGHTLY_CONFIGS` in `.hooks/project_files.py` and keep every edited file strictly `<= 1,000` lines.
- Overlap with PR #1266: keep `.agents/skills/e2e/SKILL.md` diff minimal (concise routing lines only) and avoid touching `e2e_ports`/`e2e_accounts`.
- Offline/CI forge queries: degrade gracefully in `session` and skip live forge lookup in CI when no forge token is exported.
- Recovery: revert branch commits; no external state or remote mutations performed.

## ux_reference

N/A — no app UI or visual screen changes; this change adds CLI/hook checks and Markdown skill documentation.

## Verification

Result: Passed
Evidence: Rebased onto `origin/develop` (`cf7572b92`); focused pytest passed (`670 passed` across `test_nightly_e2e.py`, `test_skill_links.py`, `test_instruction_text.py`, `test_agent_doc_cases.py`, `test_plan_controls.py`, `test_e2e_cleanup.py`, `test_plans.py`, `test_plan_runs.py`, `test_plan_parent.py`, `test_agent_hooks.py`, `test_gate_hygiene.py`, `test_gate_speed.py`, `test_rules_then_gates.py`); `tests/test_nightly_e2e.py` 6 passed at 92% branch coverage on `.hooks/nightly_e2e.py`; `tests/test_agent_doc_cases.py` 101 passed; Codex `tests/agent_checks.py --client codex --judge --case nightly-e2e-rules` passed (`PASS nightly-e2e-rules #1`; Claude `--judge` skipped because `claude auth status` is logged out on this host); Writing Great Skills Reader completed 2 passes; `hot-paths` reported 0 findings; `pyrefly check` 0 errors across the repo; `hook_work.py --base origin/develop` passed (`pre-push`, `session`, and `guard` all `counts head <= base: yes` and `CPU difference inside the control band: yes`); every touched file is `<= 1,000` lines and `.agents/skills/e2e/SKILL.md` is 7,318/8,000 bytes.
E2E: N/A — Hard Eng CLI/hook checks and skill docs with no app UI journey; end-to-end CLI/HTTP/git/forge flows are exercised in `tests/test_nightly_e2e.py`.
Real service: Passed — GitHub CLI (`gh`): ran read-only `nightly_e2e.list_open_nightly_issues(Path('.'))` against this public repository (returned 0 open `nightly-e2e` issues cleanly) and parsed a real open public issue (`#1286`, `https://...`) via `shipping.gh(..., "issue", "list", "--state", "open", "--json", "number,title,url,body", "--limit", "1")` into `nightly_e2e._parse_open_issues`, confirming exact field parity (`number`, `title`, `url`, `body`) with the test stub; write/issue-create and auth-refusal calls were not sent against the public repository to avoid creating spurious public issues.
AI calls: N/A — deterministic code and Markdown skill docs only; nightly workflow runs with zero LLM tokens.
Retro: (1) Class-syntax `TypedDict` triggered Vulture 60%-confidence unused-variable hits on string-indexed keys; switching to functional `TypedDict(...)` cleared `./dead-code`. (2) Adding one runtime `NotRequired[JsonObject]` key to `GateConfig` in `.hooks/gate_config.py` added ~85 startup Python calls on `session` and `pre-push`; placing `Report`/`Gate`/`Group`/`GateConfig` `TypedDict` definitions under `if TYPE_CHECKING:` cut ~1,300–2,600 hook startup calls while keeping `pyrefly check` at 0 errors. (3) First Codex `--judge` run caught an unasked phrase ("zero overhead") in our rubric; aligning prompt and rubric passed immediately.

Delivery target: Merge
Delivery: Pending — required remote proof.
