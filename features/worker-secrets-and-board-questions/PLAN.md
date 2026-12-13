# Worker secret guard, pre-worker key-file check, and board-only client questions

Status: Draft

## Outcome + scope

Fix items 18 and 19 from `#1135` so subagents never ask a person for secrets, coordinators verify required key files before starting workers, and client questions stay on the Trello board rather than owner chat. Specifically: (1) add the no-secret subagent rule to `.claude/rules/subagents.md` and `.agents/skills/trello-coordinator/references/run.md`; (2) refuse `request_secret` calls from subagents in `.hooks/command_guard.py` beside `question_refusal` and register the Claude `PreToolUse` hook entry in `.hooks/agent_hooks.py` and `.claude/settings.json`; (3) add a pre-worker key-file check in `.agents/skills/trello-coordinator/scripts/trello_board/health.py` backed by an optional `keyFiles` list in `trello.json` (`config.py`, `references/commands.md`); and (4) add the client-questions-on-board / chat-only-for-secrets-sign-ins-and-owner-decisions / board-comment-link rule to `.agents/skills/trello-coordinator/SKILL.md` (keeping `SKILL.md` at or below its 5,057-byte cap) and `references/run.md`. Non-goals: changing any other `#1135` item (1–17, 20–22), blocking top-level coordinator `request_secret` calls, guessing undeclared `.env` filenames, or growing always-loaded `SKILL.md` past 5,057 bytes.
Journeys: N/A — hook guard, Trello coordinator CLI health check, and agent rule/skill text only; no user-facing app screen or cross-channel user journey.

## Sources + coverage

Sources: issue #1135 (items 18 and 19), read in full; the coordinator's batch-2 message and common brief for this session, read in full; the session triage notes for #1135 (items 18 and 19), read in full
Reviewer: Pending — coordinator to run second reader on this Draft plan commit before Ready.
Deliverables: None

- #1135 item 18, subagent rule that workers never ask for secrets and report missing key files to the coordinator (`.claude/rules/subagents.md`, `trello-coordinator/references/run.md`): In scope — `.claude/rules/subagents.md` and `references/run.md` lack the rule that workers never ask for secrets and instead report missing key files to the coordinator
- #1135 item 18, refuse `request_secret` from a subagent in `.hooks/command_guard.py` beside `question_refusal`: In scope — `command_guard.decision` allows `request_secret` calls from a subagent (`agent_id` or `parentConversationId`)
- #1135 item 18, hook matcher wiring for `request_secret` in `.hooks/agent_hooks.py` and `.claude/settings.json`: Proposal — add a dedicated `SECRET_HOOK` `PreToolUse` entry matching `(?:mcp__.*__)?(?:request_secret|tool_call)` (sharing `POLL_HOOK` command) so Claude Code invokes `command_guard.py` for both direct `request_secret` and deferred T3 `tool_call(name="request_secret")` without adding work to `Bash`, `Read`, `Edit`, `Write`, or `AskUserQuestion`; Pending — coordinator confirmation
- #1135 item 18, Antigravity `PreToolUse` hook matcher for `call_mcp_tool`: Proposal — keep `AGY_POLL_HOOK` on `run_command` and handle Antigravity `toolCall` payloads in `command_guard.py` (or add an `AGY_SECRET_HOOK` matcher on `call_mcp_tool` if `hook_work` allows); Pending — coordinator confirmation
- #1135 item 18, coordinator check that needed key files exist before workers start (`trello_board/health.py`): In scope — `trello_board/health.py` does not check required local key files before workers start
- #1135 item 18, `keyFiles` schema and `check` reporting shape: Proposal — add optional `keyFiles` (list of repo-relative paths in `trello.json`, validated in `config.py` against empty/absolute/`..` paths, documented in `references/commands.md` while keeping `commands.md` under 36,000 bytes after PR #1252 merges), check each file exists and is non-empty in `main` via `health.missing_key_files`, and report each missing/empty file in `check`'s `notChecked` list with `healthy: false` so every coordinator `check` catches it before workers start without adding a new report list; Pending — coordinator confirmation
- #1135 item 19, client questions go on the board, chat is only for secrets, sign-ins and owner decisions, and a reply about a client question links the board comment (`SKILL.md`, `references/run.md`): In scope — `trello-coordinator/SKILL.md` and `references/run.md` lack the board-only client-question, chat-scope, and board-comment-link rules while keeping `SKILL.md` at or below 5,057 bytes
- #1135 item 19, `tests/agent_checks.py` case from triage note and `AGENTS.override.md:6`: Proposal — prove the rule text and guard deterministically via `tests/test_trello_coordinator.py`, `tests/test_trello_health.py`, `tests/test_polling.py`, and `tests/test_hook_setup.py`, and defer adding a live Claude/Codex `tests/agent_checks.py --judge` case unless the coordinator requests one (matching PR #1199 and PR #1252); Pending — coordinator confirmation
- Brief, hook work and Writing Great Skills Reader gates: In scope — `python3 hook_work.py --base origin/develop` passes before the first review, Writing Great Skills Reader pass completes on rule-text edits, `tests/test_skill_links.py`, `tests/test_look_craft.py`, `biome ci .agents/skills`, `check --base origin/develop --plan-stage Complete`, clean closing `challenge --local`, and `pr-text --body-file` pass

## Repository context

Owners: `.hooks/command_guard.py` (`decision`, `question_refusal`, new `secret_refusal`), `.hooks/agent_hooks.py` (`CLAUDE_TOOL_HOOKS`, new `SECRET_HOOK`) and `.claude/settings.json` (generated hook registrations), `.claude/rules/subagents.md` (subagent rules), `.agents/skills/trello-coordinator/SKILL.md` (core coordinator rules, capped at 5,057 bytes by `tests/test_look_craft.py:51`), `.agents/skills/trello-coordinator/references/run.md` (Workers and Report rules), `.agents/skills/trello-coordinator/references/commands.md` (`trello.json` field contract), `.agents/skills/trello-coordinator/scripts/trello_board/config.py` (`FIELDS`, `Config`, `load`), `.agents/skills/trello-coordinator/scripts/trello_board/health.py` (`missing_key_files`, `health_report`), `tests/test_polling.py`, `tests/test_hook_setup.py`, `tests/test_trello_health.py`, `tests/test_trello_coordinator.py`.
Same cause: Earlier fix of this cause: `command_guard.py::question_refusal` (PR `#1005` / `features/guard-faults/PLAN.md`) blocked `AskUserQuestion` from subagents via `payload.get("agent_id")`, leaving `request_secret` unguarded because T3 Code exposes `request_secret` as a separate MCP / deferred `tool_call` tool. Searched `.hooks/` for every `PreToolUse` handler (`polling.py` -> `command_guard.decision`, registered via `agent_hooks.CLAUDE_TOOL_HOOKS` and `settings_merge.AGY_POLL_HOOK`), `.claude/rules/` for every subagent rule (`subagents.md`), and `.agents/skills/trello-coordinator/` for every health check (`health.py::health_report`) and chat/report rule (`SKILL.md` lines 11, 37; `references/run.md` lines 42–64, 87–91).
Single source: Subagent `request_secret` refusal = `command_guard.secret_refusal` called from `command_guard.decision` (beside `question_refusal`), wired in `agent_hooks.SECRET_HOOK`; key-file config validation = `config.load` (`Config.key_files`), checked by `health.missing_key_files` inside `health.health_report`; subagent no-secret rule = `.claude/rules/subagents.md` + `trello-coordinator/references/run.md`; board-only client-question rule = `trello-coordinator/SKILL.md` + `references/run.md`.

## Decisions + authorization

Blockers: Second reader on this Draft plan (subagents disabled in this thread; coordinator runs the second reader) and coordinator confirmation on the four Proposal rows (`SECRET_HOOK` matcher, Antigravity `PreToolUse` matcher, `trello.json` `keyFiles` + `notChecked` shape, and `tests/agent_checks.py` judge scope).
Handoff: Clarification
Authority: Autonomous — coordinator batch-2 assignment in this session (`#1135` items 18 and 19, new branch from newest `origin/develop` `d19b6aa21`, `Refs #1135`, do not merge or watch, no subagents). Pending second reader and Proposal confirmation before Ready.

## Acceptance + steps

- [ ] Regression: `command_guard.decision` allows `request_secret` calls from a subagent (`agent_id` or `parentConversationId`) (#1135 item 18) → `.hooks/command_guard.py` `.hooks/agent_hooks.py` `.claude/settings.json` → `tests/test_polling.py::test_request_secret_from_a_subagent_is_refused` + `tests/test_hook_setup.py::test_claude_hooks_add_the_secret_tool_entry` (fails before the fix, then refuses direct `request_secret`, `mcp__t3-code__request_secret`, deferred `mcp__t3-code__tool_call` with `name="request_secret"`, and Antigravity subagent `call_mcp_tool` / `request_secret`, while allowing top-level coordinator `request_secret` calls and non-secret `tool_call`s).
- [ ] Regression: `.claude/rules/subagents.md` and `references/run.md` lack the rule that workers never ask for secrets and instead report missing key files to the coordinator (#1135 item 18) → `.claude/rules/subagents.md` `.agents/skills/trello-coordinator/references/run.md` → `tests/test_polling.py::test_subagent_rule_forbids_asking_for_secrets` + `tests/test_trello_coordinator.py::test_run_rules_forbid_worker_secret_requests_and_check_key_files`.
- [ ] Regression: `trello_board/health.py` does not check required local key files before workers start (#1135 item 18) → `.agents/skills/trello-coordinator/scripts/trello_board/config.py` `.agents/skills/trello-coordinator/scripts/trello_board/health.py` `.agents/skills/trello-coordinator/references/commands.md` → `tests/test_trello_health.py::test_check_reports_missing_or_empty_key_files_before_workers_start` (fails before the fix, then reports missing/empty configured `keyFiles` in `notChecked` with `healthy: false`, passes when present and non-empty, and refuses invalid `keyFiles` paths in `trello.json`).
- [ ] Regression: `trello-coordinator/SKILL.md` and `references/run.md` lack the board-only client-question, chat-scope, and board-comment-link rules while keeping `SKILL.md` at or below 5,057 bytes (#1135 item 19) → `.agents/skills/trello-coordinator/SKILL.md` `.agents/skills/trello-coordinator/references/run.md` → `tests/test_trello_coordinator.py::test_client_questions_belong_on_the_board_and_chat_links_them` + `tests/test_look_craft.py::test_always_loaded_text_keeps_its_size`.
- [ ] Logic: `python3 hook_work.py --base origin/develop` passes before the first review, Writing Great Skills Reader pass completes on rule-text edits, `tests/test_skill_links.py`, `tests/test_look_craft.py`, `biome ci .agents/skills`, `check --base origin/develop --plan-stage Complete`, clean closing `challenge --local`, and `pr-text --body-file` pass (coordinator brief) → N/A — verification command runs and reader results recorded in Verification.

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --quick` on `d19b6aa21` (`origin/develop`): 7 gates passed (`annotations`, `format`, `lint`, `shipped-format`, `shipped-focused-tests`, `types` with 0 diagnostics / 3 pre-existing suppressed, `secrets-files`), exit 0. Focused baseline suite (`tests/test_polling.py`, `tests/test_hook_setup.py`, `tests/test_trello_health.py`, `tests/test_trello_coordinator.py`): 205 passed in 86.72s, exit 0.
Execution: One builder (this thread), no subagents. Commit 1: this Draft plan on `fix/worker-secrets-and-board-questions` from `origin/develop` (`d19b6aa21`). Wait for coordinator's second reader + Proposal answers, fold into Ready plan, commit failing regression tests first, implement code + rule edits, send rule-text commit to coordinator for Writing Great Skills Reader, run `python3 hook_work.py --base origin/develop` before first `challenge --local`, pass `Complete` + clean closing `challenge --local` + `pr-text`, push over HTTPS, and open PR into `develop` (`Refs #1135`).

## Risks + recovery

Adding a `PreToolUse` matcher for `tool_call` could run `polling.py` on deferred T3 tool calls; keeping the check to a fast dict lookup before any imports in `command_guard.decision` keeps overhead minimal and `hook_work.py` proves hook cost. Tightening `SKILL.md` to stay at or below 5,057 bytes must not drop any existing core rule; `tests/test_look_craft.py` and the Writing Great Skills Reader verify size and fidelity. Revert the branch commits to restore prior behavior.

## ux_reference

N/A — no screen or visible UI changes; hook guard, Trello health check, and agent rule/skill text only.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user-facing app journey; hook refusal is verified by running `.hooks/polling.py` subprocesses against representative Claude/Antigravity payloads and Trello health checks run through `commands.main` against `FakeTrello`.
Real service: N/A — no external network call or third-party API shape changes; `health.missing_key_files` reads only local files in the main checkout and `command_guard.py` reads hook stdin JSON only.
AI calls: N/A — no AI or paid-media call is added or changed.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
