# Query optimization and minimum database calls

Design every hot path for indexed lookups (`O(log N)` B-tree), minimal payload size, and constant (`O(1)`) database round trips per request.

## Index every lookup, foreign key, and RLS column

Postgres does not auto-index foreign keys. Add indexes in the same migration that creates the table or column:

| Access pattern                         | Index shape                  | Example                                                                                           |
| -------------------------------------- | ---------------------------- | ------------------------------------------------------------------------------------------------- |
| Foreign key / RLS tenant filter        | B-tree on `(tenant_id, ...)` | `CREATE INDEX idx_donations_charity_created ON donations (charity_id, created_at DESC, id DESC);` |
| Active/open subset queries             | Partial index                | `CREATE INDEX idx_jobs_pending ON jobs (run_at) WHERE status = 'pending';`                        |
| High-read lookup returning few columns | Covering index (`INCLUDE`)   | `CREATE INDEX idx_members_lookup ON memberships (user_id, charity_id) INCLUDE (role);`            |
| Uniqueness + idempotency               | Unique index                 | `CREATE UNIQUE INDEX idx_webhook_events_ext_id ON webhook_events (provider, external_id);`        |

- Match `ORDER BY` direction and columns in composite indexes so Postgres reads in index order without an in-memory sort.
- Model structured data as typed relational columns: `HE-HOT-PATH` (`json-column`) refuses `json`/`jsonb` columns in `.sql` files and table `->>`/`#>>` reads (excluding `auth.jwt()`, Auth Hook `CREATE FUNCTION ... RETURNS jsonb` signatures, and `raw_user_meta_data`/`raw_app_meta_data` trigger reads); see [efficiency.md](../../he/references/efficiency.md).

## Collapse round trips

Every network hop from a browser, mobile client, or Edge Function to Postgres costs latency and pooler slots.

| Instead of                                              | Use                                                                                                                       | DB round trips                                     |
| ------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------- |
| Fetch parent, then fetch child rows per parent (N+1)    | PostgREST embedded select: `.from('charities').select('id, name, campaigns(id, title)')`                                  | 1                                                  |
| Multiple sequential reads for one screen                | Single SQL `SECURITY INVOKER` RPC returning the composite projection                                                      | 1                                                  |
| Truly independent reads that cannot share one SQL query | `Promise.all` (or bounded `mapLimit` for variable inputs per [efficiency.md](../../he/references/efficiency.md))          | N concurrent calls (1 RTT latency, N pooler slots) |
| Read balance -> compute in JS -> write balance          | Single atomic SQL update (`SET total_pence = total_pence + $1`) or transactional RPC                                      | 1                                                  |
| Loop calling `.insert(row)` per item                    | Single `.insert(rows)` batch or RPC taking `unnest(...)` arrays                                                           | 1                                                  |
| Read-then-update per row across N records               | Single SQL `UPDATE target t SET status = v.status FROM unnest($1::uuid[], $2::text[]) AS v(id, status) WHERE t.id = v.id` | 1                                                  |

- Write RPCs with `LANGUAGE sql` or `PL/pgSQL` and `SECURITY INVOKER` by default so caller RLS still applies.

## Explicit columns and keyset pagination

- Always list exact columns in `.select('id, amount_pence, created_at')` and SQL queries; `HE-HOT-PATH` refuses `SELECT *`, `.select()`, and `.select('*')` (see [efficiency.md](../../he/references/efficiency.md)).
- Never use `count: 'exact'` on large lists unless a real requirement demands an exact total; prefer `count: 'estimated'` or omit count completely.
- Replace `OFFSET` / `.range(from, to)` on growing tables with keyset pagination:

```sql
SELECT id, amount_pence, created_at
FROM donations
WHERE charity_id = $1
  AND (created_at, id) < ($2, $3)
ORDER BY created_at DESC, id DESC
LIMIT 25;
```

Keyset pagination stays `O(log N + page_size)` at page 10,000; `OFFSET` scans and discards all preceding rows.

## Connection pooling and verification

- **Supavisor transaction mode (port 6543)**: use for serverless/Edge Functions and high-concurrency clients; disable client-side prepared statements when connecting directly over Postgres drivers.
- **Session mode (port 5432)**: use only for migrations, `pg_dump`, or workflows requiring session-level state.
- **Server settings**: never run `ALTER SYSTEM` from an agent session, and do not put it in a migration: it changes the whole server, so it is a project setting. Set role timeouts in a migration with `ALTER ROLE <role> SET statement_timeout = ...`; the user changes connection limits in the project settings.
- **PostgREST (`supabase-js`)**: pools automatically over HTTP; minimize calls per request rather than adding in-process caches (`HE-HOT-PATH` refuses in-process caches).
- **Prove hot queries**: run `EXPLAIN (ANALYZE, BUFFERS)` on realistic row counts; confirm `Index Scan` / `Index Only Scan`, bounded `Buffers: shared hit`, and zero unexpected `Seq Scan` or `SubPlan` loops.
