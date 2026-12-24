"""The types gate of this repository reads every folder that it names, those with a leading dot included."""

import json
import subprocess
import sys
import tomllib
from pathlib import Path
from types import ModuleType
from unittest.mock import Mock

import project_setup
import pytest
from conftest import SOURCE, git
from gate_config import Group
from project_files import SOURCE_FILE
from python_setup import configure_python
from tool_setup import TOOL_VERSIONS

PROJECT = '[project]\nname = "app"\nversion = "1"\nrequires-python = ">=3.12"\n'
STRICT = '\n[tool.pyrefly]\npreset = "strict"\ncheck-unannotated-defs = true\n'
FAULT = 'count: int = "one"\n'
OWN = ".github/scripts/fault.py"
SKILL = ".agents/skills/report/scripts/build.py"
RECORD = json.dumps({"files": [".hooks/hook.py", SKILL, ".agents/skills/he/SKILL.md"]})


def test_the_types_gate_finds_a_fault_in_each_folder_that_it_names(
    tmp_path: Path,
) -> None:
    """Pyrefly leaves out dot folders by default, so a type fault in `.hooks` passed the full check."""
    config = json.loads((SOURCE / "hard-eng.gates.json").read_text())
    gates = [gate for group in config["packages"] for gate in group["checks"]]
    [command] = [gate["command"] for gate in gates if gate["name"] == "types"]
    paths = [word for word in command[3:] if (SOURCE / word).exists()]
    faults = [path if path.endswith(".py") else f"{path}/fault.py" for path in paths]
    for name in faults:
        (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / name).write_text('count: int = "one"\n')
    (tmp_path / "pyproject.toml").write_text((SOURCE / "pyproject.toml").read_text())
    pinned = ["uvx", f"pyrefly@{TOOL_VERSIONS['pyrefly']}", *command[2:]]
    done = subprocess.run(
        pinned, cwd=tmp_path, capture_output=True, text=True, check=False
    )
    assert done.returncode == 1, done.stderr[-2000:]
    assert [name for name in faults if f"{name}:1" not in done.stdout] == []
    assert ".hooks/fault.py" in faults


def template_group() -> Group:
    template = SOURCE / ".agents/skills/he/templates/hard-eng.python.json"
    [group] = json.loads(template.read_text())["packages"]
    types: Group = {
        "path": group["path"],
        "language": group["language"],
        "sources": group["sources"],
        "checks": [gate for gate in group["checks"] if gate["role"] == "types"],
    }
    return types


def made_up_project(root: Path, settings: str) -> Path:
    """A project with the same type fault in its own dot folders, in a virtual environment and in installed files."""
    git(root, "init", "-q")
    for name in (OWN, ".claude/tools/own.py", ".env-3/lib/tool.py", SKILL):
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(FAULT)
    (root / ".env-3/pyvenv.cfg").write_text("")
    for name in (".hooks/hook.py", ".venv/lib/tool.py", "src/app.py"):
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text("ready = 1\n" if name == "src/app.py" else FAULT)
    (root / ".venv/.gitignore").write_text("*\n")
    (root / SOURCE_FILE).write_text(RECORD)
    (root / "uv.lock").write_text("")
    (root / "pyproject.toml").write_text(PROJECT + settings)
    (root / ".claude/skills").mkdir()
    (root / ".claude/skills/report").symlink_to("../../.agents/skills/report")
    git(root, "add", OWN)
    return root


def set_up(root: Path) -> str:
    changes = {SOURCE_FILE: RECORD}
    configure_python(root, root, template_group(), changes)
    return changes.get("pyproject.toml", (root / "pyproject.toml").read_text())


def found_by(command: list[str], root: Path) -> list[str]:
    done = subprocess.run(
        command, cwd=root, capture_output=True, text=True, check=False
    )
    lines = [line.strip() for line in done.stdout.splitlines()]
    found = [line[4:].partition(":")[0] for line in lines if line.startswith("--> ")]
    assert done.returncode == bool(found), done.stderr[-2000:]
    return sorted(found)


def gate_command(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch, own: Group | None = None
) -> list[str]:
    monkeypatch.setattr(
        project_setup, "python_interpreter", Mock(return_value=sys.executable)
    )
    group = own or template_group()
    command: list[str] = runner.prepare_command(group, group["checks"][0], 300, [group])
    return command


def test_the_types_gate_of_a_new_project_reads_its_dot_folders(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Regression #1804: a type fault in `.github/scripts` passed the full check of an installed project; a run by hand finds the same files as the gate."""
    root = made_up_project(tmp_path, "")
    (root / "pyproject.toml").write_text(set_up(root))
    wanted = [".claude/tools/own.py", OWN]
    command = gate_command(runner, monkeypatch)
    assert found_by(command, root) == wanted
    (root / ".env-3/lib/tool.py").unlink()
    by_hand = ["uvx", f"pyrefly@{TOOL_VERSIONS['pyrefly']}", "check"]
    assert found_by(by_hand, root) == wanted


def test_an_old_project_keeps_its_types_gate(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """#1804: an update adds no finding to a project that has no dot folder setting."""
    root = made_up_project(tmp_path, STRICT)
    text = set_up(root)
    assert text.startswith(PROJECT + STRICT)
    assert "excludes" not in text
    command = gate_command(runner, monkeypatch)
    assert [word for word in command if word.endswith(".py")] == [
        str(root / "src/app.py")
    ]
    assert found_by(command, root) == []


@pytest.mark.parametrize("settings", ["", STRICT], ids=["new", "existing"])
def test_setup_writes_the_dot_folder_settings_only_for_a_new_package(
    tmp_path: Path, settings: str
) -> None:
    root = made_up_project(tmp_path, settings)
    table = tomllib.loads(set_up(root))["tool"]["pyrefly"]
    strict = {"preset": "strict", "check-unannotated-defs": True}
    dots = {
        "disable-project-excludes-heuristics": True,
        "project-excludes": [
            "**/.venv/**",
            "**/node_modules/**",
            "**/__pycache__/**",
            ".agents/skills/report/**",
            ".claude/skills/report/**",
            ".hooks/**",
        ],
    }
    assert table == (strict if settings else {**strict, **dots})


def own_excludes(root: Path, key: str, excludes: list[str]) -> Path:
    """An old project that reads its dot folders in a run by hand, less the folders that it names itself."""
    names = [".venv", ".hooks", ".agents", ".claude/skills", ".env-3", *excludes]
    dots = f"disable-project-excludes-heuristics = true\n{key} = {json.dumps(names)}\n"
    return made_up_project(root, STRICT + dots)


@pytest.mark.parametrize(
    ("excludes", "wanted"),
    [
        ([".github/**", ".claude"], []),
        (["**/scripts/*.py", ".cl*/own.py"], []),
        (["**/.github/", "./.claude//tools"], []),
        ([".github/scripts/**/fault.py", ".claude/**/tools/own.p?"], []),
        ([".claude/**", ".git", "fault.py", ".GITHUB/**", f"{OWN}/**"], [OWN]),
    ],
)
def test_the_types_gate_leaves_out_what_a_project_excludes_itself(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    excludes: list[str],
    wanted: list[str],
) -> None:
    """#1804: an old project with the dot folder setting and its own excludes got new findings, so an update stopped on them; the gate finds the same files as a run by hand."""
    root = own_excludes(tmp_path, "project-excludes", excludes)
    assert found_by(gate_command(runner, monkeypatch), root) == wanted
    by_hand = ["uvx", f"pyrefly@{TOOL_VERSIONS['pyrefly']}", "check"]
    assert found_by(by_hand, root) == wanted


@pytest.mark.parametrize(
    ("key", "exclude"),
    [
        ("project-excludes", "[.]claude"),
        ("project-excludes", "src/../.claude"),
        ("project-excludes", "/srv/.claude"),
        ("project-excludes", ".claude/***/own.py"),
        ("project-excludes", ""),
        ("project_excludes", "**"),
    ],
)
def test_an_exclude_that_is_not_read_with_certainty_adds_no_dot_folder_file(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    key: str,
    exclude: str,
) -> None:
    """#1804: `**` below the older key name is read, and leaves out each file."""
    root = own_excludes(tmp_path, key, [exclude])
    command = gate_command(runner, monkeypatch)
    assert [word for word in command if word.endswith(".py")] == [
        str(root / "src/app.py")
    ]
