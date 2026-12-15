"""The generated workflow keeps tool and cache directories a runner already exports."""

import importlib.util
import os
import subprocess
import tempfile
from argparse import Namespace
from collections.abc import Callable
from pathlib import Path
from types import ModuleType

import gitleaks_scan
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
from project_files import SANDBOX_UV_CACHE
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


@pytest.mark.parametrize(
    ("command", "uses_cache"),
    [
        (["uv", "run", "pytest"], True),
        (["poetry", "run", "uv", "run", "pytest"], True),
        (["sh", "-c", "cd app && uv run pytest"], True),
        (["sh", "-c", "cd app && exec uv run pytest"], True),
        (["uvx", "--offline", "poetry@2.5.3", "run", "uv", "run", "pytest"], True),
        (["sh", "-c", "echo uv"], False),
    ],
)
def test_sandbox_uv_gate_preserves_the_launcher(
    command: list[str],
    uses_cache: bool,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    from sandbox_uv_cache import sandbox_uv_command

    native_tools = tmp_path / "native-tools"
    native_tools.mkdir()
    (native_tools / "poetry").mkdir()
    cache = tmp_path / "workspace-cache"

    def tool_dir(_command: list[str], **_options: object) -> str:
        return str(native_tools)

    monkeypatch.setattr(subprocess, "check_output", tool_dir)
    wrapped, environment = sandbox_uv_command(command, {SANDBOX_UV_CACHE: str(cache)})

    assert "UV_CACHE_DIR" not in environment
    if command[0] in {"uvx", "poetry"}:
        assert f"XDG_CACHE_HOME={cache}" in wrapped
        assert "XDG_CACHE_HOME" not in environment
    else:
        assert environment.get("XDG_CACHE_HOME") == (str(cache) if uses_cache else None)
        assert wrapped == command
    if command[:1] == ["uvx"]:
        assert environment["UV_TOOL_DIR"] == str(cache / "uv-tools")
        assert (cache / "uv-tools" / "poetry").is_symlink()
        assert wrapped[:3] == ["uvx", "--cache-dir", str(tool_setup.scanner_uv_cache())]


def test_wrapped_poetry_uses_distinct_caches(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from sandbox_uv_cache import sandbox_uv_command

    env = {
        SANDBOX_UV_CACHE: str(tmp_path / "project-cache"),
        "UV_TOOL_DIR": str(tmp_path / "tools"),
    }
    scanner = tmp_path / "scanner"

    def scanner_path() -> Path:
        return scanner

    monkeypatch.setattr("sandbox_uv_cache.scanner_uv_cache", scanner_path)
    command = [
        "sh",
        "-c",
        'cd "$APP" && env FLAG=1 uvx --offline poetry@2.5.3 run uv run pytest',
    ]
    rewritten, actual = sandbox_uv_command(command, env)

    assert 'cd "$APP" && env FLAG=1 uvx --cache-dir ' in rewritten[2]
    assert (
        f"poetry@2.5.3 run /usr/bin/env XDG_CACHE_HOME={env[SANDBOX_UV_CACHE]} uv run pytest"
        in rewritten[2]
    )
    assert str(scanner) in rewritten[2]
    assert actual == env


def test_a_sandboxed_shell_gate_runs_with_the_workspace_cache(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("XDG_CACHE_HOME", str(tmp_path / "ordinary"))
    monkeypatch.setenv(SANDBOX_UV_CACHE, str(tmp_path / "sandbox"))
    monkeypatch.delenv("UV_CACHE_DIR", raising=False)

    with tempfile.TemporaryFile(mode="w+") as log:
        result = gitleaks_scan.run_gate_command(
            "tests", ["sh", "-c", "exec uv cache dir"], tmp_path, 30, log, log
        )
        log.seek(0)
        assert result.returncode == 0
        assert log.read().strip() == str(tmp_path / "sandbox" / "uv")


def test_sandbox_gate_probes_use_the_workspace_cache(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv(SANDBOX_UV_CACHE, str(tmp_path / "sandbox"))
    monkeypatch.delenv("UV_CACHE_DIR", raising=False)
    (tmp_path / "test_fixture.py").touch()
    (tmp_path / "pyproject.toml").write_text('[project]\nname = "fixture"\n')
    (tmp_path / "uv.lock").touch()
    uv = ["uv", "run", "--no-sync"]
    calls: list[list[str]] = []

    def probe(
        command: list[str], *, env: dict[str, str] | None = None, **_options: object
    ) -> subprocess.CompletedProcess[str]:
        assert env is not None
        assert env["XDG_CACHE_HOME"] == str(tmp_path / "sandbox")
        calls.append(command)
        output = (
            str(tmp_path / "test_fixture.py") if "--show-files" in command else "ok"
        )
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
    assert len(calls) == 5


def test_poetry_shard_keeps_its_environment_and_selects_the_inner_uv_cache(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from tool_setup import SANDBOX_UV_CACHE

    cache = str(tmp_path / "uv-cache")
    monkeypatch.setenv(SANDBOX_UV_CACHE, cache)
    (tmp_path / "test_fixture.py").touch()
    command = ["poetry", "run", "uv", "run", "pytest"]

    def collect(
        command: list[str], *, env: dict[str, str] | None, **_options: object
    ) -> subprocess.CompletedProcess[str]:
        assert command[:4] == [
            "poetry",
            "run",
            "/usr/bin/env",
            f"XDG_CACHE_HOME={cache}",
        ]
        assert command[4:6] == ["uv", "run"]
        assert env is not None
        assert env.get("XDG_CACHE_HOME") == os.environ.get("XDG_CACHE_HOME")
        return subprocess.CompletedProcess(command, 0, "test_fixture.py: 1", "")

    monkeypatch.setattr(shards, "run_in_group", collect)
    gate: Gate = {"name": "tests", "command": command}
    group: Group = {"path": ".", "checks": [gate]}

    assert shards.collected(tmp_path, group, gate, command, 30) == (
        tmp_path,
        {"test_fixture.py": 0},
    )


def test_codex_selects_the_gate_cache_after_uv_is_provisioned(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import python_setup

    normal = tmp_path / "ordinary"
    normal.mkdir()
    monkeypatch.setattr(os, "environ", os.environ.copy())
    monkeypatch.setenv("CODEX_SANDBOX", "seatbelt")
    monkeypatch.setenv("CODEX_SANDBOX_NETWORK_DISABLED", "1")
    for name in ("CI", "UV_CACHE_DIR"):
        monkeypatch.delenv(name, raising=False)
    monkeypatch.setenv(
        SANDBOX_UV_CACHE, str(tmp_path.parent / "another-checkout/cache")
    )
    ready = False

    def provision(_root: Path, _groups: list[Group], _timeout: float) -> None:
        nonlocal ready
        ready = True

    def cache_dir(command: list[str], **_options: object) -> str:
        assert ready and command == ["uv", "cache", "dir"]
        return str(normal)

    def can_write(path: Path, _mode: int) -> bool:
        return path != normal

    monkeypatch.setattr(os, "access", can_write)
    monkeypatch.setattr(subprocess, "check_output", cache_dir)
    gate: Gate = {"name": "locked", "command": ["uv", "sync", "--locked"]}
    group: Group = {"path": ".", "language": "python", "checks": [gate]}

    python_setup.provision_check_tools(tmp_path, [group], 30, provision)

    selected = os.environ.get(SANDBOX_UV_CACHE)
    assert selected is not None and Path(selected).is_relative_to(tmp_path)


def test_the_pre_fix_regression_uses_the_workspace_cache(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, before = tmp_path / "project", tmp_path / "before"
    for checkout in (root, before):
        (checkout / "tests").mkdir(parents=True)
    cache = str(tmp_path / "sandbox")
    monkeypatch.setenv(SANDBOX_UV_CACHE, cache)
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
    assert environment["XDG_CACHE_HOME"] == cache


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
