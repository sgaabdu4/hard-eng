"""The local bump command moves every dependency past the freshness cutoff, and moves nothing when nothing is due."""

import json
import os
import shutil
import subprocess
import sys
from pathlib import Path
from types import ModuleType

import dependency_bump
import gate_config
import gate_runner
import pytest
import tool_pins
import tool_setup
from conftest import init
from dependency_bump import apply_repairs, bump, due_repairs, repair_commands
from freshness import repair_text, validate_freshness
from gate_config import SOURCE_FILE, Gate, Group, JsonObject
from test_setup import repository

SOURCE = Path(__file__).resolve().parents[1]
FIXTURES = SOURCE / "tests/fixtures/freshness"
FRESHNESS: Gate = {
    "name": "freshness",
    "role": "freshness",
    "command": ["bun", "outdated", "--minimum-release-age=172800"],
    "report": {"type": "freshness", "path": "coverage/freshness.txt", "stdout": True},
}
SHIPPING: JsonObject = {
    "base": "main",
    "checks": ["hard-eng"],
    "ui_paths": [],
    "ci_seconds": 600,
    "pre_push_seconds": 600,
    "delivery": [],
}
HINT = "To apply these steps here, run `uv run --no-project --with pyyaml python .hooks/dependency_bump.py bump <steps file>`."


def stub_bun(tmp_path: Path, monkeypatch: pytest.MonkeyPatch, report: str) -> Path:
    log = tmp_path / "bun-calls.txt"
    tool = tmp_path / "bin/bun"
    tool.parent.mkdir()
    tool.write_text(
        "#!/bin/sh\n"
        f'case "$1" in outdated) cat {FIXTURES / report};;\n'
        f'update) case "$*" in *--dry-run*) ;; *) echo "$*" >> {log};; esac;; esac\n'
    )
    tool.chmod(0o755)
    monkeypatch.setenv("PATH", f"{tool.parent}:{os.environ['PATH']}")
    monkeypatch.setattr(gate_runner, "ROOT", tmp_path)
    return log


def test_due_releases_are_bumped_in_one_run_and_listed(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    log = stub_bun(tmp_path, monkeypatch, "bun-outdated.txt")
    groups: list[Group] = [{"path": ".", "checks": [FRESHNESS]}]
    repairs, manual = due_repairs(tmp_path, groups)
    command = "bun update --latest --minimum-release-age=172800 --ignore-scripts is-odd left-pad"
    assert (repairs, manual) == ([(tmp_path, command)], [])
    steps = tmp_path / "steps.txt"
    assert apply_repairs(tmp_path, repairs, manual, steps) == 0
    assert log.read_text() == command.removeprefix("bun ") + "\n"
    assert steps.read_text() == f".: {command}\n"


def test_the_bump_provisions_the_tools_of_the_freshness_gates_only(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    stub_bun(tmp_path, monkeypatch, "bun-up-to-date.txt")
    other: Gate = {"name": "lint", "command": ["biome", "ci"]}
    provisioned: list[list[Group]] = []

    def record(_root: Path, groups: list[Group], _timeout: float) -> None:
        provisioned.append(groups)

    monkeypatch.setattr(tool_setup, "provision_tools", record)
    due_repairs(tmp_path, [{"path": ".", "checks": [other, FRESHNESS]}])
    assert provisioned == [[{"path": ".", "checks": [FRESHNESS]}]]


def test_nothing_due_bumps_nothing(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    log = stub_bun(tmp_path, monkeypatch, "bun-up-to-date.txt")
    repairs, manual = due_repairs(tmp_path, [{"path": ".", "checks": [FRESHNESS]}])
    steps = tmp_path / "steps.txt"
    assert apply_repairs(tmp_path, repairs, manual, steps) == 0
    assert not log.exists()
    assert steps.read_text() == ""
    assert "Nothing is due" in capsys.readouterr().out


def test_a_step_that_needs_a_person_fails_the_job() -> None:
    automatic = (
        "Outdated direct dependencies: a 1.0 → 2.0; b 1.0 → 1.1. "
        "Run `uv add 'a>=2.0'`, then `uv add --group dev 'b>=1.1'` "
        "in a separate PR first (baseline repair)."
    )
    assert repair_commands(automatic) == [
        "uv add 'a>=2.0'",
        "uv add --group dev 'b>=1.1'",
    ]
    by_hand = (
        automatic
        + " Raise c to 3.0 by hand where app declares its dynamic dependencies, then run `uv lock`."
    )
    assert repair_commands(by_hand) is None
    assert repair_commands("bun output is unreadable: KeyError('x')") is None
    deno_by_hand = (
        "Outdated direct dependencies: a 1.0 → 2.0. Update pinned specifier(s) in "
        "external import map for a and run `deno install --lockfile-only` "
        "in a separate PR first (baseline repair)."
    )
    assert repair_commands(deno_by_hand) is None


UPGRADE = "flutter pub upgrade --major-versions --unlock-transitive a"
IOS_COMMAND = "flutter build ios --config-only"
UNREFRESHED = f"the iOS lock files are not refreshed; on a Mac, run `{IOS_COMMAND}`"


def flutter_failure(directory: Path) -> str:
    """The freshness failure of a Flutter project with an iOS folder, as this machine prints it."""
    (directory / "ios").mkdir(exist_ok=True)
    gate: Gate = {"name": "freshness", "role": "freshness", "command": ["flutter"]}
    step = repair_text(
        "flutter", gate, directory, directory, ([("a", "1", "2")], False)
    )
    return f"Outdated direct dependencies: a 1 → 2. {step}"


def stub_flutter(tmp_path: Path, monkeypatch: pytest.MonkeyPatch, build: int) -> Path:
    log = tmp_path / "flutter-calls.txt"
    tool = tmp_path / "bin/flutter"
    tool.parent.mkdir()
    tool.write_text(
        f'#!/bin/sh\necho "$*" >> {log}\n[ "$1" = build ] && exit {build}\nexit 0\n'
    )
    tool.chmod(0o755)
    monkeypatch.setenv("PATH", f"{tool.parent}:{os.environ['PATH']}")
    return log


@pytest.mark.parametrize(
    ("platform", "commands"),
    [("darwin", [UPGRADE, IOS_COMMAND]), ("linux", [UPGRADE])],
)
def test_the_bump_reads_the_flutter_step_with_the_ios_refresh(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    platform: str,
    commands: list[str],
) -> None:
    """On a Mac the bump runs the iOS refresh after the update; elsewhere it still runs the update, as before the iOS step."""
    monkeypatch.setattr(sys, "platform", platform)
    assert repair_commands(flutter_failure(tmp_path)) == commands


def test_off_a_mac_the_bump_runs_the_update_and_lists_the_ios_step_for_a_mac(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """The job passes, and the steps file that the PR body names says the iOS lock files still need a Mac."""
    monkeypatch.setattr(sys, "platform", "linux")
    log = stub_flutter(tmp_path, monkeypatch, 0)
    repairs = dependency_bump.freshness_repairs(tmp_path, flutter_failure(tmp_path))
    assert repairs is not None
    steps = tmp_path / "steps.txt"
    assert apply_repairs(tmp_path, repairs, [], steps) == 0
    assert log.read_text() == UPGRADE.removeprefix("flutter ") + "\n"
    assert steps.read_text() == f".: {UPGRADE}\n.: {UNREFRESHED}\n"


@pytest.mark.parametrize(
    ("kind", "said"),
    [
        ("exit", "failed with exit 3"),
        ("timeout", "ran past the 1 s limit"),
        ("start", "could not start"),
    ],
)
def test_a_failed_ios_refresh_on_a_mac_keeps_the_update_and_lists_the_failure(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    kind: str,
    said: str,
) -> None:
    """A nonzero exit, a time limit and a start failure of the iOS step each keep the listed update, name the step for a person and fail the job: never a silent pass."""
    monkeypatch.setattr(sys, "platform", "darwin")
    monkeypatch.setattr(dependency_bump, "STEP_SECONDS", 1)
    ran: list[str] = []

    def fake(
        command: list[str], **_options: object
    ) -> subprocess.CompletedProcess[str]:
        ran.append(command[-1])
        if command[-1] == IOS_COMMAND and kind == "timeout":
            raise subprocess.TimeoutExpired(command, 1)
        if command[-1] == IOS_COMMAND and kind == "start":
            raise FileNotFoundError(2, "No such file or directory", "bash")
        return subprocess.CompletedProcess(command, 3 * (command[-1] == IOS_COMMAND))

    monkeypatch.setattr(dependency_bump.subprocess, "run", fake)
    repairs = dependency_bump.freshness_repairs(tmp_path, flutter_failure(tmp_path))
    assert repairs is not None
    steps = tmp_path / "steps.txt"
    assert apply_repairs(tmp_path, repairs, [], steps) == 1
    assert ran == [UPGRADE, IOS_COMMAND]
    assert steps.read_text() == f".: {UPGRADE}\n.: {UNREFRESHED}\n"
    assert f".: `{IOS_COMMAND}` {said}" in capsys.readouterr().err


def test_setup_deletes_the_old_scheduled_bump_workflow(
    installer: ModuleType, tmp_path: Path
) -> None:
    repository(tmp_path)
    *_, retired = installer.plan_install(tmp_path)
    assert ".github/workflows/hard-eng-bump.yml" not in retired
    old = tmp_path / ".github/workflows/hard-eng-bump.yml"
    old.parent.mkdir(parents=True, exist_ok=True)
    old.write_text("run: python3 .hooks/dependency_bump.py publish main steps.txt\n")
    *_, retired = installer.plan_install(tmp_path)
    assert ".github/workflows/hard-eng-bump.yml" in retired
    old.write_text("name: Hard Eng dependency bump\nrun: ./own-updater.sh\n")
    *_, retired = installer.plan_install(tmp_path)
    assert ".github/workflows/hard-eng-bump.yml" not in retired


def test_the_freshness_failure_ends_with_the_local_bump_command_and_the_bump_still_reads_it() -> (
    None
):
    with pytest.raises(ValueError, match="baseline repair") as failure:
        validate_freshness(FIXTURES / "bun-outdated.txt", FRESHNESS)
    message = str(failure.value)
    assert message.endswith(f" {HINT}")
    assert repair_commands(message) == [
        "bun update --latest --minimum-release-age=172800 --ignore-scripts is-odd left-pad"
    ]


def test_the_bump_command_runs_from_a_project_root_and_lists_each_step(
    tmp_path: Path,
) -> None:
    root = tmp_path / "project"
    init(root)
    shutil.copytree(
        SOURCE / ".hooks", root / ".hooks", ignore=shutil.ignore_patterns("__pycache__")
    )
    for name in ("PRODUCT.md", "DESIGN.md"):
        shutil.copy(SOURCE / name, root / name)
    (root / "hard-eng.gates.json").write_text(
        json.dumps({"packages": [], "shared": [FRESHNESS], "shipping": SHIPPING})
    )
    (root / SOURCE_FILE).write_text("{}\n")
    tool = tmp_path / "bin/bun"
    tool.parent.mkdir()
    tool.write_text(
        f'#!/bin/sh\ncase "$1" in outdated) cat {FIXTURES / "bun-outdated.txt"};; esac\n'
    )
    tool.chmod(0o755)
    steps = tmp_path / "steps.txt"
    done = subprocess.run(
        [sys.executable, ".hooks/dependency_bump.py", "bump", str(steps)],
        cwd=root,
        env={**os.environ, "PATH": f"{tool.parent}:{os.environ['PATH']}"},
        capture_output=True,
        text=True,
        timeout=120,
        check=False,
    )
    assert done.returncode == 0, done.stderr
    assert steps.read_text() == (
        ".: bun update --latest --minimum-release-age=172800 --ignore-scripts is-odd left-pad\n"
    )


@pytest.mark.parametrize(
    ("installed", "found", "code", "listed"),
    [
        (False, (["pin moved"], []), 0, "pin moved\n"),
        (False, ([], ["skylos: lookup failed"]), 1, ""),
        (True, (["pin moved"], []), 0, ""),
    ],
    ids=["own-moved", "own-lookup-failed", "installed-project"],
)
def test_the_bump_moves_tool_pins_only_in_hard_eng_and_fails_on_a_failed_lookup(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    installed: bool,
    found: tuple[list[str], list[str]],
    code: int,
    listed: str,
) -> None:
    root = tmp_path / "repo"
    init(root)
    if installed:
        (root / SOURCE_FILE).parent.mkdir()
        (root / SOURCE_FILE).write_text("{}")

    def no_groups(_: Path) -> list[Group]:
        return []

    def no_repairs(
        _: Path, __: list[Group]
    ) -> tuple[list[tuple[Path, str]], list[str]]:
        return [], []

    def pins(_: Path) -> tuple[list[str], list[str]]:
        return found

    monkeypatch.setattr(gate_config, "load_groups", no_groups)
    monkeypatch.setattr(dependency_bump, "due_repairs", no_repairs)
    monkeypatch.setattr(tool_pins, "bump_pins", pins)
    steps = tmp_path / "steps.txt"
    assert bump(root, steps) == code
    assert steps.read_text() == listed
    assert ("skylos: lookup failed" in capsys.readouterr().err) is (code == 1)


@pytest.mark.parametrize("option", ["--help", "-h"])
def test_an_option_in_place_of_the_steps_file_prints_the_usage_and_bumps_nothing(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str], option: str
) -> None:
    def no_bump(root: Path, steps: Path) -> int:
        raise AssertionError(f"bumped with steps file {steps}")

    monkeypatch.setattr(dependency_bump, "bump", no_bump)
    assert dependency_bump.main(["bump", option]) == 2
    assert "usage: dependency_bump.py bump STEPS" in capsys.readouterr().err
