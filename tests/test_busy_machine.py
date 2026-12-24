"""#1436: a gate limit judges the gate's own work, so a busy machine does not stop a gate that is not slow."""

import os
import subprocess
import sys
import time
from pathlib import Path
from types import ModuleType
from typing import cast
from unittest.mock import Mock

import gate_memory
import gate_times
import gitleaks_scan
import pytest
import untrusted_input
from conftest import configure, gate
from gate_config import Gate, Group


@pytest.fixture
def busy(monkeypatch: pytest.MonkeyPatch) -> Mock:
    """A machine with 64 cores and ten times that load, on which this check is not a hosted run. The gate works a fifth of the time; its CPU clock is the answer of the mock."""
    for name in ("CI", "GITHUB_ACTIONS", "GITLAB_CI"):
        monkeypatch.delenv(name, raising=False)
    monkeypatch.setattr(os, "getloadavg", Mock(return_value=(640.0, 640.0, 640.0)))
    monkeypatch.setattr(os, "cpu_count", Mock(return_value=64))
    monkeypatch.setattr(gate_times, "LOOK_SECONDS", 1.0, raising=False)
    began = time.monotonic()

    def used(_leader: int) -> float:
        return (time.monotonic() - began) / 5

    clock = Mock(side_effect=used)
    monkeypatch.setattr(gate_memory, "session_seconds", clock, raising=False)
    return clock


def runs(seconds: float) -> list[str]:
    return [sys.executable, "-c", f"import time; time.sleep({seconds})"]


def stopped_after(command: list[str], limit: float, folder: Path) -> tuple[float, str]:
    """The seconds that a gate command got before its stop, and the note of its work."""
    with (
        (folder / "gate.log").open("w+") as log,
        pytest.raises(subprocess.TimeoutExpired) as stop,
    ):
        gitleaks_scan.run_gate_command("lint", command, folder, limit, log, log)
    return stop.value.timeout, "; ".join(getattr(stop.value, "__notes__", []))


@pytest.mark.usefixtures("busy")
def test_a_gate_that_a_busy_machine_holds_back_goes_on_and_passes(
    runner: ModuleType, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    held: dict[str, object] = {**gate("suite", ""), "command": runs(6)}
    configure(tmp_path, [held])
    assert runner.check(timeout=4) == 0
    said = capsys.readouterr().out
    assert "Hard Eng: this machine is busy (load 640 on 64 cores)." in said
    assert "CPU seconds in its limit of 4s, so it may take up to 12s.\n" in said
    assert "PASS suite" in said


@pytest.mark.usefixtures("busy")
def test_a_run_that_a_busy_machine_held_back_leaves_the_rest_its_time(
    tmp_path: Path,
) -> None:
    left = gate_times.time_left(["scan"], 2)
    with (tmp_path / "log").open("w+") as log:
        done = gitleaks_scan.run_gate_command("lint", runs(3), tmp_path, 2, log, log)
    assert done.returncode == 0
    assert 1 < left() <= 2


@pytest.mark.usefixtures("busy")
def test_a_project_after_one_that_a_busy_machine_held_back_starts(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(
        untrusted_input, "typescript_projects", Mock(return_value=[["a"], ["b"]])
    )
    group: Group = {"path": ".", "language": "javascript", "checks": []}
    types = cast(Gate, {"name": "types", "role": "types"})
    with (tmp_path / "log").open("w+") as log:
        result = runner.run_projects(group, types, runs(3), tmp_path, 2, log, log)
    assert result.returncode == 0


@pytest.mark.usefixtures("busy")
def test_a_gate_that_the_wall_guard_stops_names_its_own_work(
    runner: ModuleType, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    held: dict[str, object] = {**gate("suite", ""), "command": runs(60)}
    configure(tmp_path, [held])
    assert runner.check(timeout=2) == 1
    said = capsys.readouterr().out
    [note] = [line for line in said.splitlines() if "stopped at its limit" in line]
    assert "; no recent pass is recorded; it used " in note
    assert (
        " CPU seconds in 6s on a busy machine (load 640 on 64 cores), "
        "and the wall guard stopped it; run it alone: `"
    ) in note


def test_a_gate_that_stands_still_stops_at_the_next_look(
    busy: Mock, tmp_path: Path
) -> None:
    busy.configure_mock(side_effect=None, return_value=1.5)
    spent, note = stopped_after(runs(60), 2, tmp_path)
    assert (spent, note) == (
        3,
        "it used 1.5 CPU seconds in 3s on a busy machine (load 640 on 64 cores), and it did almost no work at the end",
    )


def test_a_gate_whose_own_work_is_over_the_budget_stops_at_its_limit(
    busy: Mock, tmp_path: Path
) -> None:
    busy.configure_mock(side_effect=None, return_value=64.0)
    assert stopped_after(runs(60), 1, tmp_path) == (
        1,
        "it used 64.0 CPU seconds in 1s on a busy machine (load 640 on 64 cores), and that is slow on a free machine too",
    )


@pytest.mark.parametrize("case", ["free", "ci", "stop", "no-cpu-time"])
def test_a_gate_stops_at_its_limit_as_before(
    busy: Mock, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, case: str
) -> None:
    busy.configure_mock(
        side_effect=None, return_value=None if case == "no-cpu-time" else 0.2
    )
    if case == "free":
        monkeypatch.setattr(os, "getloadavg", Mock(return_value=(64.0, 64.0, 64.0)))
    elif case == "ci":
        monkeypatch.setenv("CI", "true")
    elif case == "stop":
        monkeypatch.setattr(gate_times, "STOP_LOOK", ["first"])
    load = " on a busy machine (load 640 on 64 cores)"
    shown = {"free": "it used 0.2 CPU seconds in 1s", "no-cpu-time": ""}
    assert stopped_after(runs(60), 1, tmp_path) == (
        1,
        shown.get(case, f"{shown['free']}{load}"),
    )


@pytest.mark.parametrize(
    ("spent", "used", "machine", "left"),
    [
        (600, 10, (8.0, 8), 0),
        (600, 10, (0.0, 8), 0),
        (600, 10, (12.0, 8), 30),
        (880, 10, (12.0, 8), 20),
        (900, 10, (12.0, 8), 0),
        (600, 10, (800.0, 8), 30),
        (1790, 10, (800.0, 8), 10),
        (1800, 10, (800.0, 8), 0),
        (600, 4799, (800.0, 8), 30),
        (600, 4800, (800.0, 8), 0),
    ],
)
def test_the_seconds_past_a_limit_follow_the_table(
    spent: float, used: float, machine: tuple[float, int], left: float
) -> None:
    """The limit is 600 s: no more time on a free machine, at the guard, or once the CPU time is 600 s on each of 8 cores."""
    assert gate_times.seconds_left(600, spent, used, machine) == left


def test_the_work_of_a_gate_counts_its_ended_children(tmp_path: Path) -> None:
    """The real clock: this system shows it in /proc, or the answer is none."""
    ended = tmp_path / "ended"
    child = "import time\nwhile time.process_time() < 0.5: pass"
    code = (
        "import pathlib, subprocess, sys, time; "
        f"subprocess.run([sys.executable, '-c', {child!r}], check=True); "
        f"pathlib.Path({str(ended)!r}).touch(); time.sleep(60)"
    )
    process = subprocess.Popen([sys.executable, "-c", code], start_new_session=True)
    try:
        deadline = time.monotonic() + 60
        while not ended.exists() and time.monotonic() < deadline:
            time.sleep(0.05)
        used = gate_memory.session_seconds(process.pid)
    finally:
        process.kill()
        process.wait()
    if gate_memory.measurable():
        assert used is not None
        assert 0.5 <= used < 30
    else:
        assert used is None
