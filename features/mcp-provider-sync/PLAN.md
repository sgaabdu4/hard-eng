# Sync MCP providers across T3 Code, Antigravity, Codex, and Claude Code

Status: Ready

## Outcome + scope

Prevent remote OAuth MCP connection gaps in T3 Code and cross-provider MCP configuration drift across Claude Code (`.mcp.json`), Codex (`.codex/config.toml`), and Antigravity (`.agents/mcp_config.json` and `.agents/plugins/<name>/mcp_config.json`). Add T3 Code per-project MCP registry guidance (`t3_mcp_servers_read` / `t3_mcp_server_update` with `projectId`) in `.agents/skills/he/references/integrations.md` and `setup.py`, fix Antigravity OAuth/schema mirroring parity in `.hooks/mcp_setup.py` and `.hooks/agy_plugins.py`, extend `configure_mcp` to mirror compatible custom servers across all three providers without overwriting existing entries, and add a zero-overhead cross-provider MCP drift check in `.hooks/agy_plugins.py` and `.hooks/whole_project.py`. Non-goals: editing user-global `~/.gemini/config/mcp_config.json`, editing submodule skills under `.agents/skill-sources/`, or breaking existing installed projects under `HE-DEBT-SHRINK-ONLY`.
Journeys: N/A — no product user interface; CLI setup, hook checks, and agent skill documentation only.

## Sources + coverage

Sources: hard-eng issue #1279, read in full
Reviewer: N/A — one small source (issue #1279).
Deliverables: None

- #1279 Suggestion 1, update `.agents/skills/he/references/integrations.md` and setup guidance so an agent running in T3 Code checks `t3_mcp_servers_read` for the project and registers missing repo MCP servers via `t3_mcp_server_update` (`projectId`) without plaintext secrets: In scope — T3 Code guidance in `integrations.md` and `setup.py` instructs checking `t3_mcp_servers_read` and mirroring missing repo MCP servers via `t3_mcp_server_update` (`projectId`) with secret placeholders only, within Codex byte budgets, and passes the Writing Great Skills Reader
- #1279 Suggestion 2, verify Antigravity standalone `.agents/mcp_config.json` vs `.agents/plugins/<name>/mcp_config.json` and HTTP OAuth metadata/fields and align `.hooks/mcp_setup.py` and `.hooks/agy_plugins.py`: In scope — Real `agy` 1.5.30 probes verify standalone discovery of both `.agents/mcp_config.json` and `.agents/plugins/<name>/mcp_config.json` and `authProviderType`/`oauth` acceptance; `.hooks/mcp_setup.py` and `.hooks/agy_plugins.py` strip or reject invalid `authProviderType`/non-string `oauth.clientId` and keep plugin bundles aligned
- #1279 Suggestion 3, detect cross-provider MCP entry and version drift between `.mcp.json`, `.codex/config.toml`, `.agents/mcp_config.json`, and plugin MCP configs, and keep `setup` syncing cleanly with zero false findings: In scope — `configure_mcp` mirrors missing compatible custom servers across `.mcp.json`, `.codex/config.toml` (with valid TOML inline tables), `.agents/mcp_config.json`, and plugin bundles while preserving existing entries and respecting Git-ignored files; `mcp_drift_hits` catches version/target mismatches and missing compatible entries across present providers with zero false positives on canonical equivalents or provider-specific incompatible entries
- #1279 hook speed and debt compatibility: Proposal — run `mcp_drift_hits` in `whole_project.py` only when an MCP config file is in `texts` and either `whole_scan(changed)` is true or an MCP config file is in `changed`, reading from in-memory `texts` with O(1) membership checks so ordinary hook runs add zero calls, imports, opens, processes, or regex compiles, and emit file:line member lists compatible with `HE-DEBT-SHRINK-ONLY`; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #1279 file length and delivery requirements: Proposal — keep `.hooks/mcp_setup.py` and `setup.py` at or under 1,000 lines by placing shared cross-provider translation, TOML serialization, and drift checking in `.hooks/agy_plugins.py`, keep `AGENTS.md` unchanged, and open a PR targeting `develop` after full verification and clean local `challenge`; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)

## Repository context

Owners: `.agents/skills/he/references/integrations.md` (T3 Code and per-host MCP setup guidance), `setup.py` (post-install MCP guidance message), `.hooks/mcp_setup.py` (`configure_mcp`, `configure_codex_mcp`, `configure_agy_mcp`, `_agy_http_from_claude`, `codex_table`), `.hooks/agy_plugins.py` (`_server_errors`, `_sync_one_plugin`, `sync_agy_plugins`, new `mcp_drift_hits` and shared cross-provider compatibility/translation helpers), `.hooks/whole_project.py` (`whole_kinds` gating `mcp_drift_hits`), `tests/test_agy_plugins.py`, `tests/test_skill_links.py`.
Same cause: Earlier fixes `features/add-agy-compatibility/PLAN.md` (added `.agents/mcp_config.json` for detected services; helped detected parity) and `features/agy-mcp-mirror-and-rules/PLAN.md` (mirrored custom servers from `.mcp.json`/`.codex/config.toml` into `.agents/mcp_config.json`; helped Antigravity mirroring, left `.mcp.json`↔`.codex/config.toml` mirroring, invalid `authProviderType`/`oauth.clientId` filtering, T3 Code registry guidance, and cross-provider drift detection missing). Searched `.hooks/`, `setup.py`, and `.agents/skills/` for `mcp_setup`, `agy_plugins`, `mcp_config`, and `integrations.md`; all active owners are updated together.
Single source: `.hooks/agy_plugins.py` owns cross-provider MCP compatibility, translation, TOML formatting, and drift detection (`MCP_DRIFT_HEADER`, `mcp_drift_hits`), shared by `.hooks/mcp_setup.py` (during `setup`) and `.hooks/whole_project.py` (during `check`) so `setup` and `check` apply the exact same compatibility rules; `.agents/skills/he/references/integrations.md` owns per-host and T3 Code MCP integration guidance. Searched `.hooks/`, `setup.py`, and `.agents/skills/`; no duplicate compatibility table remains.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
Decisions:

1. Live `agy` 1.5.30 probes (`agy acp` 2-turn discovery and `agy plugin validate --strict --json`) confirm Antigravity standalone loads both `.agents/mcp_config.json` and `.agents/plugins/<name>/mcp_config.json` for stdio and Streamable HTTP servers, discovers OAuth automatically via `/.well-known/oauth-protected-resource` on HTTP 401 with plain `{"url": "..."}`, and skips any server whose `authProviderType` is not `"google_credentials"` or whose `oauth.clientId` is not a string. Therefore `.agents/mcp_config.json` stays the primary workspace Antigravity config (with `.agents/plugins/<name>/mcp_config.json` validated and synced when present), and only valid `authProviderType`/`oauth` values are mirrored or accepted.
2. In T3 Code, unauthenticated workspace-only HTTP OAuth servers drop silently in Antigravity ACP sessions; registering missing repo servers per project via `t3_mcp_servers_read` + `t3_mcp_server_update` (`projectId`) lets the user sign in once across Claude Code, Codex, and Antigravity.
3. `configure_mcp` preserves existing entries verbatim (never breaking `update-pr` or user customizations) while mirroring missing compatible custom servers across `.mcp.json`, `.codex/config.toml`, `.agents/mcp_config.json`, and matching plugin bundles; `mcp_drift_hits` catches cross-provider version/target mismatches and missing compatible entries during `check`, participating in `HE-DEBT-SHRINK-ONLY` for pre-existing debt on installed repos.

## Acceptance + steps

- [ ] T3 Code guidance in `integrations.md` and `setup.py` instructs checking `t3_mcp_servers_read` and mirroring missing repo MCP servers via `t3_mcp_server_update` (`projectId`) with secret placeholders only, within Codex byte budgets, and passes the Writing Great Skills Reader → `tests/test_skill_links.py::test_distributed_skill_links_resolve`, `tests/test_skill_links.py::test_distributed_skills_fit_the_codex_skill_limit`, `tests/test_agy_plugins.py::test_setup_prints_t3_code_mcp_registration_guidance`
- [ ] Real `agy` 1.5.30 probes verify standalone discovery of both `.agents/mcp_config.json` and `.agents/plugins/<name>/mcp_config.json` and `authProviderType`/`oauth` acceptance; `.hooks/mcp_setup.py` and `.hooks/agy_plugins.py` strip or reject invalid `authProviderType`/non-string `oauth.clientId` and keep plugin bundles aligned → `tests/test_agy_plugins.py::test_agy_mcp_strips_invalid_auth_provider_and_oauth_fields`, `tests/test_agy_plugins.py::test_agy_plugin_bundle_rejects_invalid_auth_provider_and_syncs_custom_http`
- [ ] `configure_mcp` mirrors missing compatible custom servers across `.mcp.json`, `.codex/config.toml` (with valid TOML inline tables), `.agents/mcp_config.json`, and plugin bundles while preserving existing entries and respecting Git-ignored files; `mcp_drift_hits` catches version/target mismatches and missing compatible entries across present providers with zero false positives on canonical equivalents or provider-specific incompatible entries → `tests/test_agy_plugins.py::test_configure_mcp_mirrors_compatible_custom_servers_three_ways_with_valid_toml`, `tests/test_agy_plugins.py::test_mcp_drift_detects_version_url_and_missing_entry_drift_without_false_positives`
- [ ] `mcp_drift_hits` integrates cleanly with `HE-DEBT-SHRINK-ONLY` and adds zero extra work on ordinary hook runs (`hook_work.py --base origin/develop` reports `counts head <= base: yes` on `pre-push`, `session`, `guard`, and `stop`) → `tests/test_agy_plugins.py::test_mcp_drift_whole_project_skips_unchanged_local_and_runs_when_mcp_changes`
- [ ] Real tool comparison of generated `.agents/mcp_config.json` / plugin configs against `agy` 1.5.30 (`agy plugin validate --strict --json` + live `agy acp`) and generated `.codex/config.toml` against `codex` 0.177.1 (`codex mcp list` / `tomllib`) → N/A — one-time real-tool verification per `AGENTS.override.md`, recorded in Verification

## Baseline + execution

Result: Passed
Evidence: Starting commit `fff81f7e6` on `origin/develop` passed all 16 GitHub Actions check runs (`hard-eng`, `hard-eng-checks`, `hard-eng-tests 1..12`, `canary`, `canary targets`), and local focused baseline pytest (`tests/test_mcp_setup.py`, `tests/test_mcp_environment_targets.py`, `tests/test_agy_plugins.py`, `tests/test_skill_links.py`) passed (`82 passed in 26.79s`).
Execution: Single builder on branch `fix/mcp-provider-sync` off `origin/develop`; commit failing reproduction tests first, implement fixes in `.hooks/agy_plugins.py`, `.hooks/mcp_setup.py`, `.hooks/whole_project.py`, `setup.py`, and `.agents/skills/he/references/integrations.md`, run Writing Great Skills Reader subagent on the changed rule text, verify with real `agy` 1.5.30 and `codex` 0.177.1, run `hook_work.py --base origin/develop`, run `hard-eng.py check --base origin/develop --plan-stage Complete`, and run `hard-eng.py challenge --local` until clean.

## Risks + recovery

- Over-strict cross-provider drift checks could flag existing installed repositories that intentionally keep provider-specific servers (e.g. `sse`, `headersHelper`, `bearer_token_env_var`, `google_credentials`, disabled servers) or canonical URL spelling differences (`https://mcp.appwrite.io` vs `https://mcp.appwrite.io/`, query parameter order); mitigated by sharing exact compatibility and URL canonicalization logic between `setup` and `check`, gating local scans to MCP edits, and participating in `HE-DEBT-SHRINK-ONLY`.
- Recovery: revert the merged PR commit(s) on `develop`.

## ux_reference

N/A — CLI/hook MCP configuration and skill/reference documentation only; no visual UI surface.

## Verification

Result: Pending
Evidence: Pending — focused tests, real `agy`/`codex` comparison, Writing Great Skills Reader, `ruff`, `pyrefly`, Semgrep `performance.yaml`, `hook_work.py`, `hard-eng.py check --plan-stage Complete`, and `challenge --local` run after implementation.
E2E: N/A — no visual user journey; real `agy` 1.5.30 and `codex` 0.177.1 validation prove the runtime config contract.
Real service: N/A — the changed code calls no outside network service; it reads and writes local repository config files and runs local CLI tools.
AI calls: N/A — no AI or paid-media API calls added.
Retro: Pending — fill at task end before setting Status: Complete.

Delivery target: Merge
Delivery: Pending — required remote proof.
