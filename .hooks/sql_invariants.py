"""Deterministic PostgreSQL and Supabase DDL invariant checks over replayed migrations."""

from pathlib import Path, PurePosixPath

from generated_marks import generated_sources
from plans import _is_test as is_test_path
from supabase_rls import replay_sql_files
from supabase_setup import is_supabase_config
from supabase_sql_ddl import SchemaState, TableKey

UNOWNED = (".hooks/", ".agents/", ".claude/")
SQL_INVARIANT_HEADER = (
    "SQL schema invariant violation: fix each missing PRIMARY KEY, missing "
    "ENABLE ROW LEVEL SECURITY, or view without security_invoker = true in migrations."
)


def _rls_is_enabled(state: SchemaState, key: TableKey) -> bool:
    if key in state.rls_enabled_tables:
        return True
    info = state.tables.get(key)
    return bool(info and info.rls_enabled)


def _scope_invariant_hits(
    state: SchemaState,
    *,
    is_supabase: bool,
    changed_sql: set[str],
) -> list[tuple[str, int, str]]:
    hits: list[tuple[str, int, str]] = []
    for (table_key, pname), (file_name, line) in state.active_policies.items():
        if not _rls_is_enabled(state, table_key) and (
            table_key in state.tables or table_key in state.disabled_rls
        ):
            schema, table = table_key
            hits.append(
                (
                    file_name,
                    line,
                    f"{file_name}:{line} defines policy {pname!r} on {schema}.{table} without ENABLE ROW LEVEL SECURITY",
                )
            )
    for (schema, table), info in state.tables.items():
        if not (info.temporary or info.unlogged or info.has_pk or info.exempt_pk):
            hits.append(
                (
                    info.file,
                    info.line,
                    f"{info.file}:{info.line} creates persistent table {schema}.{table} without a PRIMARY KEY",
                )
            )
        if (
            is_supabase
            and changed_sql
            and schema == "public"
            and not info.temporary
            and not info.unlogged
            and info.file in changed_sql
            and not _rls_is_enabled(state, (schema, table))
        ):
            hits.append(
                (
                    info.file,
                    info.line,
                    f"{info.file}:{info.line} creates public.{table} without ENABLE ROW LEVEL SECURITY",
                )
            )
    if is_supabase and changed_sql:
        for (schema, view), vinfo in state.views.items():
            if not vinfo.security_invoker and (vinfo.touched_files & changed_sql):
                hits.append(
                    (
                        vinfo.file,
                        vinfo.line,
                        f"{vinfo.file}:{vinfo.line} defines view {schema}.{view} without security_invoker = true",
                    )
                )
    return hits


def sql_invariant_findings(
    states: dict[str, SchemaState],
    *,
    is_supabase: bool = False,
    changed_sql: set[str] | None = None,
) -> list[str]:
    """Evaluate always-on SQL invariants and Supabase changed-migration invariants from replayed DDL states."""
    changed = changed_sql or set()
    hits: list[tuple[str, int, str]] = []
    for state in states.values():
        hits.extend(
            _scope_invariant_hits(state, is_supabase=is_supabase, changed_sql=changed)
        )
    hits.sort(key=lambda item: (item[0], item[1], item[2]))
    return [message for _, _, message in hits]


def sql_project_checks(
    root: Path, texts: dict[str, str], changed: set[str] | None = None
) -> tuple[list[str], list[str]]:
    """Run one chronological replay over all owned non-generated SQL files, returning (rls_auth_hits, invariant_hits)."""
    sql_files = [
        name
        for name in texts
        if name.endswith(".sql")
        and not name.startswith(UNOWNED)
        and not is_test_path(PurePosixPath(name))
    ]
    if not sql_files:
        return [], []
    skipped = generated_sources(root, sql_files)
    ordered = [(name, texts[name]) for name in sorted(sql_files) if name not in skipped]
    if not ordered:
        return [], []
    active_rls, states = replay_sql_files(ordered)
    rls_hits = [
        f"{name}:{line} calls {call} inside CREATE/ALTER POLICY without (SELECT {call})"
        for name, line, call in active_rls
    ]
    is_supabase = any(is_supabase_config(PurePosixPath(name)) for name in texts)
    changed_sql = {
        name
        for name in (changed or set())
        if name.endswith(".sql") and name not in skipped
    }
    invariants = sql_invariant_findings(
        states, is_supabase=is_supabase, changed_sql=changed_sql
    )
    return rls_hits, invariants
