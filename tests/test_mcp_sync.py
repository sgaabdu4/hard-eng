"""Tests for cross-provider MCP sync, TOML writing, alias safety, and drift checks."""

from __future__ import annotations

import json
import subprocess
import sys
import tomllib
from pathlib import Path
from types import ModuleType

import pytest
from conftest import SOURCE, commit, init
from whole_project import validate_whole_project, whole_kinds


def write_json(path: Path, data: object) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")


def test_r2_ignored_alias_and_plugin_disagree_or_fallback(
    installer: ModuleType, tmp_path: Path
) -> None:
    ign = tmp_path / "ignored-alias"
    init(ign)
    (ign / ".gitignore").write_text(
        ".mcp.local.json\n.codex/config.local.toml\n", encoding="utf-8"
    )
    write_json(ign / ".mcp.local.json", {"mcpServers": {}})
    (ign / ".mcp.json").symlink_to(".mcp.local.json")
    (ign / ".codex").mkdir(parents=True, exist_ok=True)
    (ign / ".codex/config.local.toml").write_text("", encoding="utf-8")
    (ign / ".codex/config.toml").symlink_to("config.local.toml")
    (ign / "pubspec.yaml").write_text(
        "name: demo\ndependencies:\n  flutter:\n    sdk: flutter\n", encoding="utf-8"
    )
    commit(ign, "tracked symlinks to ignored targets")
    changes: dict[str, str] = {}
    installer.configure_mcp(ign, changes)
    assert ".mcp.local.json" not in changes
    assert ".codex/config.local.toml" not in changes

    dis = tmp_path / "plugin-disagree"
    init(dis)
    write_json(
        dis / ".mcp.json",
        {"mcpServers": {"myapi": {"command": "npx", "args": ["-y", "pkg@1.0"]}}},
    )
    (dis / ".codex").mkdir()
    (dis / ".codex/config.toml").write_text(
        '[mcp_servers.myapi]\ncommand = "npx"\nargs = ["-y", "pkg@2.0"]\n',
        encoding="utf-8",
    )
    write_json(
        dis / ".agents/plugins/myapi/plugin.json",
        {"name": "myapi", "version": "1.0.0"},
    )
    dis_changes: dict[str, str] = {}
    installer.configure_mcp(dis, dis_changes)
    assert ".agents/plugins/myapi/mcp_config.json" not in dis_changes

    fallback = tmp_path / "no-command-only-fallback"
    init(fallback)
    script = fallback / "scripts/run.sh"
    script.parent.mkdir(parents=True)
    script.write_text("#!/bin/sh\nexit 0\n", encoding="utf-8")
    script.chmod(0o755)
    (fallback / ".codex").mkdir()
    (fallback / ".codex/config.toml").write_text(
        '[mcp_servers.mytool]\ncommand = "./scripts/run.sh"\n'
        'args = ["--mode", "ro"]\nenabled_tools = []\n',
        encoding="utf-8",
    )
    write_json(
        fallback / ".agents/plugins/mytool/plugin.json",
        {"name": "mytool", "version": "1.0.0"},
    )
    fb_changes: dict[str, str] = {}
    installer.configure_mcp(fallback, fb_changes)
    assert ".agents/plugins/mytool/mcp_config.json" not in fb_changes


def test_r2_later_bundle_coverage_and_plugin_fill_validation(
    installer: ModuleType, tmp_path: Path
) -> None:

    dup = tmp_path / "later-bundle-coverage"
    init(dup)
    write_json(
        dup / ".mcp.json",
        {
            "mcpServers": {
                "api": {"type": "http", "url": "https://api.example.test/mcp"}
            }
        },
    )
    write_json(
        dup / ".agents/plugins/api/plugin.json",
        {"name": "api", "version": "1.0.0"},
    )
    write_json(
        dup / ".agents/plugins/shared/plugin.json",
        {"name": "shared", "version": "1.0.0"},
    )
    write_json(
        dup / ".agents/plugins/shared/mcp_config.json",
        {"mcpServers": {"api": {"url": "https://api.example.test/mcp"}}},
    )
    dup_changes: dict[str, str] = {}
    installer.configure_mcp(dup, dup_changes)
    assert ".agents/plugins/api/mcp_config.json" not in dup_changes

    auth_ph = tmp_path / "plugin-auth-placeholder"
    init(auth_ph)
    write_json(
        auth_ph / ".mcp.json",
        {
            "mcpServers": {
                "myapi": {
                    "type": "http",
                    "url": "https://myapi.example.test/mcp",
                    "headers": {"Authorization": "Bearer ${API_TOKEN}"},
                }
            }
        },
    )
    write_json(
        auth_ph / ".agents/plugins/myapi/plugin.json",
        {"name": "myapi", "version": "1.0.0"},
    )
    ph_changes: dict[str, str] = {}
    installer.configure_mcp(auth_ph, ph_changes)
    assert ".agents/plugins/myapi/mcp_config.json" not in ph_changes
    write_json(
        auth_ph / ".agents/plugins/myapi/mcp_config.json",
        {
            "mcpServers": {
                "myapi": {
                    "url": "https://myapi.example.test/mcp",
                    "headers": {"Authorization": "Bearer literal-token"},
                }
            }
        },
    )
    with pytest.raises(ValueError, match="Authorization"):
        installer.configure_mcp(auth_ph, {})


def test_r2_quoted_inline_toml_shared_alias_sse_precedence_and_strict_types(
    installer: ModuleType, tmp_path: Path
) -> None:
    import mcp_sync

    with pytest.raises(TypeError):
        mcp_sync.toml_value(None)

    quoted = tmp_path / "quoted-inline-toml"
    init(quoted)
    write_json(
        quoted / ".mcp.json",
        {
            "mcpServers": {
                "added": {"type": "http", "url": "https://add.example.test/mcp"}
            }
        },
    )
    (quoted / ".codex").mkdir(parents=True, exist_ok=True)
    (quoted / ".codex/config.toml").write_text(
        '"mcp_servers" = { existing = { url = "https://ex.example.test/mcp" } }\n',
        encoding="utf-8",
    )
    q_changes: dict[str, str] = {}
    installer.configure_mcp(quoted, q_changes)
    parsed = tomllib.loads(q_changes[".codex/config.toml"])["mcp_servers"]
    assert parsed["added"] == {"url": "https://add.example.test/mcp"}
    assert parsed["existing"] == {"url": "https://ex.example.test/mcp"}

    shared = tmp_path / "shared-claude-agy-alias"
    init(shared)
    write_json(
        shared / "shared.mcp.json",
        {"mcpServers": {"one": {"command": "node", "args": ["a.js"]}}},
    )
    (shared / ".mcp.json").symlink_to("shared.mcp.json")
    (shared / ".agents").mkdir(parents=True, exist_ok=True)
    (shared / ".agents/mcp_config.json").symlink_to("../shared.mcp.json")
    (shared / ".codex").mkdir(parents=True, exist_ok=True)
    (shared / ".codex/config.toml").write_text(
        '[mcp_servers.one]\ncommand = "node"\nargs = ["a.js"]\n',
        encoding="utf-8",
    )
    commit(shared, "shared alias")
    validate_whole_project(shared)
    (shared / ".codex/config.toml").write_text(
        '[mcp_servers.one]\ncommand = "node"\nargs = ["a.js"]\n'
        '[mcp_servers.extra]\nurl = "https://extra.example.test/mcp"\n',
        encoding="utf-8",
    )
    sh_changes: dict[str, str] = {}
    installer.configure_mcp(shared, sh_changes)
    assert "shared.mcp.json" not in sh_changes

    sse = tmp_path / "sse-precedence"
    init(sse)
    write_json(
        sse / ".mcp.json",
        {
            "mcpServers": {
                "sse-both": {"type": "sse", "url": "https://sse.example.test/sse"},
                "common": {"command": "node", "args": ["c.js"]},
            }
        },
    )
    (sse / ".codex").mkdir()
    (sse / ".codex/config.toml").write_text(
        '[mcp_servers.sse-both]\nurl = "https://sse.example.test/mcp"\n'
        '[mcp_servers.common]\ncommand = "node"\nargs = ["c.js"]\n',
        encoding="utf-8",
    )
    write_json(
        sse / ".agents/mcp_config.json",
        {"mcpServers": {"common": {"command": "node", "args": ["c.js"]}}},
    )
    validate_whole_project(sse)


def test_r2_multiline_and_inline_toml_debt_and_header_redaction(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import debt
    import debt_rules

    for var in ("CI", "GITHUB_ACTIONS", "GITLAB_CI"):
        monkeypatch.delenv(var, raising=False)

    root = tmp_path / "debt-and-redact"
    init(root)
    write_json(
        root / ".mcp.json",
        {
            "mcpServers": {
                "multi": {
                    "command": "node",
                    "args": [
                        "script.js",
                        "--project",
                        "alpha",
                        "--tail",
                        "same",
                    ],
                },
                "samecmd": {
                    "command": "node",
                    "args": [
                        "script.js",
                        "--project",
                        "alpha",
                        "--tail",
                        "same",
                    ],
                },
                "hdr": {
                    "command": "npx",
                    "args": [
                        "-y",
                        "mcp-remote",
                        "--header",
                        "Authorization: Bearer topsecretcred999",
                    ],
                },
            }
        },
    )
    (root / ".codex").mkdir()
    (root / ".codex/config.toml").write_text(
        'model = "o3"\napproval_policy = "on-request"\n\n'
        'mcp_servers = { "multi" = { command = "deno", args = ["script.js", "--project", "alpha", "--tail", "same"] }, '
        '"samecmd" = { command = "node", args = ["script.js", "--project", "other", "--tail", "same"] }, '
        '"hdr" = { command = "npx", args = ["-y", "mcp-remote", "v2"] } }\n',
        encoding="utf-8",
    )
    base = commit(root, "base debt").strip()
    with pytest.raises(ValueError) as err:
        validate_whole_project(root)
    assert "topsecretcred999" not in str(err.value)
    assert debt.record(root, [], set(), {}) == 0
    commit(root, "record debt")

    mcp_text = (root / ".mcp.json").read_text(encoding="utf-8")
    (root / ".mcp.json").write_text(
        mcp_text.replace('"alpha"', '"beta"'), encoding="utf-8"
    )
    added_places = debt_rules.added_places(root, base)
    kinds = whole_kinds(root)
    remaining = debt_rules.recorded_rules(
        root,
        kinds,
        {f: [(ln, "") for ln in sorted(ls)] for f, ls in added_places.items()},
        base,
        {".mcp.json"},
    )
    assert any("multi" in hit for _, hits in remaining for hit in hits)
    assert any("samecmd" in hit for _, hits in remaining for hit in hits)

    (root / ".mcp.json").write_text(mcp_text, encoding="utf-8")
    toml_text = (root / ".codex/config.toml").read_text(encoding="utf-8")
    (root / ".codex/config.toml").write_text(
        toml_text.replace('"deno"', '"bun"'), encoding="utf-8"
    )
    added_toml = debt_rules.added_places(root, base)
    remaining_toml = debt_rules.recorded_rules(
        root,
        whole_kinds(root),
        {f: [(ln, "") for ln in sorted(ls)] for f, ls in added_toml.items()},
        base,
        {".codex/config.toml"},
    )
    assert any("multi" in hit for _, hits in remaining_toml for hit in hits)


def test_r2_local_alias_deleted_plugin_triggers_lazy_import_and_t3_docs(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    for var in ("CI", "GITHUB_ACTIONS", "GITLAB_CI"):
        monkeypatch.delenv(var, raising=False)

    doc = (SOURCE / ".agents/skills/he/references/integrations.md").read_text(
        encoding="utf-8"
    )
    t3_line = next(line for line in doc.splitlines() if "t3_mcp_servers_read" in line)
    assert "${PLUGIN_ROOT}" in t3_line

    local_alias = tmp_path / "local-alias-trigger"
    init(local_alias)
    write_json(
        local_alias / "shared.mcp.json",
        {"mcpServers": {"one": {"command": "node", "args": ["a.js"]}}},
    )
    (local_alias / ".mcp.json").symlink_to("shared.mcp.json")
    (local_alias / ".codex").mkdir()
    (local_alias / ".codex/config.toml").write_text(
        '[mcp_servers.one]\ncommand = "node"\nargs = ["b.js"]\n',
        encoding="utf-8",
    )
    commit(local_alias, "alias drift")
    alias_hits = [
        h
        for hdr, hs in whole_kinds(local_alias, {"shared.mcp.json"})
        if "MCP" in hdr
        for h in hs
    ]
    assert any("one" in h for h in alias_hits)

    deleted_plug = tmp_path / "deleted-plugin-trigger"
    init(deleted_plug)
    write_json(
        deleted_plug / ".mcp.json",
        {
            "mcpServers": {
                "api": {"type": "http", "url": "https://api.example.test/mcp"}
            }
        },
    )
    write_json(deleted_plug / ".agents/mcp_config.json", {"mcpServers": {}})
    commit(deleted_plug, "deleted plugin")
    del_hits = [
        h
        for hdr, hs in whole_kinds(
            deleted_plug, {".agents/plugins/api/mcp_config.json"}
        )
        if "MCP" in hdr
        for h in hs
    ]
    assert any("api" in h for h in del_hits)

    lazy = tmp_path / "lazy-plugin-check"
    init(lazy)
    write_json(
        lazy / ".agents/plugins/demo/plugin.json",
        {"name": "demo", "version": "1.0.0"},
    )
    write_json(
        lazy / ".agents/plugins/demo/mcp_config.json",
        {"mcpServers": {"demo": {"url": "https://demo.example.test/mcp"}}},
    )
    (lazy / "app.py").write_text("VALUE = 1\n", encoding="utf-8")
    commit(lazy, "plugin only")
    probe = subprocess.run(
        [
            sys.executable,
            "-c",
            (
                "import sys; sys.path.insert(0, str(sys.argv[1])); "
                "from pathlib import Path; import whole_project; "
                "whole_project.whole_kinds(Path(sys.argv[2]), {'app.py'}); "
                "assert 'mcp_sync' not in sys.modules "
                "and 'mcp_drift' not in sys.modules"
            ),
            str(SOURCE / ".hooks"),
            str(lazy),
        ],
        capture_output=True,
        text=True,
        check=False,
    )
    assert probe.returncode == 0, probe.stderr
