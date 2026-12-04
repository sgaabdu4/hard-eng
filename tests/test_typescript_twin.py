"""A project compiler check that repeats the strict check waits for it and reports its result, when both compilers print the same version; any doubt runs both."""

import json
import os
import stat
import subprocess
import sys
from pathlib import Path
from types import ModuleType

import gate_times
import pytest
from gate_config import Gate, Group
from gate_schedule import gate_order
from test_gate_speed import packages

FLAGS = ["--noEmit", "--strict"]
VERSION = "Version 5.9.3"


def compiler(
    path: Path,
    version: str,
    log: Path,
    name: str,
    code: int = 0,
    meet: tuple[Path, Path] | None = None,
) -> None:
    """A fake `tsc`: it prints its version, or logs one run under its name and exits with `code`; with `meet` it also fails unless the other compiler starts within 10 s."""
    path.parent.mkdir(parents=True, exist_ok=True)
    wait = ""
    if meet is not None:
        wait = (
            "import time, pathlib\n"
            f"pathlib.Path({str(meet[0])!r}).touch()\n"
            "end = time.monotonic() + 10\n"
            f"while not pathlib.Path({str(meet[1])!r}).exists():\n"
            "    if time.monotonic() > end: sys.exit(9)\n"
            "    time.sleep(0.02)\n"
        )
    path.write_text(
        f"#!{sys.executable}\n"
        "import sys\n"
        "if sys.argv[1:] == ['--version']:\n"
        f"    print({version!r}); sys.exit(0)\n"
        f"open({str(log)!r}, 'a').write({name!r} + '\\n')\n"
        f"{wait}"
        f"sys.exit({code})\n"
    )
    path.chmod(path.stat().st_mode | stat.S_IEXEC)


def twin_group(copy_flags: list[str] | None = None) -> Group:
    strict: Gate = {
        "name": "types",
        "role": "types",
        "parallel": True,
        "command": ["tsc", *FLAGS],
    }
    copy: Gate = {
        "name": "project-types",
        "role": "project-types",
        "parallel": True,
        "command": ["./node_modules/.bin/tsc", *(copy_flags or FLAGS)],
    }
    return {"path": "app", "language": "javascript", "checks": [copy, strict]}


def fixture(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    *,
    local: str = VERSION,
    managed_code: int = 0,
    group: Group | None = None,
) -> tuple[list[str], list[str]]:
    """Run both checks of one package through the scheduler; the runs that happened, and the gates that the runner started."""
    log = tmp_path / "runs.log"
    compiler(tmp_path / "bin/tsc", VERSION, log, "managed", managed_code)
    compiler(tmp_path / "app/node_modules/.bin/tsc", local, log, "local")
    monkeypatch.setenv("PATH", f"{tmp_path / 'bin'}{os.pathsep}{os.environ['PATH']}")
    started: list[str] = []

    def run_gate(group: Group, gate: Gate, *_: object) -> bool:
        started.append(gate["name"])
        done = subprocess.run(
            gate["command"], cwd=runner.ROOT / group["path"], check=False
        )
        return done.returncode != 0

    monkeypatch.setattr(runner, "run_gate", run_gate)
    wanted = group or twin_group()
    packages(tmp_path, monkeypatch, {**wanted, "depends_on": []})
    runner.run_gates([wanted], 60, None)
    runs = log.read_text().split() if log.exists() else []
    return runs, started


def test_a_second_typescript_run_with_the_same_compiler_version_and_flags_is_skipped(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    runs, _ = fixture(runner, tmp_path, monkeypatch)
    assert runs == ["managed"]
    assert (
        "PASS project-types (same compiler and flags as types; elapsed 0.000s) @ app"
        in capsys.readouterr().out
    )


def test_a_project_compiler_of_another_version_still_runs(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    runs, _ = fixture(runner, tmp_path, monkeypatch, local="Version 5.8.0")
    assert sorted(runs) == ["local", "managed"]


def test_a_failing_strict_check_gives_its_twin_the_same_failure(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    runs, _ = fixture(runner, tmp_path, monkeypatch, managed_code=2)
    assert runs == ["managed"]
    assert "FAIL project-types (same compiler and flags as types" in (
        capsys.readouterr().out
    )


def test_two_compilers_of_different_versions_run_side_by_side(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    log = tmp_path / "runs.log"
    first, second = tmp_path / "managed-started", tmp_path / "local-started"
    compiler(tmp_path / "bin/tsc", VERSION, log, "managed", meet=(first, second))
    compiler(
        tmp_path / "app/node_modules/.bin/tsc",
        "Version 5.8.0",
        log,
        "local",
        meet=(second, first),
    )
    monkeypatch.setenv("PATH", f"{tmp_path / 'bin'}{os.pathsep}{os.environ['PATH']}")

    def run_command(group: Group, gate: Gate, *_: object) -> bool:
        done = subprocess.run(
            gate["command"], cwd=runner.ROOT / group["path"], check=False
        )
        return done.returncode != 0

    monkeypatch.setattr(runner, "run_gate", run_command)
    group = twin_group()
    packages(tmp_path, monkeypatch, {**group, "depends_on": []})
    assert runner.run_gates([group], 60, None) is False
    assert sorted(log.read_text().split()) == ["local", "managed"]


@pytest.mark.parametrize(
    "case", ["other flags", "version unreadable", "projects fan out"]
)
def test_any_difference_between_the_two_runs_runs_both(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, case: str
) -> None:
    group = twin_group(["--noEmit"] if case == "other flags" else None)
    (tmp_path / "app").mkdir()
    if case == "projects fan out":
        (tmp_path / "app/tsconfig.json").write_text(
            json.dumps({"files": [], "references": [{"path": "./lib"}]})
        )
        (tmp_path / "app/lib").mkdir()
        (tmp_path / "app/lib/tsconfig.json").write_text("{}")
    runs, _ = fixture(
        runner,
        tmp_path,
        monkeypatch,
        local="" if case == "version unreadable" else VERSION,
        group=group,
    )
    assert sorted(runs) == ["local", "managed"]


def test_the_twin_is_ordered_after_the_strict_check_wherever_the_config_lists_it() -> (
    None
):
    group = twin_group()
    strict, copy = group["checks"][1], group["checks"][0]
    order = gate_order([(group, copy), (group, strict)])
    assert [gate["name"] for _, gate in order] == ["types", "project-types"]


def test_a_reused_result_records_no_gate_time(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    recorded: list[str] = []

    def record(_root: Path, key: str, _seconds: float) -> None:
        recorded.append(key)

    monkeypatch.setattr(gate_times, "record_gate_time", record)
    log = tmp_path / "runs.log"
    compiler(tmp_path / "bin/tsc", VERSION, log, "managed")
    compiler(tmp_path / "app/node_modules/.bin/tsc", VERSION, log, "local")
    monkeypatch.setenv("PATH", f"{tmp_path / 'bin'}{os.pathsep}{os.environ['PATH']}")

    def run_command(group: Group, gate: Gate, *_: object) -> bool:
        done = subprocess.run(
            gate["command"], cwd=runner.ROOT / group["path"], check=False
        )
        return done.returncode != 0

    monkeypatch.setattr(runner, "run_limited_gate", run_command)
    group = twin_group()
    packages(tmp_path, monkeypatch, {**group, "depends_on": []})
    assert runner.run_gates([group], 60, None) is False
    assert log.read_text().split() == ["managed"]
    assert recorded == ["app/types"]
