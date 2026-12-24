"""#1496: a tests gate that the kernel kills says that failed names can be missing and names the memory peak, and keeps its pytest folders off a memory-backed `/tmp`."""

import os
import re
import signal
import subprocess
import sys
import tempfile
from pathlib import Path

import pytest
from gate_times import MIB
from project_files import SANDBOX_UV_TOOLS

KILLED = """
import os
import signal
import time


def test_red():
    assert False


def test_green():
    pass


def test_red_too():
    assert False


def test_kill():
    time.sleep(2)
    os.killpg(0, signal.SIGKILL)
"""
QUIET = ["pytest", "-q", "-p", "no:cacheprovider"]
NO_NAME = (
    "\nHard Eng: the kill ended pytest early, so names of failed tests can be missing "
    "from the output above.\n"
)


@pytest.fixture
def gate(monkeypatch: pytest.MonkeyPatch) -> pytest.MonkeyPatch:
    for name in ("PYTEST_ADDOPTS", "PYTEST_PLUGINS", "PYTHONPATH", SANDBOX_UV_TOOLS):
        monkeypatch.delenv(name, raising=False)
    monkeypatch.setenv(
        "PATH", f"{Path(sys.executable).parent}{os.pathsep}{os.environ['PATH']}"
    )
    return monkeypatch


def gate_output(
    folder: Path, command: list[str], role: str = "tests"
) -> tuple[int, str]:
    from gitleaks_scan import run_gate_command

    with tempfile.TemporaryFile(mode="w+") as log:
        result = run_gate_command(role, command, folder, 120, log, log)
        log.seek(0)
        return result.returncode, log.read()


def unpinned(_role: object, words: list[str], *_: object) -> list[str]:
    return words


@pytest.mark.parametrize("workers", [[], ["-n", "1"]], ids=["serial", "xdist"])
def test_a_killed_tests_gate_says_that_no_failed_name_was_recorded(
    tmp_path: Path, gate: pytest.MonkeyPatch, workers: list[str]
) -> None:
    """Regression #1496: the kernel's kill left only the failure marks, and nothing said that the names are missing."""
    (tmp_path / "test_one.py").write_text(KILLED)
    code, output = gate_output(tmp_path, [*QUIET, *workers])
    assert code == -signal.SIGKILL, output
    assert output.endswith(NO_NAME), output


@pytest.mark.parametrize(
    ("role", "command", "code", "stopped", "added"),
    [
        ("tests", QUIET, 137, False, NO_NAME),
        ("tests", QUIET, -signal.SIGKILL, True, ""),
        ("tests", QUIET, -signal.SIGTERM, False, ""),
        ("tests", QUIET, 1, False, ""),
        ("tests", ["bun", "test"], -signal.SIGKILL, False, ""),
        ("lint", QUIET, -signal.SIGKILL, False, ""),
    ],
    ids=["shell-code", "stopped", "other-signal", "failed", "not-pytest", "not-tests"],
)
def test_only_a_killed_pytest_tests_gate_adds_a_line(
    tmp_path: Path,
    gate: pytest.MonkeyPatch,
    role: str,
    command: list[str],
    code: int,
    stopped: bool,
    added: str,
) -> None:
    import gitleaks_scan
    import process_group

    def ended(words: list[str], **_: object) -> subprocess.CompletedProcess[str]:
        if stopped:
            process_group.STOPPED.set()
        return subprocess.CompletedProcess(words, code)

    gate.setattr(gitleaks_scan, "run_in_group", ended)
    gate.setattr(gitleaks_scan, "with_pinned_bun", unpinned)
    try:
        assert gate_output(tmp_path, command, role) == (code, added)
    finally:
        process_group.STOPPED.clear()


def test_a_tests_gate_starts_pytest_with_the_command_and_environment_of_the_base(
    tmp_path: Path, gate: pytest.MonkeyPatch
) -> None:
    """A run that nobody kills must not differ: a plugin for the names changed passing runs."""
    import gitleaks_scan

    gate.setenv("PYTHONPATH", "own-folder")
    started: list[tuple[list[str], dict[str, str]]] = []

    def ended(
        words: list[str], *, env: dict[str, str], **_: object
    ) -> subprocess.CompletedProcess[str]:
        started.append((words, env))
        return subprocess.CompletedProcess(words, 0)

    gate.setattr(gitleaks_scan, "run_in_group", ended)
    results = [
        gate_output(tmp_path, QUIET, role) for role in ("tests", "tests-behind-utc")
    ]
    assert results == [(0, ""), (0, "")]
    (words, env), (_, plain) = started
    assert [word for word in words if not word.startswith("--basetemp=")] == QUIET
    # The rerun behind UTC sets its own zone.
    assert {**env, "TZ": ""} == {**plain, "TZ": ""}
    assert env["PYTHONPATH"] == "own-folder"


@pytest.mark.parametrize(
    ("peak", "cap", "added"),
    [
        (7600 * MIB, None, " The largest memory sampled for this gate was 7,600 MiB."),
        (
            MIB,
            2,
            (
                " The gate ran with at most 2 pytest workers, as the available memory "
                "allowed. The largest memory sampled for this gate was 1 MiB."
            ),
        ),
        (None, None, ""),
    ],
    ids=["peak", "cap-and-peak", "no-sample"],
)
def test_the_signal_note_names_the_sampled_memory_peak(
    monkeypatch: pytest.MonkeyPatch, peak: int | None, cap: int | None, added: str
) -> None:
    """Regression #1496: a kill for lack of memory did not say how much memory the gate held."""
    import gate_memory
    import process_group

    monkeypatch.setitem(vars(process_group.TRACKING), "key", "tests")
    monkeypatch.setattr(gate_memory.SAMPLER, "peaks", {"tests": peak} if peak else {})
    ended = "\nThis gate was ended by SIGKILL (signal 9) (exit -9)."
    assert process_group.stopped_note(-signal.SIGKILL, cap) == ended + added


def test_a_killed_gate_names_the_peak_that_the_runner_measured(
    tmp_path: Path, gate: pytest.MonkeyPatch
) -> None:
    import gate_memory
    import process_group

    held = "bytearray(b'x' * (64 * 1024 * 1024))"
    kill = "os.killpg(0, signal.SIGKILL)"
    code = f"import os, signal, time\nx = {held}\ntime.sleep(3)\n{kill}"
    with gate_memory.tracking("killed-gate"):
        ended, _ = gate_output(tmp_path, [sys.executable, "-c", code])
        note = process_group.stopped_note(ended)
    found = re.search(r"memory sampled for this gate was ([0-9,]+) MiB\.$", note)
    assert bool(found) == gate_memory.measurable(), note
    assert found is None or int(found[1].replace(",", "")) >= 64, note


def memory_tmp(
    root: Path, monkeypatch: pytest.MonkeyPatch, disk_type: str = "ext4"
) -> tuple[Path, Path]:
    """A temporary folder that the mount table calls memory-backed, and a disk folder beside it."""
    import project_files
    import temp_budget

    memory, disk = root / "memory", root / "disk"
    memory.mkdir()
    disk.mkdir()
    mounts = root / "mounts"
    mounts.write_text(
        f"/dev/root / ext4 rw 0 0\ntmpfs {memory} tmpfs rw 0 0\n"
        f"own {disk} {disk_type} rw 0 0\n"
    )
    monkeypatch.setattr(temp_budget, "MOUNTS", mounts, raising=False)
    monkeypatch.setattr(project_files, "DISK_TEMPORARY", disk, raising=False)
    monkeypatch.setattr(tempfile, "tempdir", str(memory))
    for name in ("TMPDIR", "TEMP", "TMP"):
        monkeypatch.delenv(name, raising=False)
    return memory, disk


def base_folder(folder: Path, command: list[str], role: str = "tests") -> str:
    """The `--basetemp` of the pytest run that the gate starts."""
    import gitleaks_scan

    started: list[str] = []

    def fake_group(words: list[str], **_: object) -> subprocess.CompletedProcess[str]:
        started.extend(words)
        return subprocess.CompletedProcess(words, 0)

    with pytest.MonkeyPatch.context() as patch:
        patch.setattr(gitleaks_scan, "run_in_group", fake_group)
        with (folder / "gate.log").open("w+") as log:
            gitleaks_scan.run_gate_command(role, command, folder, 30, log, log, 1024)
    return next(
        (word.partition("=")[2] for word in started if word.startswith("--basetemp")),
        "",
    )


def test_the_pytest_folder_of_a_tests_gate_leaves_a_memory_backed_temporary_folder(
    tmp_path: Path, gate: pytest.MonkeyPatch
) -> None:
    """Regression #1496: pytest kept its folders in a memory-backed `/tmp`, so the tests' files took memory from the run."""
    _, disk = memory_tmp(tmp_path, gate)
    base = Path(base_folder(tmp_path, QUIET))
    assert base.parent.parent == disk, base
    assert base.parent.name.startswith("hard-eng-gate-")
    assert list(disk.iterdir()) == []


@pytest.mark.parametrize(
    "case",
    [
        "TMPDIR",
        "TEMP",
        "TMP",
        "own-basetemp",
        "disk-tmp",
        "tmpfs",
        "ramfs",
        "devtmpfs",
        "closed-disk",
        "later-mount",
        "no-mounts",
    ],
)
def test_a_project_setting_or_a_disk_temporary_folder_keeps_the_pytest_folder(
    tmp_path: Path, gate: pytest.MonkeyPatch, case: str
) -> None:
    import temp_budget

    memory, disk = memory_tmp(
        tmp_path, gate, case if case.endswith(("tmpfs", "ramfs")) else "ext4"
    )
    command = QUIET
    if case.isupper():
        gate.setenv(case, str(memory))
    if case == "own-basetemp":
        command = [*QUIET, "--basetemp=kept"]
    if case == "disk-tmp":
        gate.setattr(tempfile, "tempdir", str(tmp_path))
    if case == "closed-disk":
        disk.rmdir()
    if case == "later-mount":
        with (tmp_path / "mounts").open("a") as mounts:
            mounts.write(f"own {memory} ext4 rw 0 0\n")
    if case == "no-mounts":
        gate.setattr(temp_budget, "MOUNTS", tmp_path / "absent", raising=False)
    base = base_folder(tmp_path, command)
    if case == "own-basetemp":
        assert base == "kept"
    else:
        assert Path(base).parent.parent == Path(tempfile.gettempdir()), base
    assert case == "closed-disk" or list(disk.iterdir()) == []


def test_the_sweep_removes_an_old_gate_folder_from_the_disk_folder(
    tmp_path: Path, gate: pytest.MonkeyPatch
) -> None:
    import stale_updates

    _, disk = memory_tmp(tmp_path, gate)
    old = disk / "hard-eng-gate-abcd_123"
    (old / "pytest-temp").mkdir(parents=True)
    os.utime(old, (0, 0))
    recent = disk / "hard-eng-gate-wxyz_789"
    recent.mkdir()
    stale_updates.sweep_temporary()
    assert (old.exists(), recent.exists()) == (False, True)


def test_the_sweep_takes_only_folders_of_the_tests_gate_from_the_disk_folder(
    tmp_path: Path, gate: pytest.MonkeyPatch
) -> None:
    """No hook makes another folder there, so a person made it."""
    import stale_updates
    from tidy_guards import push_copies

    _, disk = memory_tmp(tmp_path, gate)
    words = ("update", "push", "gitleaks", "seal-4242", "rules", "red", "zone")
    kept = [disk / f"hard-eng-{word}-abcd_123" for word in words]
    kept += [
        disk / "hard-eng-gate-analysis",
        push_copies(disk) / "hard-eng-push-a_1234567",
    ]
    for path in kept:
        path.mkdir(parents=True)
        os.utime(path, (0, 0))
    stale_updates.sweep_temporary()
    assert [path.name for path in kept if not path.exists()] == []


def test_the_sweep_reads_the_disk_folder_as_the_temporary_folder_when_it_is_that(
    tmp_path: Path, gate: pytest.MonkeyPatch
) -> None:
    import stale_updates

    _, disk = memory_tmp(tmp_path, gate)
    gate.setattr(tempfile, "tempdir", str(disk))
    old = disk / "hard-eng-red-abcd_123"
    old.mkdir()
    os.utime(old, (0, 0))
    stale_updates.sweep_temporary()
    assert not old.exists()
