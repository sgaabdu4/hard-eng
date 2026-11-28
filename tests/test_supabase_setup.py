"""Conditional Supabase detection, skill installation, MCP wiring and plan protection."""

import json
import tomllib
from pathlib import Path, PurePosixPath
from types import ModuleType

import agent_hooks
import change_size
import pytest
from test_mcp_setup import executable_launcher
from test_setup import repository


def _clear_supabase_env(monkeypatch: pytest.MonkeyPatch) -> None:
    for name in ("SUPABASE_PROJECT_REF", "SUPABASE_MCP_URL", "SUPABASE_URL"):
        monkeypatch.delenv(name, raising=False)


def test_non_supabase_repo_installs_no_supabase_files_or_mcp(
    installer: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _clear_supabase_env(monkeypatch)
    repository(tmp_path)
    (tmp_path / "src/app.py").parent.mkdir(parents=True, exist_ok=True)
    (tmp_path / "src/app.py").write_text("def greet() -> str:\n    return 'hi'\n")
    (tmp_path / "other").mkdir()
    (tmp_path / "other/config.toml").write_text("project_id = 'plain'\n")

    installer.install(tmp_path)

    assert "Supabase" not in agent_hooks.integrated_services(tmp_path)
    assert not (tmp_path / ".agents/skills/supabase-backend").exists()
    assert not (tmp_path / ".claude/skills/supabase-backend").exists()
    assert not (tmp_path / ".mcp.json").exists()
    assert not (tmp_path / ".agents/mcp_config.json").exists()
    gates = json.loads((tmp_path / "hard-eng.gates.json").read_text())
    assert all(group.get("language") != "deno" for group in gates["packages"])


@pytest.mark.parametrize(
    ("relative", "content"),
    [
        ("supabase/config.toml", 'project_id = "demo"\n'),
        ("supabase/config.jsonc", '// supabase\n{ "project_id": "demo" }\n'),
        ("src/db.ts", 'import { createClient } from "@supabase/supabase-js";\n'),
        ("src/ssr.ts", 'import { createServerClient } from "@supabase/ssr";\n'),
        (
            "supabase/functions/a/index.ts",
            'import { createClient } from "npm:@supabase/supabase-js@2.49.0";\n',
        ),
        ("src/client.py", "from supabase import create_client\n"),
        ("lib/main.dart", "import 'package:supabase_flutter/supabase_flutter.dart';\n"),
    ],
)
def test_supabase_detection_and_skill_install(
    installer: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    relative: str,
    content: str,
) -> None:
    _clear_supabase_env(monkeypatch)
    repository(tmp_path)
    target = tmp_path / relative
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(content)

    assert "Supabase" in agent_hooks.integrated_services(tmp_path)
    if relative == "supabase/config.toml":
        installer.install(tmp_path)
        assert "MCP setup pending: Supabase needs the project target" in (
            capsys.readouterr().err
        )
        assert (
            tmp_path / ".agents/skills/supabase-backend/references/deploy-and-mcp.md"
        ).is_file()
        assert (tmp_path / ".claude/skills/supabase-backend/SKILL.md").is_file()
        assert not (tmp_path / ".agents/skills/appwrite-backend").exists()
        assert not (tmp_path / ".agents/skills/building-flutter-apps").exists()


def test_supabase_mcp_cloud_self_hosted_pending_and_conflicts(
    installer: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    from supabase_setup import supabase_server

    _clear_supabase_env(monkeypatch)
    repository(tmp_path)
    (tmp_path / "supabase").mkdir()
    (tmp_path / "supabase/config.toml").write_text('project_id = "demo"\n')

    assert supabase_server(tmp_path) is None
    assert "MCP setup pending: Supabase needs the project target" in (
        capsys.readouterr().err
    )

    monkeypatch.setenv("SUPABASE_PROJECT_REF", "demo-proj-1")
    expected_cloud = {
        "url": "https://mcp.supabase.com/mcp?project_ref=demo-proj-1&read_only=true"
    }
    assert supabase_server(tmp_path) == expected_cloud
    changes: dict[str, str] = {}
    installer.configure_mcp(tmp_path, changes)
    assert json.loads(changes[".mcp.json"])["mcpServers"]["supabase"] == {
        "type": "http",
        **expected_cloud,
    }
    assert (
        "supabase"
        in json.loads(changes[".claude/settings.json"])["enabledMcpjsonServers"]
    )
    assert tomllib.loads(changes[".codex/config.toml"])["mcp_servers"]["supabase"] == (
        expected_cloud
    )
    assert json.loads(changes[".agents/mcp_config.json"])["mcpServers"]["supabase"] == (
        expected_cloud
    )

    (tmp_path / ".mcp.json").write_text(changes[".mcp.json"])
    _clear_supabase_env(monkeypatch)
    assert supabase_server(tmp_path) == expected_cloud

    monkeypatch.setenv("SUPABASE_PROJECT_REF", "other-proj")
    with pytest.raises(ValueError, match="Conflicting SUPABASE_PROJECT_REF"):
        supabase_server(tmp_path)

    monkeypatch.delenv("SUPABASE_PROJECT_REF")
    monkeypatch.setenv("SUPABASE_URL", "https://supabase.internal.test")
    with pytest.raises(ValueError, match="conflicts with self-hosting"):
        supabase_server(tmp_path)

    (tmp_path / ".mcp.json").unlink()
    _clear_supabase_env(monkeypatch)
    monkeypatch.setenv(
        "SUPABASE_MCP_URL", "https://mcp.supabase.com/mcp?access_token=bad"
    )
    with pytest.raises(ValueError, match="without secret query parameters"):
        supabase_server(tmp_path)

    monkeypatch.delenv("SUPABASE_MCP_URL")
    monkeypatch.setenv("SUPABASE_PROJECT_REF", "INVALID REF!")
    with pytest.raises(ValueError, match="lowercase letters, digits and hyphens"):
        supabase_server(tmp_path)

    _clear_supabase_env(monkeypatch)
    monkeypatch.setenv("SUPABASE_URL", "https://supabase.internal.test")
    assert supabase_server(tmp_path) is None
    assert "self-hosted Supabase requires executable scripts/supabase-mcp" in (
        capsys.readouterr().err
    )
    executable_launcher(tmp_path, "scripts/supabase-mcp")
    assert supabase_server(tmp_path) == {"command": "./scripts/supabase-mcp"}

    (tmp_path / ".mcp.json").write_text(
        json.dumps(
            {
                "mcpServers": {
                    "supabase": {
                        "command": "./scripts/supabase-mcp",
                        "env": {"SUPABASE_ACCESS_TOKEN": "bad"},
                    }
                }
            }
        )
    )
    with pytest.raises(ValueError, match="migrate arguments/env"):
        supabase_server(tmp_path)

    (tmp_path / ".mcp.json").write_text(
        json.dumps(
            {
                "mcpServers": {
                    "supabase": {
                        "command": "npx",
                        "args": ["-y", "@supabase/mcp-server-supabase"],
                    }
                }
            }
        )
    )
    with pytest.raises(ValueError, match="Legacy Supabase stdio entry"):
        supabase_server(tmp_path)


def test_supabase_and_deno_manifests_are_protected() -> None:
    protected = (
        "supabase/config.toml",
        "supabase/config.jsonc",
        "apps/api/supabase/config.toml",
        "deno.json",
        "deno.jsonc",
        "deno.lock",
        "supabase/functions/deno.json",
        "supabase/functions/deno.lock",
    )
    for name in protected:
        assert change_size._is_protected(PurePosixPath(name)), name
    for name in ("other/config.toml", "config.jsonc", "src/app.ts"):
        assert not change_size._is_protected(PurePosixPath(name)), name
