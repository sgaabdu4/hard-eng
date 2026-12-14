"""Tests for cross-provider MCP sync, TOML writing, alias safety, and drift checks."""

from __future__ import annotations

import inspect
import json
import subprocess
import sys
import tomllib
from pathlib import Path
from types import ModuleType

import pytest
from conftest import SOURCE, commit, init
from local_edits import validate_destinations
from test_agy_plugins import write_json, write_plugin
from whole_project import validate_whole_project, whole_kinds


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
    assert ".mcp.json" not in changes
    assert ".codex/config.local.toml" not in changes
    assert ".codex/config.toml" not in changes
    validate_destinations(ign, changes, ign / ".git/hooks/pre-push")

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
    ml_toml = (
        '"mcp_servers" = {\n'
        '  existing = { url = "https://ex.example.test/mcp" }, # shared server\n'
        "}\n"
    )
    try:
        tomllib.loads(ml_toml)
    except tomllib.TOMLDecodeError:
        pass
    else:
        (quoted / ".codex/config.toml").write_text(ml_toml, encoding="utf-8")
        ml_changes: dict[str, str] = {}
        installer.configure_mcp(quoted, ml_changes)
        ml_parsed = tomllib.loads(ml_changes[".codex/config.toml"])["mcp_servers"]
        assert ml_parsed["added"] == {"url": "https://add.example.test/mcp"}
        assert ml_parsed["existing"] == {"url": "https://ex.example.test/mcp"}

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
    assert ".mcp.json" not in sh_changes
    assert ".agents/mcp_config.json" not in sh_changes
    validate_destinations(shared, sh_changes, shared / ".git/hooks/pre-push")
    validate_whole_project(shared)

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
                        "--header",
                        "X-Api-Token: opaquecred777",
                        "--header=X-Custom-Key: opaquecred888",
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
    assert "opaquecred777" not in str(err.value)
    assert "opaquecred888" not in str(err.value)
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

    ex_repo = tmp_path / "example-file-no-trigger"
    init(ex_repo)
    write_json(
        ex_repo / ".mcp.json",
        {"mcpServers": {"one": {"command": "node", "args": ["a.js"]}}},
    )
    (ex_repo / ".codex").mkdir()
    (ex_repo / ".codex/config.toml").write_text(
        '[mcp_servers.one]\ncommand = "node"\nargs = ["b.js"]\n',
        encoding="utf-8",
    )
    commit(ex_repo, "example trigger base")
    assert [
        h
        for hdr, hs in whole_kinds(
            ex_repo, {".agents/plugins/demo/mcp_config.json.example"}
        )
        if "MCP" in hdr
        for h in hs
    ] == []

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
                "assert 'mcp_sync' not in sys.modules"
            ),
            str(SOURCE / ".hooks"),
            str(lazy),
        ],
        capture_output=True,
        text=True,
        check=False,
    )
    assert probe.returncode == 0, probe.stderr


def test_r3_bundle_codex_fallback_and_plugin_symlink(
    installer: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    for var in ("CI", "GITHUB_ACTIONS", "GITLAB_CI"):
        monkeypatch.delenv(var, raising=False)

    plug = tmp_path / "bundle-sse-precedence"
    init(plug)
    write_json(
        plug / ".mcp.json",
        {
            "mcpServers": {
                "sse-both": {"type": "sse", "url": "https://sse.example.test/sse"},
                "common": {"command": "node", "args": ["c.js"]},
            }
        },
    )
    (plug / ".codex").mkdir()
    (plug / ".codex/config.toml").write_text(
        '[mcp_servers.sse-both]\nurl = "https://sse.example.test/mcp"\n'
        '[mcp_servers.common]\ncommand = "node"\nargs = ["c.js"]\n',
        encoding="utf-8",
    )
    write_json(
        plug / ".agents/mcp_config.json",
        {"mcpServers": {"common": {"command": "node", "args": ["c.js"]}}},
    )
    write_json(
        plug / ".agents/plugins/sse-both/plugin.json",
        {"name": "sse-both", "version": "1.0.0"},
    )
    commit(plug, "sse precedence with matching plugin")
    validate_whole_project(plug)
    local_hits = [
        h
        for hdr, hs in whole_kinds(plug, {".agents/plugins/sse-both/plugin.json"})
        if "MCP" in hdr
        for h in hs
    ]
    ci_hits = [h for hdr, hs in whole_kinds(plug, None) if "MCP" in hdr for h in hs]
    assert local_hits == ci_hits == []
    plug_changes: dict[str, str] = {}
    installer.configure_mcp(plug, plug_changes)
    assert ".agents/plugins/sse-both/mcp_config.json" not in plug_changes

    codex_plug = tmp_path / "bundle-codex-only-and-symlink"
    init(codex_plug)
    (codex_plug / ".codex").mkdir()
    (codex_plug / ".codex/config.toml").write_text(
        '[mcp_servers.onlycodex]\nurl = "https://only.example.test/mcp"\n'
        '[mcp_servers.common]\ncommand = "node"\nargs = ["c.js"]\n',
        encoding="utf-8",
    )
    write_json(
        codex_plug / ".agents/mcp_config.json",
        {"mcpServers": {"common": {"command": "node", "args": ["c.js"]}}},
    )
    write_json(
        codex_plug / ".agents/plugins/onlycodex/plugin.json",
        {"name": "onlycodex", "version": "1.0.0"},
    )
    with pytest.raises(ValueError, match="onlycodex"):
        validate_whole_project(codex_plug)
    only_changes: dict[str, str] = {}
    installer.configure_mcp(codex_plug, only_changes)
    assert ".agents/plugins/onlycodex/mcp_config.json" in only_changes

    write_json(codex_plug / "linked-bundle.json", {"mcpServers": {}})
    (codex_plug / ".agents/plugins/onlycodex/mcp_config.json").symlink_to(
        "../../../linked-bundle.json"
    )
    commit(codex_plug, "tracked plugin symlink")
    sym_changes: dict[str, str] = {}
    installer.configure_mcp(codex_plug, sym_changes)
    assert ".agents/plugins/onlycodex/mcp_config.json" not in sym_changes
    validate_destinations(codex_plug, sym_changes, codex_plug / ".git/hooks/pre-push")

    (codex_plug / ".agents/plugins/onlycodex/mcp_config.json").unlink()
    (codex_plug / ".gitignore").write_text(
        ".agents/plugins/onlycodex/mcp_config.json\n", encoding="utf-8"
    )
    commit(codex_plug, "ignored plugin mcp config")
    ign_bundle_changes: dict[str, str] = {}
    installer.configure_mcp(codex_plug, ign_bundle_changes)
    assert ".agents/plugins/onlycodex/mcp_config.json" not in ign_bundle_changes

    unrelated = tmp_path / "unrelated-bundle-sse"
    init(unrelated)
    write_json(
        unrelated / ".mcp.json",
        {
            "mcpServers": {
                "sse-both": {"type": "sse", "url": "https://sse.example.test/sse"},
                "common": {"command": "node", "args": ["c.js"]},
            }
        },
    )
    (unrelated / ".codex").mkdir()
    (unrelated / ".codex/config.toml").write_text(
        '[mcp_servers.sse-both]\nurl = "https://sse.example.test/mcp"\n'
        '[mcp_servers.common]\ncommand = "node"\nargs = ["c.js"]\n',
        encoding="utf-8",
    )
    write_json(
        unrelated / ".agents/plugins/other/plugin.json",
        {"name": "other", "version": "1.0.0"},
    )
    write_json(
        unrelated / ".agents/plugins/other/mcp_config.json",
        {"mcpServers": {"common": {"command": "node", "args": ["c.js"]}}},
    )
    validate_whole_project(unrelated)


def test_r3_multiline_table_and_inline_debt(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import debt
    import debt_rules

    for var in ("CI", "GITHUB_ACTIONS", "GITLAB_CI"):
        monkeypatch.delenv(var, raising=False)

    tbl = tmp_path / "multiline-table-debt"
    init(tbl)
    write_json(
        tbl / ".mcp.json",
        {
            "mcpServers": {
                "api": {"command": "node", "args": ["script.js", "base"]},
                "beta": {"command": "node", "args": ["script.js", "base"]},
                "mlstr": {
                    "command": "node",
                    "args": ["[\n  1\n]", "--profile", "base"],
                },
            }
        },
    )
    (tbl / ".codex").mkdir()
    beta_ml = (
        "beta = {\n"
        '  command = "node",\n'
        '  env.LOG_LEVEL = "info", args = [\n'
        '    "script.js",\n'
        '    "alpha",\n'
        "  ],\n"
        '  env.MODE = "prod"\n'
        "}\n"
    )
    mlstr_ml = (
        'mlstr = { command = "node", args = [\n'
        '  """[\n'
        "  1\n"
        ']""",\n'
        '  "--profile",\n'
        '  "alpha",\n'
        "] }\n"
    )
    try:
        tomllib.loads(f"[mcp_servers]\n{beta_ml}{mlstr_ml}")
        supports_toml11 = True
    except tomllib.TOMLDecodeError:
        supports_toml11 = False
    toml_base = (
        "[mcp_servers]\n"
        'api.command = "node"\n'
        'api . args = [\n  "script.js",\n  "alpha",\n]\n'
        + (
            beta_ml + mlstr_ml
            if supports_toml11
            else 'beta = { command = "node", args = ["script.js", "alpha"] }\n'
            'mlstr = { command = "node", args = ["[\\n  1\\n]", "--profile", "alpha"] }\n'
        )
    )
    (tbl / ".codex/config.toml").write_text(toml_base, encoding="utf-8")
    base = commit(tbl, "multiline table base").strip()
    assert debt.record(tbl, [], set(), {}) == 0
    commit(tbl, "record multiline table debt")
    if supports_toml11:
        (tbl / ".codex/config.toml").write_text(
            toml_base.replace('"prod"', '"stage"'), encoding="utf-8"
        )
        added_env = debt_rules.added_places(tbl, base)
        remaining_env = debt_rules.recorded_rules(
            tbl,
            whole_kinds(tbl),
            {f: [(ln, "") for ln in sorted(ls)] for f, ls in added_env.items()},
            base,
            {".codex/config.toml"},
        )
        assert not any("beta" in hit for _, hits in remaining_env for hit in hits)
    (tbl / ".codex/config.toml").write_text(
        toml_base.replace('"alpha"', '"gamma"'), encoding="utf-8"
    )
    added = debt_rules.added_places(tbl, base)
    remaining = debt_rules.recorded_rules(
        tbl,
        whole_kinds(tbl),
        {f: [(ln, "") for ln in sorted(ls)] for f, ls in added.items()},
        base,
        {".codex/config.toml"},
    )
    assert any("api" in hit for _, hits in remaining for hit in hits)
    assert any("beta" in hit for _, hits in remaining for hit in hits)
    assert any("mlstr" in hit for _, hits in remaining for hit in hits)

    if supports_toml11:
        cmt = tmp_path / "inline-comment-debt"
        init(cmt)
        write_json(
            cmt / ".mcp.json",
            {
                "mcpServers": {
                    "first": {"command": "node", "args": ["a.js"]},
                    "second": {"command": "deno", "args": ["base"]},
                }
            },
        )
        (cmt / ".codex").mkdir()
        cmt_toml = (
            "mcp_servers = {\n"
            '  "first" = { command = "node", args = ["a.js"] }, # shared server\n'
            '  "second" = { command = "deno", args = ["alpha"] },\n'
            "}\n"
        )
        (cmt / ".codex/config.toml").write_text(cmt_toml, encoding="utf-8")
        cmt_base = commit(cmt, "inline comment base").strip()
        assert debt.record(cmt, [], set(), {}) == 0
        commit(cmt, "record inline comment debt")
        (cmt / ".codex/config.toml").write_text(
            cmt_toml.replace('"alpha"', '"gamma"'), encoding="utf-8"
        )
        cmt_added = debt_rules.added_places(cmt, cmt_base)
        cmt_remaining = debt_rules.recorded_rules(
            cmt,
            whole_kinds(cmt),
            {f: [(ln, "") for ln in sorted(ls)] for f, ls in cmt_added.items()},
            cmt_base,
            {".codex/config.toml"},
        )
        assert any("second" in hit for _, hits in cmt_remaining for hit in hits)


def test_r6_acyclic_signature_token_bundle_and_no_probes(
    installer: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import agy_plugins
    import mcp_setup
    import mcp_sync
    import project_files

    for var in ("CI", "GITHUB_ACTIONS", "GITLAB_CI"):
        monkeypatch.delenv(var, raising=False)

    assert project_files.is_plugin_mcp_path(".agents/plugins/demo/mcp_config.json")
    assert not project_files.is_plugin_mcp_path(".agents/plugins/demo/other.json")
    acyclic = subprocess.run(
        [
            sys.executable,
            "-c",
            (
                "import sys; sys.path.insert(0, str(sys.argv[1])); "
                "import mcp_sync; assert 'whole_project' not in sys.modules"
            ),
            str(SOURCE / ".hooks"),
        ],
        capture_output=True,
        text=True,
        check=False,
    )
    assert acyclic.returncode == 0, acyclic.stderr

    sig = inspect.signature(mcp_setup.configure_agy_mcp)
    assert sig.parameters["claude_ignored"].default is inspect.Parameter.empty
    assert sig.parameters["codex_ignored"].default is inspect.Parameter.empty

    tok = tmp_path / "sse-bundle-token-file"
    init(tok)
    launcher = tok / "scripts/run.sh"
    launcher.parent.mkdir(parents=True)
    launcher.write_text("#!/bin/sh\nexit 0\n", encoding="utf-8")
    launcher.chmod(0o755)
    write_json(
        tok / ".mcp.json",
        {
            "mcpServers": {
                "sse-both": {"type": "sse", "url": "https://sse.example.test/sse"},
                "common": {"command": "node", "args": ["c.js"]},
            }
        },
    )
    (tok / ".codex").mkdir()
    (tok / ".codex/config.toml").write_text(
        '[mcp_servers.sse-both]\ncommand = "./scripts/run.sh"\n'
        'env = { API_TOKEN_FILE = "/run/secrets/token" }\n'
        '[mcp_servers.common]\ncommand = "node"\nargs = ["c.js"]\n',
        encoding="utf-8",
    )
    write_json(
        tok / ".agents/mcp_config.json",
        {"mcpServers": {"common": {"command": "node", "args": ["c.js"]}}},
    )
    write_json(
        tok / ".agents/plugins/sse-both/plugin.json",
        {"name": "sse-both", "version": "1.0.0"},
    )
    commit(tok, "token file bundle")
    validate_whole_project(tok)
    tok_changes: dict[str, str] = {}
    installer.configure_mcp(tok, tok_changes)
    assert tok_changes == {}

    aligned_texts = {
        ".mcp.json": json.dumps(
            {"mcpServers": {"common": {"command": "node", "args": ["c.js"]}}}
        ),
        ".codex/config.toml": '[mcp_servers.common]\ncommand = "node"\nargs = ["c.js"]\n',
        ".agents/plugins/demo/plugin.json": '{"name": "demo"}',
    }

    def _no_subprocess(*_a: object, **_kw: object) -> None:
        raise AssertionError("unexpected subprocess")

    monkeypatch.setattr(agy_plugins.subprocess, "run", _no_subprocess)
    assert mcp_sync.mcp_drift_hits(aligned_texts) == []


def test_r6_proxy_header_bundle_and_single_pass_sync(
    installer: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import agy_plugins
    import mcp_sync

    for var in ("CI", "GITHUB_ACTIONS", "GITLAB_CI"):
        monkeypatch.delenv(var, raising=False)

    proxy = tmp_path / "proxy-header-bundle"
    init(proxy)
    write_json(
        proxy / ".agents/plugins/proxy/plugin.json",
        {"name": "proxy", "version": "1.0.0"},
    )
    write_json(
        proxy / ".agents/plugins/proxy/mcp_config.json",
        {
            "mcpServers": {
                "proxy": {
                    "url": "https://proxy.example.test/mcp",
                    "headers": {"Proxy-Authorization": "Basic ${PROXY_AUTH}"},
                }
            }
        },
    )
    commit(proxy, "proxy auth placeholder")
    validate_whole_project(proxy)
    calls: list[str] = []
    real_ignored = agy_plugins.is_git_ignored

    def count_ignored(root: Path, name: str) -> bool:
        if name.startswith(".agents/plugins/"):
            calls.append(name)
        return real_ignored(root, name)

    monkeypatch.setattr(agy_plugins, "is_git_ignored", count_ignored)
    agy_plugins.sync_agy_plugins(proxy, {}, {}, {}, {}, set(), set())
    assert calls == [".agents/plugins/proxy/mcp_config.json"]
    monkeypatch.undo()
    proxy_changes: dict[str, str] = {}
    installer.configure_mcp(proxy, proxy_changes)
    target = mcp_sync.canonical_target(
        {
            "command": "npx",
            "args": ["mcp-remote", "Proxy-Authorization: opaque-proxy-val"],
        }
    )
    assert target is not None and "opaque-proxy-val" not in target[1]

    lit_proxy = tmp_path / "literal-proxy-bundle"
    init(lit_proxy)
    write_json(
        lit_proxy / ".mcp.json",
        {
            "mcpServers": {
                "prox": {
                    "type": "http",
                    "url": "https://prox.example.test/mcp",
                    "headers": {"Proxy-Authorization": "Basic dXNlcjpwYXNz"},
                }
            }
        },
    )
    write_json(
        lit_proxy / ".agents/plugins/prox/plugin.json",
        {"name": "prox", "version": "1.0.0"},
    )
    lit_changes: dict[str, str] = {}
    installer.configure_mcp(lit_proxy, lit_changes)
    assert ".agents/plugins/prox/mcp_config.json" not in lit_changes
    write_json(
        lit_proxy / ".agents/plugins/prox/mcp_config.json",
        {
            "mcpServers": {
                "prox": {
                    "url": "https://prox.example.test/mcp",
                    "headers": {"Proxy-Authorization": "Basic dXNlcjpwYXNz"},
                }
            }
        },
    )
    with pytest.raises(ValueError, match="Proxy-Authorization"):
        validate_whole_project(lit_proxy)
    with pytest.raises(ValueError, match="Proxy-Authorization"):
        installer.configure_mcp(lit_proxy, {})


def test_r8_closing_nested_table_debt_and_peer_converter_ownership(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import debt
    import debt_rules
    import mcp_sync

    for var in ("CI", "GITHUB_ACTIONS", "GITLAB_CI"):
        monkeypatch.delenv(var, raising=False)

    assert mcp_sync.claude_server_from_peer.__module__ == "mcp_sync"
    assert mcp_sync.codex_server_from_peer.__module__ == "mcp_sync"
    assert (
        mcp_sync.claude_server_from_peer(
            {
                "url": "https://oauth.example.test/mcp",
                "oauth": {"clientId": "cid", "callbackPort": None},
            }
        )
        is None
    )

    arr_toml = (
        'mcp_servers = { arr = { command = "node", env_vars = [\n  "LOG_LEVEL"\n'
        '], args = [\n  "script.js",\n  "alpha"\n], tail_vars = [\n  "TAIL"\n] } }\n'
    )
    beta_toml = (
        "mcp_servers = {\n"
        '  beta = {\n    command = "node",\n    env = {\n      LOG_LEVEL = "info"\n'
        '    }, args = [\n      "script.js",\n      "alpha"\n'
        '    ], env_vars = [\n      "TAIL"\n    ]\n  }\n}\n'
    )
    for srv, raw, safe_from, safe_to, required in (
        ("arr", arr_toml, ('"LOG_LEVEL"', '"TAIL"'), ('"TRACE"', '"END"'), True),
        ("beta", beta_toml, ('"info"', '"TAIL"'), ('"debug"', '"END"'), False),
    ):
        try:
            tomllib.loads(raw)
        except tomllib.TOMLDecodeError:
            assert not required
            continue
        repo = tmp_path / f"closing-{srv}-debt"
        init(repo)
        write_json(
            repo / ".mcp.json",
            {"mcpServers": {srv: {"command": "node", "args": ["script.js", "base"]}}},
        )
        (repo / ".codex").mkdir()
        (repo / ".codex/config.toml").write_text(raw, encoding="utf-8")
        base = commit(repo, f"closing {srv} base").strip()
        assert debt.record(repo, [], set(), {}) == 0
        commit(repo, f"record {srv} debt")
        safe = raw.replace(safe_from[0], safe_to[0]).replace(safe_from[1], safe_to[1])
        for edited, expect_hit in (
            (safe, False),
            (raw.replace('"alpha"', '"gamma"'), True),
        ):
            (repo / ".codex/config.toml").write_text(edited, encoding="utf-8")
            added = debt_rules.added_places(repo, base)
            remaining = debt_rules.recorded_rules(
                repo,
                whole_kinds(repo),
                {f: [(ln, "") for ln in sorted(ls)] for f, ls in added.items()},
                base,
                {".codex/config.toml"},
            )
            assert (
                any(srv in hit for _, hits in remaining for hit in hits) is expect_hit
            )


def test_r8_plugin_secret_never_recorded_and_strict_proxy_placeholders(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import debt
    import debt_rules

    for var in ("CI", "GITHUB_ACTIONS", "GITLAB_CI"):
        monkeypatch.delenv(var, raising=False)

    repo = tmp_path / "plugin-secret-debt"
    init(repo)
    write_plugin(
        repo,
        "prox",
        {
            "prox": {
                "url": "https://prox.example.test/mcp",
                "headers": {"Proxy-Authorization": "Basic dXNlcjpwYXNz"},
            },
            "envsec": {
                "command": "node",
                "args": ["srv.js"],
                "env": {"API_KEY": "literal-key"},
            },
        },
    )
    commit(repo, "tracked plugin secrets")
    assert debt.record(repo, [], set(), {}) == 0
    assert not (repo / "hard-eng.debt.json").exists()
    with pytest.raises(ValueError, match="Proxy-Authorization"):
        validate_whole_project(repo)

    recorded: dict[str, object] = {
        "version": 1,
        "schedules": [{"total": 1, "prs": 0}],
        "gates": {},
        "rules": {
            "Antigravity plugin MCP": {
                (
                    ".agents/plugins/prox/mcp_config.json server `prox` embeds sensitive header "
                    "`Proxy-Authorization`; never commit credentials in tracked MCP config"
                ): 1
            }
        },
    }
    write_json(repo / "hard-eng.debt.json", recorded)
    with pytest.raises(ValueError, match="Proxy-Authorization"):
        validate_whole_project(repo)
    assert not debt_rules.never_recorded(
        "Antigravity plugin MCP",
        '.agents/plugins/prox/mcp_config.json server `prox` sets "type"',
    )

    for idx, (hdr, allowed) in enumerate(
        (
            ("Basic $PROXY_AUTH", False),
            ("Basic ${PROXY_USER}:${PROXY_PASSWORD}", False),
            ("${PROXY_AUTH}", True),
        )
    ):
        case = tmp_path / f"proxy-hdr-{idx}"
        init(case)
        write_plugin(
            case,
            "prox",
            {
                "prox": {
                    "url": "https://prox.example.test/mcp",
                    "headers": {"Proxy-Authorization": hdr},
                }
            },
        )
        commit(case, "proxy header placeholder")
        if allowed:
            validate_whole_project(case)
        else:
            with pytest.raises(ValueError, match="Proxy-Authorization"):
                validate_whole_project(case)
