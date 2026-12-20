"""HE-TEST-SETUP-ONCE: a tests gate whose tests each make their own copy of a costly setup fails with the copies named; one shared copy passes; old test folders go only when no run holds them."""

import getpass
import os
import signal
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import cast

import pytest
from conftest import SOURCE
from gate_config import Gate, Group
from project_files import SANDBOX_UV_TOOLS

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


GIB = 1024**3
AUTO = ["uv", "run", "--no-sync", "pytest", "-n", "auto"]
CHILD_RUNS = """
import subprocess
import sys


def test_a_child_pytest_with_no_xdist_runs(tmp_path):
    (tmp_path / "pytest.ini").write_text("[pytest]\\n")
    (tmp_path / "test_inner.py").write_text("def test_inner():\\n    assert True\\n")
    inner = [sys.executable, "-m", "pytest", "-p", "no:xdist", "-p", "no:cacheprovider"]
    ran = subprocess.run([*inner, str(tmp_path)], capture_output=True, text=True)
    assert ran.returncode == 0, ran.stdout + ran.stderr
"""


def eight_cpus() -> int:
    return 8


@pytest.fixture
def plain(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> pytest.MonkeyPatch:
    import process_group

    for name in ("PYTEST_ADDOPTS", "PYTEST_XDIST_AUTO_NUM_WORKERS", SANDBOX_UV_TOOLS):
        monkeypatch.delenv(name, raising=False)
    monkeypatch.setenv("PYTHON_CPU_COUNT", "4")
    monkeypatch.setenv(
        "PATH", f"{Path(sys.executable).parent}{os.pathsep}{os.environ['PATH']}"
    )
    monkeypatch.setattr(os, "cpu_count", eight_cpus)
    monkeypatch.setattr(process_group.TRACKING, "cap", None, raising=False)
    (tmp_path / "pytest.ini").write_text("[pytest]\n")
    return monkeypatch


def gate_words(
    monkeypatch: pytest.MonkeyPatch,
    folder: Path,
    memory: int | None,
    gate: tuple[str, list[str]] = ("tests", AUTO),
    code: int = 0,
    space: int | None = None,
) -> tuple[list[list[str]], list[dict[str, str]], int]:
    import gate_schedule
    import gitleaks_scan

    started: list[list[str]] = []
    environments: list[dict[str, str]] = []
    reads: list[int | None] = []

    def memory_read() -> int | None:
        reads.append(memory)
        return memory

    def fake_group(
        words: list[str], *, env: dict[str, str] | None = None, **_: object
    ) -> subprocess.CompletedProcess[str]:
        started.append(list(words))
        environments.append(dict(env or {}))
        return subprocess.CompletedProcess(words, code)

    monkeypatch.setattr(gate_schedule, "available_memory_bytes", memory_read)
    monkeypatch.setattr(gitleaks_scan, "run_in_group", fake_group)
    with tempfile.TemporaryFile(mode="w+") as log:
        gitleaks_scan.run_gate_command(*gate, folder, 30, log, log, space)
    return started, environments, len(reads)


def real_workers(
    monkeypatch: pytest.MonkeyPatch, folder: Path, memory: int | None
) -> str:
    import gate_schedule
    import gitleaks_scan

    def memory_read() -> int | None:
        return memory

    monkeypatch.setattr(gate_schedule, "available_memory_bytes", memory_read)
    command = ["pytest", "-n", "auto", "-p", "no:cacheprovider"]
    with tempfile.TemporaryFile(mode="w+") as log:
        result = gitleaks_scan.run_gate_command("tests", command, folder, 120, log, log)
        log.seek(0)
        output = log.read()
    assert result.returncode == 0, output
    return next(line for line in output.splitlines() if line.startswith("created:"))


def test_a_tests_gate_on_a_small_machine_starts_pytest_with_the_cap_its_memory_books(
    tmp_path: Path, plain: pytest.MonkeyPatch
) -> None:
    started, environments, reads = gate_words(plain, tmp_path, 6 * GIB)
    assert started == [[*AUTO[:4], "--maxprocesses=3", "-n", "auto"]]
    assert reads == 1
    unknown = gate_words(plain, tmp_path, None)[1]
    same_environment = environments == unknown
    assert same_environment
    caps = [gate_words(plain, tmp_path, size * GIB)[0][0][4] for size in (4, 1)]
    assert caps == ["--maxprocesses=2", "--maxprocesses=1"]


@pytest.mark.parametrize(
    "count",
    [
        ["-n", "auto"],
        ["-nauto"],
        ["-n=auto"],
        ["--numprocesses", "auto"],
        ["--numprocesses=auto"],
        ["-n", "logical"],
        ["-nlogical"],
        ["-n=logical"],
        ["--numprocesses", "logical"],
        ["--numprocesses=logical"],
        ["-n", "4", "-n", "auto"],
    ],
)
def test_each_spelling_of_an_automatic_worker_count_gets_the_cap(
    tmp_path: Path, plain: pytest.MonkeyPatch, count: list[str]
) -> None:
    started = gate_words(plain, tmp_path, 6 * GIB, ("tests", ["pytest", *count]))[0]
    assert started == [["pytest", "--maxprocesses=3", *count]]


@pytest.mark.parametrize(
    ("role", "command", "variables", "memory", "reads"),
    [
        ("lint", AUTO, {}, 4 * GIB, 0),
        ("tests", ["tool", "-n", "auto"], {}, 4 * GIB, 0),
        ("tests", ["pytest"], {}, 4 * GIB, 0),
        ("tests", ["pytest", "-n", "4"], {}, 4 * GIB, 0),
        ("tests", [*AUTO, "-n", "4"], {}, 4 * GIB, 0),
        ("tests", [*AUTO, "--maxprocesses=3"], {}, 4 * GIB, 1),
        ("tests", [*AUTO, "--maxprocesses", "3"], {}, 4 * GIB, 1),
        ("tests", AUTO, {}, None, 1),
        ("tests", AUTO, {}, 16 * GIB, 1),
        ("tests", [*AUTO[:3], "--directory", "app", *AUTO[3:]], {}, 4 * GIB, 1),
        ("tests", [*AUTO, "-o", "cache_dir=x"], {}, 4 * GIB, 1),
        ("tests", [*AUTO, "-c", "other.ini"], {}, 4 * GIB, 1),
        ("tests", AUTO, {"PYTEST_ADDOPTS": "-p no:cacheprovider"}, 4 * GIB, 1),
        ("tests", AUTO, {"PYTEST_XDIST_AUTO_NUM_WORKERS": "4"}, 4 * GIB, 1),
    ],
)
def test_one_case_for_each_line_of_the_closed_rule_keeps_the_command(
    tmp_path: Path,
    plain: pytest.MonkeyPatch,
    role: str,
    command: list[str],
    variables: dict[str, str],
    memory: int | None,
    reads: int,
) -> None:
    import shard_discovery

    settings: list[Path] = []

    def settings_read(
        directory: Path, paths: list[Path]
    ) -> tuple[Path, str, dict[str, object]]:
        settings.append(directory)
        return directory, "", {}

    plain.setattr(shard_discovery, "pytest_config_for_paths", settings_read)
    for name, value in variables.items():
        plain.setenv(name, value)
    started, _, memory_reads = gate_words(plain, tmp_path, memory, (role, command))
    assert started == [command]
    assert (memory_reads, settings) == (reads, [])


def test_a_settings_file_beside_the_test_paths_that_caps_the_workers_keeps_the_command(
    tmp_path: Path, plain: pytest.MonkeyPatch
) -> None:
    (tmp_path / "tests").mkdir()
    (tmp_path / "tests" / "pytest.ini").write_text(
        "[pytest]\naddopts = --maxprocesses=1\n"
    )
    command = ["pytest", "-n", "auto", "tests"]
    assert gate_words(plain, tmp_path, 4 * GIB, ("tests", command))[0] == [command]
    (tmp_path / "pytest.ini").write_text("[pytest]\naddopts = --maxprocesses=1\n")
    assert gate_words(plain, tmp_path, 4 * GIB)[0] == [AUTO]
    (tmp_path / "pytest.ini").unlink()
    for folder in ("a", "b"):
        (tmp_path / folder).mkdir()
    (tmp_path / "b" / "pytest.ini").write_text("[pytest]\naddopts = --maxprocesses=1\n")
    command = ["pytest", "-n", "auto", "a", "b"]
    assert gate_words(plain, tmp_path, 4 * GIB, ("tests", command))[0] == [command]


def test_a_doctest_file_that_the_path_reader_does_not_take_keeps_the_command(
    tmp_path: Path, plain: pytest.MonkeyPatch
) -> None:
    (tmp_path / "pytest.ini").write_text("[pytest]\naddopts = --maxprocesses=1\n")
    for folder in ("tests", "docs"):
        (tmp_path / folder).mkdir()
    (tmp_path / "tests" / "pytest.ini").write_text("[pytest]\n")
    (tmp_path / "docs" / "usage.txt").write_text(">>> 1\n1\n")
    command = ["pytest", "-n", "auto", "tests", "docs/usage.txt"]
    assert gate_words(plain, tmp_path, 4 * GIB, ("tests", command))[0] == [command]


def test_an_argument_file_that_the_path_reader_does_not_take_keeps_the_command(
    tmp_path: Path, plain: pytest.MonkeyPatch
) -> None:
    (tmp_path / "ci-args.txt").write_text("-o\naddopts=--maxprocesses=1\n")
    command = ["pytest", "-n", "auto", "@ci-args.txt"]
    assert gate_words(plain, tmp_path, 4 * GIB, ("tests", command))[0] == [command]


def test_an_override_of_the_worker_limit_keeps_the_command(
    tmp_path: Path, plain: pytest.MonkeyPatch
) -> None:
    command = [*AUTO, "-o", "addopts=--maxprocesses=1"]
    assert gate_words(plain, tmp_path, 4 * GIB, ("tests", command))[0] == [command]
    for value in ("--maxprocesses=1", "-o addopts=--maxprocesses=1"):
        plain.setenv("PYTEST_ADDOPTS", value)
        assert gate_words(plain, tmp_path, 4 * GIB)[0] == [AUTO]


def test_a_launcher_that_sets_the_worker_variables_keeps_the_command(
    tmp_path: Path, plain: pytest.MonkeyPatch
) -> None:
    for setting in (
        "PYTEST_ADDOPTS=--maxprocesses=1",
        "PYTEST_XDIST_AUTO_NUM_WORKERS=4",
    ):
        command = ["env", setting, "pytest", "-n", "auto"]
        assert gate_words(plain, tmp_path, 4 * GIB, ("tests", command))[0] == [command]


def test_the_launchers_that_hard_eng_writes_get_the_cap(
    tmp_path: Path, plain: pytest.MonkeyPatch
) -> None:
    import json

    from python_setup import parallel_pytest, python_gate_command

    def tests_gate(path: Path) -> list[str]:
        gates = json.loads(path.read_text())["packages"]
        return next(
            c["command"] for g in gates for c in g["checks"] if c.get("role") == "tests"
        )

    template = tests_gate(SOURCE / ".agents/skills/he/templates/hard-eng.python.json")
    commands = [tests_gate(SOURCE / "hard-eng.gates.json")]
    for manager in ("uv", "poetry"):
        gate: Gate = {
            "name": "tests",
            "role": "tests",
            "command": python_gate_command(template, manager),
        }
        parallel_pytest({"path": ".", "language": "python", "checks": [gate]})
        commands.append(gate["command"])
    for command in commands:
        start = len(command) - command[::-1].index("pytest")
        capped = [*command[:start], "--maxprocesses=2", *command[start:]]
        assert gate_words(plain, tmp_path, 4 * GIB, ("tests", command))[0] == [capped]


def test_a_real_tests_gate_with_a_cap_of_two_starts_two_workers_and_its_children_run(
    tmp_path: Path, plain: pytest.MonkeyPatch
) -> None:
    (tmp_path / "test_child.py").write_text(CHILD_RUNS)
    assert real_workers(plain, tmp_path, 4 * GIB) == "created: 2/2 workers"


def test_a_real_tests_gate_on_a_large_machine_starts_the_same_workers_as_with_no_cap(
    tmp_path: Path, plain: pytest.MonkeyPatch
) -> None:
    (tmp_path / "test_one.py").write_text("def test_one():\n    assert True\n")
    capped = real_workers(plain, tmp_path, 16 * GIB)
    assert (capped, real_workers(plain, tmp_path, None)) == (
        "created: 4/4 workers",
        "created: 4/4 workers",
    )


def test_a_shard_run_gets_the_cap_right_after_its_pytest_word(
    tmp_path: Path, plain: pytest.MonkeyPatch
) -> None:
    (tmp_path / "tests").mkdir()
    (tmp_path / "tests" / "test_a.py").write_text("def test_a():\n    assert True\n")
    shard = [*AUTO, "--cov-fail-under=0", "--", "tests/test_a.py"]
    started = gate_words(plain, tmp_path, 4 * GIB, ("tests", shard))[0]
    assert started == [[*AUTO[:4], "--maxprocesses=2", *shard[4:]]]
    rerun = [*AUTO, "--junitxml=rerun.xml", "tests/test_a.py"]
    behind = gate_words(plain, tmp_path, 4 * GIB, ("tests-behind-utc", rerun))[0]
    assert behind == [[*AUTO[:4], "--maxprocesses=2", *rerun[4:]]]
    budget = gate_words(plain, tmp_path, 4 * GIB, space=GIB)[0][0]
    assert budget[:7] == [*AUTO[:4], "--maxprocesses=2", "-n", "auto"]
    assert budget[7].startswith("--basetemp=")
    assert len(budget) == 8


def test_a_killed_tests_gate_names_its_cap_in_the_signal_note(
    tmp_path: Path, plain: pytest.MonkeyPatch
) -> None:
    from process_group import gate_status_line

    group: Group = {"path": ".", "language": "python", "checks": []}
    gate: Gate = {"name": "tests", "role": "tests", "command": AUTO}

    def status(memory: int | None) -> str:
        gate_words(plain, tmp_path, memory, code=-signal.SIGKILL)
        outcome = (-signal.SIGKILL, False)
        return gate_status_line((group, gate), outcome, (1.0, 30.0), (True, AUTO, None))

    head = "FAIL tests (exit -9; elapsed 1.000s; limit 30s per command) @ .\n"
    ended = "This gate was ended by SIGKILL (signal 9) (exit -9)."
    assert status(6 * GIB) == (
        f"{head}{ended} The gate ran with at most 3 pytest workers, as the "
        "available memory allowed."
    )
    assert status(GIB) == (
        f"{head}{ended} The gate ran with at most 1 pytest worker, as the "
        "available memory allowed."
    )
    assert status(None) == f"{head}{ended}"
