"""Tests for the backend CLI and MCP server pins in the local stack script that setup writes."""

from __future__ import annotations

from pathlib import Path

import pytest
from test_local_stack_setup import PACKAGE, _appwrite_start_script, _project, _write


@pytest.mark.parametrize(
    "pin", ['"aqua:supabase/cli" = "3.0.1"', 'supabase = { version = "3.0.1" }']
)
def test_a_new_start_script_runs_the_mise_pin_of_the_backend_cli(
    tmp_path: Path, pin: str
) -> None:
    import local_stack_setup
    from local_stack_layout import SCRIPT
    from tool_setup import TOOL_VERSIONS

    _project(tmp_path, "supabase/config.toml")
    _write(tmp_path, "package.json", PACKAGE)
    plain: dict[str, str] = {}
    local_stack_setup.plan_local_stack(tmp_path, plain)
    assert f"bun x supabase@{TOOL_VERSIONS['supabase']} " in plain[SCRIPT]
    _write(tmp_path, "mise.toml", f"[tools]\n{pin}\n")
    pinned: dict[str, str] = {}
    local_stack_setup.plan_local_stack(tmp_path, pinned)
    assert pinned[SCRIPT] == plain[SCRIPT].replace(
        f"supabase@{TOOL_VERSIONS['supabase']} ", "supabase@3.0.1 "
    )
    appwrite = tmp_path / "appwrite-project"
    appwrite.mkdir()
    script = _appwrite_start_script(appwrite, '{"projectId": "zzlocal"}\n')
    assert f"bun x appwrite-cli@{TOOL_VERSIONS['appwrite-cli']} " in script
    _write(appwrite, "mise.toml", '[tools]\n"npm:appwrite-cli" = "20.0.1"\n')
    text, _ = local_stack_setup.start_script(appwrite, ["Appwrite"])
    assert text == script.replace(
        f"appwrite-cli@{TOOL_VERSIONS['appwrite-cli']} ", "appwrite-cli@20.0.1 "
    )


def test_setup_moves_only_the_generated_cli_pin_of_an_existing_script(
    tmp_path: Path,
) -> None:
    import local_stack_setup
    from local_stack_layout import SCRIPT
    from tool_setup import TOOL_VERSIONS

    _project(tmp_path, "supabase/config.toml")
    _write(tmp_path, "package.json", PACKAGE)
    planned: dict[str, str] = {}
    local_stack_setup.plan_local_stack(tmp_path, planned)
    script = planned[SCRIPT]
    current = f"bun x supabase@{TOOL_VERSIONS['supabase']} "

    def plan() -> dict[str, str]:
        changes: dict[str, str] = {}
        local_stack_setup.plan_local_stack(tmp_path, changes)
        return changes

    _write(tmp_path, SCRIPT, script)
    assert plan() == {}
    _write(tmp_path, "mise.toml", '[tools]\n"aqua:supabase/cli" = "3.0.1"\n')
    moved = script.replace(current, "bun x supabase@3.0.1 ")
    assert plan() == {SCRIPT: moved}
    _write(tmp_path, SCRIPT, moved)
    assert plan() == {}
    (tmp_path / "mise.toml").unlink()
    assert plan() == {SCRIPT: script}
    for custom in (
        "#!/bin/sh\nsupabase start\n",
        "#!/bin/sh\nnpx supabase@3.0.1 start\n",
    ):
        _write(tmp_path, SCRIPT, custom)
        assert plan() == {}


def test_setup_moves_the_generated_mcp_server_pin_of_an_existing_appwrite_script(
    tmp_path: Path,
) -> None:
    import local_stack_setup
    from local_stack_layout import SCRIPT
    from tool_setup import TOOL_VERSIONS

    script = _appwrite_start_script(tmp_path, '{"projectId": "zzlocal"}\n')
    current = f"exec uvx mcp-server-appwrite@{TOOL_VERSIONS['mcp-server-appwrite']}\n"
    assert current in script
    _write(
        tmp_path,
        SCRIPT,
        script.replace(current, "exec uvx mcp-server-appwrite@1.0.0\n"),
    )
    changes: dict[str, str] = {}
    local_stack_setup.plan_local_stack(tmp_path, changes)
    assert changes == {SCRIPT: script}
    custom = script.replace(
        script[script.index("  APPWRITE_ENDPOINT=") : script.index(current)],
        "  . ./mcp.env && ",
    ).replace(current, "exec uvx mcp-server-appwrite@1.0.0\n")
    _write(tmp_path, SCRIPT, custom)
    changes = {}
    local_stack_setup.plan_local_stack(tmp_path, changes)
    assert changes == {}
    tabbed = script.replace("  APPWRITE_ENDPOINT=", "\tAPPWRITE_ENDPOINT=")
    _write(
        tmp_path,
        SCRIPT,
        tabbed.replace(current, "exec uvx mcp-server-appwrite@1.0.0\n"),
    )
    changes = {}
    local_stack_setup.plan_local_stack(tmp_path, changes)
    assert changes == {SCRIPT: tabbed}


@pytest.mark.parametrize(
    ("backend", "pin"),
    [
        ("Supabase", "supabase = '3.0.1'"),
        ("Supabase", "'aqua:supabase/cli' = { version = '3.0.1' }"),
        ("Appwrite", "'npm:appwrite-cli' = '3.0.1'"),
    ],
)
def test_the_cli_pin_reads_toml_literal_strings(
    tmp_path: Path, backend: str, pin: str
) -> None:
    import local_stack_setup

    _write(tmp_path, "mise.toml", f"[tools]\n{pin}\n")
    assert local_stack_setup.cli_version(tmp_path, backend) == "3.0.1"


@pytest.mark.parametrize(
    "call",
    [
        "bun x appwrite-cli@28.19.0 push all --force",
        'appwrite_cli() { bun x appwrite-cli@28.19.0 "$@"; }',
        'appwrite() { bun x appwrite-cli@28.19.0 "$@"; }',
    ],
)
def test_setup_keeps_a_direct_cli_call_in_a_custom_script(
    tmp_path: Path, call: str
) -> None:
    import local_stack_setup
    from local_stack_layout import SCRIPT

    _project(tmp_path, "appwrite.config.json")
    _write(tmp_path, "mise.toml", '[tools]\n"npm:appwrite-cli" = "20.0.1"\n')
    _write(tmp_path, SCRIPT, f"#!/bin/sh\n{call}\n")
    changes: dict[str, str] = {}
    local_stack_setup.plan_local_stack(tmp_path, changes)
    assert changes == {}
