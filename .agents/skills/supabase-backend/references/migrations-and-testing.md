# Migrations, CLI v3, pgTAP testing, and generated types

Track every schema change in Git so staging, production, and fresh clones reproduce the exact same database.

## Safe SQL migrations

- Store all DDL under `supabase/migrations/<timestamp>_<name>.sql` (Hard Eng's `change_size.py` treats `.sql`, `migrations/`, `supabase/config.toml`, and `supabase/config.jsonc` as protected paths requiring a plan).
- Never mutate production tables ad hoc through the Dashboard or MCP write tools; author a migration, test locally, and apply through CI.
- Stage destructive changes (column/table drops, renames, incompatible type changes) as separate deployments:
  1. **Expand + dual-write**: add the new column/table and enable dual-write (trigger or app deploy) so concurrent writes populate both shapes.
  2. **Backfill**: populate existing rows in bounded batches.
  3. **Switch reads/writes**: deploy application code reading and writing only the new schema.
  4. **Contract**: dedicated planned migration dropping the old column/table after verification.
- Guard lock-sensitive DDL on populated tables:
  - `CREATE INDEX CONCURRENTLY` cannot run inside a transaction block: isolate it in its own migration without `BEGIN`/`COMMIT` when your migration runner executes non-transactional files, or measure index lock duration on staging before production deploy.
  - Adding a nullable column or a non-volatile `DEFAULT` is fast in Postgres 11+. Avoid bare `ADD COLUMN ... NOT NULL` without a default on large tables; instead add it nullable, backfill, add `CHECK (... IS NOT NULL) NOT VALID`, and run `VALIDATE CONSTRAINT`.

## Supabase CLI v3 notes

- Pin the Supabase CLI version in CI (`supabase/setup-cli` with SHA-pinned action + explicit `version`).
- CLI v3 flags and config:
  - Pass `--remote="$SUPABASE_PROJECT_REF" --yes` directly (for example `supabase db push --remote="$SUPABASE_PROJECT_REF" --yes`, `supabase functions deploy --remote="$SUPABASE_PROJECT_REF" --yes`, `supabase secrets set --remote="$SUPABASE_PROJECT_REF" --env-file ... --yes`) — CLI v3 defaults `db push` to local without `--remote`, deprecates `--project-ref`, and requires `--yes` in non-interactive / agent runs. Prefer project-scoped access tokens over legacy account-wide tokens.
  - `supabase/config.jsonc` (alongside `supabase/config.toml`) is detected by Hard Eng for conditional Supabase support.
  - Seed buckets and `[db.vault]` entries belong in declarative project config rather than manual dashboard clicks; never commit plaintext secrets in `config.toml` / `config.jsonc` (reference `env(VAR_NAME)` instead).

## pgTAP database and RLS tests

Prove RLS policies, triggers, unique constraints, and RPCs directly in Postgres with pgTAP files under `supabase/tests/database/*.sql`:

- Test **both** allow and deny cases for every role (`anon`, authenticated owner, authenticated non-owner, admin) using `set_config('request.jwt.claims', ...)` and `SET LOCAL ROLE authenticated`.
- Run `supabase test db` in a **dedicated CI job** (after `supabase start`) rather than inside Hard Eng's local `pre-push` worktree hook, because `supabase start` binds fixed Docker ports that collide across concurrent local worktrees.
- The app's local stack is `scripts/local-stack.sh` ([local stack](../../he/references/env-config.md#local-stack)): `supabase start`, then `supabase migration up`, because a second `supabase start` does not apply new migrations to an existing database. Its CI job runs it with the argument `e2e`, which runs the app's E2E suite against this stack; it never runs in `pre-push`.
- Keep Edge Function unit tests fast and self-contained in `deno test` (pure handlers + injected fakes) so Hard Eng's pre-push and Stop checks stay quick; verify real Postgres/PostgREST/Auth contracts once against staging per `HE-REAL-SERVICE-RUN`.

## Generated database types

- Generate TypeScript types from the tracked local migration schema: `supabase gen types typescript --local > src/lib/database.types.ts`.
- Mark the exact generated file path in `.gitattributes`:

```gitattributes
src/lib/database.types.ts linguist-generated=true
```

- Exact-path marking exempts the generated file from `HE-FILE-LENGTH`, `HE-COVERAGE-MIN`, and `HE-COMMENT-LINES` without opening any catch-all exemption.
- Run the schema-type drift check (`supabase gen types typescript --local` compared against the committed file) inside the dedicated `pgtap` CI job after `supabase start` — never with `--project-id` (which queries the remote deployed DB instead of PR migrations) and never as a `package.json` `check:generated` script (which triggers Hard Eng's local pre-push `generated` gate and collides on Docker ports).
