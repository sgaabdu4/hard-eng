"""#1455: a run that has no base scans the secret history of its own branch, not of every remote branch and tag."""

import subprocess
from pathlib import Path
from types import ModuleType
from unittest.mock import Mock

import gate_times
import gitleaks_scan
import pytest
from conftest import commit, git, pin_ruff
from gate_config import Group
from test_secrets_history_range import KEY, SINCE, history_project

MARK = ".hooks/hard-eng.py"


def two_tasks(root: Path) -> tuple[Path, str]:
    """A project whose remote holds Hard Eng on `main`, a secret on another task's branch and on a tag, and a clean task branch checked out here."""
    project = history_project(root, {})
    (project / ".hooks").mkdir()
    (project / MARK).write_text("print('installed')\n")
    pin_ruff(project, "0.0.1")
    point = commit(project, "install Hard Eng")
    git(project, "remote", "add", "origin", "https://github.com/acme/widget.git")
    git(project, "update-ref", "refs/remotes/origin/main", point)
    git(project, "switch", "-qc", "other")
    (project / "other.txt").write_text(KEY)
    commit(project, "another task")
    git(project, "update-ref", "refs/remotes/origin/other", "HEAD")
    git(project, "tag", "other-build")
    git(project, "switch", "-qc", "task", point)
    git(project, "branch", "-qD", "other")
    (project / "own.txt").write_text("own work\n")
    commit(project, "task")
    return project, point


@pytest.fixture
def tasks(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> tuple[Path, str]:
    """The project, run as on a person's machine: a CI run keeps the wide scan."""
    from gitleaks_entries import ensure_gitleaks

    ensure_gitleaks(900)
    for name in ("CI", "GITHUB_ACTIONS"):
        monkeypatch.delenv(name, raising=False)
    made = two_tasks(tmp_path)
    monkeypatch.setitem(runner.__dict__, "ROOT", made[0])
    return made


def own_secret(project: Path) -> None:
    (project / "leak.txt").write_text(KEY)
    commit(project, "a secret on the task branch")
    git(project, "rm", "-q", "leak.txt")
    git(project, "commit", "-qm", "remove the secret")


def history(project: Path, role: str = "secrets-history") -> list[Group]:
    import gate_config

    groups = gate_config.load_groups(project, all_groups=True)
    return [
        {**group, "checks": [gate for gate in group["checks"] if gate["role"] == role]}
        for group in groups
    ]


def scope(groups: list[Group]) -> str:
    [word] = [
        word
        for group in groups
        for gate in group["checks"]
        for word in gate["command"]
        if word.startswith("--log-opts=")
    ]
    return word


def run(runner: ModuleType, name: str) -> int:
    if name == "check":
        return runner.check(verify_plan=False)
    return runner.adopt(update=name == "adopt --update")


@pytest.mark.parametrize("name", ["check", "adopt", "adopt --update"])
def test_a_run_with_no_base_skips_the_secret_of_another_branch(
    runner: ModuleType,
    tasks: tuple[Path, str],
    capsys: pytest.CaptureFixture[str],
    name: str,
) -> None:
    """The update runs only the gates that it changed, so its branch changes the options of the history gate."""
    if name == "adopt --update":
        path = tasks[0] / "hard-eng.gates.json"
        path.write_text(path.read_text().replace("--no-banner", "--no-color"))
        commit(tasks[0], "an update changes the history gate")
    assert run(runner, name) == 0
    said = capsys.readouterr().out
    assert f"{SINCE}{tasks[1][:7]}.\n" in said
    assert "PASS secrets-history" in said


@pytest.mark.parametrize("name", ["check", "adopt"])
def test_a_run_with_no_base_finds_a_secret_that_its_own_branch_removed(
    runner: ModuleType,
    tasks: tuple[Path, str],
    capsys: pytest.CaptureFixture[str],
    name: str,
) -> None:
    own_secret(tasks[0])
    assert run(runner, name) == 1
    assert "FAIL secrets-history" in capsys.readouterr().out


@pytest.mark.parametrize(
    "case", ["push", "ci", "first install", "no remote base", "only a local base"]
)
def test_every_other_run_keeps_the_wide_scan(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, case: str
) -> None:
    project, point = two_tasks(tmp_path)
    if case == "push":
        monkeypatch.setenv("HARD_ENG_PUSH_REF", "refs/heads/task")
    elif case == "ci":
        monkeypatch.setenv("CI", "true")
    elif case == "first install":
        before = git(project, "rev-parse", f"{point}^")
        git(project, "update-ref", "refs/remotes/origin/main", before)
    else:
        git(project, "update-ref", "-d", "refs/remotes/origin/main")
        if case == "no remote base":
            git(project, "branch", "-qD", "main")
    groups = gate_times.owed(project, None, history(project))
    assert scope(groups) == gitleaks_scan.PUSHABLE


def test_a_base_from_the_caller_stays_as_it_is(tmp_path: Path) -> None:
    project, _ = two_tasks(tmp_path)
    named = gate_times.owed(project, "0" * 40, history(project))
    assert scope(named) == gitleaks_scan.PUSHABLE


def test_a_run_without_the_shared_history_gate_asks_git_nothing(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project, _ = two_tasks(tmp_path)
    groups = history(project, "secrets-files")
    monkeypatch.setattr(subprocess, "run", Mock(side_effect=AssertionError))
    monkeypatch.setattr(subprocess, "check_output", Mock(side_effect=AssertionError))
    assert gate_times.owed(project, None, groups) == groups
