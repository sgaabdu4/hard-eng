"""Tests for deterministic PostgreSQL and Supabase DDL invariant checks."""

from pathlib import Path

import comments
import pytest
import sql_invariants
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
