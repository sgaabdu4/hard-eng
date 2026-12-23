"""An Apple gate does not start while Xcode still waits for its first-launch step (#1404). A fake `xcodebuild` stands in for Xcode."""

import os
import shutil
from collections.abc import Callable
from pathlib import Path
from types import ModuleType

import pytest
import swift_setup
from conftest import commit, configure, git
from gate_config import DEBT_FILE

STEP = "sudo xcodebuild -runFirstLaunch"
APPLE = ["sh", "-c", "touch ran; xcodebuild test -scheme App"]
SIMULATOR = ["xcrun", "simctl", "list"]
PLAIN = ["sh", "-c", "touch ran"]
Xcode = Callable[[str], Path]


@pytest.fixture
def fake_xcode(
    tmp_path_factory: pytest.TempPathFactory, monkeypatch: pytest.MonkeyPatch
) -> Xcode:
    """An `xcodebuild` that answers the status question as told, writes down each call and passes each test run."""
    folder = tmp_path_factory.mktemp("xcode")
    tools = folder / "tools"
    tools.mkdir()
    calls = folder / "calls"
    calls.touch()

    def answers(status: str) -> Path:
        (tools / "xcodebuild").write_text(
            f'#!/bin/sh\necho "$1" >> "{calls}"\n'
            f'[ "$1" = -checkFirstLaunchStatus ] || exit 0\n{status}\n'
        )
        (tools / "xcrun").write_text("#!/bin/sh\nexit 0\n")
        for tool in tools.iterdir():
            tool.chmod(0o755)
        monkeypatch.setenv("PATH", str(tools), prepend=os.pathsep)
        return calls

    return answers


def gates(root: Path, *commands: list[str]) -> None:
    names = "abc"
    configure(
        root,
        [{"name": names[at], "command": words} for at, words in enumerate(commands)],
    )


@pytest.mark.parametrize("command", [APPLE, SIMULATOR])
def test_an_apple_gate_stops_the_check_with_the_step_before_any_gate_runs(
    runner: ModuleType,
    tmp_path: Path,
    fake_xcode: Xcode,
    command: list[str],
) -> None:
    fake_xcode("echo 'Install the packages first' >&2; exit 69")
    gates(tmp_path, PLAIN, command)
    with pytest.raises(ValueError, match=STEP) as stopped:
        runner.check(timeout=120)
    assert "Install the packages first" in str(stopped.value)
    assert "exit 69" in str(stopped.value)
    assert not (tmp_path / "ran").exists()


def test_a_recording_stops_too_and_records_no_apple_finding(
    runner: ModuleType, tmp_path: Path, fake_xcode: Xcode
) -> None:
    fake_xcode("exit 69")
    gates(tmp_path, ["sh", "-c", "touch ran; xcodebuild; echo 'a.swift: bad'; exit 1"])
    git(tmp_path, "config", "user.name", "Fixture")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    commit(tmp_path, "baseline")
    git(tmp_path, "branch", "-f", "main", "HEAD")
    with pytest.raises(ValueError, match=STEP):
        runner.adopt()
    assert not (tmp_path / "ran").exists()
    assert not (tmp_path / DEBT_FILE).exists()


def test_an_xcode_that_does_not_answer_stops_the_check(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, fake_xcode: Xcode
) -> None:
    fake_xcode("exec sleep 60")
    monkeypatch.setattr(swift_setup, "FIRST_LAUNCH_SECONDS", 1)
    with pytest.raises(ValueError, match=STEP) as stopped:
        swift_setup.require_first_launch(
            [{"path": ".", "checks": [{"name": "tests", "command": APPLE}]}]
        )
    assert "gave no answer in 1 seconds" in str(stopped.value)


def test_a_ready_xcode_is_asked_one_time_and_the_gates_run(
    runner: ModuleType, tmp_path: Path, fake_xcode: Xcode
) -> None:
    calls = fake_xcode("exit 0")
    gates(tmp_path, APPLE, SIMULATOR)
    assert runner.check(timeout=120) == 0
    assert calls.read_text().split() == ["-checkFirstLaunchStatus", "test"]
    assert (tmp_path / "ran").exists()


def test_a_check_with_no_apple_gate_does_not_ask_xcode(
    runner: ModuleType, tmp_path: Path, fake_xcode: Xcode
) -> None:
    calls = fake_xcode("exit 69")
    gates(tmp_path, PLAIN)
    assert runner.check(timeout=120) == 0
    assert calls.read_text() == ""


def test_a_machine_with_no_xcode_keeps_the_error_of_the_gate(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    find = shutil.which

    def without_xcode(name: str, *_: object, **__: object) -> str | None:
        return None if name == "xcodebuild" else find(name)

    monkeypatch.setattr(shutil, "which", without_xcode)
    gates(tmp_path, ["sh", "-c", "PATH=/nowhere; xcodebuild test"])
    assert runner.check(timeout=120) == 1
    shown = capsys.readouterr()
    assert "xcodebuild" in shown.out
    assert STEP not in shown.out + shown.err
