"""HE-TEST-SETUP-ONCE: a tests gate whose tests each make their own copy of a costly setup fails with the copies named; one shared copy passes; old test folders go only when no run holds them."""

import getpass
import os
import subprocess
import sys
from pathlib import Path
from typing import cast

import pytest
from gate_config import Gate, Group

EACH_COPY = """
def make(folder):
    folder.mkdir()
    (folder / "tool.bin").write_bytes(bytes(600 * 1024))


def test_a(tmp_path):
    make(tmp_path / "install")


def test_b(tmp_path):
    make(tmp_path / "install")


def test_c(tmp_path):
    make(tmp_path / "install")
"""
SHARED_COPY = """
import pytest


@pytest.fixture(scope="session")
def install(tmp_path_factory):
    folder = tmp_path_factory.mktemp("install")
    (folder / "tool.bin").write_bytes(bytes(600 * 1024))
    return folder


def test_a(install):
    assert (install / "tool.bin").is_file()


def test_b(install):
    assert (install / "tool.bin").is_file()


def test_c(install):
    assert (install / "tool.bin").is_file()
"""


def gate_of(**extra: object) -> Gate:
    command = [sys.executable, "-m", "pytest", "-q", "-p", "no:cacheprovider"]
    return cast(Gate, {"name": "tests", "role": "tests", "command": command, **extra})


def run_tests_gate(tmp_path: Path, tests: str, gate: Gate) -> tuple[int, str]:
    import gate_runner

    project = tmp_path / "project"
    (project / "tests").mkdir(parents=True)
    (project / "tests/test_setup.py").write_text(tests)
    group: Group = {"path": ".", "language": "python", "checks": [gate]}
    log = tmp_path / "gate.log"
    with log.open("w+") as stderr:
        result = gate_runner.run_projects(
            group, gate, gate["command"], project, 120, stderr, stderr
        )
    return result.returncode, log.read_text()


def test_tests_that_each_copy_a_setup_fail_the_gate_with_the_copies_named(
    tmp_path: Path,
) -> None:
    """HE-TEST-SETUP-ONCE: tests that each copy a setup fail the gate, which names the copies."""
    code, output = run_tests_gate(tmp_path, EACH_COPY, gate_of(temp_budget_mb=1))
    assert code == 1
    assert "HE-TEST-SETUP-ONCE" in output
    assert "over the 1 MB budget" in output
    assert "test_a0" in output and "test_b0" in output


def test_tests_that_share_one_setup_pass_the_same_budget(tmp_path: Path) -> None:
    code, output = run_tests_gate(tmp_path, SHARED_COPY, gate_of(temp_budget_mb=1))
    assert code == 0, output
    assert "HE-TEST-SETUP-ONCE" not in output


def test_the_default_budget_passes_a_small_suite_and_the_gate_removes_its_folder(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import tempfile

    gates = tmp_path / "gate-temp"
    gates.mkdir()
    monkeypatch.setattr(tempfile, "tempdir", str(gates))
    code, output = run_tests_gate(tmp_path, EACH_COPY, gate_of())
    assert code == 0, output
    assert list(gates.iterdir()) == []


@pytest.mark.parametrize(
    ("gate", "refused"),
    [
        (gate_of(temp_budget_mb=512), False),
        (gate_of(temp_budget_mb=2048), False),
        (gate_of(temp_budget_mb=2049), True),
        (gate_of(temp_budget_mb=0), True),
        (gate_of(temp_budget_mb="512"), True),
        (gate_of(temp_budget_mb=True), True),
        (gate_of(temp_budget_mb=512, role="lint"), True),
    ],
)
def test_a_gate_may_only_lower_the_budget_of_a_tests_gate(
    gate: Gate, refused: bool
) -> None:
    import temp_budget

    if refused:
        with pytest.raises(ValueError, match="temp_budget_mb must be 1 to 2048"):
            temp_budget.validate_budget(gate)
    else:
        temp_budget.validate_budget(gate)


def test_a_command_that_names_its_own_base_folder_is_left_as_it_is(
    tmp_path: Path,
) -> None:
    import temp_budget

    own = ["pytest", "--basetemp=/elsewhere"]
    assert temp_budget.owned_command(own, tmp_path) == (own, None)
    assert temp_budget.owned_command(["npm", "test"], tmp_path) == (
        ["npm", "test"],
        None,
    )


def test_cleanup_removes_only_test_folders_that_no_run_holds(tmp_path: Path) -> None:
    import temp_budget

    runs = tmp_path / f"pytest-of-{getpass.getuser()}"
    dead = subprocess.Popen(["true"])
    dead.wait()
    for name, lock in [
        ("pytest-1", None),
        ("pytest-2", str(dead.pid)),
        ("pytest-3", str(os.getpid())),
    ]:
        (runs / name).mkdir(parents=True)
        (runs / name / "big.bin").write_bytes(bytes(1024))
        if lock is not None:
            (runs / name / ".lock").write_text(lock)
    (runs / "pytest-current").symlink_to(runs / "pytest-3")
    note = temp_budget.remove_old_test_folders(tmp_path)
    assert sorted(path.name for path in runs.iterdir()) == [
        "pytest-3",
        "pytest-current",
    ]
    assert note == "Removed 2 old test folders (0.0 MB)."
    assert temp_budget.remove_old_test_folders(tmp_path / "none") is None


def test_cleanup_removes_a_read_only_test_folder_and_reports_only_what_went(
    tmp_path: Path,
) -> None:
    import temp_budget

    runs = tmp_path / f"pytest-of-{getpass.getuser()}"
    locked = runs / "pytest-1" / "test_a0"
    locked.mkdir(parents=True)
    (locked / "tool.bin").write_bytes(bytes(1024))
    locked.chmod(0o555)
    (runs / "pytest-1").chmod(0o555)
    assert temp_budget.remove_old_test_folders(tmp_path) == (
        "Removed 1 old test folders (0.0 MB)."
    )
    assert not (runs / "pytest-1").exists()
    (runs / "pytest-2").mkdir()
    runs.chmod(0o555)
    try:
        assert temp_budget.remove_old_test_folders(tmp_path) is None
        assert (runs / "pytest-2").exists()
        assert runs.stat().st_mode & 0o777 == 0o555
    finally:
        runs.chmod(0o755)


@pytest.mark.parametrize(
    ("names", "folder"),
    [
        ({"LOGNAME": "runner"}, "pytest-of-runner"),
        ({"LOGNAME": "runner", "USER": "other"}, "pytest-of-runner"),
        ({}, "pytest-of-unknown"),
    ],
)
def test_cleanup_looks_where_pytest_names_its_folder(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, names: dict[str, str], folder: str
) -> None:
    import temp_budget

    for name in ("LOGNAME", "USER", "LNAME", "USERNAME"):
        monkeypatch.delenv(name, raising=False)
    for name, value in names.items():
        monkeypatch.setenv(name, value)
    if not names:

        def no_account() -> str:
            raise OSError

        monkeypatch.setattr(getpass, "getuser", no_account)
    run = tmp_path / folder / "pytest-1"
    run.mkdir(parents=True)
    assert temp_budget.old_test_folders(tmp_path) == [run]
