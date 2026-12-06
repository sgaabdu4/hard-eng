# Deployment, optional SOPS credentials, and Supabase MCP

Keep credentials in one auditable source, deploy only from CI with GitHub Environments, and connect Supabase MCP without putting tokens in tracked files.

## Supabase MCP wiring

Hard Eng installs `supabase-backend` and configures Supabase MCP only when the repository contains `supabase/config.toml`, `supabase/config.jsonc`, or a Supabase SDK import.

| Hosting                | Configuration                                                                                                                                                                                                                                                    | Tracked MCP target                                                                                                                                              |
| ---------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Supabase Cloud (OAuth) | Supply `SUPABASE_PROJECT_REF=<ref>` (defaults to `read_only=true`) or explicit `SUPABASE_MCP_URL=https://mcp.supabase.com/mcp?project_ref=<ref>&read_only=true`, then rerun Hard Eng setup (`curl -fsSL .../setup.sh \| sh`).                                    | `https://mcp.supabase.com/mcp?project_ref=<ref>&read_only=true` (written as HTTP/URL entry in `.agents/mcp_config.json`, `.mcp.json`, and `.codex/config.toml`) |
| Self-hosted            | Create executable `scripts/supabase-mcp` that resolves the repo root, loads your gitignored `.env`, validates required vars (such as `SUPABASE_URL` and the MCP server auth env var), and `exec`s your self-hosted MCP server binary; then rerun Hard Eng setup. | `./scripts/supabase-mcp` (only for non-Cloud hosts; rejected if `SUPABASE_URL` is a `*.supabase.co` Cloud host or Cloud MCP is configured)                      |

- Never commit `SUPABASE_ACCESS_TOKEN`, `SUPABASE_SECRET_KEY`, or `--access-token` flags inside `.mcp.json`, `.codex/config.toml`, or `.agents/mcp_config.json`. Hard Eng refuses `@supabase/mcp-server-supabase` launched via `npx`, `bunx`, `bun`, `pnpm`, `npm`, or `deno`, and refuses secret query params (`access_token`, `token`, `key`, `secret`, `apikey`) in `SUPABASE_MCP_URL`.
- Agents operate on a live project only through Supabase MCP: never `psql`, the CLI with `--remote`, the Management API, or a personal access token. MCP writes, including SQL through `execute_sql`, never touch production; production schema, data and settings change only through migrations that CI applies. Settings that exist only in the dashboard (not in `supabase/config.toml`) and production maintenance (`analyze`, statistics resets, `ALTER SYSTEM`) are the user's steps.
- No secret (token, key, role password) in any tracked file, migrations included; SOPS ciphertext is the only exception.
- Prefer `read_only=true` on Cloud MCP so agent reads inspect schema, advisors, logs, and query plans safely while schema/data mutations flow exclusively through tracked Git migrations and CI.
- Verify readiness with one read-only call (e.g., list tables or inspect advisors) against the intended `project_ref` before relying on MCP output; report configured, authenticated, and verified separately.

## Optional single-source credentials with SOPS + age

Use GitHub Environment secrets directly when simple secret storage suffices; when a project needs staging + production parity and clean client account handover, keep environment config in one reviewed place using SOPS + `age`:

- Commit `.sops.yaml` with **partial encryption** so non-secret IDs and URLs stay readable in diffs while secrets and database URLs stay ciphertext:
  - `encrypted_regex: '^(.*(KEY|SECRET|TOKEN|PASSWORD|PASS|PRIVATE|DSN|POSTGRES|PG_|DB_URL|DB_URI|DATABASE_URL|DATABASE_URI|CONNECTION|WEBHOOK).*)$'`
  - `mac_only_encrypted: true`
  - Inspect the encrypted dotenv file before committing to confirm every password-bearing or secret key (including any custom database URI name) is `ENC[...]` ciphertext.
- Store one `.env` file per environment (`config/staging.enc.env`, `config/production.enc.env`) so SOPS auto-detects dotenv format cleanly. SOPS ciphertext passes Gitleaks with zero exceptions.
- Put **only** the environment's `SOPS_AGE_KEY` in GitHub Environment secrets (never repository-wide secrets on jobs without `environment:`, which Hard Eng's `zizmor` gate rejects).
- In GitHub Actions:
  1. Bind each deploy job to `environment: staging` or `environment: production`.
  2. Decrypt into memory / temporary file (`chmod 600`), mask every decrypted secret value with `::add-mask::` before printing anything, and remove the temp file in an `if: always()` step.
  3. Pin every GitHub Action to a full 40-character commit SHA (`zizmor` + `actionlint`).

## Staging, production, and handover

- Keep separate Supabase projects for **staging** and **production** (never run staging tests or seed scripts against production).
- Deploy pipeline order in CI:
  1. Required `hard-eng` check passes (reusable workflow `needs:`).
  2. Dedicated `pgtap` job passes (`supabase start && supabase test db` plus `supabase gen types typescript --local` drift check).
  3. Push migrations (`supabase db push --remote="$SUPABASE_PROJECT_REF" --yes`, with a preflight check rejecting unapproved drops/renames) using a project-scoped access token rather than a legacy account-wide token.
  4. Set only changed/required function secrets (`supabase secrets set --remote="$SUPABASE_PROJECT_REF" --env-file ... --yes`) and deploy functions (`supabase functions deploy --remote="$SUPABASE_PROJECT_REF" --yes`).
  5. Frontend deploy (Cloudflare Workers / static assets) + post-deploy verification ([integrations.md](../../he/references/integrations.md) staging/production contract).
- Account handover: when using SOPS, swapping a Supabase organization or account means updating the SOPS environment file in one reviewed commit, rotating `SOPS_AGE_KEY` in GitHub Environments, and triggering one CI deploy.
