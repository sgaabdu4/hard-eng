"""Setup takes a missing backend MCP target from the environments files, the deployed environment first, then staging; an existing entry or variable still wins."""

import json
import tomllib
from pathlib import Path
from types import ModuleType

import pytest
from test_mcp_setup import executable_launcher
from test_setup import repository

PROD_REF = "prodrefaaaaaaaaaaaaa"
STAGING_REF = "stagingrefbbbbbbbbbb"
VARIABLES = (
    "APPWRITE_ENDPOINT",
    "SUPABASE_URL",
    "SUPABASE_PROJECT_REF",
    "SUPABASE_MCP_URL",
)


def _project(
    root: Path,
    monkeypatch: pytest.MonkeyPatch,
    service: str,
    **files: dict[str, object],
) -> None:
    for variable in VARIABLES:
        monkeypatch.delenv(variable, raising=False)
    repository(root)
    if service == "supabase":
        (root / "supabase").mkdir()
        (root / "supabase/config.toml").write_text('project_id = "demo"\n')
    else:
        (root / "app.py").write_text("import appwrite\n")
    (root / "environments").mkdir()
    for name, data in files.items():
        (root / f"environments/{name}.json").write_text(json.dumps(data))


def _targets(installer: ModuleType, root: Path, service: str) -> list[object]:
    changes: dict[str, str] = {}
    installer.configure_mcp(root, changes)
    claude = json.loads(changes.get(".mcp.json", "{}")).get("mcpServers", {})
    codex = tomllib.loads(changes.get(".codex/config.toml", "")).get("mcp_servers", {})
    agy = json.loads(changes.get(".agents/mcp_config.json", "{}")).get("mcpServers", {})
    return [
        server.get("url") or server.get("serverUrl") or server.get("command")
        for server in (
            claude.get(service, {}),
            codex.get(service, {}),
            agy.get(service, {}),
        )
    ]


def _supabase(ref: str) -> dict[str, object]:
    return {"supabase": {"url": f"https://{ref}.supabase.co", "anonKey": "public"}}


@pytest.mark.parametrize(
    ("files", "ref"),
    [
        ({"staging": _supabase(STAGING_REF)}, STAGING_REF),
        (
            {"production": _supabase(PROD_REF), "staging": _supabase(STAGING_REF)},
            PROD_REF,
        ),
        (
            {
                "production": {"supabase": {"url": "TODO"}},
                "staging": _supabase(STAGING_REF),
            },
            STAGING_REF,
        ),
    ],
    ids=["staging-only", "deployed-first", "placeholder-skipped"],
)
def test_a_supabase_cloud_target_in_the_environments_files_gets_its_entry(
    installer: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    files: dict[str, dict[str, object]],
    ref: str,
) -> None:
    _project(tmp_path, monkeypatch, "supabase", **files)
    url = f"https://mcp.supabase.com/mcp?project_ref={ref}&read_only=true"
    assert _targets(installer, tmp_path, "supabase") == [url, url, url]
    assert "MCP setup pending" not in capsys.readouterr().err


@pytest.mark.parametrize(
    ("endpoint", "launcher", "target", "pending"),
    [
        ("https://fra.cloud.appwrite.io/v1", False, "https://mcp.appwrite.io/", ""),
        ("https://backend.example.test/v1", True, "./scripts/appwrite-mcp", ""),
        (
            "https://backend.example.test/v1",
            False,
            None,
            "self-hosted Appwrite requires executable scripts/appwrite-mcp",
        ),
    ],
    ids=["cloud", "self-hosted-launcher", "self-hosted-no-launcher"],
)
def test_an_appwrite_endpoint_in_the_environments_files_gets_its_entry(
    installer: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    endpoint: str,
    launcher: bool,
    target: str | None,
    pending: str,
) -> None:
    _project(
        tmp_path,
        monkeypatch,
        "appwrite",
        staging={"appwrite": {"endpoint": endpoint, "projectId": "demo"}},
    )
    if launcher:
        executable_launcher(tmp_path, "scripts/appwrite-mcp")
    assert _targets(installer, tmp_path, "appwrite") == [target] * 3
    error = capsys.readouterr().err
    assert (pending in error) if pending else "MCP setup pending" not in error


def test_with_no_environments_target_the_pending_line_stays(
    installer: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    _project(tmp_path, monkeypatch, "supabase", local=_supabase("localref"))
    assert _targets(installer, tmp_path, "supabase") == [None] * 3
    assert (
        "MCP setup pending: Supabase needs the project target"
        in capsys.readouterr().err
    )


def test_an_existing_entry_wins_over_the_environments_files(
    installer: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    _project(tmp_path, monkeypatch, "supabase", production=_supabase(PROD_REF))
    kept = f"https://mcp.supabase.com/mcp?project_ref={STAGING_REF}&read_only=true"
    (tmp_path / ".mcp.json").write_text(
        json.dumps({"mcpServers": {"supabase": {"type": "http", "url": kept}}})
    )
    changes: dict[str, str] = {}
    installer.configure_mcp(tmp_path, changes)
    assert (
        json.loads((tmp_path / ".mcp.json").read_text())["mcpServers"]["supabase"][
            "url"
        ]
        == kept
    )
    assert PROD_REF not in "".join(changes.values())


@pytest.mark.parametrize(
    ("stack", "local_url", "entry"),
    [
        (True, "http://127.0.0.1:54321", "http://127.0.0.1:54321/mcp"),
        (True, "http://localhost:56321/", "http://localhost:56321/mcp"),
        (False, "http://127.0.0.1:54321", None),
        (True, f"https://{STAGING_REF}.supabase.co", None),
    ],
    ids=["stack", "other-port", "no-stack", "remote-local-file"],
)
def test_a_local_stack_gets_its_own_local_supabase_entry(
    installer: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    stack: bool,
    local_url: str,
    entry: str | None,
) -> None:
    _project(
        tmp_path,
        monkeypatch,
        "supabase",
        local={"supabase": {"url": local_url, "anonKey": "public"}},
        staging=_supabase(STAGING_REF),
    )
    if stack:
        (tmp_path / "scripts").mkdir()
        (tmp_path / "scripts/local-stack.sh").write_text("#!/bin/sh\n")
    assert _targets(installer, tmp_path, "supabase-local") == [entry] * 3
    cloud = f"https://mcp.supabase.com/mcp?project_ref={STAGING_REF}&read_only=true"
    assert _targets(installer, tmp_path, "supabase") == [cloud] * 3


@pytest.mark.parametrize(
    ("service", "files"),
    [
        ("supabase", {"staging": _supabase(STAGING_REF)}),
        (
            "appwrite",
            {"staging": {"appwrite": {"endpoint": "https://fra.cloud.appwrite.io/v1"}}},
        ),
    ],
    ids=["supabase", "appwrite"],
)
def test_a_repository_launcher_wins_over_the_environments_files(
    installer: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    service: str,
    files: dict[str, dict[str, object]],
) -> None:
    _project(tmp_path, monkeypatch, service, **files)
    launcher = executable_launcher(tmp_path, f"scripts/{service}-mcp")
    assert _targets(installer, tmp_path, service) == [launcher] * 3


@pytest.mark.parametrize(
    ("script", "entry"),
    [
        (
            '#!/bin/sh\nif [ "${1:-}" = mcp ]; then\n  exec uvx mcp-server-appwrite\nfi\n',
            {"command": "sh", "args": ["scripts/local-stack.sh", "mcp"]},
        ),
        ("#!/bin/sh\ndocker compose up -d\n", None),
        (None, None),
    ],
    ids=["mcp-mode", "older-script", "no-stack"],
)
def test_a_local_appwrite_stack_gets_an_entry_that_starts_its_mcp_mode(
    installer: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    script: str | None,
    entry: dict[str, object] | None,
) -> None:
    _project(tmp_path, monkeypatch, "appwrite")
    if script is not None:
        (tmp_path / "scripts").mkdir()
        (tmp_path / "scripts/local-stack.sh").write_text(script)
    changes: dict[str, str] = {}
    installer.configure_mcp(tmp_path, changes)
    claude = json.loads(changes.get(".mcp.json", "{}")).get("mcpServers", {})
    codex = tomllib.loads(changes.get(".codex/config.toml", "")).get("mcp_servers", {})
    agy = json.loads(changes.get(".agents/mcp_config.json", "{}")).get("mcpServers", {})
    found = [
        {key: server[key] for key in ("command", "args")} if server else None
        for server in (
            claude.get("appwrite-local"),
            codex.get("appwrite-local"),
            agy.get("appwrite-local"),
        )
    ]
    assert found == [entry] * 3
    assert "APPWRITE_API_KEY" not in "".join(changes.values())
