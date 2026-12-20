# Trello Coordinator On-Demand Trigger Support

Status: Complete

## Outcome + scope

Add optional `"schedule": "timer" | "manual"` support to `trello.json`, have `trello.py probe` report local `trello-trigger` installation and board registration from `~/.config/trello-coordinator/trigger.json`, and update `trello-coordinator` host instructions so manual boards keep no recurring timer and first-run setup detects local or linked-host trigger setups and can install `trello-trigger` automatically on owner approval. Non-goals: no runtime network calls from `probe`, no changes to existing recurring-timer defaults when `schedule` is omitted or `"timer"`, and no personal or host-specific defaults.
Journeys: N/A — developer CLI and skill instructions only; no app screen or user-facing message flow changes.

## Sources + coverage

Sources: N/A — user request in this session is the only source.
Deliverables: None

## Repository context

Owners: `.agents/skills/trello-coordinator/scripts/trello_board/config.py` (`trello.json` validation and trigger descriptor reader); `.agents/skills/trello-coordinator/scripts/trello_board/commands.py` (`probe` JSON output); `.agents/skills/trello-coordinator/references/hosts.md` (T3 Code schedule check and on-demand trigger discovery/install steps); `.agents/skills/trello-coordinator/references/commands.md` (`trello.json` field and `probe` command docs); `tests/test_trello_health.py` (unit tests for `schedule` validation and `probe` trigger detection).
Same cause: N/A — new optional feature rather than a bug fix.
Single source: `trello.json` `schedule` validation and `trigger.json` discovery live in `.agents/skills/trello-coordinator/scripts/trello_board/config.py`; searched `.agents/skills/trello-coordinator/` and `tests/test_trello*.py` and found no duplicate copies.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — user explicitly requested adding `trello-trigger` detection, remote-host check, and automatic install to Hard Eng's `trello-coordinator` skill in this session.

## Acceptance + steps

- [x] Logic: `trello.json` accepts optional `"schedule": "timer" | "manual"`, defaults to `"timer"` with `schedule_configured=False`, and refuses invalid values with `TrelloError` → `tests/test_trello_health.py::test_schedule_config_defaults_accepts_manual_and_refuses_invalid`
- [x] Logic: `probe` includes `schedule`, `scheduleConfigured`, and `trigger` (`installed: False` when descriptor is missing or unreadable; `installed: True` with `registered`, `register`, and `appUrl` when `~/.config/trello-coordinator/trigger.json` exists, matching `targets.json` against the main checkout even from a linked worktree) → `tests/test_trello_health.py::test_probe_reports_schedule_and_trigger_registration`
- [x] Logic: `references/hosts.md` and `references/commands.md` document `schedule`, keep recurring `timer` off when `schedule` is `"manual"`, and specify first-run detection of local `trello-trigger`, linked remote machines (`t3_environment_links`), and one-command automatic install (`scripts/setup.mjs`) while passing all skill link, size, and script-path checks → `tests/test_skill_links.py::test_distributed_skill_links_resolve`, `tests/test_skill_links.py::test_distributed_skills_call_scripts_by_path_from_any_folder`, `tests/test_skill_links.py::test_distributed_skills_fit_the_codex_skill_limit`

## Baseline + execution

Result: Passed
Evidence: On branch point `origin/develop` (`f882587b4b`) after `git submodule update --init --recursive`, `uv run --no-sync pytest -q tests/test_trello_coordinator.py tests/test_trello_board.py tests/test_skill_links.py` passed (`139 passed` across coordinator/board + `18 passed` for skill links and trello install test).
Execution: Single builder implementing `config.py`, `commands.py`, `hosts.md`, `commands.md`, and `tests/test_trello_health.py`, followed by targeted pytest, `python3 .hooks/hard-eng.py check`, `challenge` review, and PR targeting `develop`.

## Risks + recovery

A malformed `~/.config/trello-coordinator/trigger.json` or `targets.json` must never break `probe`: `inspect_trigger` handles `OSError`/`ValueError` and falls back cleanly (`installed: False` or `registered: False`). Recovery: revert the feature commits on `develop`.

## ux_reference

N/A — no visual UI or screen changes; CLI output and Markdown skill references only.

## Verification

Result: Passed
Evidence: `uv run --no-sync pytest -q tests/test_trello*.py tests/test_skill_links.py` passed (`217 passed`), re-verified after final cleanup with `uv run --no-sync pytest -q tests/test_trello_health.py tests/test_skill_links.py` (`35 passed`), and `python3 .hooks/hard-eng.py check --base origin/develop` passed every local gate (`dependencies-locked`, `lint`, `complexity`, `annotations`, `format`, `shipped-focused-tests`, `shipped-format`, `duplicates`, `types`, `declarations`, `hook-text`, `shellcheck`, `actionlint`, `freshness`, `secrets-history`, `vulnerabilities`, `source-freshness`, `zizmor`, `secrets-files`, `dead-code`). Limits: full 12-shard pytest suite, performance, and Semgrep security gates run in CI per `shipping.pre_push_checks: "ci"`.
E2E: N/A — no user-facing app journey; covered by unit tests and Hard Eng CI gates.
Real service: N/A — `probe` reads local filesystem descriptors only; no external API call is added or changed.
AI calls: N/A — no AI or paid-media calls in changed code.
Retro: None — new optional feature with no escaped bug; tightening long padded table rows in `commands.md` kept the file over 2 KB under Codex's 36,000-byte reference limit while preserving Biome formatting.

Delivery target: PR
Delivery: Pending — required remote proof.
