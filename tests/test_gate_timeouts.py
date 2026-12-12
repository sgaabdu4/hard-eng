"""A gate stopped at its limit says so, with its recent passes and the command that timed out."""

import errno
import json
import subprocess
import tempfile
from pathlib import Path
from types import ModuleType, TracebackType

import failed_gates
import gate_times
import pytest
from conftest import hang_one_check, pass_one_check
from gate_config import Gate, Group


def test_a_gate_that_stops_at_its_limit_names_its_recent_passes_and_its_command(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    pass_one_check(runner, tmp_path, monkeypatch)
    hang_one_check(tmp_path)
    capsys.readouterr()
    assert runner.check(timeout=120) == 1
    shown = capsys.readouterr().out
    note = next(line for line in shown.splitlines() if "stopped at its limit" in line)
    assert note.startswith("Hard Eng: suite stopped at its limit; recent passes took ")
    assert "run it alone: `" in note and "import time" in note
    assert f"\n{note}\n" in failed_gates.failure_summary(shown)


def test_a_cleanup_fault_after_a_time_out_does_not_hide_the_time_out(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    pass_one_check(runner, tmp_path, monkeypatch)
    hang_one_check(tmp_path)
    remove = tempfile.TemporaryDirectory.__exit__

    def stuck(
        folder: tempfile.TemporaryDirectory[str],
        kind: type[BaseException] | None,
        error: BaseException | None,
        trace: TracebackType | None,
    ) -> None:
        remove(folder, kind, error, trace)
        if kind is not None:
            raise OSError(errno.ENOTEMPTY, "Directory not empty", folder.name)

    monkeypatch.setattr(tempfile.TemporaryDirectory, "__exit__", stuck)
    capsys.readouterr()
    assert runner.check(timeout=120) == 1
    shown = capsys.readouterr().out
    assert "suite stopped at its limit" in shown
    assert shown.index("timed out after") < shown.index("Directory not empty")
    assert "; a second error followed it: [Errno" in shown
    times = json.loads((tmp_path / ".git/hard-eng-gate-times.json").read_text())
    assert times["./suite"]["timed_out"] is True


def test_a_time_out_note_names_the_command_that_timed_out(tmp_path: Path) -> None:
    subprocess.run(["git", "init", "-q", str(tmp_path)], check=True)
    shell: Gate = {"name": "shell", "command": ["shellcheck", "a.sh"]}
    group: Group = {"path": ".", "checks": [shell]}
    ran = subprocess.TimeoutExpired(["shellcheck", "--norc", "a.sh"], 1)
    note = gate_times.timeout_note(tmp_path, group, shell, None, ran.cmd)
    assert note.endswith("run it alone: `shellcheck --norc a.sh` in .")
