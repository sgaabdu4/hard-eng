"""Antigravity plugin bundles (.agents/plugins/<name>/plugin.json + mcp_config.json) stay valid, secret-free and synced."""

import json
import stat
from pathlib import Path
from types import ModuleType

import pytest
from conftest import init
from whole_project import validate_whole_project


def executable_launcher(root: Path, relative: str) -> Path:
    launcher = root / relative
    launcher.parent.mkdir(parents=True, exist_ok=True)
    launcher.write_text("#!/usr/bin/env bash\nexit 0\n", encoding="utf-8")
    launcher.chmod(launcher.stat().st_mode | stat.S_IXUSR)
    return launcher


def write_json(path: Path, data: object) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")


def test_agy_plugin_bundle_validation_and_sync_match_real_agy_contract(
    installer: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delenv("APPWRITE_ENDPOINT", raising=False)
    root = tmp_path / "appwrite-plugin-sync"
    init(root)
    (root / "appwrite.json").write_text('{"projectId": "demo"}\n', encoding="utf-8")
    executable_launcher(root, "scripts/appwrite-mcp")
    write_json(
        root / ".agents/plugins/appwrite/plugin.json",
        {"name": "appwrite", "version": "1.0.0"},
    )

    changes: dict[str, str] = {}
    installer.configure_mcp(root, changes)

    assert json.loads(changes[".agents/plugins/appwrite/mcp_config.json"]) == {
        "mcpServers": {"appwrite": {"command": "./scripts/appwrite-mcp"}}
    }
    assert json.loads(changes[".mcp.json"])["mcpServers"]["appwrite"] == {
        "command": "./scripts/appwrite-mcp"
    }
    assert 'command = "./scripts/appwrite-mcp"' in changes[".codex/config.toml"]
    assert ".agents/mcp_config.json" not in changes

    for rel, content in changes.items():
        target = root / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(content, encoding="utf-8")
    validate_whole_project(root)

    rerun_changes: dict[str, str] = {}
    installer.configure_mcp(root, rerun_changes)
    assert ".agents/plugins/appwrite/mcp_config.json" not in rerun_changes
    assert ".agents/mcp_config.json" not in rerun_changes


def test_agy_plugin_bundle_rejects_missing_manifest_type_plugin_root_secrets_and_drift(
    tmp_path: Path,
) -> None:
    root = tmp_path / "bad-plugins"
    init(root)
    executable_launcher(root, "scripts/appwrite-mcp")
    executable_launcher(root, "scripts/other-mcp")
    write_json(
        root / ".mcp.json",
        {"mcpServers": {"appwrite": {"command": "./scripts/appwrite-mcp"}}},
    )
    write_json(
        root / ".agents/plugins/no-manifest/mcp_config.json",
        {"mcpServers": {"demo": {"command": "./scripts/appwrite-mcp"}}},
    )
    write_json(
        root / ".agents/plugins/bad-fields/plugin.json",
        {"version": "1.0.0"},
    )
    write_json(
        root / ".agents/plugins/bad-fields/mcp_config.json",
        {
            "mcpServers": {
                "appwrite": {
                    "type": "stdio",
                    "command": "./scripts/other-mcp",
                    "env": {"APPWRITE_API_KEY": "secret-value"},
                },
                "expanded": {
                    "command": "${PLUGIN_ROOT}/../../../scripts/appwrite-mcp",
                },
                "missing": {
                    "command": "./scripts/does-not-exist",
                },
                "authed": {
                    "url": "https://example.test/mcp",
                    "headers": {"Authorization": "Bearer secret"},
                },
            }
        },
    )
    with pytest.raises(ValueError) as error:
        validate_whole_project(root)
    message = str(error.value)
    assert "no-manifest" in message and "plugin.json" in message
    assert "bad-fields/plugin.json" in message and "name" in message
    assert 'unknown field "type"' in message
    assert "PLUGIN_ROOT" in message
    assert "APPWRITE_API_KEY" in message
    assert "Authorization" in message
    assert "does-not-exist" in message
    assert "./scripts/appwrite-mcp" in message


def test_agy_plugin_bundle_retires_old_servers_and_blocks_unsafe_supabase(
    installer: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delenv("SUPABASE_PROJECT_REF", raising=False)
    monkeypatch.delenv("SUPABASE_MCP_URL", raising=False)
    root = tmp_path / "retire-plugin"
    init(root)
    write_json(
        root / ".agents/plugins/legacy/plugin.json",
        {"name": "legacy", "version": "1.0.0"},
    )
    write_json(
        root / ".agents/plugins/legacy/mcp_config.json",
        {
            "mcpServers": {
                "context-mode": {"command": "npx", "args": ["-y", "context-mode"]}
            }
        },
    )
    with pytest.raises(ValueError, match="retired"):
        validate_whole_project(root)
    changes: dict[str, str] = {}
    retired = installer.configure_mcp(root, changes)
    assert ".agents/plugins/legacy/mcp_config.json" in retired

    sb_root = tmp_path / "unsafe-sb-plugin"
    init(sb_root)
    (sb_root / "supabase").mkdir()
    (sb_root / "supabase/config.toml").write_text(
        'project_id = "demo"\n', encoding="utf-8"
    )
    write_json(
        sb_root / ".agents/plugins/supabase/plugin.json",
        {"name": "supabase", "version": "1.0.0"},
    )
    write_json(
        sb_root / ".agents/plugins/supabase/mcp_config.json",
        {
            "mcpServers": {
                "supabase": {
                    "command": "npx",
                    "args": ["-y", "@supabase/mcp-server-supabase"],
                }
            }
        },
    )
    with pytest.raises(ValueError, match="supabase-mcp"):
        installer.configure_mcp(sb_root, {})
    with pytest.raises(ValueError, match="supabase-mcp"):
        validate_whole_project(sb_root)
