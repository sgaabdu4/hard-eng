# Worker secret rules, pre-worker key-file check, and board-only client questions

Status: Draft

## Outcome + scope

Fix items 18 and 19 from `#1135` so workers never ask a person for secrets, coordinators check required key files before starting workers, and client questions stay on the Trello board rather than owner chat. Specifically: (1) add the rule that workers never ask for secrets and instead report missing key files to the coordinator in `.claude/rules/subagents.md` and `.agents/skills/trello-coordinator/references/run.md`; (2) add a pre-worker key-file check in `.agents/skills/trello-coordinator/scripts/trello_board/health.py` that checks every `browser.roles.*.env_file` declared in `hard-eng.gates.json` plus any optional `keyFiles` list in `trello.json` (`config.py`, `references/commands.md`), reporting missing or empty files in `notChecked` with `healthy: false`; and (3) add the client-questions-on-board / chat-only-for-secrets-sign-ins-and-owner-decisions / board-comment-link rule to `.agents/skills/trello-coordinator/SKILL.md` (keeping `SKILL.md` at or below its 5,057-byte cap) and `references/run.md`. Non-goals: changing any other `#1135` item (1–17, 20–22), touching `.hooks/`, adding a `command_guard` hook guard (deferred until a host marks worker threads in hook payloads), guessing undeclared `.env` filenames, or growing always-loaded `SKILL.md` past 5,057 bytes.
Journeys: N/A — Trello coordinator CLI health check and agent rule/skill text only; no user-facing app screen or cross-channel user journey.

## Sources + coverage

Sources: issue #1135 (items 18 and 19), read in full; the coordinator's batch-2 message, rulings, and common brief for this session, read in full; the session triage notes for #1135 (items 18 and 19), read in full
Reviewer: Pending — coordinator started the second reader on `e4927535f`; waiting for its list before Ready.
Deliverables: None

- #1135 item 18, subagent rule that workers never ask for secrets and report missing key files to the coordinator (`.claude/rules/subagents.md`, `trello-coordinator/references/run.md`): In scope — `.claude/rules/subagents.md` and `references/run.md` lack the rule that workers never ask for secrets and instead report missing key files to the coordinator
- #1135 item 18, hook guard for worker `request_secret` calls: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); a hook guard waits until a host marks worker threads in hook payloads (Trello workers run in separate host threads without `agent_id` or `parentConversationId`, so a `command_guard.py` hook guard would never fire on the real case)
- #1135 item 18, coordinator check that needed key files exist before workers start (`trello_board/health.py`): In scope — `trello_board/health.py` does not check required local key files before workers start
- #1135 item 18, `keyFiles` schema and reuse of existing Hard Eng declarations: Proposal — `env_config` (`environments/<name>.json`) holds non-secret settings only and declares no key-file list, whereas `hard-eng.gates.json` `browser.roles.<role>.env_file` (`.hooks/browser.py:226`) already declares optional browser-role secret env files; therefore `health.missing_key_files` checks every `browser.roles.*.env_file` in `hard-eng.gates.json` plus any optional `keyFiles` list in `trello.json` (repo-relative paths validated in `config.load` against empty, absolute, or `..` paths, documented in `references/commands.md` while keeping `commands.md` under 36,000 bytes even after PR `#1252` merges), and `health_report` lists each missing or empty file in `notChecked` with `healthy: false`; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #1135 item 19, client questions go on the board, chat is only for secrets, sign-ins and owner decisions, and a reply about a client question links the board comment (`SKILL.md`, `references/run.md`): In scope — `trello-coordinator/SKILL.md` and `references/run.md` lack the board-only client-question, chat-scope, and board-comment-link rules while keeping `SKILL.md` at or below 5,057 bytes
- #1135 item 19, `tests/agent_checks.py` judge case: Proposal — deterministic tests only (`tests/test_polling.py`, `tests/test_trello_health.py`, `tests/test_trello_coordinator.py`, `tests/test_look_craft.py`), no live judge run (matching PR `#1199` and PR `#1252`); yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Brief, Writing Great Skills Reader and shipping gates: In scope — coordinator Writing Great Skills Reader pass on rule-text edits (`.claude/rules/subagents.md`, `SKILL.md`, `references/run.md`, `references/commands.md`), every test naming an edited file, `tests/test_skill_links.py`, `tests/test_look_craft.py`, `biome ci .agents/skills`, `check --base origin/develop --plan-stage Complete`, clean closing `challenge --local`, `pr-text --body-file`, and one PR into `develop` (`Refs #1135`) touching no `.hooks/` file

## Repository context

Owners: `.claude/rules/subagents.md` (subagent rules), `.agents/skills/trello-coordinator/SKILL.md` (core coordinator rules, capped at 5,057 bytes by `tests/test_look_craft.py:51`), `.agents/skills/trello-coordinator/references/run.md` (Workers and Report rules), `.agents/skills/trello-coordinator/references/commands.md` (`trello.json` field contract), `.agents/skills/trello-coordinator/scripts/trello_board/config.py` (`FIELDS`, `Config`, `load`), `.agents/skills/trello-coordinator/scripts/trello_board/health.py` (`missing_key_files`, `health_report`, reading `hard-eng.gates.json`), `tests/test_polling.py`, `tests/test_trello_health.py`, `tests/test_trello_coordinator.py`, `tests/test_look_craft.py`.
Same cause: Earlier fixes in this area: `command_guard.py::question_refusal` (PR `#1005`) blocked in-process Claude subagents via `agent_id`, whereas Trello workers run as separate host threads (`references/run.md` Workers, `hosts.md`); `health.py::health_report` already reads `hard-eng.gates.json` (`GATES`) and checks `.env.trello.local` (`SENTRY_ACCESS_TOKEN`) before reporting `healthy`, but checked neither `browser.roles.*.env_file` nor project worker `keyFiles`. Searched `.hooks/` for every existing env/key-file declaration (`env_config.py` declares non-secret `environments/<name>.json` only; `browser.py:226` declares optional `browser.roles.<role>.env_file` in `hard-eng.gates.json`), `.claude/rules/subagents.md`, and `.agents/skills/trello-coordinator/` (`SKILL.md`, `references/run.md`, `references/commands.md`).
Single source: Key-file list = `hard-eng.gates.json` `browser.roles.*.env_file` (reused from `health.py`'s existing `GATES` file read) plus optional `trello.json` `keyFiles` validated in `config.load` (`Config.key_files`), checked once by `health.missing_key_files` inside `health.health_report`; subagent no-secret rule = `.claude/rules/subagents.md` + `trello-coordinator/references/run.md`; board-only client-question rule = `trello-coordinator/SKILL.md` + `references/run.md`.

## Decisions + authorization

Blockers: Waiting for the coordinator's second reader list on `e4927535f` before setting this plan to Ready.
Handoff: Clarification
Authority: Autonomous — coordinator batch-2 assignment and rulings in this session (`#1135` items 18 and 19, branch `fix/worker-secrets-and-board-questions` from `origin/develop` `d19b6aa21`, `Refs #1135`, do not merge or watch, no subagents). Coordinator rulings folded in: (1) drop `command_guard.py` hook guard, hook matchers, and `hook_work` row and record as `Later` under ADR 0003; (2) reuse `hard-eng.gates.json` `browser.roles.*.env_file` plus optional `trello.json` `keyFiles` in `health.missing_key_files` (since `env_config` holds non-secret settings only); (3) deterministic tests only, no judge run.

Decision: `health.missing_key_files` reuses `browser.roles.*.env_file` from `hard-eng.gates.json` (the only existing Hard Eng local secret-file declaration; `env_config` covers non-secret `environments/<name>.json` only) and appends any optional `keyFiles` from `trello.json` (deduplicated, repo-relative paths validated in `config.load`), reporting each missing or empty regular file in `check`'s `notChecked` list with `healthy: false`.

## Acceptance + steps

- [ ] Regression: `.claude/rules/subagents.md` and `references/run.md` lack the rule that workers never ask for secrets and instead report missing key files to the coordinator (#1135 item 18) → `.claude/rules/subagents.md` `.agents/skills/trello-coordinator/references/run.md` → `tests/test_polling.py::test_subagent_rule_forbids_asking_for_secrets` + `tests/test_trello_coordinator.py::test_run_rules_forbid_worker_secret_requests_and_check_key_files`.
- [ ] Regression: `trello_board/health.py` does not check required local key files before workers start (#1135 item 18; Proposal: `#1135 item 18, keyFiles schema and reuse of existing Hard Eng declarations`) → `.agents/skills/trello-coordinator/scripts/trello_board/config.py` `.agents/skills/trello-coordinator/scripts/trello_board/health.py` `.agents/skills/trello-coordinator/references/commands.md` → `tests/test_trello_health.py::test_check_reports_missing_or_empty_key_files_before_workers_start` (fails before the fix, then reports missing or empty files declared in `hard-eng.gates.json` `browser.roles.*.env_file` or `trello.json` `keyFiles` in `notChecked` with `healthy: false`, passes when present and non-empty, and refuses empty, absolute, or `..` `keyFiles` entries in `trello.json`).
- [ ] Regression: `trello-coordinator/SKILL.md` and `references/run.md` lack the board-only client-question, chat-scope, and board-comment-link rules while keeping `SKILL.md` at or below 5,057 bytes (#1135 item 19) → `.agents/skills/trello-coordinator/SKILL.md` `.agents/skills/trello-coordinator/references/run.md` → `tests/test_trello_coordinator.py::test_client_questions_belong_on_the_board_and_chat_links_them` + `tests/test_look_craft.py::test_always_loaded_text_keeps_its_size`.
- [ ] Logic: coordinator Writing Great Skills Reader pass on rule-text edits (`.claude/rules/subagents.md`, `SKILL.md`, `references/run.md`, `references/commands.md`), every test naming an edited file, `tests/test_skill_links.py`, `tests/test_look_craft.py`, `biome ci .agents/skills`, `check --base origin/develop --plan-stage Complete`, clean closing `challenge --local`, `pr-text --body-file`, and one PR into `develop` (`Refs #1135`) touching no `.hooks/` file pass (coordinator brief) → N/A — reader report, verification command runs, and diff inspection recorded in Verification.

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --quick` on `d19b6aa21` (`origin/develop`): 7 gates passed (`annotations`, `format`, `lint`, `shipped-format`, `shipped-focused-tests`, `types` with 0 diagnostics / 3 pre-existing suppressed, `secrets-files`), exit 0. Focused baseline suite (`tests/test_polling.py`, `tests/test_hook_setup.py`, `tests/test_trello_health.py`, `tests/test_trello_coordinator.py`): 205 passed in 86.72s, exit 0.
Execution: One builder (this thread), no subagents. Commit 1: this Draft plan on `fix/worker-secrets-and-board-questions` from `origin/develop` (`d19b6aa21`). Fold in the coordinator's second reader list and set `Ready`, commit failing regression tests first, implement `config.py`, `health.py`, and the rule-text edits, send the rule-text commit to the coordinator for the Writing Great Skills Reader pass before the first `challenge --local`, pass `Complete` + clean closing `challenge --local` + `pr-text`, push over HTTPS, and open one PR into `develop` (`Refs #1135`).

## Risks + recovery

Tightening `SKILL.md` to stay at or below 5,057 bytes must not drop any existing core rule; `tests/test_look_craft.py` and the Writing Great Skills Reader verify size and fidelity. Adding `keyFiles` to `references/commands.md` must leave headroom under the 36,000-byte limit even when merged alongside PR `#1252` (358 bytes left on PR `#1252`, so keep the `keyFiles` row within the existing `trello.json` table column width). Revert the branch commits to restore prior behavior.

## ux_reference

N/A — no screen or visible UI changes; Trello coordinator CLI health check and agent rule/skill text only.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user-facing app journey; Trello key-file checks run through `commands.main` against `FakeTrello` and rule contracts are proved by deterministic tests.
Real service: N/A — no external network call or third-party API shape changes; `health.missing_key_files` reads only local files in the main checkout.
AI calls: N/A — no AI or paid-media call is added or changed.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
