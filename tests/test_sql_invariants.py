"""Tests for deterministic PostgreSQL and Supabase DDL invariant checks."""

import time
from pathlib import Path

import comments
import pytest
import sql_invariants
import supabase_rls
import whole_project
from test_pbt_guards import _repo


def test_policy_without_rls_and_after_disable_rls_fail(tmp_path: Path) -> None:
    """Fail when CREATE POLICY targets a table whose RLS is off or later disabled."""
    no_rls = _repo(
        tmp_path,
        "no-rls",
        {
            "migrations/001.sql": (
                "CREATE TABLE public.orders (id uuid PRIMARY KEY, user_id uuid);\n"
                'CREATE POLICY "own" ON public.orders FOR SELECT USING (user_id = (SELECT auth.uid()));\n'
            )
        },
    )
    with pytest.raises(ValueError, match="without ENABLE ROW LEVEL SECURITY"):
        whole_project.validate_whole_project(no_rls)

    disabled = _repo(
        tmp_path,
        "disabled-rls",
        {
            "migrations/001.sql": (
                "CREATE TABLE public.orders (id uuid PRIMARY KEY, user_id uuid);\n"
                "ALTER TABLE public.orders ENABLE ROW LEVEL SECURITY;\n"
                'CREATE POLICY "own" ON public.orders FOR SELECT USING (user_id = (SELECT auth.uid()));\n'
            ),
            "migrations/002.sql": "ALTER TABLE public.orders DISABLE ROW LEVEL SECURITY;\n",
        },
    )
    with pytest.raises(ValueError, match="without ENABLE ROW LEVEL SECURITY"):
        whole_project.validate_whole_project(disabled)

    enabled_later = _repo(
        tmp_path,
        "enabled-later",
        {
            "migrations/001.sql": (
                "CREATE TABLE public.orders (id uuid PRIMARY KEY, user_id uuid);\n"
                'CREATE POLICY "own" ON public.orders FOR SELECT USING (user_id = (SELECT auth.uid()));\n'
            ),
            "migrations/002.sql": "ALTER TABLE public.orders ENABLE ROW LEVEL SECURITY;\n",
        },
    )
    whole_project.validate_whole_project(enabled_later)


def test_persistent_table_primary_key_rules_and_exemptions(tmp_path: Path) -> None:
    """Require PRIMARY KEY on persistent tables while exempting TEMP, UNLOGGED, LIKE INCLUDING ALL, INHERITS, and PARTITION OF."""
    missing_pk = _repo(
        tmp_path,
        "missing-pk",
        {
            "migrations/001.sql": "CREATE TABLE public.events (name text, created_at timestamptz);\n"
        },
    )
    with pytest.raises(ValueError, match="without a PRIMARY KEY"):
        whole_project.validate_whole_project(missing_pk)

    valid = _repo(
        tmp_path,
        "valid-pk",
        {
            "migrations/001.sql": (
                "CREATE TABLE public.inline_pk (id uuid PRIMARY KEY, name text);\n"
                "CREATE TABLE public.table_pk (a int, b int, PRIMARY KEY (a, b));\n"
                "CREATE TABLE public.later_pk (id int, val text);\n"
                "CREATE TEMP TABLE scratch (x int);\n"
                "CREATE TEMPORARY TABLE scratch2 (x int);\n"
                "CREATE UNLOGGED TABLE cache_entries (k text, v text);\n"
                "CREATE TABLE public.copied (LIKE public.inline_pk INCLUDING ALL);\n"
                "CREATE TABLE public.child_inh (extra text) INHERITS (public.inline_pk);\n"
                "CREATE TABLE public.logs (id bigint, day date, PRIMARY KEY (id, day)) PARTITION BY RANGE (day);\n"
                "CREATE TABLE public.logs_2026 PARTITION OF public.logs FOR VALUES FROM ('2026-01-01') TO ('2027-01-01');\n"
                "CREATE TABLE public.dropped_no_pk (x int);\n"
            ),
            "migrations/002.sql": (
                "ALTER TABLE public.later_pk ADD CONSTRAINT later_pk_pkey PRIMARY KEY (id);\n"
                "DROP TABLE public.dropped_no_pk;\n"
            ),
        },
    )
    whole_project.validate_whole_project(valid)


def test_rename_table_preserves_rls_and_pk_state(tmp_path: Path) -> None:
    """Track RENAME TABLE and SET SCHEMA across migrations for both RLS and PRIMARY KEY state."""
    renamed_bad = _repo(
        tmp_path,
        "rename-bad",
        {
            "migrations/001.sql": "CREATE TABLE public.old_items (id uuid PRIMARY KEY, user_id uuid);\n",
            "migrations/002.sql": (
                "ALTER TABLE public.old_items RENAME TO items;\n"
                'CREATE POLICY "p" ON public.items FOR SELECT USING (user_id = (SELECT auth.uid()));\n'
            ),
        },
    )
    with pytest.raises(
        ValueError, match=r"public\.items without ENABLE ROW LEVEL SECURITY"
    ):
        whole_project.validate_whole_project(renamed_bad)

    renamed_ok = _repo(
        tmp_path,
        "rename-ok",
        {
            "migrations/001.sql": (
                "CREATE TABLE public.old_items (id uuid PRIMARY KEY, user_id uuid);\n"
                "ALTER TABLE public.old_items ENABLE ROW LEVEL SECURITY;\n"
            ),
            "migrations/002.sql": (
                "ALTER TABLE public.old_items RENAME TO items;\n"
                'CREATE POLICY "p" ON public.items FOR SELECT USING (user_id = (SELECT auth.uid()));\n'
            ),
        },
    )
    whole_project.validate_whole_project(renamed_ok)


def test_supabase_changed_sql_enforces_public_rls_and_view_security_invoker(
    tmp_path: Path,
) -> None:
    """Enforce public.* RLS and view security_invoker on changed Supabase SQL without breaking unchanged legacy migrations."""
    root = _repo(
        tmp_path,
        "sb",
        {
            "supabase/config.toml": 'project_id = "demo"\n',
            "supabase/migrations/001_legacy.sql": (
                "CREATE TABLE public.legacy_lookup (code text PRIMARY KEY, label text);\n"
                "CREATE VIEW public.legacy_view AS SELECT code FROM public.legacy_lookup;\n"
            ),
        },
    )
    whole_project.validate_whole_project(root)
    comments.validate_suppressions(root, "HEAD", screens=False, full=True)

    bad_tbl = root / "supabase/migrations/002_new_table.sql"
    bad_tbl.write_text(
        "CREATE TABLE public.invoices (id uuid PRIMARY KEY, total int);\n"
    )
    with pytest.raises(
        ValueError, match=r"public\.invoices without ENABLE ROW LEVEL SECURITY"
    ):
        comments.validate_suppressions(root, "HEAD", screens=False, full=True)

    bad_tbl.write_text(
        "CREATE TABLE public.invoices (id uuid PRIMARY KEY, total int);\n"
        "ALTER TABLE public.invoices ENABLE ROW LEVEL SECURITY;\n"
        "CREATE TABLE private.audit_log (id bigint PRIMARY KEY, body text);\n"
    )
    comments.validate_suppressions(root, "HEAD", screens=False, full=True)

    bad_view = root / "supabase/migrations/003_view.sql"
    bad_view.write_text(
        "CREATE OR REPLACE VIEW public.active_invoices AS SELECT id FROM public.invoices;\n"
    )
    with pytest.raises(
        ValueError, match=r"public\.active_invoices without security_invoker = true"
    ):
        comments.validate_suppressions(root, "HEAD", screens=False, full=True)

    fix_view = root / "supabase/migrations/004_fix_view.sql"
    fix_view.write_text(
        "ALTER VIEW public.active_invoices SET (security_invoker = true);\n"
    )
    comments.validate_suppressions(root, "HEAD", screens=False, full=True)

    fix_view.unlink()
    bad_view.write_text(
        "CREATE VIEW public.active_invoices WITH (security_invoker = true) AS SELECT id FROM public.invoices;\n"
        "CREATE MATERIALIZED VIEW public.invoice_totals AS SELECT count(*) AS n FROM public.invoices;\n"
    )
    comments.validate_suppressions(root, "HEAD", screens=False, full=True)


def test_non_supabase_repo_skips_supabase_only_public_rls_and_view_rules(
    tmp_path: Path,
) -> None:
    """Repos without supabase/config.toml or config.jsonc only enforce always-on PK and policy-without-RLS checks."""
    root = _repo(
        tmp_path,
        "plain-pg",
        {"migrations/001.sql": "CREATE TABLE public.users (id uuid PRIMARY KEY);\n"},
    )
    (root / "migrations/002.sql").write_text(
        "CREATE TABLE public.roles (id uuid PRIMARY KEY);\n"
        "CREATE VIEW public.role_names AS SELECT id FROM public.roles;\n"
    )
    comments.validate_suppressions(root, "HEAD", screens=False, full=True)
    rls_hits, inv_hits = sql_invariants.sql_project_checks(
        root, whole_project.text_files(root), changed={"migrations/002.sql"}
    )
    assert rls_hits == []
    assert inv_hits == []


def test_supabase_later_migration_disabling_rls_or_moving_to_public_fails(
    tmp_path: Path,
) -> None:
    """Catch later changed Supabase migrations that disable RLS or move an unprotected table into public."""
    root = _repo(
        tmp_path,
        "sb-mutate",
        {
            "supabase/config.toml": 'project_id = "demo"\n',
            "supabase/migrations/001_init.sql": (
                "CREATE TABLE public.items (id uuid PRIMARY KEY);\n"
                "ALTER TABLE public.items ENABLE ROW LEVEL SECURITY;\n"
                "CREATE TABLE private.secrets (id uuid PRIMARY KEY);\n"
            ),
        },
    )
    disable_mig = root / "supabase/migrations/002_disable.sql"
    disable_mig.write_text("ALTER TABLE public.items DISABLE ROW LEVEL SECURITY;\n")
    with pytest.raises(
        ValueError, match=r"public\.items without ENABLE ROW LEVEL SECURITY"
    ):
        comments.validate_suppressions(root, "HEAD", screens=False, full=True)
    disable_mig.unlink()

    ext_mig = root / "supabase/migrations/002_ext_disable.sql"
    ext_mig.write_text("ALTER TABLE public.external_tbl DISABLE ROW LEVEL SECURITY;\n")
    with pytest.raises(
        ValueError, match=r"public\.external_tbl without ENABLE ROW LEVEL SECURITY"
    ):
        comments.validate_suppressions(root, "HEAD", screens=False, full=True)
    ext_mig.unlink()

    move_mig = root / "supabase/migrations/002_move.sql"
    move_mig.write_text("ALTER TABLE private.secrets SET SCHEMA public;\n")
    with pytest.raises(
        ValueError,
        match=r"moves public\.secrets into public without ENABLE ROW LEVEL SECURITY",
    ):
        comments.validate_suppressions(root, "HEAD", screens=False, full=True)

    move_mig.write_text(
        "ALTER TABLE private.secrets SET SCHEMA public;\n"
        "ALTER TABLE public.secrets ENABLE ROW LEVEL SECURITY;\n"
    )
    comments.validate_suppressions(root, "HEAD", screens=False, full=True)


def test_supabase_unlogged_public_table_still_requires_rls(tmp_path: Path) -> None:
    """Keep UNLOGGED tables exempt from PRIMARY KEY while still requiring RLS on changed Supabase public tables."""
    root = _repo(
        tmp_path,
        "sb-unlogged",
        {"supabase/config.toml": 'project_id = "demo"\n'},
    )
    mig = root / "supabase/migrations/001_cache.sql"
    mig.parent.mkdir(parents=True, exist_ok=True)
    mig.write_text("CREATE UNLOGGED TABLE public.cache (k text, v text);\n")
    with pytest.raises(
        ValueError, match=r"public\.cache without ENABLE ROW LEVEL SECURITY"
    ):
        comments.validate_suppressions(root, "HEAD", screens=False, full=True)

    mig.write_text(
        "CREATE UNLOGGED TABLE public.cache (k text, v text);\n"
        "ALTER TABLE public.cache ENABLE ROW LEVEL SECURITY;\n"
    )
    comments.validate_suppressions(root, "HEAD", screens=False, full=True)


def test_sql_replay_tracks_search_path_and_resets_per_migration(tmp_path: Path) -> None:
    """Resolve unqualified DDL against per-migration search_path and reset search_path to public on each file."""
    root = _repo(
        tmp_path,
        "sb-search-path",
        {"supabase/config.toml": 'project_id = "demo"\n'},
    )
    mig1 = root / "supabase/migrations/001_app.sql"
    mig1.parent.mkdir(parents=True, exist_ok=True)
    mig1.write_text(
        "SET LOCAL search_path = pg_catalog, app, public;\n"
        "CREATE TABLE accounts (id uuid PRIMARY KEY, owner uuid);\n"
    )
    with pytest.raises(
        ValueError, match=r"public\.accounts without ENABLE ROW LEVEL SECURITY"
    ):
        comments.validate_suppressions(root, "HEAD", screens=False, full=True)

    mig1.write_text(
        "CREATE SCHEMA app;\n"
        "SET LOCAL search_path = pg_catalog, app, public;\n"
        "CREATE TABLE accounts (id uuid PRIMARY KEY, owner uuid);\n"
        "SELECT pg_catalog.set_config('search_path', 'app, public', false);\n"
        "CREATE VIEW active_accounts AS SELECT id FROM accounts;\n"
    )
    with pytest.raises(
        ValueError, match=r"app\.active_accounts without security_invoker = true"
    ):
        comments.validate_suppressions(root, "HEAD", screens=False, full=True)

    mig1.write_text(
        "CREATE SCHEMA app;\n"
        "SET LOCAL search_path = pg_catalog, app, public;\n"
        "CREATE TABLE accounts (id uuid PRIMARY KEY, owner uuid);\n"
        "SELECT pg_catalog.set_config('search_path', 'app, public', false);\n"
        "CREATE VIEW active_accounts WITH (security_invoker = true) AS SELECT id FROM accounts;\n"
    )
    comments.validate_suppressions(root, "HEAD", screens=False, full=True)

    mig1.write_text(
        "CREATE SCHEMA app;\n"
        "SET search_path TO app, public;\n"
        "CREATE TABLE accounts (id uuid PRIMARY KEY, owner uuid);\n"
        'CREATE POLICY "own" ON accounts FOR SELECT USING (owner = (SELECT auth.uid()));\n'
    )
    with pytest.raises(
        ValueError, match=r"app\.accounts without ENABLE ROW LEVEL SECURITY"
    ):
        whole_project.validate_whole_project(root)

    mig1.write_text(
        "CREATE SCHEMA app;\n"
        "SET search_path TO app, public;\n"
        "CREATE TABLE accounts (id uuid PRIMARY KEY, owner uuid);\n"
        "ALTER TABLE accounts ENABLE ROW LEVEL SECURITY;\n"
        'CREATE POLICY "own" ON accounts FOR SELECT USING (owner = (SELECT auth.uid()));\n'
    )
    mig2 = root / "supabase/migrations/002_reset.sql"
    mig2.write_text("CREATE TABLE notes (id uuid PRIMARY KEY);\n")
    with pytest.raises(
        ValueError, match=r"public\.notes without ENABLE ROW LEVEL SECURITY"
    ):
        comments.validate_suppressions(root, "HEAD", screens=False, full=True)

    mig2.write_text(
        "DROP SCHEMA app;\n"
        "SET search_path TO app, public;\n"
        "CREATE TABLE notes (id uuid PRIMARY KEY);\n"
    )
    with pytest.raises(
        ValueError, match=r"public\.notes without ENABLE ROW LEVEL SECURITY"
    ):
        comments.validate_suppressions(root, "HEAD", screens=False, full=True)


def test_dropping_primary_key_constraint_clears_pk_protection(tmp_path: Path) -> None:
    """Clear has_pk when ALTER TABLE DROP CONSTRAINT removes the default, explicit, or renamed primary key."""
    default_drop = _repo(
        tmp_path,
        "drop-default-pk",
        {
            "migrations/001.sql": "CREATE TABLE public.t (id uuid PRIMARY KEY);\n",
            "migrations/002.sql": "ALTER TABLE public.t DROP CONSTRAINT t_pkey;\n",
        },
    )
    with pytest.raises(ValueError, match=r"public\.t without a PRIMARY KEY"):
        whole_project.validate_whole_project(default_drop)

    explicit_drop = _repo(
        tmp_path,
        "drop-explicit-pk",
        {
            "migrations/001.sql": (
                "CREATE TABLE public.t2 (id uuid, CONSTRAINT custom_pk PRIMARY KEY (id));\n"
            ),
            "migrations/002.sql": (
                "ALTER TABLE public.t2 DROP CONSTRAINT IF EXISTS custom_pk;\n"
            ),
        },
    )
    with pytest.raises(ValueError, match=r"public\.t2 without a PRIMARY KEY"):
        whole_project.validate_whole_project(explicit_drop)

    renamed_drop = _repo(
        tmp_path,
        "drop-renamed-pk",
        {
            "migrations/001.sql": (
                "CREATE TABLE public.t3 (id uuid CONSTRAINT nn NOT NULL CONSTRAINT named_pk PRIMARY KEY);\n"
            ),
            "migrations/002.sql": (
                "ALTER TABLE public.t3 RENAME CONSTRAINT named_pk TO pk_v2;\n"
                "ALTER TABLE public.t3 DROP CONSTRAINT pk_v2;\n"
            ),
        },
    )
    with pytest.raises(ValueError, match=r"public\.t3 without a PRIMARY KEY"):
        whole_project.validate_whole_project(renamed_drop)

    other_drop = _repo(
        tmp_path,
        "drop-non-pk",
        {
            "migrations/001.sql": (
                "CREATE TABLE public.t4 (id uuid PRIMARY KEY, email text UNIQUE);\n"
            ),
            "migrations/002.sql": "ALTER TABLE public.t4 DROP CONSTRAINT t4_email_key;\n",
        },
    )
    whole_project.validate_whole_project(other_drop)


def test_sql_checks_respect_monorepo_supabase_roots_and_sqlite_dialect(
    tmp_path: Path,
) -> None:
    """Scope Supabase rules strictly to each Supabase root and skip PostgreSQL PRIMARY KEY checks on SQLite."""
    monorepo = _repo(
        tmp_path,
        "mono",
        {
            "apps/api/supabase/config.toml": 'project_id = "api"\n',
            "apps/api/supabase/migrations/001.sql": (
                "CREATE TABLE public.api_users (id uuid PRIMARY KEY);\n"
                "ALTER TABLE public.api_users ENABLE ROW LEVEL SECURITY;\n"
            ),
            "services/billing/migrations/001.sql": (
                "CREATE TABLE public.ledger (id uuid PRIMARY KEY);\n"
            ),
        },
    )
    sibling = monorepo / "services/billing/migrations/002.sql"
    sibling.write_text(
        "CREATE TABLE public.entries (id uuid PRIMARY KEY);\n"
        "CREATE VIEW public.entries_v AS SELECT id FROM public.entries;\n"
    )
    comments.validate_suppressions(monorepo, "HEAD", screens=False, full=True)

    api_bad = monorepo / "apps/api/supabase/migrations/002.sql"
    api_bad.write_text("CREATE TABLE public.api_keys (id uuid PRIMARY KEY);\n")
    with pytest.raises(
        ValueError, match=r"public\.api_keys without ENABLE ROW LEVEL SECURITY"
    ):
        comments.validate_suppressions(monorepo, "HEAD", screens=False, full=True)

    sqlite_path = _repo(
        tmp_path,
        "sqlite-path",
        {"db/sqlite/001.sql": "CREATE TABLE notes (body text);\n"},
    )
    whole_project.validate_whole_project(sqlite_path)

    sqlite_pragma = _repo(
        tmp_path,
        "sqlite-pragma",
        {
            "migrations/001.sql": (
                "PRAGMA foreign_keys = ON;\nCREATE TABLE notes (body text);\n"
            )
        },
    )
    whole_project.validate_whole_project(sqlite_pragma)

    sqlite_prisma = _repo(
        tmp_path,
        "sqlite-prisma",
        {
            "prisma/schema.prisma": 'datasource db {\n  provider = "sqlite"\n}\n',
            "prisma/migrations/001_init/migration.sql": "CREATE TABLE notes (body text);\n",
        },
    )
    whole_project.validate_whole_project(sqlite_prisma)

    sqlite_drizzle = _repo(
        tmp_path,
        "sqlite-drizzle",
        {
            "drizzle.config.ts": 'export default { dialect: "sqlite", out: "./drizzle" };\n',
            "drizzle/0000_init.sql": "CREATE TABLE notes (body text);\n",
        },
    )
    whole_project.validate_whole_project(sqlite_drizzle)

    mono_drizzle = _repo(
        tmp_path,
        "mono-drizzle",
        {
            "packages/app/drizzle.config.ts": 'export default { dialect: "sqlite", out: "./src/db/migrations" };\n',
            "packages/app/src/db/migrations/0001.sql": "CREATE TABLE notes (body text);\n",
            "packages/mobile/prisma/schema.prisma": 'datasource db {\n  provider = "sqlite"\n}\n',
            "packages/mobile/db/migrations/0001.sql": "CREATE TABLE drafts (body text);\n",
            "packages/api/migrations/0001.sql": "CREATE TABLE public.orders (id uuid PRIMARY KEY);\n",
        },
    )
    whole_project.validate_whole_project(mono_drizzle)
    server_mig = mono_drizzle / "packages/app/server/migrations/0001.sql"
    server_mig.parent.mkdir(parents=True, exist_ok=True)
    server_mig.write_text("CREATE TABLE public.server_logs (body text);\n")
    with pytest.raises(ValueError, match=r"public\.server_logs without a PRIMARY KEY"):
        whole_project.validate_whole_project(mono_drizzle)
    server_mig.unlink()

    (mono_drizzle / "packages/api/migrations/0002.sql").write_text(
        "CREATE TABLE public.events (body text);\n"
    )
    with pytest.raises(ValueError, match=r"public\.events without a PRIMARY KEY"):
        whole_project.validate_whole_project(mono_drizzle)

    computed_drizzle = _repo(
        tmp_path,
        "computed-drizzle",
        {
            "packages/web/drizzle.config.ts": (
                'export default { dialect: "sqlite", '
                'out: resolve(process.cwd(), "packages/web/src/db/migrations") };\n'
            ),
            "packages/web/src/db/migrations/0001.sql": "CREATE TABLE notes (body text);\n",
            "packages/dyn/drizzle.config.ts": (
                'const MIGRATIONS_DIR = "./migrations";\n'
                'export default { dialect: "sqlite", out: MIGRATIONS_DIR };\n'
            ),
            "packages/dyn/migrations/0001.sql": "CREATE TABLE drafts (body text);\n",
            "packages/unk/drizzle.config.ts": (
                'export default { dialect: "sqlite", out: getDynamicOutDir() };\n'
            ),
            "packages/unk/drizzle/0001.sql": (
                "-- uses JSONB later\n"
                "CREATE TABLE local_cache (id UUID, \"serial\" TEXT DEFAULT 'JSONB');\n"
            ),
        },
    )
    whole_project.validate_whole_project(computed_drizzle)
    for bad_rel, bad_sql, table_name in (
        (
            "packages/web/server/migrations/0001.sql",
            "CREATE TABLE public.srv (body text);\n",
            "srv",
        ),
        (
            "packages/dyn/server/migrations/0001.sql",
            "CREATE TABLE public.dyn_srv (body text);\n",
            "dyn_srv",
        ),
        (
            "packages/unk/server/migrations/0001.sql",
            "CREATE TABLE public.pg_logs (id serial, payload jsonb);\n",
            "pg_logs",
        ),
    ):
        bad_file = computed_drizzle / bad_rel
        bad_file.parent.mkdir(parents=True, exist_ok=True)
        bad_file.write_text(bad_sql)
        with pytest.raises(
            ValueError, match=rf"public\.{table_name} without a PRIMARY KEY"
        ):
            whole_project.validate_whole_project(computed_drizzle)
        bad_file.unlink()

    nested_drizzle = _repo(
        tmp_path,
        "nested-drizzle-default",
        {
            "packages/web/drizzle.config.ts": 'export default { dialect: "sqlite" };\n',
            "packages/web/server/drizzle/0001_init.sql": (
                "CREATE TABLE public.pg_items (body text);\n"
            ),
        },
    )
    with pytest.raises(ValueError, match=r"public\.pg_items without a PRIMARY KEY"):
        whole_project.validate_whole_project(nested_drizzle)

    pg_sqlite_named = _repo(
        tmp_path,
        "pg-sqlite-filename",
        {
            "drizzle.config.ts": (
                "export default {\n"
                '  // dialect: "sqlite",\n'
                '  dialect: "postgresql",\n'
                '  out: "./drizzle",\n'
                "};\n"
            ),
            "drizzle/0001_sqlite_imports.sql": (
                "CREATE TABLE public.sqlite_imports (id UUID NOT NULL, source TEXT);\n"
            ),
        },
    )
    with pytest.raises(
        ValueError, match=r"public\.sqlite_imports without a PRIMARY KEY"
    ):
        whole_project.validate_whole_project(pg_sqlite_named)

    pg_catalog_named = _repo(
        tmp_path,
        "pg-catalog-filename",
        {
            "migrations/001_sqlite_imports.sql": (
                'CREATE TABLE public.pg_imports (payload "pg_catalog"."jsonb");\n'
            ),
        },
    )
    with pytest.raises(ValueError, match=r"public\.pg_imports without a PRIMARY KEY"):
        whole_project.validate_whole_project(pg_catalog_named)


def test_search_path_walks_ordered_schemas_and_using_index_pk_drops(
    tmp_path: Path,
) -> None:
    """Resolve unqualified ALTER/POLICY/VIEW across ordered search_path schemas and track USING INDEX PK names."""
    root = _repo(
        tmp_path,
        "sp-walk",
        {
            "supabase/config.toml": 'project_id = "demo"\n',
            "supabase/migrations/001_init.sql": (
                "CREATE TABLE public.accounts (id uuid PRIMARY KEY, owner uuid);\n"
                "ALTER TABLE public.accounts ENABLE ROW LEVEL SECURITY;\n"
                "CREATE VIEW public.account_v WITH (security_invoker = true) AS SELECT id FROM public.accounts;\n"
            ),
        },
    )
    disable_mig = root / "supabase/migrations/002_disable.sql"
    disable_mig.write_text(
        "SET search_path TO app, public;\n"
        "ALTER TABLE accounts DISABLE ROW LEVEL SECURITY;\n"
    )
    with pytest.raises(
        ValueError, match=r"public\.accounts without ENABLE ROW LEVEL SECURITY"
    ):
        comments.validate_suppressions(root, "HEAD", screens=False, full=True)

    disable_mig.write_text(
        "SET search_path TO app, public;\n"
        "ALTER VIEW account_v RESET (security_invoker);\n"
    )
    with pytest.raises(
        ValueError, match=r"public\.account_v without security_invoker = true"
    ):
        comments.validate_suppressions(root, "HEAD", screens=False, full=True)

    disable_mig.write_text(
        "CREATE SCHEMA app;\n"
        "SET search_path TO app, public;\n"
        "CREATE TABLE accounts (id uuid PRIMARY KEY, owner uuid);\n"
        "ALTER TABLE accounts DISABLE ROW LEVEL SECURITY;\n"
    )
    comments.validate_suppressions(root, "HEAD", screens=False, full=True)

    policy_root = _repo(
        tmp_path,
        "sp-policy",
        {
            "migrations/001.sql": "CREATE TABLE public.accounts (id uuid PRIMARY KEY, owner uuid);\n",
            "migrations/002.sql": (
                "SET search_path TO app, public;\n"
                'CREATE POLICY "own" ON accounts FOR SELECT USING (owner = (SELECT auth.uid()));\n'
            ),
        },
    )
    with pytest.raises(
        ValueError, match=r"public\.accounts without ENABLE ROW LEVEL SECURITY"
    ):
        whole_project.validate_whole_project(policy_root)

    idx_pk = _repo(
        tmp_path,
        "using-index-pk",
        {
            "migrations/001.sql": (
                "CREATE TABLE public.accounts (id uuid);\n"
                "ALTER TABLE public.accounts ADD PRIMARY KEY USING INDEX accounts_id_idx;\n"
            ),
        },
    )
    whole_project.validate_whole_project(idx_pk)
    (idx_pk / "migrations/002.sql").write_text(
        "ALTER TABLE public.accounts DROP CONSTRAINT accounts_id_idx;\n"
    )
    with pytest.raises(ValueError, match=r"public\.accounts without a PRIMARY KEY"):
        whole_project.validate_whole_project(idx_pk)


def test_search_path_replay_stays_linear_with_4000_policies() -> None:
    """Resolve 4,000 unqualified policies under multi-schema search_path in linear O(N) time."""
    header = (
        "CREATE TABLE public.accounts (id uuid PRIMARY KEY, owner uuid);\n"
        "ALTER TABLE public.accounts ENABLE ROW LEVEL SECURITY;\n"
        "SET search_path TO app, public;\n"
    )
    policies = "".join(
        f'CREATE POLICY "p_{i}" ON accounts FOR SELECT USING (owner = (SELECT auth.uid()));\n'
        for i in range(4000)
    )
    start = time.process_time()
    hits, states = supabase_rls.replay_sql_files(
        [("migrations/001_many.sql", header + policies)]
    )
    elapsed = time.process_time() - start
    assert hits == []
    assert len(states["migrations"].active_policies) == 4000
    assert elapsed < 1.5, f"Expected linear O(N) replay, took {elapsed:.3f}s CPU"


def test_alter_schema_rename_and_drop_schema_cascade_update_replay_state(
    tmp_path: Path,
) -> None:
    """Move schema state on ALTER SCHEMA RENAME TO and clear dropped schema objects on DROP SCHEMA."""
    renamed = _repo(
        tmp_path,
        "rename-schema",
        {
            "migrations/001.sql": (
                "CREATE SCHEMA app;\n"
                "CREATE TABLE app.accounts (id uuid PRIMARY KEY, owner uuid);\n"
                "ALTER SCHEMA app RENAME TO v2;\n"
                "SET search_path TO v2, public;\n"
                'CREATE POLICY "own" ON accounts FOR SELECT USING (owner = (SELECT auth.uid()));\n'
            ),
        },
    )
    with pytest.raises(
        ValueError, match=r"v2\.accounts without ENABLE ROW LEVEL SECURITY"
    ):
        whole_project.validate_whole_project(renamed)

    dropped = _repo(
        tmp_path,
        "drop-schema",
        {
            "supabase/config.toml": 'project_id = "demo"\n',
            "supabase/migrations/001_init.sql": (
                "CREATE SCHEMA app;\n"
                "CREATE TABLE app.accounts (id uuid PRIMARY KEY);\n"
                "CREATE TABLE public.accounts (id uuid PRIMARY KEY);\n"
                "ALTER TABLE public.accounts ENABLE ROW LEVEL SECURITY;\n"
            ),
        },
    )
    (dropped / "supabase/migrations/002_drop.sql").write_text(
        "DROP SCHEMA app CASCADE;\n"
        "SET search_path TO app, public;\n"
        "ALTER TABLE accounts DISABLE ROW LEVEL SECURITY;\n"
    )
    with pytest.raises(
        ValueError, match=r"public\.accounts without ENABLE ROW LEVEL SECURITY"
    ):
        comments.validate_suppressions(dropped, "HEAD", screens=False, full=True)

    promoted = _repo(
        tmp_path,
        "promote-schema",
        {
            "supabase/config.toml": (
                'project_id = "demo"\n[api]\nschemas = ["public", "ReportApi"]\n'
            ),
            "supabase/migrations/001_init.sql": (
                "CREATE SCHEMA reporting;\n"
                "CREATE TABLE reporting.secrets (id uuid PRIMARY KEY);\n"
                "CREATE VIEW reporting.summary AS SELECT id FROM reporting.secrets;\n"
            ),
        },
    )
    (promoted / "supabase/migrations/002_promote.sql").write_text(
        "ALTER SCHEMA reporting RENAME TO internal_reporting;\n"
    )
    comments.validate_suppressions(promoted, "HEAD", screens=False, full=True)

    (promoted / "supabase/migrations/002_promote.sql").write_text(
        'ALTER SCHEMA reporting RENAME TO "ReportApi";\n'
        'GRANT SELECT ON "ReportApi".summary TO authenticated;\n'
    )
    with pytest.raises(ValueError) as api_exc:
        comments.validate_suppressions(promoted, "HEAD", screens=False, full=True)
    api_msg = str(api_exc.value)
    assert (
        "moves ReportApi.secrets into ReportApi without ENABLE ROW LEVEL SECURITY"
        in api_msg
    )
    assert "defines view ReportApi.summary without security_invoker = true" in api_msg

    (promoted / "supabase/migrations/002_promote.sql").write_text(
        "ALTER SCHEMA reporting RENAME TO public;\n"
    )
    with pytest.raises(ValueError) as exc_info:
        comments.validate_suppressions(promoted, "HEAD", screens=False, full=True)
    msg = str(exc_info.value)
    assert "moves public.secrets into public without ENABLE ROW LEVEL SECURITY" in msg
    assert "defines view public.summary without security_invoker = true" in msg

    bulk_parts = ["CREATE SCHEMA staging;\n"]
    for idx in range(500):
        bulk_parts.append(
            f"CREATE TABLE staging.t_{idx} (id uuid PRIMARY KEY, owner uuid);\n"
            f"ALTER TABLE staging.t_{idx} ENABLE ROW LEVEL SECURITY;\n"
        )
        for p_idx in range(4):
            bulk_parts.append(
                f'CREATE POLICY "p_{p_idx}" ON staging.t_{idx} FOR SELECT USING (owner = (SELECT auth.uid()));\n'
            )
    bulk_parts.append("ALTER SCHEMA staging RENAME TO live;\n")
    bulk_parts.append("DROP SCHEMA live CASCADE;\n")
    start = time.process_time()
    bulk_hits, bulk_states = supabase_rls.replay_sql_files(
        [("migrations/001_bulk.sql", "".join(bulk_parts))]
    )
    elapsed = time.process_time() - start
    assert bulk_hits == []
    assert bulk_states["migrations"].tables == {}
    assert bulk_states["migrations"].active_policies == {}
    assert elapsed < 1.5, f"Expected O(T+P) schema rename+drop, took {elapsed:.3f}s CPU"

    array_line = "SELECT " + ",".join("ARRAY[1]" for _ in range(20000)) + ";"
    unclosed_line = "SELECT " + "[a" * 20000 + ";"
    t0 = time.process_time()
    cleaned_arr = supabase_rls.sql_without_comments(
        array_line, strip_strings=True, strip_idents=True
    )
    cleaned_unclosed = supabase_rls.sql_without_comments(
        unclosed_line, strip_strings=True, strip_idents=True
    )
    strip_elapsed = time.process_time() - t0
    assert "ARRAY" in cleaned_arr
    assert "[a" in cleaned_unclosed
    assert strip_elapsed < 0.5, (
        f"Expected O(N) SQL stripping, took {strip_elapsed:.3f}s"
    )


SUPABASE_CLI_JSONC = """{
  "$schema": "https://supabase.com/schemas/config/v1.json",
  // A string used to distinguish different Supabase projects on the same host.
  "project_id": "demo",

  "api": {
    "enabled": true,
    // Schemas to expose in your API.
    "schemas": ["public", "graphql_public"],
    "tls": {
      "enabled": false,
      // "cert_path": "../certs/my-cert.pem",
      // "key_path": "../certs/my-key.pem",
    }
  },
}
"""


def test_the_config_form_that_the_supabase_cli_writes_keeps_every_listed_schema_checked(
    tmp_path: Path,
) -> None:
    """A config.jsonc with comments and trailing commas still names its exposed schemas; one that cannot be read fails."""
    root = _repo(
        tmp_path,
        "sb-jsonc",
        {
            "supabase/config.jsonc": SUPABASE_CLI_JSONC,
            "supabase/migrations/001_init.sql": (
                "CREATE TABLE public.notes (id uuid PRIMARY KEY);\n"
                "ALTER TABLE public.notes ENABLE ROW LEVEL SECURITY;\n"
            ),
        },
    )
    comments.validate_suppressions(root, "HEAD", screens=False, full=True)
    (root / "supabase/migrations/002_graphql.sql").write_text(
        "CREATE TABLE graphql_public.notes (id uuid PRIMARY KEY);\n"
    )
    with pytest.raises(
        ValueError, match=r"graphql_public\.notes without ENABLE ROW LEVEL SECURITY"
    ):
        comments.validate_suppressions(root, "HEAD", screens=False, full=True)

    (root / "supabase/config.toml").write_text(
        'project_id = "demo"\n[api]\nschemas = ["public"]\n'
    )
    with pytest.raises(
        ValueError, match=r"graphql_public\.notes without ENABLE ROW LEVEL SECURITY"
    ):
        comments.validate_suppressions(root, "HEAD", screens=False, full=True)
    (root / "supabase/config.toml").unlink()

    (root / "supabase/config.jsonc").write_text('{ "api": { "schemas": [ }\n')
    with pytest.raises(ValueError, match=r"supabase/config\.jsonc:1 cannot be read"):
        comments.validate_suppressions(root, "HEAD", screens=False, full=True)
    texts = {"supabase/config.jsonc": '{ "api": { "schemas": [ }\n'}
    _, findings = sql_invariants.sql_project_checks(root, texts)
    assert len(findings) == 1
    assert findings[0].startswith("supabase/config.jsonc:1 cannot be read")
