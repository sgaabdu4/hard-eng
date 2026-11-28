---
name: supabase-backend
description: Supabase Postgres schema, RLS policies, indexed query and round-trip optimization, Deno Edge Functions, SQL migrations, pgTAP database testing, CI deployment, and Supabase MCP wiring.
---

# Supabase Development

## Route

Load matching owners before acting. Unlisted detail = read the owner, never infer.

| Trigger | Owner |
| --- | --- |
| Slow query, index design, N+1 calls, joins, RPCs, pagination, bulk writes, Supavisor pooler | [query-optimization](references/query-optimization.md) |
| Row Level Security, InitPlan caching, memberships vs JWT claims, `sb_publishable_`/`sb_secret_`, SSR auth, Storage buckets | [rls-and-auth](references/rls-and-auth.md) |
| Deno 2 Edge Functions, `_shared/`, webhooks (`verify_jwt = false`), untrusted JSON parsing, cron/idempotency, `deno test` coverage | [edge-functions](references/edge-functions.md) |
| Schema migrations, expand/contract drops, Supabase CLI v3, pgTAP tests, `supabase gen types typescript` | [migrations-and-testing](references/migrations-and-testing.md) |
| Supabase MCP wiring (Cloud OAuth or self-hosted), optional SOPS + age secrets, GitHub Environments deploy, account handover | [deploy-and-mcp](references/deploy-and-mcp.md) |

## Invariants

1. **Indexed lookups + minimum database calls** — every hot lookup, filter, join, and RLS predicate uses an index (`O(log N)` B-tree via PK, unique, composite, partial, or covering index; prove with `EXPLAIN (ANALYZE, BUFFERS)`). Keep round trips constant (`O(1)` DB calls per request) by collapsing dependent reads or writes into one PostgREST embedded select, SQL CTE, or `SECURITY INVOKER` RPC; never issue N+1 queries or per-row write loops.
2. **Explicit column lists + keyset pagination** — name exact columns in `.select('id, name')` and SQL (`HE-HOT-PATH` refuses `SELECT *`, `.select()`, and `.select('*')`). Page lists with keyset cursors (`WHERE (created_at, id) < ($1, $2)`), never deep `OFFSET`.
3. **Preserve write intent + batch atomically** — batch multi-row inserts with `.insert([...])`, bulk updates with `UPDATE ... FROM unnest(...)`, and concurrent counters with atomic SQL (`total = total + $1`). Never route update-only writes through `upsert`, and never split one atomic invariant across separate HTTP requests.
4. **RLS on every exposed table + InitPlan caching** — run `ALTER TABLE <schema>.<table> ENABLE ROW LEVEL SECURITY` in the same migration that creates each table in exposed schemas. Wrap every `auth.uid()`, `auth.jwt()`, and `auth.role()` inside `(SELECT ...)` (`HE-HOT-PATH` `uncached-rls-auth-sql` fails unwrapped policy calls), index RLS filter columns, and bind policies explicitly (`TO authenticated` / `TO anon`).
5. **Server-verified auth + modern keys** — use `sb_publishable_` in clients and `sb_secret_` server-side only (never expose `sb_secret_` or legacy `service_role` keys to browsers or mobile apps). Store authorization roles in an indexed memberships table or server-minted `app_metadata`, never `user_metadata`. On SSR and authenticated Edge Functions, verify callers with `auth.getClaims(token)` / `auth.getUser(token)` (passing the bearer token explicitly in stateless Edge Functions and rejecting on `error || !data`), never raw `getSession()`.
6. **Deno 2 Edge Functions under strict gates** — structure functions as a Deno 2 workspace (`supabase/functions/deno.json` + `_shared/`). Validate `await req.json()` with a schema validator (`zod` or the project's validator) or type guard (`HE-UNTRUSTED-JSON`), keep `deno.lock` committed, and use `verify_jwt = false` only for public webhooks with cryptographic raw-body verification (`constructEventAsync` or timing-safe HMAC) or authenticated functions that verify tokens in code via `auth.getClaims()` / `auth.getUser()`. Unattended webhooks and scheduled jobs enforce `HE-SEND-LIMIT`.
7. **Expand/contract migrations + generated types** — put every schema change in a tracked migration under `supabase/migrations/`. Stage column/table removals and renames as expand + dual-write -> backfill -> switch reads/writes -> contract. Commit `supabase gen types typescript --local` output marked `<exact path> linguist-generated=true` in `.gitattributes`.
8. **Scoped MCP + CI-only deploys** — prefer Cloud OAuth MCP scoped to `project_ref` with `read_only=true`, or executable `./scripts/supabase-mcp` for self-hosted; never commit tokens in MCP config. Deploy migrations and Edge Functions from GitHub Actions jobs bound to `environment:` (using GitHub Environment secrets, or optional SOPS + `age` encrypted files when staging/production handover needs one reviewed config); never push from a local machine to production.

## SDK Routing

| Runtime | Package | Notes |
| --- | --- | --- |
| Web JS/TS/React (SPA) | `@supabase/supabase-js` | `sb_publishable_` key only; relies on RLS. |
| Next.js / SSR | `@supabase/ssr` + `@supabase/supabase-js` | Per-request cookie client; verify with `auth.getClaims()` / `auth.getUser()`. |
| Edge Functions (Deno 2) | `npm:@supabase/supabase-js` in `deno.json` | Per-request user client (`Authorization` header) or dedicated `sb_secret_` client for webhooks/cron. |
| Flutter / Dart | `supabase_flutter` | Initialize once; explicit `.select('cols')` + RLS. |
| Python server / workers | `supabase` | Explicit column selects; use `sb_publishable_` + user JWT for user-scoped RLS calls, and `sb_secret_` only for trusted background/webhook jobs. |
