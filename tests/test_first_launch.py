"""An Apple gate does not start while Xcode still waits for its first-launch step (#1404). A fake `xcodebuild` stands in for Xcode."""

import json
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


GROUP_PATH = "."
XCODE_MISSING = (
    "echo \"xcode-select: error: tool 'xcodebuild' requires Xcode, but active "
    "developer directory '/Library/Developer/CommandLineTools' is a command line "
    'tools instance" >&2; exit 1'
)


def asked(root: Path, command: list[str]) -> bool:
    try:
        swift_setup.require_first_launch(
            [{"path": GROUP_PATH, "checks": [{"name": "t", "command": command}]}], root
        )
    except ValueError:
        return True
    return False


@pytest.mark.parametrize(
    "command",
    [
        ["sh", "-c", "! grep -rn xcodebuild src"],
        ["python3", "-c", "print('ok')", "docs/xcodebuild-notes.md"],
        ["sh", "-c", "echo bunx xcodebuildmcp --version"],
        ["sh", "-c", "touch lint # no simctl"],
        ["sh", "-c", "echo 'xcodebuild test'"],
        ["sh", "-c", "command -v xcodebuild || true"],
        ["bunx", "xcodebuildmcp"],
        ["xcrun", "swift-format", "lint"],
    ],
)
def test_a_gate_that_only_names_xcode_does_not_ask_it(
    tmp_path: Path, fake_xcode: Xcode, command: list[str]
) -> None:
    calls = fake_xcode("exit 69")
    assert not asked(tmp_path, command)
    assert calls.read_text() == ""


@pytest.mark.parametrize(
    "command",
    [
        ["xcodebuild", "test"],
        ["/usr/bin/xcodebuild", "test"],
        ["xcrun", "--sdk", "iphonesimulator", "xcodebuild", "build"],
        ["bash", "-c", "set -o pipefail && xcodebuild test | tee log"],
        ["sh", "-ec", "cd ios\nCI=1 xcrun simctl list"],
        ["sh", "-c", "if true; then timeout 600 xcodebuild test; fi"],
        ["env", "NSUnbufferedIO=YES", "nice", "-n", "5", "xcodebuild", "test"],
        ["sh", "-c", "echo $(xcrun simctl list)"],
        ["mise", "exec", "--", "xcodebuild", "test"],
        ["caffeinate", "-i", "xcodebuild", "test"],
        ["arch", "-arm64", "xcodebuild", "test"],
    ],
)
def test_a_gate_that_starts_an_apple_program_asks_xcode(
    tmp_path: Path, fake_xcode: Xcode, command: list[str]
) -> None:
    fake_xcode("exit 69")
    assert asked(tmp_path, command)


@pytest.mark.parametrize(
    "command",
    [
        ["bun", "run", "test:ios"],
        ["bun", "test:ios"],
        ["npm", "test"],
        ["sh", "-c", "bun run test:ios"],
        ["bun", "--cwd=app", "run", "test:ios"],
        ["bun", "run", "--silent", "test:ios"],
        ["npm", "run", "-s", "test:ios"],
    ],
)
def test_the_apple_program_behind_a_package_script_asks_xcode(
    tmp_path: Path, fake_xcode: Xcode, command: list[str]
) -> None:
    fake_xcode("exit 69")
    scripts = {"test:ios": "cd ios && xcodebuild test", "test": "xcrun simctl list"}
    for folder in (tmp_path, tmp_path / "app"):
        folder.mkdir(exist_ok=True)
        (folder / "package.json").write_text(json.dumps({"scripts": scripts}))
    assert asked(tmp_path, command)


def test_a_run_finds_the_package_script_in_the_folder_of_the_run(
    runner: ModuleType, tmp_path: Path, fake_xcode: Xcode
) -> None:
    fake_xcode("exit 69")
    scripts = {"test:ios": "xcodebuild test"}
    (tmp_path / "package.json").write_text(json.dumps({"scripts": scripts}))
    command = ["bun", "run", "test:ios"]
    gates(tmp_path, command)
    group = {"path": ".", "checks": [{"name": "a", "command": command}]}
    with pytest.raises(ValueError, match=STEP):
        runner.run_gates([group], 120, None)


def test_an_xcode_that_is_missing_leaves_each_gate_to_its_own_error(
    runner: ModuleType,
    tmp_path: Path,
    fake_xcode: Xcode,
    capsys: pytest.CaptureFixture[str],
) -> None:
    fake_xcode(XCODE_MISSING)
    gates(tmp_path, PLAIN, APPLE)
    assert runner.check(timeout=120) == 0
    assert (tmp_path / "ran").exists()
    shown = capsys.readouterr()
    assert STEP not in shown.out + shown.err
