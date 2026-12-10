"""The generated workflow keeps tool and cache directories a runner already exports."""

import importlib.util
import os
import subprocess
from argparse import Namespace
from collections.abc import Callable
from pathlib import Path
from types import ModuleType

import pytest
import tool_setup
import yaml
from ci_setup import configure_ci
from conftest import SOURCE, WORKFLOW_TEMPLATE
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
