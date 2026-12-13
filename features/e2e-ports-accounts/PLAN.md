# Enforce E2E env ports, own-process teardown and hosted account restoration

Status: Complete

## Outcome + scope

Enforce two E2E safety rules in the full project check (`.hooks/e2e_cleanup.py` called from `.hooks/whole_project.py`) and document them in the E2E skill: (1) refuse E2E configs (`playwright.config.*`, `cypress.config.*`) and E2E scripts that hard-code a localhost server port without reading an environment variable or a free-port helper, or whose teardown kills servers by port or process name instead of the process it started; (2) require hosted E2E CI cleanup steps to use `if: always()` and refuse hosted E2E specs that mutate a password, role or session without restoring it in an always-run block (`finally`, `afterEach`, `afterAll`, Cypress `after`, or Python `finally`/teardown). Non-goals: other items of #1135, Stop or pre-push hook changes, new CLI subcommands, and new language parsers.
Journeys: N/A — no product user journey; these are Hard Eng full-check rules and E2E skill references.

## Sources + coverage

Sources: hard-eng issue #1135, items 14 and 15, read in full (items 1–13 and 16–22 excluded by the coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md))
Reviewer: N/A — one small source (two items of #1135, already triaged by the coordinator).
Deliverables: None

- #1135 item 14 E2E config takes a free port from the environment and check refuses hard-coded localhost port: In scope — Regression: local E2E configs and E2E scripts that hard-code a localhost server port without an env var or free-port helper are refused
- #1135 item 14 near-misses for env-port and free-port forms: In scope — Env-port and free-port E2E configs pass while near-misses (non-port env vars, partial env usage, constant ports, hard-coded command flags) still fail
- #1135 item 14 teardown stops only the servers its own run started: In scope — Regression: E2E teardown killing servers by port or process name is refused while killing its own started process passes
- #1135 item 14 document the env-port form in the E2E skill: In scope — The E2E skill links a local-servers reference documenting env-port, free-port and own-process teardown forms within the skill size ceiling
- #1135 item 15 hosted E2E CI cleanup runs in an always-run step: In scope — Regression: hosted E2E CI cleanup steps and downstream cleanup jobs without `if: always()` are refused
- #1135 item 15 hosted E2E specs restoring mutated passwords, roles and sessions in an always-run block: In scope — Regression: hosted E2E specs that change a password, role or session without restoring it in an always-run block are refused
- #1135 item 15 near-misses for always-run restoration and leftovers check: In scope — Always-run account restoration passes while near-misses (inline restore, catch-only, unrelated finally, sibling describe, partial restore) still fail, and leftovers reports un-restored account counts
- #1135 item 15 document hosted account restoration and leftovers in hosted-data.md: In scope — Hosted E2E reference documents always-run restoration of passwords, roles and sessions, `if: always()`, and checking account state in `e2e.leftovers`
- #1135 item 15 hosted E2E CI job and always-run checks for .gitlab-ci.yml: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); e2e_cleanup reads only GitHub Actions workflows (`.github/workflows/*.yml` and `.yaml`), and GitLab pipeline support belongs in its own follow-up

## Repository context

Owners: `.hooks/e2e_cleanup.py` (run tag, leftovers CLI, hosted CI check and re-exports), `.hooks/e2e_ports.py` (local E2E port and teardown checks), `.hooks/e2e_accounts.py` (hosted E2E spec account-restoration checks), `.hooks/whole_project.py` (full-check dispatch), `pyproject.toml` (`known_first_party`), `tests/test_e2e_cleanup.py` (tests), `.agents/skills/e2e/SKILL.md`, `.agents/skills/e2e/references/local-servers.md` and `.agents/skills/e2e/references/hosted-data.md` (skill docs).
Same cause: `.hooks/e2e_cleanup.py` only checked hosted CI jobs for the presence of `e2e-cleanup` without checking `if: always()`, checked no E2E config/script for hard-coded localhost ports or port/name teardown kills, and checked no hosted E2E spec for un-restored password/role/session mutations. Searched `.hooks/whole_project.py`, `.hooks/e2e_cleanup.py`, `.hooks/e2e_writes.py`, `.hooks/local_stack.py`, `.hooks/local_stack_setup.py` and `.agents/skills/e2e/` for other E2E cleanup owners; no duplicate owner exists (`local_stack.py` owns Docker local stacks, `e2e_writes.py` owns Playwright UI-vs-API writes).
Single source: `.hooks/e2e_cleanup.py`, `.hooks/e2e_ports.py` and `.hooks/e2e_accounts.py` own all E2E cleanup, port, teardown and hosted account-restoration rules, dispatched once from `.hooks/whole_project.py`; `.agents/skills/e2e/references/local-servers.md` owns local E2E server port and teardown guidance; `.agents/skills/e2e/references/hosted-data.md` owns hosted E2E data and account-restoration guidance; `.agents/skills/e2e/references/browser.md` owns the browser step/capture/signin reference while `.agents/skills/e2e/SKILL.md` keeps the reused-build, session and credential rules inline.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — coordinator brief: "Act as the implementation sub-agent for this task... Issue: #1135 of sgaabdu4/hard-eng, items 14 and 15 only... When done: Complete check, a clean review round, push after it is clean, open the PR into develop (Refs #1135)... Do not merge or watch."

## Acceptance + steps

- [x] Regression: local E2E configs and E2E scripts that hard-code a localhost server port without an env var or free-port helper are refused (changes `.hooks/e2e_cleanup.py` and `.hooks/whole_project.py`) → `tests/test_e2e_cleanup.py::test_local_e2e_config_with_hardcoded_port_fails`
- [x] Env-port and free-port E2E configs pass while near-misses (non-port env vars, partial env usage, constant ports, hard-coded command flags) still fail → `tests/test_e2e_cleanup.py::test_local_e2e_port_env_and_free_port_forms_and_near_misses`
- [x] Regression: E2E teardown killing servers by port or process name is refused while killing its own started process passes (changes `.hooks/e2e_cleanup.py` and `.hooks/whole_project.py`) → `tests/test_e2e_cleanup.py::test_e2e_teardown_killing_by_port_or_name_fails_and_own_pid_passes`
- [x] Regression: hosted E2E CI cleanup steps and downstream cleanup jobs without `if: always()` are refused (changes `.hooks/e2e_cleanup.py`) → `tests/test_e2e_cleanup.py::test_hosted_e2e_cleanup_step_requires_if_always`
- [x] Regression: hosted E2E specs that change a password, role or session without restoring it in an always-run block are refused (changes `.hooks/e2e_cleanup.py` and `.hooks/whole_project.py`) → `tests/test_e2e_cleanup.py::test_hosted_e2e_spec_mutating_account_state_requires_always_run_restore`
- [x] Always-run account restoration passes while near-misses (inline restore, catch-only, unrelated finally, sibling describe, partial restore) still fail, and leftovers reports un-restored account counts → `tests/test_e2e_cleanup.py::test_hosted_e2e_account_restore_valid_forms_and_near_misses`
- [x] Hosted Python E2E specs accept pytest `yield` fixtures (local and `conftest.py`), `request.addfinalizer` and `addCleanup` while refusing unused, setup-only or unrelated teardowns → `tests/test_e2e_cleanup.py::test_hosted_python_e2e_accepts_pytest_yield_finalizer_addcleanup_and_conftest`
- [x] `port: 0` and `.listen({ port: 0 })` count as free-port helpers while still refusing a hard-coded `webServer` port beside them → `tests/test_e2e_cleanup.py::test_port_zero_and_listen_port_zero_count_as_free_port_helpers`
- [x] `check_leftovers` refusals name changed accounts as well as tagged rows → `tests/test_e2e_cleanup.py::test_check_leftovers_refusal_names_accounts_and_tagged_rows`
- [x] The E2E skill links a local-servers reference documenting env-port, free-port and own-process teardown forms within the skill size ceiling, while keeping the reused-build and browser session rules inline → `tests/test_skill_links.py::test_distributed_skill_links_resolve` + `tests/test_look_craft.py::test_always_loaded_text_keeps_its_size` + `tests/test_browser.py::test_skills_point_to_the_command`
- [x] Hosted E2E reference documents always-run restoration of passwords, roles and sessions, `if: always()`, and checking account state in `e2e.leftovers` → `tests/test_skill_links.py::test_distributed_skill_links_resolve` + `biome ci --config-path .agents/biome.json .agents/skills`
- [x] Hook work proof shows no added imports, file opens, process starts or regex compiles on session, stop, pre-push and guard → N/A — `hook_work.py` verdict lines, not a test

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --base origin/develop --plan-stage Draft` on `origin/develop` `aa59b5505` with this plan: exit 0 (`secrets-history` and `secrets-files` passed; package gates skipped because no package files changed yet).
Execution: one builder; commit plan first, then red regression tests for items 14 and 15, then Item 14 implementation, then Item 15 implementation, then skill docs (sending the rule-text commit to the coordinator for the Writing Great Skills Reader); verify with focused tests, static checks, `hook_work.py`, `check --plan-stage Complete` and `challenge --local`.

## Risks + recovery

False positives on ordinary login flows (filling a Password field or calling `signInWithPassword`) or on `scripts/local-stack.sh` (generated Docker stack script) or valid env-port fallbacks; mitigated by scoping password/role/session detection to mutations (not sign-in), scoping port checks to E2E configs/scripts (not `local-stack.sh`), and adding explicit valid and near-miss test cases for each accepted form. Recovery: revert commits; no external state is modified.

## ux_reference

N/A — no screen; full-check rule code and Markdown skill documentation only.

## Verification

Result: Passed
Evidence: Red then green: Commit `7a483493d` failed 37/63 cases before fixes (`a193e51f3` + `111757c6c` -> 63/63 pass); skills-reader code faults each failed red first (`a9bed87e5` 5 failed -> `841904773` 9/9 pass; `0b35c8235` 3 failed -> `c90d2ff3f` 38/38 port tests pass; `0ca39ca78` 1 failed -> `63ffa78a6` 4/4 leftovers tests pass). Focused tests at `62d895c2e`: `uv run pytest -q tests/test_e2e_cleanup.py` 77 passed (16.80s); `tests/test_skill_links.py` + `tests/test_look_craft.py::test_always_loaded_text_keeps_its_size` + `tests/test_browser.py::test_skills_point_to_the_command` 19 passed (15.94s); earlier `test_e2e_writes.py`, `test_local_stack.py`, `test_typescript_sources.py` and `hook-text` 100 passed. Static checks at `62d895c2e`: `ruff format --check`, `ruff check`, complexity (`C901<=10`, `PLR0912<=12`, `PLR0915<=50`), annotations (`ANN,TID251,RUF017,ASYNC210`), `pyrefly check` (0 diagnostics), `deptry` (0 issues across 277 files), `vulture` (0 findings), `jscpd` (0 clones across 4 files), `biome ci .agents/skills` (231 files, 0 fixes; `SKILL.md` is 6,373 bytes <= 6,737). Semgrep `performance.yaml` + `p/python` (163 rules) on `.hooks/e2e_cleanup.py`, `.hooks/e2e_ports.py`, `.hooks/e2e_accounts.py`, `.hooks/whole_project.py`: 0 findings, 0 timeouts (`await-in-loop-python` max 1.146s under load; 0.149s-0.675s idle). Hook work proof on one installed project (`hook_work.py --base origin/develop` at head `62d895c2e`): `session: counts head <= base: yes; CPU difference inside the control band: yes` (134 imports, 138 opens, 7 procs, 606 regexes); `guard: counts head <= base: yes; CPU difference inside the control band: yes` (14/14/0/27); `pre-push: counts head <= base: yes; CPU difference inside the control band: yes` (572,381 calls, 431 imports, 659 opens, 26 procs, 1683 regexes, exact match); `stop: no verdict, the hook found nothing to check` (67/67/7/129, exact match). Full test suite, performance and security gates run in CI (`shipping.pre_push_checks: "ci"`).
E2E: N/A — Hard Eng CLI rule checks and skill docs only; no app E2E surface.
Real service: N/A — no external service calls are added or changed.
AI calls: N/A — no AI or paid-media calls are added or changed.
Retro: (1) Semgrep `await-in-loop-python` timed out on the 911-line `.hooks/e2e_cleanup.py` -> split into `.hooks/e2e_ports.py` and `.hooks/e2e_accounts.py` (`0fb52ead4`), dropping match time from 2.04s/timeout to 0.15-0.68s idle (1.15s loaded) with 0 timeouts. (2) Writing Great Skills Reader on `41ea07bb9` caught 3 code gaps (Python teardown forms, `port: 0`/`.listen({ port: 0 })`, `check_leftovers` message) and lost meaning in `SKILL.md` -> added red tests first (`tests/test_e2e_cleanup.py::test_hosted_python_e2e_accepts_pytest_yield_finalizer_addcleanup_and_conftest`, `::test_port_zero_and_listen_port_zero_count_as_free_port_helpers`, `::test_check_leftovers_refusal_names_accounts_and_tagged_rows`), fixed each in its own commit, restored the reused-build rule inline in `SKILL.md` while keeping line 31 inline for `tests/test_browser.py::test_skills_point_to_the_command`. (3) Initial `ISC004` and `C901` lint hits during build -> resolved before commit (`ruff check`, complexity gate pass). (4) All-4-entry `hook_work.py` hit 900s on a loaded machine -> split runs with `--entry` per `AGENTS.override.md`, all verdicts `yes`.

Delivery target: Merge
Delivery: Pending — required remote proof.
