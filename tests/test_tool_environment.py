"""The generated workflow keeps tool and cache directories a runner already exports."""

import importlib.util
import os
import subprocess
import tempfile
from argparse import Namespace
from collections.abc import Callable
from pathlib import Path
from types import ModuleType
from typing import IO

import gitleaks_scan
import poetry_freshness
import project_setup
import pytest
import regression_commands
import resolved_settings
import shards
import tool_setup
import yaml
from ci_setup import configure_ci
from conftest import SOURCE, WORKFLOW_TEMPLATE
from gate_config import Gate, Group
from project_files import SANDBOX_UV_CACHE, SANDBOX_UV_TOOLS
from test_setup import repository
from test_swift import flutter_app, generated_workflow

WORKFLOW = ".github/workflows/hard-eng.yml"
DIRECTORIES = {
    "MISE_DATA_DIR": "hard-eng-tools/mise/data",
    "MISE_CACHE_DIR": "hard-eng-tools/mise/cache",
    "MISE_STATE_DIR": "hard-eng-tools/mise/state",
    "BUN_INSTALL_CACHE_DIR": "hard-eng-tools/bun/cache",
}


def exported(workflow: str, runner: Path, preset: dict[str, str]) -> dict[str, str]:
    """The variables the impact step hands to later steps, as GitHub reads them."""
    jobs = yaml.safe_load(workflow)["jobs"]
    run = next(s["run"] for s in jobs["hard-eng"]["steps"] if s.get("id") == "impact")
    temporary, github_env = runner / "temp", runner / "github_env"
    temporary.mkdir(parents=True)
    environment = {
        key: value for key, value in os.environ.items() if key not in DIRECTORIES
    }
    environment |= {
        **preset,
        "RUNNER_TEMP": str(temporary),
        "RUNNER_ARCH": "X64",
        "BASE_SHA": "none",
        "GITHUB_ENV": str(github_env),
        "GITHUB_OUTPUT": str(runner / "github_output"),
    }
    result = subprocess.run(
        ["bash", "-c", run], check=False, cwd=runner, env=environment
    )
    assert result.returncode == 0
    lines = github_env.read_text().splitlines()
    return dict(
        line.split("=", 1) for line in lines if line.startswith(tuple(DIRECTORIES))
    )


def sandbox_gate_cache(root: Path, monkeypatch: pytest.MonkeyPatch) -> str:
    home = root / ".hard-eng" / "sandbox-uv-cache"
    cache = str(home / "uv")
    monkeypatch.setenv(SANDBOX_UV_CACHE, cache)
    monkeypatch.setenv(SANDBOX_UV_TOOLS, str(home / "tools"))
    monkeypatch.delenv("UV_CACHE_DIR", raising=False)
    monkeypatch.delenv("UV_TOOL_DIR", raising=False)
    return cache


@pytest.mark.parametrize(
    ("command", "expected"),
    [
        (["sh", "-c", 'tool=u; exec "${tool}v" cache dir'], "uv"),
        (
            ["sh", "-c", "uv cache dir && poetry --no-interaction run uv cache dir"],
            "uv\nuv",
        ),
        (
            [
                "sh",
                "-c",
                'env UV_CACHE_DIR="$PWD/chosen" uvx poetry@2.5.3 run uv cache dir',
            ],
            "chosen",
        ),
    ],
)
def test_gate_children_keep_the_inherited_cache_and_local_overrides(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    command: list[str],
    expected: str,
) -> None:
    ordinary = tmp_path / "ordinary"
    binary = tmp_path / "bin"
    binary.mkdir()
    for name, body in (
        ("uv", 'printf "%s\\n" "${UV_CACHE_DIR:-$XDG_CACHE_HOME/uv}"'),
        ("uvx", '[ "$1" = poetry@2.5.3 ] || exit 22\nshift\nexec poetry "$@"'),
        (
            "poetry",
            (
                f'[ "$XDG_CACHE_HOME" = "{ordinary}" ] || exit 23\n'
                '[ "$1" != --no-interaction ] || shift\n'
                '[ "$1" = run ] || exit 24\nshift\nexec "$@"'
            ),
        ),
    ):
        path = binary / name
        path.write_text(f"#!/bin/sh\n{body}\n")
        path.chmod(0o755)
    monkeypatch.setenv("PATH", str(binary), prepend=os.pathsep)
    monkeypatch.setenv("CODEX_SANDBOX_NETWORK_DISABLED", "1")
    monkeypatch.setenv("XDG_CACHE_HOME", str(ordinary))
    sandbox_gate_cache(tmp_path, monkeypatch)

    with tempfile.TemporaryFile(mode="w+") as log:
        result = gitleaks_scan.run_gate_command(
            "tests", command, tmp_path, 30, log, log
        )
        log.seek(0)
        actual = log.read().strip()

    assert result.returncode == 0, actual
    assert result.args == command
    assert [Path(line).name for line in actual.splitlines()] == expected.splitlines()


@pytest.mark.parametrize(
    ("settings", "expected"),
    [
        (None, "sandbox"),
        (("uv.toml", 'cache-dir = "chosen"\n'), "chosen"),
        (("pyproject.toml", '[tool.uv]\ncache-dir = "chosen"\n'), "chosen"),
    ],
)
def test_check_passes_the_cache_to_all_uv_descendants(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    settings: tuple[str, str] | None,
    expected: str,
) -> None:
    import gate_runner

    repository(tmp_path)
    plain = tmp_path / "plain"
    configured = tmp_path / "configured"
    for directory in (plain, configured):
        directory.mkdir()
    if settings:
        (configured / settings[0]).write_text(settings[1])
    ordinary = tmp_path / "ordinary"
    ordinary.mkdir()
    (ordinary / "uv").mkdir()
    monkeypatch.setattr(gate_runner, "ROOT", tmp_path)
    monkeypatch.chdir(tmp_path)
    monkeypatch.delenv("CODEX_SANDBOX", raising=False)
    monkeypatch.setenv("CODEX_SANDBOX_NETWORK_DISABLED", "1")
    monkeypatch.setenv("XDG_CACHE_HOME", str(ordinary))
    for name in ("CI", "UV_CACHE_DIR", SANDBOX_UV_CACHE, SANDBOX_UV_TOOLS):
        monkeypatch.setenv(name, "")
        monkeypatch.delenv(name, raising=False)

    def writable(path: Path) -> bool:
        return path != ordinary / "uv"

    paths: list[str] = []

    def run_gates(**_options: object) -> int:
        for directory in (plain, configured):
            with tempfile.TemporaryFile(mode="w+") as log:
                result = gitleaks_scan.run_gate_command(
                    "tests",
                    ["sh", "-c", 'tool=u; exec "${tool}v" cache dir'],
                    directory,
                    30,
                    log,
                    log,
                )
                log.seek(0)
                paths.append(log.read().strip())
                assert result.returncode == 0, paths[-1]
        return 0

    monkeypatch.setattr("sandbox_uv_cache.writable_parent", writable)
    monkeypatch.setattr(gate_runner, "check", run_gates)
    monkeypatch.setattr("sys.argv", ["hard-eng.py", "check"])

    assert gate_runner.main() == 0
    assert Path(paths[0]).is_relative_to(tmp_path / ".hard-eng")
    if expected == "sandbox":
        assert paths[1] == paths[0]
    else:
        assert paths[1] == expected
    assert os.environ.get("XDG_CACHE_HOME") == str(ordinary)


def test_gate_that_changes_directory_to_a_blocked_cache_prints_a_fix(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    ordinary = tmp_path / "ordinary"
    ordinary.mkdir()
    (ordinary / "uv").touch()
    for name in ("configured", "plain"):
        (tmp_path / name).mkdir()
    (tmp_path / "configured" / "uv.toml").write_text('cache-dir = "chosen"\n')
    monkeypatch.setenv("XDG_CACHE_HOME", str(ordinary))
    sandbox_gate_cache(tmp_path, monkeypatch)
    monkeypatch.setattr("sandbox_uv_cache.uv_value_flags", None)
    command = [
        "sh",
        "-c",
        "cd ../plain && exec uv run --offline --no-project python -c pass",
    ]
    with tempfile.TemporaryFile(mode="w+") as log:
        result = gitleaks_scan.run_gate_command(
            "tests", command, tmp_path / "configured", 30, log, log
        )
        log.seek(0)
        output = log.read()

    assert result.returncode != 0
    assert str(ordinary / "uv") in output
    assert "set cache-dir to a writable path in that package's uv.toml" in output


def test_uv_workspace_member_keeps_the_root_cache(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    sandbox_gate_cache(tmp_path, monkeypatch)
    member = tmp_path / "member"
    member.mkdir()
    (tmp_path / "pyproject.toml").write_text(
        '[tool.uv]\ncache-dir = "configured"\n[tool.uv.workspace]\nmembers = ["member"]\n'
    )
    (member / "pyproject.toml").write_text("[tool.uv]\noffline = true\n")

    environment = tool_setup.command_uv_env(["uv", "run"], directory=member)

    assert environment is not None and "UV_CACHE_DIR" not in environment


@pytest.mark.parametrize(
    "mode", ["project", "disabled", "environment", "explicit", "resolution"]
)
def test_native_uv_project_option_keeps_the_selected_packages_cache(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, mode: str
) -> None:
    cache = sandbox_gate_cache(tmp_path, monkeypatch)
    monkeypatch.delenv("UV_NO_CONFIG", raising=False)
    monkeypatch.delenv("UV_CONFIG_FILE", raising=False)
    package = tmp_path / "docs"
    package.mkdir()
    (package / "uv.toml").write_text('cache-dir = "chosen"\n')

    options = ["--no-config"] if mode in {"disabled", "explicit", "resolution"} else []
    if mode in {"explicit", "resolution"}:
        (tmp_path / "ci.uv.toml").write_text('cache-dir = "explicit"\n')
        options.append("--config-file=ci.uv.toml")
    if mode == "environment":
        monkeypatch.setenv("UV_NO_CONFIG", "yes")
    if mode == "resolution":
        options[:0] = ["--resolution", "lowest-direct"]
    command = ["uv", "run", *options, "--project", "docs", "mkdocs"]
    env = tool_setup.command_uv_env(command, directory=tmp_path)

    assert env is not None
    assert env.get("UV_CACHE_DIR") == (
        cache if mode in {"disabled", "environment"} else None
    )


def test_an_ordinary_gate_failure_has_no_uv_cache_advice(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    sandbox_gate_cache(tmp_path, monkeypatch)
    with tempfile.TemporaryFile(mode="w+") as log:
        result = gitleaks_scan.run_gate_command(
            "tests",
            ["sh", "-c", "echo 'assertion failed' >&2; exit 1"],
            tmp_path,
            30,
            log,
            log,
        )
        log.seek(0)
        assert result.returncode == 1
        assert log.read() == "assertion failed\n"


@pytest.mark.parametrize("probe_name", ["printed", "shown"])
def test_ruff_cache_miss_names_the_pinned_tool_fill_command(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, probe_name: str
) -> None:
    sandbox_gate_cache(tmp_path, monkeypatch)
    command = ["uvx", "--offline", "ruff@0.17.7"]

    def cache_miss(
        args: list[str], **_options: object
    ) -> subprocess.CompletedProcess[str]:
        return subprocess.CompletedProcess(
            args, 1, "", "Because ruff was not found in the cache and you require ruff."
        )

    monkeypatch.setattr(resolved_settings.subprocess, "run", cache_miss)
    with pytest.raises(ValueError, match="uvx ruff@0.17.7 --version"):
        getattr(resolved_settings, probe_name)(command, [], tmp_path, 30)


def test_shard_probe_cache_miss_names_the_fill_command(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    sandbox_gate_cache(tmp_path, monkeypatch)
    command = ["uv", "run", "--no-sync", "pytest"]
    gate: Gate = {"name": "tests", "command": command}
    group: Group = {"path": ".", "checks": [gate]}

    def cache_miss(
        args: list[str], **_options: object
    ) -> subprocess.CompletedProcess[str]:
        return subprocess.CompletedProcess(
            args,
            1,
            "Because pytest was not found in the cache and you require pytest.",
            "",
        )

    monkeypatch.setattr(shards, "run_in_group", cache_miss)
    with pytest.raises(ValueError, match="uv sync --locked"):
        shards.collected(tmp_path, group, gate, command, 30)


@pytest.mark.parametrize("explicit", [False, True])
def test_gate_cache_miss_names_the_pinned_scanner(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, explicit: bool
) -> None:
    sandbox_gate_cache(tmp_path, monkeypatch)
    monkeypatch.setenv("RUNNER_TEMP", str(tmp_path / "runner"))
    monkeypatch.setattr("sandbox_uv_cache.uv_project_fill", None)

    def miss(
        command: list[str], *, stderr: IO[str], **_options: object
    ) -> subprocess.CompletedProcess[str]:
        stderr.write("Because ruff was not found in the cache and you require ruff.\n")
        return subprocess.CompletedProcess(command, 1)

    monkeypatch.setattr(gitleaks_scan, "run_in_group", miss)
    options = ["--cache-dir", "chosen"] if explicit else []
    with tempfile.TemporaryFile(mode="w+") as log:
        result = gitleaks_scan.run_gate_command(
            "lint",
            ["uvx", *options, "--offline", "ruff@0.17.7", "check"],
            tmp_path,
            30,
            log,
            log,
        )
        log.seek(0)
        output = log.read()
    assert result.returncode == 1
    expected_cache = "chosen" if explicit else str(tool_setup.scanner_uv_cache())
    assert f"UV_CACHE_DIR={expected_cache}" in output
    assert "uvx ruff@0.17.7 --version" in output


@pytest.mark.parametrize(
    ("command", "failure", "advice"),
    [
        (
            ["uv", "run", "--locked", "--with", "deptry", "deptry", "."],
            "Failed to fetch: `https://pypi.org/simple/deptry/`",
            "uv run --locked --with deptry",
        ),
        (
            [
                "uv",
                "run",
                "--no-sync",
                "--cache-dir",
                "chosen",
                "--with",
                "deptry",
                "deptry",
                ".",
            ],
            "Failed to download deptry",
            "uv run --no-sync --cache-dir chosen --with deptry",
        ),
        (
            [
                "uvx",
                "poetry@2.5.3",
                "run",
                "uv",
                "run",
                "--active",
                "--no-sync",
                "--index",
                "https://example.invalid/simple/",
                "--with",
                "deptry",
                "deptry",
                ".",
            ],
            "Failed to download deptry",
            "uvx poetry@2.5.3 run uv run --active --no-sync --index https://example.invalid/simple/ --with deptry",
        ),
        (
            ["uv", "tree", "--outdated"],
            "Failed to fetch registry: error sending request",
            "",
        ),
        (
            ["uv", "sync", "--locked", "--all-packages", "--offline"],
            "Because deptry was not found in the cache",
            "uv sync --locked --all-packages",
        ),
        (
            ["uv", "run", "--offline", "--with", "pyyaml", "--script", "script.py"],
            "Because pyyaml was not found in the cache",
            "uv sync --script script.py",
        ),
    ],
)
def test_uv_gate_cache_miss_prints_a_fill_command_for_the_failed_install(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    command: list[str],
    failure: str,
    advice: str,
) -> None:
    sandbox_gate_cache(tmp_path, monkeypatch)
    config = tmp_path / "ci.uv.toml"
    config.write_text('cache-dir = "chosen"\n')
    if command[-1] == "script.py":
        (tmp_path / "script.py").write_text("# /// script\n# ///\n")
    monkeypatch.setenv("UV_CONFIG_FILE", str(config))

    def miss(
        command: list[str], *, stderr: IO[str], **_options: object
    ) -> subprocess.CompletedProcess[str]:
        stderr.write(f"error: {failure}\n")
        return subprocess.CompletedProcess(command, 1)

    monkeypatch.setattr(gitleaks_scan, "run_in_group", miss)
    with tempfile.TemporaryFile(mode="w+") as log:
        result = gitleaks_scan.run_gate_command(
            "imports",
            command,
            tmp_path,
            30,
            log,
            log,
        )
        log.seek(0)
        output = log.read()
    assert result.returncode == 1
    if advice:
        assert advice in output
        assert command[-1] != "script.py" or "--with pyyaml" in output
        assert "--no-offline" in output
        assert f"UV_CONFIG_FILE={config}" in output
    else:
        assert output == f"error: {failure}\n"


def test_cold_poetry_virtualenv_has_its_own_fill_command(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    cache = sandbox_gate_cache(tmp_path, monkeypatch)
    command = ["uvx", "--cache-dir", cache, "poetry@2.5.3", "run", "uv", "cache", "dir"]

    def miss(
        args: list[str], *, stderr: IO[str], **_options: object
    ) -> subprocess.CompletedProcess[str]:
        stderr.write("Creating virtualenv in pypoetry/virtualenvs\n")
        stderr.write(
            "virtualenv: error: argument dest: the destination is not write-able\n"
        )
        return subprocess.CompletedProcess(args, 2)

    monkeypatch.setattr(gitleaks_scan, "run_in_group", miss)
    with tempfile.TemporaryFile(mode="w+") as log:
        result = gitleaks_scan.run_gate_command(
            "tests", command, tmp_path, 30, log, log
        )
        log.seek(0)
        assert result.returncode == 2
        assert "uvx poetry@2.5.3 env use python" in log.read()


def test_sandbox_gate_probes_use_the_workspace_cache(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    cache = sandbox_gate_cache(tmp_path, monkeypatch)
    (tmp_path / "test_fixture.py").touch()
    (tmp_path / "pyproject.toml").write_text('[project]\nname = "fixture"\n')
    (tmp_path / "uv.lock").touch()
    uv = ["uv", "run", "--no-sync"]
    calls: list[list[str]] = []

    def probe(
        command: list[str], *, env: dict[str, str] | None = None, **_options: object
    ) -> subprocess.CompletedProcess[str]:
        assert env is not None
        assert env["UV_CACHE_DIR"] == cache
        assert env["UV_TOOL_DIR"] == str(Path(cache).with_name("tools"))
        calls.append(command)
        output = str(tmp_path) if "--path" in command else "ok"
        if "--show-files" in command:
            output = str(tmp_path / "test_fixture.py")
        return subprocess.CompletedProcess(command, 0, output, "")

    def collect(
        command: list[str], *, env: dict[str, str] | None = None, **options: object
    ) -> subprocess.CompletedProcess[str]:
        probe(command, env=env, **options)
        return subprocess.CompletedProcess(command, 0, "test_fixture.py: 1", "")

    def check_output(
        command: list[str], *, env: dict[str, str] | None = None, **options: object
    ) -> str:
        return probe(command, env=env, **options).stdout

    monkeypatch.setattr(project_setup.subprocess, "check_output", check_output)
    monkeypatch.setattr(resolved_settings.subprocess, "run", probe)
    monkeypatch.setattr(shards, "run_in_group", collect)
    gate: Gate = {"name": "tests", "command": [*uv, "pytest"]}
    assert resolved_settings.printed([*uv, "ruff"], [], tmp_path, 30) == "ok"
    assert resolved_settings.shown([*uv, "ruff"], [], tmp_path, 30) == {
        "test_fixture.py"
    }
    assert resolved_settings.own_binary_hits(uv, tmp_path, gate, 30) == []
    group: Group = {"path": ".", "checks": [gate]}
    assert shards.collected(tmp_path, group, gate, [*uv, "pytest"], 30) == (
        tmp_path,
        {"test_fixture.py": 0},
    )
    assert project_setup.python_interpreter(tmp_path, 30) == "ok"
    assert regression_commands.poetry_venv(tmp_path) == tmp_path
    assert poetry_freshness.solver_versions(tmp_path, ["update", "--dry-run"]) == {}
    assert len(calls) == 7


@pytest.mark.parametrize("available", [True, False])
def test_sandbox_tool_warmup_uses_the_gate_cache(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, available: bool
) -> None:
    cache = sandbox_gate_cache(tmp_path, monkeypatch)
    monkeypatch.chdir(tmp_path)
    monkeypatch.setenv("RUNNER_TEMP", str(tmp_path / "runner"))
    pin = tool_setup.TOOL_VERSIONS["poetry"]
    calls: list[list[str]] = []

    def version(
        command: list[str], *, env: dict[str, str], **_options: object
    ) -> subprocess.CompletedProcess[str]:
        assert env["UV_CACHE_DIR"] == cache
        assert env["UV_TOOL_DIR"] == str(Path(cache).with_name("tools"))
        assert command[:2] == ["uvx", "--offline"]
        calls.append(command)
        if not available:
            raise subprocess.CalledProcessError(1, command)
        return subprocess.CompletedProcess(command, 0)

    monkeypatch.setattr(tool_setup.subprocess, "run", version)
    from sandbox_uv_cache import gate_tool_inventory, warm_gate_tools

    group: Group = {
        "path": ".",
        "checks": [{"name": "poetry", "command": ["poetry", "run", "pytest"]}],
    }
    _, _, targets = gate_tool_inventory(tmp_path, [group])
    if available:
        warm_gate_tools(targets, 30)
        assert (Path(cache) / "hard-eng-warmed" / f"poetry@{pin}").is_file()
    else:
        with pytest.raises(ValueError, match=f"uvx poetry@{pin} --version"):
            warm_gate_tools(targets, 30)
    assert calls == [["uvx", "--offline", f"poetry@{pin}", "--version"]]


def test_sandbox_tool_warmup_uses_the_selected_gate_directory(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    cache = sandbox_gate_cache(tmp_path, monkeypatch)
    home, package = tmp_path / "caller", tmp_path / "package"
    home.mkdir()
    package.mkdir()
    (home / "uv.toml").write_text('cache-dir = "chosen"\n')
    monkeypatch.chdir(home)
    inventory = tool_setup._group_executables
    visits: list[str] = []

    def inspect(root: Path, groups: list[Group]) -> tuple[set[str], set[str]]:
        visits.extend(group["path"] for group in groups)
        return inventory(root, groups)

    def provision(_batch: list[str], _timeout: float, **_options: object) -> None:
        pass

    def version(
        command: list[str],
        *,
        env: dict[str, str],
        cwd: Path | None = None,
        **_options: object,
    ) -> subprocess.CompletedProcess[str]:
        assert cwd == package
        assert env["UV_CACHE_DIR"] == cache
        return subprocess.CompletedProcess(command, 0)

    monkeypatch.setattr(tool_setup, "provision_batch", provision)
    monkeypatch.setattr(tool_setup, "_group_executables", inspect)
    monkeypatch.setattr(tool_setup.subprocess, "run", version)
    group: Group = {
        "path": "package",
        "checks": [{"name": "poetry", "command": ["poetry", "run", "pytest"]}],
    }
    tool_setup.provision_tools(tmp_path, [group], 30, offline=True)
    assert visits == ["package"]


def test_poetry_shard_keeps_its_environment_and_selects_the_inner_uv_cache(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    cache = sandbox_gate_cache(tmp_path, monkeypatch)
    (tmp_path / "test_fixture.py").touch()
    command = ["poetry", "run", "uv", "run", "pytest"]

    def collect(
        listing: list[str], *, env: dict[str, str] | None, **_options: object
    ) -> subprocess.CompletedProcess[str]:
        assert listing[: len(command)] == command
        assert env is not None
        assert env["UV_CACHE_DIR"] == cache
        assert env.get("XDG_CACHE_HOME") == os.environ.get("XDG_CACHE_HOME")
        return subprocess.CompletedProcess(listing, 0, "test_fixture.py: 1", "")

    monkeypatch.setattr(shards, "run_in_group", collect)
    gate: Gate = {"name": "tests", "command": command}
    group: Group = {"path": ".", "checks": [gate]}

    assert shards.collected(tmp_path, group, gate, command, 30) == (
        tmp_path,
        {"test_fixture.py": 0},
    )


def test_ordinary_poetry_probes_use_the_managed_tool_cache(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delenv(SANDBOX_UV_TOOLS, raising=False)
    monkeypatch.delenv("UV_CACHE_DIR", raising=False)
    monkeypatch.delenv("CI", raising=False)
    monkeypatch.setenv("RUNNER_TEMP", str(tmp_path / "runner"))
    (tmp_path / "test_fixture.py").touch()
    command = tool_setup.managed_command(["poetry", "run", "pytest"])
    calls: list[str] = []

    def probe(
        args: list[str], *, env: dict[str, str] | None, **_options: object
    ) -> subprocess.CompletedProcess[str]:
        calls.append(env.get("UV_CACHE_DIR", "") if env else "")
        output = str(tmp_path) if "--path" in args else "test_fixture.py: 1"
        return subprocess.CompletedProcess(args, 0, output, "")

    monkeypatch.setattr(regression_commands.subprocess, "run", probe)
    monkeypatch.setattr(shards, "run_in_group", probe)
    gate: Gate = {"name": "tests", "command": command}
    group: Group = {"path": ".", "checks": [gate]}
    assert regression_commands.poetry_venv(tmp_path) == tmp_path
    assert shards.collected(tmp_path, group, gate, command, 30)[0] == tmp_path
    assert calls == [str(tool_setup.scanner_uv_cache())] * 2


def test_poetry_replay_preserves_the_pre_fix_checkout_and_test_timezone(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, before = tmp_path / "project", tmp_path / "before"
    for checkout in (root, before):
        (checkout / "tests").mkdir(parents=True)
    monkeypatch.delenv(SANDBOX_UV_TOOLS, raising=False)
    monkeypatch.setenv("GITHUB_WORKSPACE", str(root))
    monkeypatch.setenv("TZ", "America/New_York")
    gate: Gate = {"name": "tests", "command": ["poetry", "run", "pytest", "tests"]}
    group: Group = {"path": ".", "language": "python", "checks": [gate]}

    def venv(_directory: Path) -> None:
        return None

    monkeypatch.setattr(regression_commands, "poetry_venv", venv)
    run = regression_commands.build_run(
        root, before, group, gate, "tests/test_a.py", "test_case", "test_case"
    )

    assert run is not None
    _, environment, _ = run
    assert environment["GITHUB_WORKSPACE"] == str(before)
    assert environment["TZ"] == "Pacific/Kiritimati"


@pytest.mark.parametrize("cache_in_checkout", ["live", "before"])
def test_the_pre_fix_regression_uses_the_workspace_cache(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, cache_in_checkout: str
) -> None:
    root, before = tmp_path / "project", tmp_path / "before"
    for checkout in (root, before):
        (checkout / "tests").mkdir(parents=True)
    cache = sandbox_gate_cache(root, monkeypatch)
    configured = root if cache_in_checkout == "live" else before
    (configured / "uv.toml").write_text('cache-dir = "chosen"\n')
    gate: Gate = {
        "name": "tests",
        "role": "tests",
        "command": ["sh", "-c", "uv run --no-sync pytest tests"],
    }
    group: Group = {"path": ".", "language": "python", "checks": [gate]}

    run = regression_commands.build_run(
        root, before, group, gate, "tests/test_a.py", "test_case", "test_case"
    )

    assert run is not None
    command, environment, _ = run
    assert "--offline" in command
    expected = cache if cache_in_checkout == "live" else str(root / "chosen")
    actual = subprocess.check_output(
        ["uv", "cache", "dir"], cwd=before, env=environment, text=True
    ).strip()
    assert actual == expected


@pytest.mark.parametrize(
    "warm_cache", ["ordinary", "project", "user", "stale", "explicit"]
)
def test_yaml_bootstrap_can_use_the_ordinary_or_project_cache(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, warm_cache: str
) -> None:
    from sandbox_uv_cache import prepare_sandbox_uv_cache, seed_yaml_cache
    from test_storage_hygiene import _populate_package_cache

    normal, configured = tmp_path / "normal", tmp_path / "configured"
    if warm_cache != "user":
        (tmp_path / "uv.toml").write_text('cache-dir = "configured"\n')
    monkeypatch.chdir(tmp_path)
    warm = normal if warm_cache in {"ordinary", "explicit"} else configured
    artifact, _ = _populate_package_cache(warm)
    package = Path("wheels-v8/pypi/pyyaml/pyyaml-wheel")
    if warm_cache == "stale":
        _populate_package_cache(normal)
        seed_yaml_cache(normal, tmp_path / ".hard-eng/sandbox-uv-cache/bootstrap")
        (normal / package).unlink()
    monkeypatch.setattr(os, "environ", os.environ.copy())
    monkeypatch.setenv("CODEX_SANDBOX_NETWORK_DISABLED", "1")
    for name in (
        "CI",
        "UV_CACHE_DIR",
        "UV_CONFIG_FILE",
        SANDBOX_UV_CACHE,
        SANDBOX_UV_TOOLS,
    ):
        monkeypatch.delenv(name, raising=False)
    if warm_cache == "explicit":
        monkeypatch.setenv("UV_CONFIG_FILE", "uv.toml")

    def cache_dir(
        command: list[str], *, env: dict[str, str] | None = None, **_options: object
    ) -> str:
        effective = "--no-config" not in command or "UV_CONFIG_FILE" in (
            env or os.environ
        )
        return str(configured if effective else normal)

    monkeypatch.setattr(subprocess, "check_output", cache_dir)
    monkeypatch.setattr("sandbox_uv_cache.writable_parent", configured.__eq__)

    options = prepare_sandbox_uv_cache(tmp_path)

    selected = Path(options[options.index("--cache-dir") + 1])
    result = selected / artifact.relative_to(warm)
    assert result.is_file()
    assert result.read_text() == "cached package"
    assert (selected / package).is_dir()


def test_unset_directories_use_the_runner_temp_paths(tmp_path: Path) -> None:
    workflow = WORKFLOW_TEMPLATE.read_text()
    assert exported(workflow, tmp_path, {}) == {
        name: f"{tmp_path}/temp/{tail}" for name, tail in DIRECTORIES.items()
    }


def test_directories_the_runner_exports_are_kept(tmp_path: Path) -> None:
    workflow = WORKFLOW_TEMPLATE.read_text()
    preset = {
        "MISE_DATA_DIR": "/opt/tools/data",
        "BUN_INSTALL_CACHE_DIR": "/opt/tools/bun",
    }
    assert exported(workflow, tmp_path, preset) == {
        "MISE_DATA_DIR": "/opt/tools/data",
        "MISE_CACHE_DIR": f"{tmp_path}/temp/hard-eng-tools/mise/cache",
        "MISE_STATE_DIR": f"{tmp_path}/temp/hard-eng-tools/mise/state",
        "BUN_INSTALL_CACHE_DIR": "/opt/tools/bun",
    }


def update_from(
    installer: ModuleType, tmp_path: Path, older_of: Callable[[str], str]
) -> tuple[str, dict[str, str], Path]:
    root = tmp_path / "app"
    flutter_app(root)
    config = installer.gate_config(root)
    current = generated_workflow(root, config)
    older = older_of(current)
    assert older != current
    path = root / WORKFLOW
    path.parent.mkdir(parents=True)
    path.write_text(older)
    changes: dict[str, str] = {}
    configure_ci(root, SOURCE, config, changes)
    return current, changes, path


def echo_without_defaults(current: str) -> str:
    for name, tail in DIRECTORIES.items():
        current = current.replace(
            f'echo "{name}=${{{name}:-$RUNNER_TEMP/{tail}}}"',
            f'echo "{name}=$RUNNER_TEMP/{tail}"',
        )
    return current


def test_older_workflow_keeps_runner_directories_after_the_update(
    installer: ModuleType, tmp_path: Path
) -> None:
    current, changes, path = update_from(installer, tmp_path, echo_without_defaults)
    assert changes == {WORKFLOW: current}
    path.write_text(current)
    changes.clear()
    configure_ci(
        path.parents[2], SOURCE, installer.gate_config(path.parents[2]), changes
    )
    assert changes == {}


def test_a_custom_tool_directory_stays_when_the_update_arrives(
    installer: ModuleType, tmp_path: Path
) -> None:
    root = tmp_path / "app"
    flutter_app(root)
    config = installer.gate_config(root)
    custom = generated_workflow(root, config).replace(
        "${MISE_DATA_DIR:-$RUNNER_TEMP/hard-eng-tools/mise/data}", "/srv/tools/data"
    )
    path = root / WORKFLOW
    path.parent.mkdir(parents=True)
    path.write_text(custom)
    changes: dict[str, str] = {}
    configure_ci(root, SOURCE, config, changes)
    assert changes == {}


def project_workflow(lines: str) -> str:
    return f"jobs:\n  check:\n    steps:\n      - run: |\n{lines}"


def test_project_owned_workflow_moves_to_runner_directories(tmp_path: Path) -> None:
    older = "".join(
        f'          echo "{name}=$RUNNER_TEMP/{tail}"\n'
        for name, tail in DIRECTORIES.items()
    )
    current = "".join(
        f'          echo "{name}=${{{name}:-$RUNNER_TEMP/{tail}}}"\n'
        for name, tail in DIRECTORIES.items()
    )
    path = tmp_path / ".github/workflows/ci.yml"
    path.parent.mkdir(parents=True)
    path.write_text(project_workflow(older))
    changes: dict[str, str] = {}
    configure_ci(tmp_path, SOURCE, {"packages": [], "shared": []}, changes)
    assert changes == {".github/workflows/ci.yml": project_workflow(current)}


def test_setup_plan_includes_the_project_owned_workflow_move(
    installer: ModuleType, tmp_path: Path
) -> None:
    repository(tmp_path)
    path = tmp_path / ".github/workflows/ci.yml"
    path.parent.mkdir(parents=True)
    path.write_text(
        project_workflow(
            f'          echo "MISE_DATA_DIR=$RUNNER_TEMP/{DIRECTORIES["MISE_DATA_DIR"]}"\n'
        )
    )
    planned = installer.plan_install(tmp_path.resolve())[0]
    assert "${MISE_DATA_DIR:-$RUNNER_TEMP/" in planned[".github/workflows/ci.yml"]


def test_leftover_env_mapping_stops_overriding_the_runner_directories(
    installer: ModuleType, tmp_path: Path
) -> None:
    anchor = "          BASE_SHA: ${{ inputs.base_sha || github.event.pull_request.base.sha || github.event.before }}\n"
    mapping = "".join(
        f"          {name}: ${{{{ runner.temp }}}}/{tail}\n"
        for name, tail in list(DIRECTORIES.items())[:3]
    )

    def with_mapping(text: str) -> str:
        return text.replace(anchor, anchor + mapping)

    current, changes, _ = update_from(installer, tmp_path, with_mapping)
    assert changes == {WORKFLOW: current}


def test_a_missing_uv_is_named(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:

    def no_spec(name: str) -> None:
        return None

    monkeypatch.setattr(importlib.util, "find_spec", no_spec)
    monkeypatch.setenv("PATH", str(tmp_path))
    with pytest.raises(OSError, match="uv"):
        tool_setup.ensure_python_runtime()


def test_ship_loads_the_yaml_runtime_before_it_runs(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    import deliver
    import ship_actions
    import ship_status

    calls: list[str] = []
    monkeypatch.setattr(tool_setup, "ensure_python_runtime", lambda: calls.append("."))

    def run(*arguments: object) -> int:
        return 0

    monkeypatch.setattr(ship_actions, "run", run)

    def timed(*_: object) -> None:
        calls.append("timed")

    monkeypatch.setattr(ship_status, "record_step", timed)
    args = Namespace(
        command="ship",
        status=False,
        plan="PLAN.md",
        pr="",
        stage="ready",
        worktree="",
        merge_method="",
    )
    assert deliver.deliver(SOURCE, args, lambda _update: 0) == 0
    assert calls == [".", "timed"]


class Restarted(Exception):
    pass


@pytest.mark.parametrize(
    "argv",
    [
        ["capture", "http://127.0.0.1:9/page.html", "--session", "s"],
        ["measure", "--session", "s", "--name", "page"],
    ],
)
def test_capture_and_measure_on_a_python_with_no_yaml_restart_with_it_before_the_browser(
    argv: list[str], tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import browser

    calls: list[object] = []

    def no_yaml(name: str) -> None:
        return None

    def execvp(file: str, arguments: list[str]) -> None:
        calls.append(arguments[:5])
        raise Restarted

    def tool() -> str:
        calls.append("browser")
        return "agent-browser"

    monkeypatch.setattr(importlib.util, "find_spec", no_yaml)
    monkeypatch.setattr(os, "execvp", execvp)
    monkeypatch.setattr(browser, "ensure_tool", tool)
    monkeypatch.setattr(browser, "USERNS_LIMIT", tmp_path / "no-userns-limit")
    monkeypatch.setenv(tool_setup.RESTARTED, "")
    with pytest.raises(Restarted):
        browser.browser_command(tmp_path, argv)
    assert calls == [["uv", "run", "--no-project", "--with", "pyyaml"]]
