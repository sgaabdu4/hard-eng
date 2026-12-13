# Enforce E2E env ports, own-process teardown and hosted account restoration

Status: Ready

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

## Repository context

Owners: `.hooks/e2e_cleanup.py` (checks and CLI helper), `.hooks/whole_project.py` (full-check dispatch), `tests/test_e2e_cleanup.py` (tests), `.agents/skills/e2e/SKILL.md`, `.agents/skills/e2e/references/local-servers.md` and `.agents/skills/e2e/references/hosted-data.md` (skill docs).
Same cause: `.hooks/e2e_cleanup.py` only checked hosted CI jobs for the presence of `e2e-cleanup` without checking `if: always()`, checked no E2E config/script for hard-coded localhost ports or port/name teardown kills, and checked no hosted E2E spec for un-restored password/role/session mutations. Searched `.hooks/whole_project.py`, `.hooks/e2e_cleanup.py`, `.hooks/e2e_writes.py`, `.hooks/local_stack.py`, `.hooks/local_stack_setup.py` and `.agents/skills/e2e/` for other E2E cleanup owners; no duplicate owner exists (`local_stack.py` owns Docker local stacks, `e2e_writes.py` owns Playwright UI-vs-API writes).
Single source: `.hooks/e2e_cleanup.py` owns all E2E cleanup, port, teardown and hosted account-restoration rules, dispatched once from `.hooks/whole_project.py`; `.agents/skills/e2e/references/local-servers.md` owns local E2E server port and teardown guidance; `.agents/skills/e2e/references/hosted-data.md` owns hosted E2E data and account-restoration guidance.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — coordinator brief: "Act as the implementation sub-agent for this task... Issue: #1135 of sgaabdu4/hard-eng, items 14 and 15 only... When done: Complete check, a clean review round, push after it is clean, open the PR into develop (Refs #1135)... Do not merge or watch."

## Acceptance + steps

- [ ] Regression: local E2E configs and E2E scripts that hard-code a localhost server port without an env var or free-port helper are refused (changes `.hooks/e2e_cleanup.py` and `.hooks/whole_project.py`) → `tests/test_e2e_cleanup.py::test_local_e2e_config_with_hardcoded_port_fails`
- [ ] Env-port and free-port E2E configs pass while near-misses (non-port env vars, partial env usage, constant ports, hard-coded command flags) still fail → `tests/test_e2e_cleanup.py::test_local_e2e_port_env_and_free_port_forms_and_near_misses`
- [ ] Regression: E2E teardown killing servers by port or process name is refused while killing its own started process passes (changes `.hooks/e2e_cleanup.py` and `.hooks/whole_project.py`) → `tests/test_e2e_cleanup.py::test_e2e_teardown_killing_by_port_or_name_fails_and_own_pid_passes`
- [ ] Regression: hosted E2E CI cleanup steps and downstream cleanup jobs without `if: always()` are refused (changes `.hooks/e2e_cleanup.py`) → `tests/test_e2e_cleanup.py::test_hosted_e2e_cleanup_step_requires_if_always`
- [ ] Regression: hosted E2E specs that change a password, role or session without restoring it in an always-run block are refused (changes `.hooks/e2e_cleanup.py` and `.hooks/whole_project.py`) → `tests/test_e2e_cleanup.py::test_hosted_e2e_spec_mutating_account_state_requires_always_run_restore`
- [ ] Always-run account restoration passes while near-misses (inline restore, catch-only, unrelated finally, sibling describe, partial restore) still fail, and leftovers reports un-restored account counts → `tests/test_e2e_cleanup.py::test_hosted_e2e_account_restore_valid_forms_and_near_misses`
- [ ] The E2E skill links a local-servers reference documenting env-port, free-port and own-process teardown forms within the skill size ceiling → `tests/test_skill_links.py::test_distributed_skill_links_resolve` + `tests/test_look_craft.py::test_always_loaded_text_keeps_its_size`
- [ ] Hosted E2E reference documents always-run restoration of passwords, roles and sessions, `if: always()`, and checking account state in `e2e.leftovers` → `tests/test_skill_links.py::test_distributed_skill_links_resolve` + `biome ci --config-path .agents/biome.json .agents/skills`
- [ ] Hook work proof shows no added imports, file opens, process starts or regex compiles on session, stop, pre-push and guard → N/A — `hook_work.py` verdict lines, not a test

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --base origin/develop --plan-stage Draft` on `origin/develop` `aa59b5505` with this plan: exit 0 (`secrets-history` and `secrets-files` passed; package gates skipped because no package files changed yet).
Execution: one builder; commit plan first, then red regression tests for items 14 and 15, then Item 14 implementation, then Item 15 implementation, then skill docs (sending the rule-text commit to the coordinator for the Writing Great Skills Reader); verify with focused tests, static checks, `hook_work.py`, `check --plan-stage Complete` and `challenge --local`.

## Risks + recovery

False positives on ordinary login flows (filling a Password field or calling `signInWithPassword`) or on `scripts/local-stack.sh` (generated Docker stack script) or valid env-port fallbacks; mitigated by scoping password/role/session detection to mutations (not sign-in), scoping port checks to E2E configs/scripts (not `local-stack.sh`), and adding explicit valid and near-miss test cases for each accepted form. Recovery: revert commits; no external state is modified.

## ux_reference

N/A — no screen; full-check rule code and Markdown skill documentation only.

## Verification

Result: Pending
Evidence: Pending implementation and focused checks.
E2E: N/A — Hard Eng CLI rule checks and skill docs only; no app E2E surface.
Real service: N/A — no external service calls are added or changed.
AI calls: N/A — no AI or paid-media calls are added or changed.
Retro: Pending task end.

Delivery target: Merge
Delivery: Pending — required remote proof.
