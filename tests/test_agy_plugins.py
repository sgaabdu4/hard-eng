"""Antigravity plugin bundles (.agents/plugins/<name>/plugin.json + mcp_config.json) stay valid, secret-free and synced."""

import json
import stat
import tomllib
from pathlib import Path
from types import ModuleType

import pytest
from conftest import SOURCE, commit, init
from local_edits import validate_destinations
from test_setup import repository
from whole_project import validate_whole_project, whole_kinds


def executable_launcher(root: Path, relative: str) -> Path:
    launcher = root / relative
    launcher.parent.mkdir(parents=True, exist_ok=True)
    launcher.write_text("#!/usr/bin/env bash\nexit 0\n", encoding="utf-8")
    launcher.chmod(launcher.stat().st_mode | stat.S_IXUSR)
    return launcher


def write_json(path: Path, data: object) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")


def write_plugin(
    root: Path, name: str, servers: dict[str, object] | None = None
) -> None:
    write_json(
        root / f".agents/plugins/{name}/plugin.json",
        {"name": name, "version": "1.0.0"},
    )
    if servers is not None:
        write_json(
            root / f".agents/plugins/{name}/mcp_config.json",
            {"mcpServers": servers},
        )


def test_agy_plugin_bundle_validation_and_sync_match_real_agy_contract(
    installer: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delenv("APPWRITE_ENDPOINT", raising=False)
    root = tmp_path / "appwrite-plugin-sync"
    init(root)
    (root / "appwrite.json").write_text('{"projectId": "demo"}\n', encoding="utf-8")
    executable_launcher(root, "scripts/appwrite-mcp")
    write_plugin(root, "appwrite")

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
    for rel, body in (
        (
            ".mcp.json",
            {"mcpServers": {"appwrite": {"command": "./scripts/appwrite-mcp"}}},
        ),
        (
            ".agents/plugins/no-manifest/mcp_config.json",
            {"mcpServers": {"demo": {"command": "./scripts/appwrite-mcp"}}},
        ),
        (".agents/plugins/bad-fields/plugin.json", {"version": "1.0.0"}),
    ):
        write_json(root / rel, body)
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
    write_plugin(
        root,
        "legacy",
        {"context-mode": {"command": "npx", "args": ["-y", "context-mode"]}},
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
    write_plugin(
        sb_root,
        "supabase",
        {
            "supabase": {
                "command": "npx",
                "args": ["-y", "@supabase/mcp-server-supabase"],
            }
        },
    )
    with pytest.raises(ValueError, match="supabase-mcp"):
        installer.configure_mcp(sb_root, {})
    with pytest.raises(ValueError, match="supabase-mcp"):
        validate_whole_project(sb_root)


def test_setup_prints_t3_code_mcp_registration_guidance(
    installer: ModuleType, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    root = tmp_path / "t3-guidance"
    repository(root)
    installer.install(root)
    out = capsys.readouterr().out
    assert "t3_mcp_servers_read" in out
    assert "t3_mcp_server_update" in out
    assert "projectId" in out
    doc = (SOURCE / ".agents/skills/he/references/integrations.md").read_text(
        encoding="utf-8"
    )
    assert "t3_mcp_servers_read" in doc
    assert "t3_mcp_server_update" in doc
    assert "projectId" in doc
    assert "secretRef" in doc


def test_agy_mcp_strips_invalid_auth_provider_and_oauth_fields(
    installer: ModuleType, tmp_path: Path
) -> None:
    root = tmp_path / "agy-oauth-fields"
    repository(root)
    write_json(
        root / ".mcp.json",
        {
            "mcpServers": {
                "oauth-invalid-provider": {
                    "type": "http",
                    "url": "https://api.example.test/mcp",
                    "authProviderType": "dynamic_discovery",
                },
                "oauth-bad-client-id": {
                    "type": "http",
                    "url": "https://api2.example.test/mcp",
                    "oauth": {"clientId": 123},
                },
                "oauth-valid-google": {
                    "type": "http",
                    "url": "https://g.example.test/mcp",
                    "authProviderType": "google_credentials",
                    "oauth": {"clientId": "demo-client"},
                },
            }
        },
    )
    changes: dict[str, str] = {}
    installer.configure_mcp(root, changes)
    agy = json.loads(changes[".agents/mcp_config.json"])["mcpServers"]
    assert agy["oauth-invalid-provider"] == {"url": "https://api.example.test/mcp"}
    assert agy["oauth-bad-client-id"] == {"url": "https://api2.example.test/mcp"}
    assert agy["oauth-valid-google"] == {
        "url": "https://g.example.test/mcp",
        "authProviderType": "google_credentials",
        "oauth": {"clientId": "demo-client"},
    }


def test_agy_plugin_bundle_rejects_invalid_auth_provider_and_syncs_custom_http(
    installer: ModuleType, tmp_path: Path
) -> None:
    bad = tmp_path / "bad-auth-plugin"
    init(bad)
    write_plugin(
        bad,
        "bad-auth",
        {
            "one": {"url": "https://one.example.test/mcp", "authProviderType": "oauth"},
            "two": {"url": "https://two.example.test/mcp", "oauth": {"clientId": 42}},
        },
    )
    with pytest.raises(ValueError) as error:
        validate_whole_project(bad)
    message = str(error.value)
    assert "authProviderType" in message
    assert "clientId" in message

    custom = tmp_path / "custom-http-plugin"
    init(custom)
    write_json(
        custom / ".mcp.json",
        {
            "mcpServers": {
                "myapi": {"type": "http", "url": "https://myapi.example.test/mcp"}
            }
        },
    )
    write_plugin(custom, "myapi")
    changes: dict[str, str] = {}
    installer.configure_mcp(custom, changes)
    assert json.loads(changes[".agents/plugins/myapi/mcp_config.json"]) == {
        "mcpServers": {"myapi": {"url": "https://myapi.example.test/mcp"}}
    }
    assert ".agents/mcp_config.json" not in changes
    for rel, content in changes.items():
        target = custom / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(content, encoding="utf-8")
    validate_whole_project(custom)


def test_configure_mcp_mirrors_compatible_custom_servers_three_ways_with_valid_toml(
    installer: ModuleType, tmp_path: Path
) -> None:
    root = tmp_path / "three-way-mirror"
    repository(root)
    write_json(
        root / ".mcp.json",
        {
            "mcpServers": {
                "api": {
                    "type": "http",
                    "url": "https://api.example.test/mcp",
                    "headers": {"X-Scope": "read"},
                },
                "tool": {
                    "command": "node",
                    "args": ["server.js"],
                    "env": {"MODE": "strict"},
                    "cwd": ".",
                },
                "sse-only": {"type": "sse", "url": "https://sse.example.test/sse"},
                "google-only": {
                    "type": "http",
                    "url": "https://google.example.test/mcp",
                    "authProviderType": "google_credentials",
                },
            }
        },
    )
    (root / ".codex").mkdir(parents=True, exist_ok=True)
    (root / ".codex/config.toml").write_text(
        "[mcp_servers.codex-http]\n"
        'url = "https://codex.example.test/mcp"\n'
        'http_headers = { "X-Client" = "codex" }\n'
        "[mcp_servers.codex-bearer]\n"
        'url = "https://bearer.example.test/mcp"\n'
        'bearer_token_env_var = "DEMO_TOKEN"\n'
        "[mcp_servers.codex-off]\n"
        'command = "node"\n'
        "enabled = false\n",
        encoding="utf-8",
    )
    write_json(
        root / ".agents/mcp_config.json",
        {
            "mcpServers": {
                "agy-only": {"command": "python3", "args": ["mcp_server.py"]},
                "agy-off": {"command": "python3", "disabled": True},
            }
        },
    )
    changes: dict[str, str] = {}
    installer.configure_mcp(root, changes)

    codex = tomllib.loads(changes[".codex/config.toml"])["mcp_servers"]
    assert codex["api"] == {
        "url": "https://api.example.test/mcp",
        "http_headers": {"X-Scope": "read"},
    }
    assert codex["tool"] == {
        "command": "node",
        "args": ["server.js"],
        "env": {"MODE": "strict"},
        "cwd": ".",
    }
    assert codex["agy-only"] == {"command": "python3", "args": ["mcp_server.py"]}
    assert "sse-only" not in codex
    assert "google-only" not in codex
    assert "agy-off" not in codex

    claude = json.loads(changes[".mcp.json"])["mcpServers"]
    assert claude["codex-http"] == {
        "type": "http",
        "url": "https://codex.example.test/mcp",
        "headers": {"X-Client": "codex"},
    }
    assert claude["agy-only"] == {"command": "python3", "args": ["mcp_server.py"]}
    assert "codex-bearer" not in claude
    assert "codex-off" not in claude
    assert "agy-off" not in claude

    agy = json.loads(changes[".agents/mcp_config.json"])["mcpServers"]
    assert agy["api"] == {
        "url": "https://api.example.test/mcp",
        "headers": {"X-Scope": "read"},
    }
    assert agy["codex-http"] == {
        "url": "https://codex.example.test/mcp",
        "headers": {"X-Client": "codex"},
    }
    assert agy["codex-off"] == {"command": "node", "disabled": True}
    assert "sse-only" not in agy
    assert "codex-bearer" not in agy

    for rel, content in changes.items():
        target = root / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(content, encoding="utf-8")
    repeated: dict[str, str] = {}
    installer.configure_mcp(root, repeated)
    assert repeated == {}
    validate_whole_project(root)


def test_mcp_drift_detects_version_url_and_missing_entry_drift_without_false_positives(
    tmp_path: Path,
) -> None:
    single = tmp_path / "single-provider"
    init(single)
    write_json(
        single / ".mcp.json",
        {
            "mcpServers": {
                "demo-cli": {
                    "command": "npx",
                    "args": ["-y", "demo_mcp@0.7.0"],
                }
            }
        },
    )
    (single / ".codex").mkdir()
    (single / ".codex/config.toml").write_text(
        "[features]\nhooks = true\n", encoding="utf-8"
    )
    validate_whole_project(single)

    root = tmp_path / "multi-provider"
    init(root)
    write_json(
        root / ".mcp.json",
        {
            "mcpServers": {
                "appwrite": {"type": "http", "url": "https://mcp.appwrite.io"},
                "supabase": {
                    "type": "http",
                    "url": "https://mcp.supabase.com/mcp?project_ref=abcdefghijklmnopqrst&read_only=true",
                },
                "demo-cli": {
                    "command": "npx",
                    "args": ["-y", "demo_mcp@0.7.0"],
                },
                "sse-only": {"type": "sse", "url": "https://sse.example.test/sse"},
            }
        },
    )
    (root / ".codex").mkdir()
    (root / ".codex/config.toml").write_text(
        "[mcp_servers.appwrite]\n"
        'url = "https://mcp.appwrite.io/"\n'
        "[mcp_servers.supabase]\n"
        'url = "https://mcp.supabase.com/mcp?read_only=true&project_ref=abcdefghijklmnopqrst"\n'
        "[mcp_servers.demo-cli]\n"
        'command = "npx"\n'
        'args = ["-y", "demo_mcp@0.7.0"]\n'
        "[mcp_servers.codex-bearer]\n"
        'url = "https://bearer.example.test/mcp"\n'
        'bearer_token_env_var = "TOKEN_VAR"\n'
        "[mcp_servers.codex-off]\n"
        'command = "node"\n'
        "enabled = false\n",
        encoding="utf-8",
    )
    write_json(
        root / ".agents/mcp_config.json",
        {
            "mcpServers": {
                "supabase": {
                    "url": "https://mcp.supabase.com/mcp?project_ref=abcdefghijklmnopqrst&read_only=true"
                },
                "demo-cli": {
                    "command": "npx",
                    "args": ["-y", "demo_mcp@0.7.0"],
                },
                "google-only": {
                    "url": "https://g.example.test/mcp",
                    "authProviderType": "google_credentials",
                },
            }
        },
    )
    write_json(
        root / ".agents/plugins/appwrite/plugin.json",
        {"name": "appwrite", "version": "1.0.0"},
    )
    write_json(
        root / ".agents/plugins/appwrite/mcp_config.json",
        {"mcpServers": {"appwrite": {"serverUrl": "https://mcp.appwrite.io/"}}},
    )
    validate_whole_project(root)

    (root / ".codex/config.toml").write_text(
        (root / ".codex/config.toml")
        .read_text(encoding="utf-8")
        .replace("demo_mcp@0.7.0", "demo_mcp@0.6.0")
        + '[mcp_servers.sentry]\nurl = "https://mcp.sentry.dev/mcp/org/app"\n',
        encoding="utf-8",
    )
    agy_data = json.loads(
        (root / ".agents/mcp_config.json").read_text(encoding="utf-8")
    )
    agy_data["mcpServers"]["demo-cli"]["args"] = ["-y", "demo_mcp@0.6.0"]
    write_json(root / ".agents/mcp_config.json", agy_data)
    claude_data = json.loads((root / ".mcp.json").read_text(encoding="utf-8"))
    claude_data["mcpServers"]["sentry"] = {
        "type": "http",
        "url": "https://mcp.sentry.dev/mcp/org/app",
    }
    write_json(root / ".mcp.json", claude_data)
    write_json(
        root / ".agents/plugins/appwrite/mcp_config.json",
        {"mcpServers": {"appwrite": {"url": "https://other.example.test/mcp"}}},
    )

    with pytest.raises(ValueError) as error:
        validate_whole_project(root)
    message = str(error.value)
    assert (
        "demo-cli" in message
        and "demo_mcp@0.7.0" in message
        and "demo_mcp@0.6.0" in message
    )
    assert (
        "appwrite" in message and ".agents/plugins/appwrite/mcp_config.json" in message
    )
    assert "sentry" in message and ".agents/mcp_config.json" in message


def test_mcp_drift_whole_project_skips_unchanged_local_and_runs_when_mcp_changes(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import debt_rules

    for var in ("CI", "GITHUB_ACTIONS", "GITLAB_CI"):
        monkeypatch.delenv(var, raising=False)
    root = tmp_path / "local-gate-scope"
    init(root)
    (root / "src").mkdir()
    (root / "src/app.py").write_text("VALUE = 1\n", encoding="utf-8")
    write_json(
        root / ".mcp.json",
        {
            "mcpServers": {
                "demo-cli": {
                    "command": "npx",
                    "args": ["-y", "demo_mcp@0.7.0"],
                }
            }
        },
    )
    (root / ".codex").mkdir()
    (root / ".codex/config.toml").write_text(
        '[mcp_servers.demo-cli]\ncommand = "npx"\nargs = ["-y", "demo_mcp@0.6.0"]\n',
        encoding="utf-8",
    )
    base = commit(root, "drifted base").strip()

    local_unrelated = [
        hit
        for header, hits in whole_kinds(root, {"src/app.py"})
        if "MCP" in header
        for hit in hits
    ]
    assert local_unrelated == []

    local_mcp = [
        hit
        for header, hits in whole_kinds(root, {".mcp.json"})
        if "MCP" in header
        for hit in hits
    ]
    assert any("demo-cli" in hit for hit in local_mcp)

    old_debt = debt_rules.rule_lines(root, base)
    old_count = sum(
        count
        for found in old_debt.values()
        for line, count in found.items()
        if "demo-cli" in line
    )
    assert old_count >= 2
    write_json(
        root / ".mcp.json",
        {
            "mcpServers": {
                "other": {
                    "command": "npx",
                    "args": ["-y", "other@1.0.0"],
                    "env": {"demo-cli": "ignored-env-key"},
                },
                "demo-cli": {"command": "npx", "args": ["-y", "demo_mcp@0.8.0"]},
            }
        },
    )
    new_debt = debt_rules.rule_lines(root, base)
    assert (
        sum(
            count
            for found in new_debt.values()
            for line, count in found.items()
            if "demo-cli" in line
        )
        < old_count
    )


def test_configure_mcp_keeps_mirrored_file_out_of_retired_and_skips_gitignored_agy(
    installer: ModuleType, tmp_path: Path
) -> None:
    root = tmp_path / "retired-and-ignored"
    repository(root)
    (root / ".gitignore").write_text(".agents/mcp_config.json\n", encoding="utf-8")
    write_json(
        root / ".mcp.json",
        {"mcpServers": {"context-mode": {"command": "npx", "args": ["context-mode"]}}},
    )
    (root / ".codex").mkdir(parents=True, exist_ok=True)
    (root / ".codex/config.toml").write_text(
        '[mcp_servers.myapi]\nurl = "https://myapi.example.test/mcp"\n',
        encoding="utf-8",
    )
    write_json(
        root / ".agents/mcp_config.json",
        {"mcpServers": {"private-local": {"command": "python3", "args": ["local.py"]}}},
    )
    changes: dict[str, str] = {}
    retired = installer.configure_mcp(root, changes)
    assert ".mcp.json" not in retired
    assert ".mcp.json" in changes
    claude = json.loads(changes[".mcp.json"])["mcpServers"]
    assert claude == {
        "myapi": {"type": "http", "url": "https://myapi.example.test/mcp"}
    }
    assert "private-local" not in claude
    assert "private-local" not in changes.get(".codex/config.toml", "")


def test_review_fixes_plugin_validation_filtering_and_ignore_guards(
    installer: ModuleType, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    setup_repo = tmp_path / "setup-msg"
    repository(setup_repo)
    installer.install(setup_repo)
    out = capsys.readouterr().out
    assert "placeholder" in out.lower()

    secret_plugin = tmp_path / "secret-plugin"
    init(secret_plugin)
    write_json(
        secret_plugin / ".mcp.json",
        {
            "mcpServers": {
                "myapi": {
                    "type": "http",
                    "url": "https://myapi.example.test/mcp",
                    "headers": {"Authorization": "Bearer secret-token"},
                }
            }
        },
    )
    write_json(
        secret_plugin / ".agents/plugins/myapi/plugin.json",
        {"name": "myapi", "version": "1.0.0"},
    )
    sec_changes: dict[str, str] = {}
    installer.configure_mcp(secret_plugin, sec_changes)
    assert ".agents/plugins/myapi/mcp_config.json" not in sec_changes
    write_json(
        secret_plugin / ".agents/plugins/myapi/mcp_config.json",
        {
            "mcpServers": {
                "myapi": {
                    "url": "https://myapi.example.test/mcp",
                    "headers": {"Authorization": "Bearer secret-token"},
                }
            }
        },
    )
    with pytest.raises(ValueError, match="Authorization"):
        installer.configure_mcp(secret_plugin, {})

    launcher_plugin = tmp_path / "launcher-plugin"
    init(launcher_plugin)
    script = launcher_plugin / "scripts/run.sh"
    script.parent.mkdir(parents=True)
    script.write_text("#!/bin/sh\nexit 0\n", encoding="utf-8")
    script.chmod(0o755)
    write_json(
        launcher_plugin / ".mcp.json",
        {
            "mcpServers": {
                "mytool": {
                    "command": "./scripts/run.sh",
                    "args": ["--project", "demo"],
                    "cwd": "packages/app",
                },
                "disabled-by-codex": {
                    "type": "http",
                    "url": "https://disabled.example.test/mcp",
                },
                "already-agy": {
                    "type": "http",
                    "url": "https://already.example.test/mcp",
                },
            }
        },
    )
    (launcher_plugin / ".codex").mkdir()
    (launcher_plugin / ".codex/config.toml").write_text(
        '[mcp_servers.disabled-by-codex]\nurl = "https://disabled.example.test/mcp"\nenabled_tools = []\n',
        encoding="utf-8",
    )
    write_json(
        launcher_plugin / ".agents/mcp_config.json",
        {
            "mcpServers": {
                "already-agy": {"url": "https://already.example.test/mcp"},
            }
        },
    )
    for name in ("mytool", "disabled-by-codex", "already-agy"):
        write_json(
            launcher_plugin / f".agents/plugins/{name}/plugin.json",
            {"name": name, "version": "1.0.0"},
        )
    changes: dict[str, str] = {}
    installer.configure_mcp(launcher_plugin, changes)
    assert json.loads(changes[".agents/plugins/mytool/mcp_config.json"]) == {
        "mcpServers": {
            "mytool": {
                "command": "./scripts/run.sh",
                "args": ["--project", "demo"],
                "cwd": "packages/app",
            }
        }
    }
    assert json.loads(changes[".agents/plugins/disabled-by-codex/mcp_config.json"]) == {
        "mcpServers": {
            "disabled-by-codex": {
                "url": "https://disabled.example.test/mcp",
                "disabled": True,
            }
        }
    }
    assert ".agents/plugins/already-agy/mcp_config.json" not in changes

    ignored = tmp_path / "ignored-targets"
    repository(ignored)
    (ignored / ".gitignore").write_text(
        ".codex/config.toml\n.agents/mcp_config.json\n.agents/plugins/secret/\n",
        encoding="utf-8",
    )
    for rel, body in (
        (
            ".mcp.json",
            {
                "mcpServers": {
                    "api": {"type": "http", "url": "https://api.example.test/mcp"}
                }
            },
        ),
        (".agents/mcp_config.json", {"mcpServers": {"local": {"command": "node"}}}),
        (".agents/plugins/secret/plugin.json", {"name": "secret", "version": "1.0.0"}),
        (
            ".agents/plugins/secret/mcp_config.json",
            {"mcpServers": {"api": {"url": "https://api.example.test/mcp"}}},
        ),
    ):
        write_json(ignored / rel, body)
    ign_changes: dict[str, str] = {}
    installer.configure_mcp(ignored, ign_changes)
    assert ".codex/config.toml" not in ign_changes
    assert ".agents/mcp_config.json" not in ign_changes
    assert ".agents/plugins/secret/mcp_config.json" not in ign_changes


def test_review_fixes_mirror_safety_toml_approval_symlinks_and_disagreement(
    installer: ModuleType, tmp_path: Path
) -> None:
    root = tmp_path / "mirror-safety"
    repository(root)
    write_json(
        root / ".claude/settings.json",
        {"disabledMcpjsonServers": ["denied-srv"]},
    )
    write_json(
        root / ".mcp.json",
        {
            "mcpServers": {
                "emoji-tool": {
                    "command": "node",
                    "args": ["run.js", "🚀"],
                },
                "disagree": {
                    "command": "npx",
                    "args": ["-y", "pkg@1.0"],
                },
            }
        },
    )
    (root / ".codex").mkdir(parents=True, exist_ok=True)
    (root / ".codex/config.toml").write_text(
        'mcp_servers = { "existing" = { url = "https://ex.example.test/mcp" }, '
        '"restricted" = { command = "node", enabled_tools = ["list_items"] }, '
        '"denied-srv" = { url = "https://denied.example.test/mcp" } }\n',
        encoding="utf-8",
    )
    write_json(
        root / ".agents/mcp_config.json",
        {
            "mcpServers": {
                "disagree": {"command": "npx", "args": ["-y", "pkg@2.0"]},
                "agy-tools-map": {
                    "command": "node",
                    "tools": {"delete_item": {"disabled": True}},
                },
                "agy-oauth-only": {
                    "url": "https://oauth.example.test/mcp",
                    "oauth": {"clientId": "cid-1", "scopes": ["read"]},
                },
                "agy-oauth-claude": {
                    "url": "https://oauth2.example.test/mcp",
                    "oauth": {"clientId": "cid-2", "callbackPort": 8080},
                },
                "shadowed": {"command": "node", "disabled": True},
            }
        },
    )
    write_json(
        root / ".agents/plugins/plug/plugin.json",
        {"name": "plug", "version": "1.0.0"},
    )
    write_json(
        root / ".agents/plugins/plug/mcp_config.json",
        {
            "mcpServers": {
                "plugin-var": {
                    "command": "node",
                    "args": ["${PLUGIN_ROOT}/server.js"],
                },
                "shadowed": {"url": "https://shadow.example.test/mcp"},
            }
        },
    )
    changes: dict[str, str] = {}
    installer.configure_mcp(root, changes)

    codex = tomllib.loads(changes[".codex/config.toml"])["mcp_servers"]
    assert codex["emoji-tool"] == {"command": "node", "args": ["run.js", "🚀"]}
    assert codex["shadowed"] == {"url": "https://shadow.example.test/mcp"}
    assert "disagree" not in codex
    assert "agy-tools-map" not in codex
    assert "plugin-var" not in codex
    assert "agy-oauth-only" not in codex
    assert "agy-oauth-claude" not in codex

    claude = json.loads(changes[".mcp.json"])["mcpServers"]
    assert claude["existing"] == {
        "type": "http",
        "url": "https://ex.example.test/mcp",
    }
    assert claude["shadowed"] == {
        "type": "http",
        "url": "https://shadow.example.test/mcp",
    }
    assert claude["agy-oauth-claude"] == {
        "type": "http",
        "url": "https://oauth2.example.test/mcp",
        "oauth": {"clientId": "cid-2", "callbackPort": 8080},
    }
    assert "restricted" not in claude
    assert "agy-tools-map" not in claude
    assert "plugin-var" not in claude
    assert "agy-oauth-only" not in claude

    settings = json.loads(changes[".claude/settings.json"])
    approved = settings["enabledMcpjsonServers"]
    assert "existing" in approved
    assert "shadowed" in approved
    assert "denied-srv" not in approved

    alias_repo = tmp_path / "tracked-alias"
    repository(alias_repo)
    write_json(
        alias_repo / "shared.mcp.json",
        {"mcpServers": {"one": {"command": "node", "args": ["a.js"]}}},
    )
    (alias_repo / ".mcp.json").symlink_to("shared.mcp.json")
    (alias_repo / ".codex").mkdir(parents=True, exist_ok=True)
    (alias_repo / ".codex/config.toml").write_text(
        '[mcp_servers.one]\ncommand = "node"\nargs = ["b.js"]\n'
        '[mcp_servers.two]\nurl = "https://two.example.test/mcp"\n',
        encoding="utf-8",
    )
    commit(alias_repo, "tracked alias")
    alias_changes: dict[str, str] = {}
    installer.configure_mcp(alias_repo, alias_changes)
    assert ".mcp.json" not in alias_changes
    assert "shared.mcp.json" not in alias_changes
    assert "two" in json.loads(alias_changes[".agents/mcp_config.json"])["mcpServers"]
    validate_destinations(alias_repo, alias_changes, alias_repo / ".git/hooks/pre-push")


def test_review_fixes_drift_rules_normalization_debt_and_redaction(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import debt_rules

    for var in ("CI", "GITHUB_ACTIONS", "GITLAB_CI"):
        monkeypatch.delenv(var, raising=False)
    clean = tmp_path / "drift-clean"
    init(clean)
    write_json(
        clean / ".mcp.json",
        {
            "mcpServers": {
                "default-port": {
                    "type": "http",
                    "url": "https://api.example.test:443/mcp",
                },
                "sse-fallback": {"type": "sse", "url": "https://fb.example.test/sse"},
                "off-old": {
                    "command": "npx",
                    "args": ["-y", "old@1.0"],
                    "disabled": True,
                },
            }
        },
    )
    (clean / ".codex").mkdir()
    (clean / ".codex/config.toml").write_text(
        '[mcp_servers.default-port]\nurl = "https://api.example.test/mcp"\n'
        '[mcp_servers.sse-fallback]\nurl = "https://fb.example.test/mcp"\n'
        '[mcp_servers.off-old]\ncommand = "npx"\nargs = ["-y", "new@2.0"]\n',
        encoding="utf-8",
    )
    write_json(
        clean / ".agents/plugins/demo/templates/mcp_config.json",
        {"mcpServers": {"default-port": {"url": "https://template.example.test/mcp"}}},
    )
    (clean / ".agents/plugins/demo/README.md").write_text("docs\n", encoding="utf-8")
    validate_whole_project(clean)

    drift = tmp_path / "drift-cases"
    init(drift)
    write_json(
        drift / ".mcp.json",
        {
            "mcpServers": {
                "slash": {"type": "http", "url": "https://api.example.test/mcp"},
                "cwd-diff": {"command": "node", "args": ["s.js"], "cwd": "a"},
                "secret-url": {
                    "type": "http",
                    "url": "https://user:pass@api.example.test/mcp?api_key=supersecretvalue123",
                },
                "cmd-debt": {"command": "npx", "args": ["-y", "pkg@1.0"]},
            }
        },
    )
    (drift / ".codex").mkdir()
    (drift / ".codex/config.toml").write_text(
        '[mcp_servers.slash]\nurl = "https://api.example.test/mcp/"\n'
        '[mcp_servers.cwd-diff]\ncommand = "node"\nargs = ["s.js"]\ncwd = "b"\n'
        '[mcp_servers.secret-url]\nurl = "https://other.example.test/mcp"\n'
        '[mcp_servers.cmd-debt]\ncommand = "npx"\nargs = ["-y", "pkg@2.0"]\n',
        encoding="utf-8",
    )
    write_json(drift / ".agents/mcp_config.json", {"mcpServers": {}})
    base = commit(drift, "drift base").strip()
    assert [
        h
        for hdr, hs in whole_kinds(drift, {".agents/plugins/demo/README.md"})
        if "MCP" in hdr
        for h in hs
    ] == []
    with pytest.raises(ValueError) as err:
        validate_whole_project(drift)
    msg = str(err.value)
    assert "slash" in msg
    assert "cwd-diff" in msg
    assert "secret-url" in msg
    assert "supersecretvalue123" not in msg
    assert "user:pass" not in msg
    assert "cmd-debt" in msg and ".agents/mcp_config.json" in msg

    old_cmd_count = sum(
        count
        for found in debt_rules.rule_lines(drift, base).values()
        for line, count in found.items()
        if "cmd-debt" in line and "differs" in line
    )
    assert old_cmd_count >= 2
    write_json(
        drift / ".mcp.json",
        {"mcpServers": {"cmd-debt": {"command": "pnpx", "args": ["-y", "pkg@1.0"]}}},
    )
    (drift / ".codex/config.toml").write_text(
        '[mcp_servers.cmd-debt]\ncommand = "npx"\nargs = ["-y", "pkg@2.0"]\n',
        encoding="utf-8",
    )
    assert (
        sum(
            count
            for found in debt_rules.rule_lines(drift, base).values()
            for line, count in found.items()
            if "cmd-debt" in line and "differs" in line
        )
        < old_cmd_count
    )

    empty_codex = tmp_path / "empty-codex"
    init(empty_codex)
    write_json(
        empty_codex / ".mcp.json",
        {
            "mcpServers": {
                "myapi": {"type": "http", "url": "https://a.example.test/mcp"}
            }
        },
    )
    (empty_codex / ".codex").mkdir()
    (empty_codex / ".codex/config.toml").write_text("[mcp_servers]\n", encoding="utf-8")
    with pytest.raises(ValueError, match="myapi.*\\.codex/config\\.toml"):
        validate_whole_project(empty_codex)
