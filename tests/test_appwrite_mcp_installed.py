"""The Appwrite start script runs an installed server of the pinned version and else `uvx`."""

import os
import subprocess
from pathlib import Path

import local_stack_setup
import pytest
from local_stack_layout import SCRIPT
from test_local_stack_setup import _appwrite_start_script, _write
from tool_setup import TOOL_VERSIONS

PIN = TOOL_VERSIONS["mcp-server-appwrite"]
NAME = "mcp-server-appwrite"
FAKE_UV = """#!/bin/sh
[ "$1 $2" = "tool dir" ] && { [ -s "$FAKE/dir" ] && cat "$FAKE/dir" || exit 1; }
[ "$1 $2" = "tool list" ] && cat "$FAKE/list"
exit 0
"""


def program(path: Path, text: str, mode: int = 0o755) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    path.chmod(mode)


@pytest.mark.parametrize(
    ("listed", "binary", "uv", "started"),
    [
        (f"{NAME} v{PIN}", 0o755, "ok", "installed"),
        (f"ruff v1.0.0\n{NAME} v{PIN}\n- {NAME}", 0o755, "ok", "installed"),
        (f"{NAME} v1.0.0", 0o755, "ok", "uvx"),
        (f"{NAME} v{PIN}0", 0o755, "ok", "uvx"),
        (f"{NAME} v{PIN}.post1", 0o755, "ok", "uvx"),
        (f"{NAME} v{PIN.replace('.', 'x')}", 0o755, "ok", "uvx"),
        (f"{NAME}-extra v{PIN}", 0o755, "ok", "uvx"),
        (f"other-{NAME} v{PIN}", 0o755, "ok", "uvx"),
        (f"{NAME} v{PIN} [required: =={PIN}]", 0o755, "ok", "uvx"),
        ("", 0o755, "ok", "uvx"),
        (f"{NAME} v{PIN}", None, "ok", "uvx"),
        (f"{NAME} v{PIN}", 0o644, "ok", "uvx"),
        (f"{NAME} v{PIN}", 0o755, "no-tool-folder", "uvx"),
        (f"{NAME} v{PIN}", 0o755, "absent", "uvx"),
    ],
)
def test_the_start_script_runs_an_installed_server_of_the_pin(
    tmp_path: Path, listed: str, binary: int | None, uv: str, started: str
) -> None:
    root = tmp_path / "project"
    root.mkdir()
    script = _appwrite_start_script(root, '{"projectId": "zzlocal"}\n')
    _write(root, SCRIPT, script)
    _write(root, ".local-stack/appwrite-key", "zzkey\n")
    fake, tools, bin_folder = tmp_path / "fake", tmp_path / "tools", tmp_path / "bin"
    fake.mkdir()
    (fake / "list").write_text(f"{listed}\n")
    (fake / "dir").write_text("" if uv == "no-tool-folder" else f"{tools}\n")
    said = 'echo "{} $APPWRITE_PROJECT_ID $APPWRITE_API_KEY $APPWRITE_ENDPOINT $*"\n'
    program(bin_folder / "uvx", "#!/bin/sh\n" + said.format("uvx"))
    if uv != "absent":
        program(bin_folder / "uv", FAKE_UV)
    if binary is not None:
        program(
            tools / NAME / "bin" / NAME,
            "#!/bin/sh\n" + said.format("installed"),
            binary,
        )

    ran = subprocess.run(
        ["sh", SCRIPT, "mcp"],
        cwd=root,
        env={"PATH": f"{bin_folder}{os.pathsep}/usr/bin:/bin", "FAKE": str(fake)},
        capture_output=True,
        text=True,
        check=True,
    )

    words = ran.stdout.split()
    assert words[:3] == [started, "zzlocal", "zzkey"]
    assert words[3].startswith("http://localhost:")
    assert words[4:] == ([f"{NAME}@{PIN}"] if started == "uvx" else [])


def planned(root: Path, text: str) -> dict[str, str]:
    _write(root, SCRIPT, text)
    changes: dict[str, str] = {}
    local_stack_setup.plan_local_stack(root, changes)
    return changes


def without_installed_lines(script: str) -> str:
    start = script.index("  installed=")
    end = script.index("  fi\n", start) + len("  fi\n")
    return script[:start] + script[end:]


def test_an_update_gives_an_old_start_script_the_new_lines(tmp_path: Path) -> None:
    script = _appwrite_start_script(tmp_path, '{"projectId": "zzlocal"}\n')
    old = without_installed_lines(script)
    assert old != script and f"exec uvx {NAME}@{PIN}\n" in old
    assert planned(tmp_path, old) == {SCRIPT: script}
    assert planned(tmp_path, old.replace(f"@{PIN}\n", "@1.0.0\n")) == {SCRIPT: script}
    assert planned(tmp_path, script) == {}
    stale = script.replace(f"v{PIN}'", "v1.0.0'").replace(f"@{PIN}\n", "@1.0.0\n")
    assert planned(tmp_path, stale) == {SCRIPT: script}
    for edited in (
        old.replace("  APPWRITE_ENDPOINT=", "  . ./mcp.env && APPWRITE_ENDPOINT="),
        old.replace("  APPWRITE_ENDPOINT=", "  export EXTRA=1\n  APPWRITE_ENDPOINT="),
        old.replace("Start the local stack first", "Start it first"),
        old.replace(f"@{PIN}\n", f"@{PIN} --verbose\n"),
    ):
        assert planned(tmp_path, edited) == {}
