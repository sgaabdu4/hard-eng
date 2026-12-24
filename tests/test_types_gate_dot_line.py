"""#1804: a full check names the own tracked files in dot folders that an old project's types gate skips, and changes no gate."""

import json
import re
from collections.abc import Sequence
from pathlib import Path
from types import ModuleType

import pytest
from conftest import git
from gate_config import Group
from project_files import SOURCE_FILE
from resolved_settings import validate_resolved
from test_types_gate import (
    FAULT,
    OWN,
    STRICT,
    found_by,
    gate_command,
    made_up_project,
    template_group,
)

TOOL = ".claude/tools/own.py"
EXCLUDES = [
    "**/.venv/**",
    "**/node_modules/**",
    "**/__pycache__/**",
    ".agents/skills/report/**",
    ".claude/skills/report/**",
    ".hooks/**",
]


def old_project(root: Path, settings: str, tracked: Sequence[str] = ()) -> Path:
    made_up_project(root, settings)
    for name in tracked:
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(FAULT)
        git(root, "add", "-f", name)
    return root


def printed(
    root: Path, groups: list[Group], capsys: pytest.CaptureFixture[str]
) -> list[str]:
    capsys.readouterr()
    validate_resolved(root, groups, 300, groups)
    return capsys.readouterr().out.splitlines()


def line_for(count: str, folders: str, excludes: Sequence[str], where: str) -> str:
    return (
        f"Hard Eng: the types gate skips {count} in dot folders ({folders}). To check "
        f"them, set disable-project-excludes-heuristics = true and project-excludes = "
        f"{json.dumps(list(excludes))} {where}."
    )


def test_a_full_check_names_the_dot_folder_files_that_the_types_gate_skips(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    """Regression #1804: an old project with no dot folder setting learned nothing about the files that its types gate skips. The settings in the line make the real gate read them."""
    monkeypatch.delenv("HARD_ENG_PUSH_REF", raising=False)
    installed = (".hooks/hook.py", ".agents/skills/report/scripts/build.py")
    root = old_project(tmp_path, STRICT, (TOOL, "src/.gen/made.py", *installed))
    lines = printed(root, [template_group()], capsys)
    where = "under [tool.pyrefly] in pyproject.toml"
    assert lines == [
        line_for("2 own Python files", ".claude, .github", EXCLUDES, where)
    ]
    settings = re.findall(r"(?:set |and )(\S+) = (true|\[[^]]*\])", lines[0])
    text = (root / "pyproject.toml").read_text()
    text += "".join(f"{key} = {value}\n" for key, value in settings)
    (root / "pyproject.toml").write_text(text)
    (root / "src/.gen/made.py").unlink()
    assert found_by(gate_command(runner, monkeypatch), root) == [TOOL, OWN]
    assert printed(root, [template_group()], capsys) == []


def test_one_line_covers_each_package_and_keeps_the_excludes_of_the_project(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    monkeypatch.delenv("HARD_ENG_PUSH_REF", raising=False)
    root = old_project(tmp_path, STRICT, ("app/.ci/step.py", "app/.old/gone.py"))
    (root / "app/pyrefly.toml").write_text(
        'preset = "strict"\nproject-excludes = ["**/.old"]\n'
    )
    second: Group = {**template_group(), "path": "app"}
    own = ["**/.old", "**/.venv/**", "**/node_modules/**", "**/__pycache__/**"]
    [line] = printed(root, [template_group(), second], capsys)
    first = line_for(
        "2 own Python files",
        ".github, app/.ci",
        EXCLUDES,
        "under [tool.pyrefly] in pyproject.toml",
    )
    rest = (
        "; set disable-project-excludes-heuristics = true and project-excludes = "
        f"{json.dumps(own)} at the top of app/pyrefly.toml, before any [table] line."
    )
    assert line == first.removesuffix(".") + rest


@pytest.mark.parametrize(
    "case",
    [
        "setting-true",
        "setting-false",
        "no-tracked-file",
        "file-the-gate-names",
        "file-in-the-command",
        "push-hook",
        "no-types-gate",
        "other-types-tool",
    ],
)
def test_no_line_when_the_types_gate_skips_no_own_tracked_file(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    case: str,
) -> None:
    monkeypatch.delenv("HARD_ENG_PUSH_REF", raising=False)
    value = {"setting-true": "true", "setting-false": "false"}.get(case)
    settings = STRICT
    if value:
        settings += f"disable-project-excludes-heuristics = {value}\n"
    root = old_project(tmp_path, settings)
    group = template_group()
    if case == "no-tracked-file":
        git(root, "rm", "-q", "--cached", OWN)
    if case == "file-the-gate-names":
        group["sources"] = [".github", "src"]
    if case == "file-in-the-command":
        group["checks"][0]["command"].append(OWN)
    if case == "push-hook":
        monkeypatch.setenv("HARD_ENG_PUSH_REF", "refs/heads/topic")
    if case == "no-types-gate":
        group["checks"] = []
    if case == "other-types-tool":
        group["checks"] = [{**group["checks"][0], "command": ["mypy", "src"]}]
    assert printed(root, [group], capsys) == []


@pytest.mark.parametrize("word", [".", ".github"])
def test_a_folder_in_the_command_does_not_make_the_gate_read_its_dot_files(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    word: str,
) -> None:
    """Pyrefly leaves out a dot folder below a folder that the command names, and that folder itself."""
    monkeypatch.delenv("HARD_ENG_PUSH_REF", raising=False)
    root = old_project(tmp_path, STRICT)
    group = template_group()
    group["checks"][0]["command"].append(word)
    assert OWN not in found_by(gate_command(runner, monkeypatch, group), root)
    [line] = printed(root, [group], capsys)
    assert "1 own Python file in dot folders (.github)" in line


def test_sources_of_the_whole_package_let_the_gate_read_the_dot_folders(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    monkeypatch.delenv("HARD_ENG_PUSH_REF", raising=False)
    root = old_project(tmp_path, STRICT)
    group = template_group()
    group["sources"] = ["."]
    assert OWN in found_by(gate_command(runner, monkeypatch, group), root)
    assert printed(root, [group], capsys) == []


@pytest.mark.parametrize("settings", [None, "tool = [", "tool = 1\n"])
def test_a_settings_file_that_cannot_be_read_gives_no_line(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    settings: str | None,
) -> None:
    monkeypatch.delenv("HARD_ENG_PUSH_REF", raising=False)
    root = old_project(tmp_path, STRICT)
    if settings is None:
        (root / "pyproject.toml").unlink()
    else:
        (root / "pyproject.toml").write_text(settings)
    assert printed(root, [template_group()], capsys) == []


@pytest.mark.parametrize("record", ["{", "[]", '{"files": 5}', '{"files": [1]}'])
def test_a_broken_record_of_the_installed_files_gives_no_line(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    record: str,
) -> None:
    monkeypatch.delenv("HARD_ENG_PUSH_REF", raising=False)
    root = old_project(tmp_path, STRICT)
    (root / SOURCE_FILE).parent.mkdir(exist_ok=True)
    (root / SOURCE_FILE).write_text(record)
    assert printed(root, [template_group()], capsys) == []


def test_a_long_word_in_the_command_is_no_file(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    monkeypatch.delenv("HARD_ENG_PUSH_REF", raising=False)
    root = old_project(tmp_path, STRICT)
    group = template_group()
    group["checks"][0]["command"].append("--" + "a" * 300)
    [line] = printed(root, [group], capsys)
    assert "1 own Python file in dot folders (.github)" in line


def test_a_check_of_one_gate_prints_no_line(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    monkeypatch.delenv("HARD_ENG_PUSH_REF", raising=False)
    root = old_project(tmp_path, STRICT)
    group = template_group()
    capsys.readouterr()
    validate_resolved(root, [group], 300, [group], group["checks"][0])
    assert capsys.readouterr().out == ""
