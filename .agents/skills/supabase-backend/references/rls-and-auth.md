# Row Level Security, authentication, and keys

Supabase exposes Postgres directly through PostgREST and Realtime; RLS is the database authorization boundary.

## Mandatory RLS baseline

1. Run `ALTER TABLE <schema>.<table> ENABLE ROW LEVEL SECURITY;` in the same migration that creates every table in exposed schemas (including join, audit, and webhook tables). Tables with RLS enabled and no policies default-deny all `anon` and `authenticated` access while `sb_secret_` (or legacy `service_role`) connections bypass RLS. Pair RLS with explicit table grants (`REVOKE ALL ON public.<table> FROM anon;` when private; `GRANT SELECT, INSERT, ... ON public.<table> TO authenticated;` for permitted operations) so migrations do not fail with Postgres `42501` or leave unintended privileges open.
2. Specify explicit roles on every policy (`TO authenticated`, `TO anon`); omitting `TO` evaluates for every role including `anon`.
3. Separate `FOR SELECT`, `FOR INSERT`, `FOR UPDATE`, and `FOR DELETE` policies; `INSERT` needs `WITH CHECK`, `UPDATE` needs both `USING` and `WITH CHECK`.
4. Never use `USING (true)` or `WITH CHECK (true)` on write policies unless the table is intentionally world-writable and rate-limited.
5. Create Postgres views in exposed schemas with `WITH (security_invoker = true)`; default Postgres views run as the view owner and bypass caller RLS.

## InitPlan caching for auth calls

Calling `auth.uid()`, `auth.jwt()`, or `auth.role()` directly in a policy forces Postgres to re-evaluate the function on every candidate row. Wrap every call in a scalar subquery so Postgres computes it once per statement as an InitPlan:

```sql
CREATE POLICY "members_read_donations"
  ON public.donations
  FOR SELECT
  TO authenticated
  USING (
    EXISTS (
      SELECT 1
      FROM public.memberships m
      WHERE m.charity_id = donations.charity_id
        AND m.user_id = (SELECT auth.uid())
    )
  );
```

- `HE-HOT-PATH` rule `uncached-rls-auth-sql` fails bare `auth.uid()`, `auth.jwt()`, and `auth.role()` inside `CREATE POLICY`.
- Always index every column referenced by `USING` and `WITH CHECK` (e.g., `(user_id, charity_id)` on `memberships` and `(charity_id)` on `donations`).

## Memberships table vs JWT claims

| Authorization model              | When to use                                                        | Caveat                                                                                                               |
| -------------------------------- | ------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------- |
| Indexed `memberships` table      | Default for multi-tenant apps, revocable roles, org switches       | Instant revocation; keep `(user_id, org_id)` composite unique index so `EXISTS` is `O(log N)`.                       |
| Custom `app_metadata` JWT claims | High-throughput read paths where claim freshness can lag token TTL | Only server code (`sb_secret_`) or Auth Hooks may write `app_metadata`. Never trust `user_metadata` (user-editable). |

- If a `SECURITY DEFINER` helper function is unavoidable for breaking RLS recursion across tables, place it in a private non-exposed schema (not `public`, so PostgREST never exposes it as an RPC), set `SET search_path = ''`, schema-qualify all table names (`public.memberships`), `REVOKE EXECUTE ON FUNCTION ... FROM PUBLIC` (and `anon` if unused), and `GRANT EXECUTE` only to the role(s) whose RLS policies invoke it (for example `authenticated`).

## API keys and server auth verification

- **Publishable key (`sb_publishable_...`)**: safe for browser/mobile clients; enforces RLS.
- **Secret key (`sb_secret_...`)**: server-only (Edge Functions, backend workers, CI). Bypasses RLS completely; never ship in client bundles or tracked files. Prefer `sb_publishable_` / `sb_secret_` over legacy `anon` / `service_role` JWT keys on new projects.
- **Server-side verification**: in SSR (`@supabase/ssr`), verify callers with `supabase.auth.getClaims()` (local JWKS verification with zero Auth round trip once cached on projects using asymmetric JWT signing keys; legacy HS256 projects fall back to an Auth server check) or `supabase.auth.getUser()` (live Auth check when immediate revocation matters). In stateless Edge Functions, extract the bearer token from `Authorization` and pass it explicitly (`getClaims(token)` / `getUser(token)`), rejecting whenever `error || !data`. Never trust `supabase.auth.getSession()` on a server — cookies and headers can be forged.

## Storage bucket policies

- Keep sensitive files in **private** buckets (`public = false`) and serve short-lived signed URLs (`createSignedUrl`) after authorization.
- Define RLS policies on `storage.objects` checking `bucket_id` and folder prefix `(storage.foldername(name))[1]` (which returns `text`) against `(SELECT auth.uid())::text` or an indexed membership lookup.
- Enforce file size and MIME type allowlists in bucket config (`supabase/config.toml` / `supabase/config.jsonc` / migration) and validate uploads server-side before processing.
