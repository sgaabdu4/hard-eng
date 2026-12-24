"""Poetry gates with their own uv cache, and gates that change folders, in the Codex sandbox with real uv and uvx."""

import tempfile
import zipfile
from pathlib import Path

import gitleaks_scan
import pytest
import tool_setup
from sandbox_uv_cache import warm_gate_tools
from test_tool_environment import sandbox_gate_cache

POETRY = tool_setup.TOOL_VERSIONS["poetry"]
STAND_IN = (
    "import subprocess, sys\n\n\n"
    "def main():\n"
    '    if sys.argv[1:2] == ["run"]:\n'
    "        sys.exit(subprocess.call(sys.argv[2:]))\n"
    '    print("Poetry")\n'
)


def publish_poetry(folder: Path) -> None:
    """A stand-in wheel of the pinned Poetry, which runs the command after `run`."""
    folder.mkdir()
    info = f"poetry-{POETRY}.dist-info"
    with zipfile.ZipFile(folder / f"poetry-{POETRY}-py3-none-any.whl", "w") as wheel:
        wheel.writestr("poetry_stand_in.py", STAND_IN)
        wheel.writestr(
            f"{info}/METADATA",
            f"Metadata-Version: 2.1\nName: poetry\nVersion: {POETRY}\n",
        )
        wheel.writestr(
            f"{info}/WHEEL",
            "Wheel-Version: 1.0\nRoot-Is-Purelib: true\nTag: py3-none-any\n",
        )
        wheel.writestr(
            f"{info}/entry_points.txt",
            "[console_scripts]\npoetry = poetry_stand_in:main\n",
        )
        wheel.writestr(f"{info}/RECORD", "")


@pytest.fixture
def sandbox(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> str:
    """The ordinary uv cache cannot be written; the answer is the sandbox's cache."""
    ordinary = tmp_path / "ordinary"
    ordinary.mkdir()
    (ordinary / "uv").touch()
    publish_poetry(tmp_path / "links")
    for name in ("CI", "UV_NATIVE_TLS", "UV_OFFLINE", "UV_WORKING_DIR", "UV_PROJECT"):
        monkeypatch.delenv(name, raising=False)
    monkeypatch.setenv("XDG_CACHE_HOME", str(ordinary))
    # A gate drops XDG_CONFIG_HOME, so uv reads the user's settings below HOME.
    monkeypatch.setenv("HOME", str(tmp_path / "home"))
    monkeypatch.delenv("XDG_CONFIG_HOME", raising=False)
    monkeypatch.setenv("UV_FIND_LINKS", str(tmp_path / "links"))
    monkeypatch.setenv("UV_NO_INDEX", "1")
    monkeypatch.setenv("UV_PYTHON_DOWNLOADS", "never")
    return sandbox_gate_cache(tmp_path, monkeypatch)


def own_project(folder: Path) -> None:
    """A project of its own, so uv reads this folder's settings and none above it."""
    folder.mkdir()
    (folder / "pyproject.toml").write_text(
        f'[project]\nname = "{folder.name}"\nversion = "1"\n'
    )


def configured_package(folder: Path, name: str) -> Path:
    package = folder / name
    own_project(package)
    (package / "uv.toml").write_text('cache-dir = "chosen"\n')
    return package


def run_gate(command: list[str], directory: Path) -> tuple[int, str]:
    with tempfile.TemporaryFile(mode="w+") as log:
        result = gitleaks_scan.run_gate_command(
            "tests", command, directory, 120, log, log
        )
        log.seek(0)
        return result.returncode, log.read().strip()


def test_a_poetry_gate_with_a_package_cache_starts(
    tmp_path: Path, sandbox: str
) -> None:
    package = configured_package(tmp_path, "package")
    command = tool_setup.managed_command(
        ["poetry", "run", "uv", "cache", "dir"], package
    )

    code, output = run_gate(command, package)

    assert code == 0, output
    assert Path(output.splitlines()[-1]).name == "chosen"
    assert (Path(sandbox) / "CACHEDIR.TAG").is_file()


@pytest.mark.parametrize("setting", ["user file", "environment", "shell"])
def test_uvx_keeps_a_cache_that_a_setting_names(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, sandbox: str, setting: str
) -> None:
    package = configured_package(tmp_path, "package")
    named = tmp_path / "named"
    gate = ["poetry", "run", "uv", "cache", "dir"]
    if setting == "user file":
        user = tmp_path / "home/.config/uv/uv.toml"
        user.parent.mkdir(parents=True)
        user.write_text(f'cache-dir = "{named}"\n')
    elif setting == "environment":
        monkeypatch.setenv("UV_CACHE_DIR", str(named))
    else:
        gate = ["sh", "-c", f"uvx poetry@{POETRY} run uv cache dir"]

    command = tool_setup.managed_command(gate, package)

    assert "--cache-dir" not in command
    assert sandbox not in command
    if setting == "shell":
        assert command == gate
    else:
        code, output = run_gate(command, package)
        assert code == 0, output
        assert (named / "CACHEDIR.TAG").is_file()


def test_the_warm_up_of_a_poetry_package_uses_the_writable_cache(
    tmp_path: Path, sandbox: str
) -> None:
    package = configured_package(tmp_path, "package")
    wheel = next((tmp_path / "links").iterdir())
    away = wheel.rename(tmp_path / wheel.name)
    with pytest.raises(ValueError, match=f"UV_CACHE_DIR={sandbox}"):
        warm_gate_tools({package: {"poetry"}}, 120)
    away.rename(wheel)

    warm_gate_tools({package: {"poetry"}}, 120)

    assert (Path(sandbox) / "hard-eng-warmed" / f"poetry@{POETRY}").is_file()


@pytest.mark.parametrize("way", ["set cache-dir", "launch from its directory"])
def test_the_printed_step_for_a_changed_folder_works(
    tmp_path: Path, sandbox: str, way: str
) -> None:
    configured = configured_package(tmp_path, "configured")
    plain = tmp_path / "plain"
    own_project(plain)
    command = [
        "sh",
        "-c",
        "cd ../plain && exec uv run --offline --no-project python -c pass",
    ]
    code, output = run_gate(command, configured)
    assert code != 0
    assert "set cache-dir to a writable path in that package's uv.toml" in output
    assert "or launch from its gate directory" in output

    if way == "set cache-dir":
        (plain / "uv.toml").write_text('cache-dir = "chosen"\n')
        code, output = run_gate(command, configured)
    else:
        code, output = run_gate(command, plain)

    assert code == 0, output
