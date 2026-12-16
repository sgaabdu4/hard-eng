"""A query that names a field the backend schema does not hold fails the whole-project check before the real service refuses it with HTTP 400."""

import json
import subprocess
import sys
from pathlib import Path

import pytest
from backend_queries import backend_query_hits
from changed_scans import scan_refusal
from conftest import init
from project_files import UNOWNED
from source_scan import reply_candidates
from whole_project import validate_whole_project

APPWRITE = json.dumps(
    {
        "projectId": "demo",
        "tables": [
            {"$id": "orders", "columns": [{"key": "status"}, {"key": "customer"}]},
            {"$id": "people", "columns": [{"key": "fullName"}]},
        ],
    }
)
TYPES = """export type Database = {
  public: {
    Tables: {
      orders: {
        Row: {
          id: string;
          status: string | null;
          meta: Json;
        };
        Insert: {
          id?: string;
        };
      };
    };
    Views: {
      open_orders: {
        Row: {
          id: string | null;
        };
      };
    };
  };
};
"""


def appwrite(source: str, name: str = "src/orders.ts") -> list[str]:
    return backend_query_hits({"appwrite.config.json": APPWRITE, name: source}, [name])


def supabase(source: str) -> list[str]:
    texts = {"src/database.ts": TYPES, "src/orders.ts": source}
    return backend_query_hits(texts, ["src/database.ts", "src/orders.ts"])


@pytest.mark.parametrize(
    ("source", "name", "missing"),
    [
        ("Query.equal('state', ['open'])", "src/orders.ts", "state"),
        ('sdk.Query.orderDesc("createdOn")', "src/orders.ts", "createdOn"),
        ("Query.select(['$id', 'status', 'total'])", "src/orders.ts", "total"),
        ("Query.equal('\\$owner', ['a'])", "lib/orders.dart", "$owner"),
        (
            "Query.lessThan('dueOn', now.toIso8601String())",
            "lib/orders.dart",
            "dueOn",
        ),
    ],
    ids=["equal", "order", "select", "dart-system-name", "value-with-a-call"],
)
def test_an_appwrite_query_naming_a_missing_column_fails(
    source: str, name: str, missing: str
) -> None:
    hits = appwrite(source, name)
    assert len(hits) == 1
    assert f"names '{missing}', which no table" in hits[0]


@pytest.mark.parametrize(
    ("source", "name"),
    [
        (
            "Query.equal('status', ['open']); Query.select(['$id', 'fullName', 'customer.*'])",
            "src/orders.ts",
        ),
        ("Query.equal(field, ['open'])", "src/orders.ts"),
        ("Query.equal('$column', ['open'])", "lib/orders.dart"),
        (
            "const users = new Users(client);\nusers.list([Query.contains('labels', ['staff'])]);",
            "src/orders.ts",
        ),
        ("const code = \"Query.equal('state', ['open'])\";", "src/orders.ts"),
        ("// Query.equal('state', ['open'])", "src/orders.ts"),
        ("Query.equal('state', ['open'])", "src/orders.test.ts"),
    ],
    ids=[
        "known-columns-and-system-names",
        "name-from-a-variable",
        "dart-interpolation",
        "users-list-field",
        "inside-a-string",
        "inside-a-comment",
        "test-file",
    ],
)
def test_an_appwrite_query_that_the_schema_holds_or_cannot_read_passes(
    source: str, name: str
) -> None:
    assert appwrite(source, name) == []


def test_an_appwrite_query_over_the_service_length_fails() -> None:
    def ids(count: int) -> str:
        return ", ".join(f"'{index:040d}'" for index in range(count))

    assert appwrite(f"Query.equal('$id', [{ids(100)}])") == [
        "src/orders.ts:1: Query.equal is 4347 characters; the limit is 4096"
    ]
    assert appwrite(f"Query.equal('$id', [{ids(90)}])") == []


def test_an_appwrite_project_with_no_table_in_its_config_is_not_checked() -> None:
    texts = {"appwrite.config.json": '{"projectId": "demo", "functions": []}'}
    texts["src/orders.ts"] = "Query.equal('state', ['open'])"
    assert backend_query_hits(texts, ["src/orders.ts"]) == []


@pytest.mark.parametrize(
    ("source", "missing"),
    [
        (
            'db.from("orders").select("id, state").eq("id", 1);',
            "select('state') on orders",
        ),
        ('db.from("orders").select("*").eq("owner", 1);', "eq('owner') on orders"),
        ('db.from("order").select("*");', "from('order') names a table"),
        (
            'const { data } = await db\n  .from("orders")\n  .select("id")\n  .eq("owner", 1)\nshow(data)\n',
            "eq('owner') on orders",
        ),
    ],
    ids=["select", "filter", "table", "no-semicolons"],
)
def test_a_supabase_query_naming_a_missing_column_or_table_fails(
    source: str, missing: str
) -> None:
    hits = supabase(source)
    assert len(hits) == 1
    assert missing in hits[0]


@pytest.mark.parametrize(
    "source",
    [
        'db.from("orders").select("id, label:status, meta->kind, buyer:people(name)").eq("status", "open").order("id");',
        'db.from("open_orders").select("id");',
        'db.storage.from("photos").upload(path, file);',
        'Buffer.from("text");',
        'db.from("orders").select("*").eq("people.name", "x");',
        (
            'const { data } = await db\n  .from("orders")\n  .select("id")\n'
            "const active = el.classList.contains('active')\n"
            "const shown = items.filter('open')\n"
        ),
    ],
    ids=[
        "known-forms",
        "view",
        "storage-bucket",
        "class-method",
        "embedded-filter",
        "no-semicolons",
    ],
)
def test_a_supabase_query_that_the_types_hold_or_cannot_read_passes(
    source: str,
) -> None:
    assert supabase(source) == []


def test_the_whole_project_check_names_the_missing_column(tmp_path: Path) -> None:
    root = tmp_path / "project"
    init(root)
    (root / "appwrite.config.json").write_text(APPWRITE)
    (root / "src").mkdir()
    (root / "src/orders.ts").write_text(
        "export const q = Query.equal('status', ['open']);\n"
    )
    validate_whole_project(root)
    (root / "src/orders.ts").write_text(
        "export const q = Query.equal('state', ['open']);\n"
    )
    with pytest.raises(ValueError, match="Backend query name missing from the schema"):
        validate_whole_project(root)


def _quick(root: Path, changed: set[str]) -> None:
    if own := reply_candidates(root, sorted(changed), UNOWNED):
        scan_refusal(root, own)


def _two_queries(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    for name in ("CI", "GITHUB_ACTIONS", "GITLAB_CI"):
        monkeypatch.delenv(name, raising=False)
    root = tmp_path / "project"
    init(root)
    (root / "appwrite.config.json").write_text(APPWRITE)
    (root / "src").mkdir()
    (root / "src/old.ts").write_text("export const q = Query.equal('state', []);\n")
    (root / "src/new.ts").write_text("export const q = Query.equal('stage', []);\n")
    subprocess.run(["git", "add", "."], cwd=root, check=True)
    return root


def test_a_local_check_scans_the_changed_sources_and_ci_scans_them_all(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Pre-push and a local check judge the change; the full check in CI still judges old code."""
    root = _two_queries(tmp_path, monkeypatch)
    with pytest.raises(ValueError, match="new.ts") as local:
        validate_whole_project(root, changed={"src/new.ts"})
    assert "old.ts" not in str(local.value)
    monkeypatch.setitem(sys.modules, "changed_scans", None)
    validate_whole_project(root, changed={"README.md"})
    monkeypatch.delitem(sys.modules, "changed_scans")
    monkeypatch.setenv("CI", "true")
    with pytest.raises(ValueError, match="old.ts"):
        validate_whole_project(root, changed={"README.md"})


def test_the_quick_check_scans_only_changed_sources_and_reads_no_other_file(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = _two_queries(tmp_path, monkeypatch)
    with pytest.raises(
        ValueError, match="src/new.ts:1: Query.equal names 'stage'"
    ) as quick:
        _quick(root, {"src/new.ts", "README.md"})
    assert "old.ts" not in str(quick.value)
    (root / ".gitattributes").write_text("src/old.ts linguist-generated\n")
    _quick(root, {"src/old.ts"})
    (root / "src/plain.ts").write_text("export const total = 1;\n")
    assert (
        reply_candidates(root, ["README.md", "src/plain.ts", "src/gone.ts"], UNOWNED)
        == {}
    )
    (root / "src/info.ts").write_text("const done = reply.ok && reply.status;\n")
    monkeypatch.setitem(sys.modules, "backend_queries", None)
    monkeypatch.setitem(sys.modules, "silent_drops", None)
    _quick(root, {"src/info.ts"})
    monkeypatch.delitem(sys.modules, "backend_queries")
    monkeypatch.delitem(sys.modules, "silent_drops")
    (root / ".hooks").mkdir()
    (root / ".hooks/hook.py").write_text("if not reply.ok:\n    return None\n")
    assert reply_candidates(root, [".hooks/hook.py"], UNOWNED) == {}


def test_a_changed_supabase_query_finds_the_generated_types_through_git(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = _two_queries(tmp_path, monkeypatch)
    (root / "src/database.types.ts").write_text(TYPES)
    (root / "src/load.ts").write_text(
        "export const rows = supabase.from('orders').select('id, colour');\n"
    )
    subprocess.run(["git", "add", "src/database.types.ts"], cwd=root, check=True)
    with pytest.raises(ValueError, match="colour"):
        _quick(root, {"src/load.ts"})


def test_the_runner_quick_check_refuses_a_changed_query_naming_a_missing_column(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import gate_runner

    root = _two_queries(tmp_path, monkeypatch)
    monkeypatch.setattr(gate_runner, "ROOT", root)
    with pytest.raises(ValueError, match="src/new.ts:1: Query.equal names 'stage'"):
        gate_runner.changed_file_rules({"src/new.ts"}, quick=True, verify_plan=True)
    gate_runner.changed_file_rules({"README.md"}, quick=True, verify_plan=True)


def test_the_quick_check_takes_the_appwrite_config_from_the_listing_it_holds(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """The check lists the project once before the rules run; the quick scan starts no second Git listing for the config."""
    import generated_marks
    import project_files

    root = _two_queries(tmp_path, monkeypatch)
    generated_marks.listed_with_blobs(root)
    monkeypatch.setattr(project_files, "GIT_LISTING", ("false",))
    with pytest.raises(ValueError, match="'stage'"):
        _quick(root, {"src/new.ts"})
