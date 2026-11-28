# Conditional Supabase and Deno support

Status: Ready

## Outcome + scope

Add strictly conditional Supabase and Deno Edge Function support to Hard Eng — matching the Appwrite quality bar with zero files, skills, MCP entries, or Deno tools installed in repositories that do not use Supabase or Deno — and fix the `integrations.md` secrets contradiction and `json-column` `auth.jwt()` false positive. Non-goals: no new `--new` starter stack, no GitLab implementation in this PR (research only), and no modifications to external projects.

## Sources + coverage

Sources: N/A — user requests in this thread are the only source.
Deliverables: None

## Repository context

Owners: `.hooks/supabase_setup.py` (new Supabase detection and MCP config), `.hooks/deno_setup.py` (new Deno discovery, config, switch-off, audit, and freshness helpers), `.agents/skills/he/templates/hard-eng.deno.json` (new Deno template), `.agents/skills/supabase-backend/` (new conditional skill and references), `.agents/skills/he/semgrep/performance.yaml` (`json-column` and `uncached-rls-auth-sql`), `.agents/skills/he/references/integrations.md`, `.agents/skills/he/references/efficiency.md`, `.agents/skills/he/references/gates.md`, `.agents/skills/he/references/requirements.md`, plus minimal call-sites in `setup.py`, `.hooks/agent_hooks.py`, `.hooks/mcp_setup.py`, `.hooks/gate_config.py`, `.hooks/gate_runner.py`, `.hooks/project_setup.py`, `.hooks/tool_setup.py`, `.hooks/ci_setup.py`, `.hooks/ci_jobs.py`, `.hooks/coverage_sources.py`, `.hooks/dependency_graph.py`, `.hooks/dart_boundaries.py`, `.hooks/untrusted_input.py`, `.hooks/reports.py`, `.hooks/freshness.py`, `.hooks/comments.py`, `.hooks/whole_project.py`, `.hooks/retry_forms.py`, `.hooks/change_size.py`, `.hooks/project_files.py`, `README.md`, and `DECISION.md`.
Same cause: N/A — new conditional stack support plus targeted fixes for `json-column` matching `auth.jwt()` and `integrations.md` recommending unguarded repository secrets rejected by `zizmor`.
Single source: Supabase detection and MCP server resolution live in `.hooks/supabase_setup.py` (searched `.hooks/agent_hooks.py`, `.hooks/mcp_setup.py`, `setup.py`; no duplicate copies). Deno manifest discovery, configuration, settings/command switch-offs, audit report validation, and freshness parsing live in `.hooks/deno_setup.py` (searched `.hooks/gate_config.py`, `.hooks/project_setup.py`, `.hooks/tool_setup.py`, `.hooks/ci_setup.py`, `.hooks/freshness.py`, `.hooks/reports.py`, `.hooks/comments.py`, `.hooks/whole_project.py`; no duplicate copies). Enforced rule definitions live only in `.agents/skills/he/references/requirements.md`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous within user's explicit request to create a PR into `develop` in `sgaabdu4/hard-eng` for conditional Supabase support, run an adversarial review loop with GPT 6.2 Sol, get an advisor review from Claude Fable 5.2, and research GitLab support without merging unasked.

## Acceptance + steps

- [ ] Detect Supabase from `supabase/config.toml`, `supabase/config.jsonc`, or production SDK imports (`@supabase/supabase-js`, `@supabase/ssr`, `supabase_flutter`, Python `supabase`) and install `.agents/skills/supabase-backend/` and Supabase MCP only when Supabase is present, leaving non-Supabase repositories completely untouched → `tests/test_supabase_setup.py::test_non_supabase_repo_installs_no_supabase_files_or_mcp` and `tests/test_supabase_setup.py::test_supabase_detection_and_skill_install`
- [ ] Configure Supabase MCP cleanly for Cloud OAuth (`SUPABASE_MCP_URL` or `SUPABASE_PROJECT_REF` defaulting to `read_only=true`) and self-hosted `./scripts/supabase-mcp`, report `MCP setup pending` when unresolved, reject conflicting or tracked-secret legacy stdio entries, approve in `.claude/settings.json`, and mirror to Codex and Antigravity → `tests/test_supabase_setup.py::test_supabase_mcp_cloud_self_hosted_pending_and_conflicts`
- [ ] Discover standalone and workspace Deno packages (`deno.json` / `deno.jsonc`, including `supabase/functions/`), exclude workspace members from duplicate groups and folders already owning `package.json`, wire `deno` gates (`lockfiles`, `format`, `lint`, `types`, `tests`, `duplicates`, `vulnerabilities`, `freshness`, `security`, `performance`) and CI `deno@latest` only when Deno is present, and coexist cleanly with a parent JavaScript package (Biome, Fallow, `readers_above`) → `tests/test_deno.py::test_deno_discovery_workspaces_and_js_coexistence` and `tests/test_deno.py::test_deno_ci_tools_only_when_deno_present`
- [ ] Enforce `HE-NO-SWITCH-OFF`, `HE-UNTRUSTED-JSON`, `HE-COVERAGE-MIN`, `HE-PERFORMANCE-SUITE`, and real-tool parity on Deno projects (`deno.json` config rules, `deno` CLI flags, `deno-lint-ignore` / `deno-fmt-ignore` / `Deno.test.ignore` / `Deno.test.only` / `ignore: true`, `deno audit`, `deno outdated` freshness, `jscpd` TypeScript reports, and end-to-end real `deno` execution) → `tests/test_deno.py::test_deno_switch_offs_and_untrusted_json` and `tests/test_deno.py::test_real_deno_end_to_end_and_tool_parity`
- [ ] Exclude `auth.jwt()` from `json-column` in `.agents/skills/he/semgrep/performance.yaml`, add `uncached-rls-auth-sql` to catch unwrapped `auth.uid()`/`auth.jwt()`/`auth.role()` inside `CREATE POLICY`, and prove zero false positives on annotated fixtures → `tests/test_hot_paths.py::test_each_rule_finds_exactly_the_annotated_lines` and `tests/test_hot_paths.py::test_the_annotated_chunks_cover_every_fixture_and_every_rule`
- [ ] Ship `.agents/skills/supabase-backend/` with concise `SKILL.md` (<= 8,000 bytes) and references covering O(1) query optimization and minimal DB calls, RLS/auth, Deno Edge Functions, migrations/pgTAP, and deploy/SOPS/MCP, passing skill link, size, routing, similarity, and independent Reader checks, and fix `.agents/skills/he/references/integrations.md` secrets guidance → `tests/test_skill_links.py::test_skill_sizes` and `tests/test_skill_routing.py::test_every_request_picks_its_own_skill` and `tests/test_skill_routing.py::test_no_two_descriptions_are_too_alike`
- [ ] Protect `supabase/config.toml`, `supabase/config.jsonc`, `deno.json`, `deno.jsonc`, and `deno.lock` in `.hooks/change_size.py` so edits always require a plan → `tests/test_supabase_setup.py::test_supabase_and_deno_manifests_are_protected`

## Baseline + execution

Result: Passed
Evidence: Clean worktree at `origin/develop` (`5f480ad4`); `uv run --no-sync --with pytest pytest tests/test_skill_links.py tests/test_skill_routing.py -q` passed (17 passed); `python3 .hooks/hard-eng.py check --base origin/develop --quick` passed (`PASS secrets-files`, exit 0).
Execution: Implement in vertical slices: (1) `.hooks/supabase_setup.py` + `agent_hooks.py` / `mcp_setup.py` / `setup.py` / `change_size.py`; (2) `.hooks/deno_setup.py` + `hard-eng.deno.json` + language/CI/report/switch-off wiring; (3) `.agents/skills/supabase-backend/` + Semgrep SQL rules + docs + Reader subagent review; (4) comprehensive unit + real-tool parity tests + full Hard Eng `check`; (5) adversarial review loop with GPT 6.2 Sol and advisor review with Claude Fable 5.2; (6) PR to `develop`.

## Risks + recovery

- Parent JS + child Deno interaction (root Biome, root Fallow, `readers_above`) could falsely flag or fail on Deno files in `supabase/functions/`. Recovery: explicitly exclude child `deno` groups in `biome_children`, `biome_entries`, `nested_package_patterns`, and `readers_above`, verified with dedicated coexistence tests.
- Existing `.hooks/*.py` files sit near the 1,000-line `HE-FILE-LENGTH` cap (`setup.py` 983, `project_setup.py` 998, `agent_hooks.py` 998, `mcp_setup.py` 990, `comments.py` 999). Recovery: place all substantial new logic in `.hooks/supabase_setup.py` and `.hooks/deno_setup.py` with minimal call-sites.
- `json-column` regex changes or new `uncached-rls-auth-sql` Semgrep rule could break existing fixtures or introduce false positives. Recovery: test directly with real `semgrep` via `tests/test_hot_paths.py` across all performance and reviewer fixtures.

## ux_reference

N/A — non-visual harness, CLI, Semgrep rule, and skill change.

## Verification

Result: Pending
Evidence: Pending implementation and full `python3 .hooks/hard-eng.py check --base origin/develop --plan-stage Complete` run.
E2E: Required — real-repo `setup.py` install and real `deno` + `semgrep` + `jscpd` gate execution on temporary non-Supabase, Supabase+JS+Deno, and standalone Deno repositories → `tests/test_deno.py::test_real_deno_end_to_end_and_tool_parity` and `tests/test_supabase_setup.py::test_non_supabase_repo_installs_no_supabase_files_or_mcp`
Real service: N/A — Hard Eng harness, CLI, and skill checks run only against local repositories and local CLI tools (`deno`, `semgrep`, `jscpd`, `gitleaks`), with no calls to a hosted Supabase account from Hard Eng itself.
Retro: Pending task completion.

Delivery target: PR
Delivery: Pending — required remote proof.
