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
| Other Supabase product or debugging | [official](references/official/supabase/guide.md); ours: agent live work only via MCP, no production writes, CI deploys (safety); [all differences](references/official-differences.md) |
| Postgres locks, connections, types, partitions, monitoring | [official](references/official/supabase-postgres-best-practices/guide.md); ours: named columns, `(SELECT auth.uid())`, staged drops, no agent production changes (safety); [all differences](references/official-differences.md) |

## Invariants

1. **Indexed lookups + constant DB calls** — every hot lookup, filter, join, RLS predicate uses an index (`O(log N)` B-tree), and each request collapses reads/writes into `O(1)` DB round trips (embedded selects, CTEs, or `SECURITY INVOKER` RPCs).
2. **Explicit columns + keyset pagination** — name exact columns (`HE-HOT-PATH` refuses `SELECT *`, `.select()`, `.select('*')`) and page growing lists with keyset cursors, never deep `OFFSET`.
3. **Preserve write intent + batch atomically** — batch bulk inserts/updates and use atomic SQL for concurrent counters; never route update-only writes through `upsert`.
4. **RLS + InitPlan caching + invoker views** — enable RLS in the table's creation migration, bind explicit roles and privileges, wrap auth calls in `(SELECT ...)` (`uncached-rls-auth-sql`), and create Postgres views with `WITH (security_invoker = true)`.
5. **Server-verified auth + modern keys** — keep `sb_secret_` server-only, base roles on indexed memberships or `app_metadata` (never `user_metadata`), and verify callers server-side via `getClaims`/`getUser`, never `getSession()`.
6. **Deno 2 Edge Functions under strict gates** — use one Deno 2 workspace with committed `deno.lock` and validated untrusted JSON (`HE-UNTRUSTED-JSON`).
7. **Expand/contract migrations + generated types** — put every DDL change in `supabase/migrations/`, stage drops/renames as expand/backfill/switch/contract, and mark generated types `linguist-generated=true` in `.gitattributes`.
8. **Scoped MCP + CI-only deploys** — wire Cloud OAuth (`read_only=true`) or self-hosted `./scripts/supabase-mcp` with zero tracked secrets, and deploy only from CI.

## SDK Routing

| Runtime | Package | Notes |
| --- | --- | --- |
| Web JS/TS/React (SPA) | `@supabase/supabase-js` | `sb_publishable_` key only; relies on RLS. |
| Next.js / SSR | `@supabase/ssr` + `@supabase/supabase-js` | Per-request cookie client; verify per Invariant 5. |
| Edge Functions (Deno 2) | `npm:@supabase/supabase-js` in `deno.json` | Per-request user client, or dedicated `sb_secret_` client for webhooks/cron. |
| Flutter / Dart | `supabase_flutter` | Initialize once; relies on RLS. |
| Python server / workers | `supabase` | Use `sb_publishable_` + user JWT for user-scoped RLS calls, and `sb_secret_` only for trusted background/webhook jobs. |
