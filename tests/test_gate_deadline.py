"""One limit holds for a whole gate: each retry, project, step and second run takes what is left of it, and a wait after a kill ends."""

import json
import os
import signal
import subprocess
import sys
import threading
import time
from collections.abc import Callable, Mapping
from contextlib import nullcontext
from pathlib import Path
from types import ModuleType, SimpleNamespace
from unittest.mock import Mock

import dart_changed
import debt
import gate_cache
import gate_times
import gitleaks_scan
import perf_split
import process_group
import pytest
import reports
import semgrep_report
import shards
import tool_setup
import untrusted_input
import zone_rerun
from conftest import commit, git
from gate_config import Gate, Group

LIMIT = 100.0
SPENT = 30.0


def this_python_for_uv(folder: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    """`python3` and `uv run ... python` start this Python, so a test needs no network and no uv cache."""
    folder.mkdir()
    skip = 'while [ $# -gt 0 ] && [ "$1" != python ]; do shift; done\nshift\n'
    for name, before in (("python3", ""), ("uv", skip)):
        (folder / name).write_text(f'#!/bin/sh\n{before}exec {sys.executable} "$@"\n')
        (folder / name).chmod(0o755)
    monkeypatch.setenv("PATH", f"{folder}{os.pathsep}{os.environ['PATH']}")


class Clock:
    """A clock that only moves when a test's stand-in for a command says how long it ran."""

    def __init__(self, monkeypatch: pytest.MonkeyPatch) -> None:
        self.now = 1000.0
        self.limits: list[float] = []
        monkeypatch.setattr(time, "monotonic", lambda: self.now)

    def ran(self, limit: float) -> None:
        self.limits.append(limit)
        self.now += SPENT

    def runs(
        self, code: int = 0, wrote: Path | None = None
    ) -> Callable[..., subprocess.CompletedProcess[bytes]]:
        """A stand-in for a run of the gate that takes `SPENT` seconds and can write a file."""

        def run(
            _group: Group,
            _gate: Gate,
            command: list[str],
            _directory: Path,
            limit: float,
            *_streams: object,
        ) -> subprocess.CompletedProcess[bytes]:
            self.ran(limit)
            if wrote is not None:
                wrote.write_text("{}")
            return subprocess.CompletedProcess(command, code)

        return run

    def checks(
        self,
        _role: object,
        command: list[str],
        _directory: Path,
        limit: float,
        *_rest: object,
    ) -> subprocess.CompletedProcess[bytes]:
        """A stand-in for one project of a TypeScript gate."""
        self.ran(limit)
        return subprocess.CompletedProcess(command, 0)


@pytest.fixture
def clock(monkeypatch: pytest.MonkeyPatch) -> Clock:
    return Clock(monkeypatch)


def always[Value](value: Value) -> Callable[..., Value]:
    def answer(*_arguments: object) -> Value:
        return value

    return answer


def test_a_semgrep_retry_takes_what_is_left(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, clock: Clock
) -> None:
    report = tmp_path / "semgrep.json"
    left = iter([{"a.py"}, {"a.py"}, set[str]()])

    def next_left(*_arguments: object) -> set[str]:
        return next(left)

    monkeypatch.setattr(semgrep_report, "timed_out", next_left)
    monkeypatch.setattr(semgrep_report, "complete_log", always(True))
    monkeypatch.setattr(semgrep_report, "merge_retry", always(None))
    gate: Gate = {"name": "security", "command": ["semgrep", "scan", "."]}

    with (tmp_path / "log").open("w+") as log:
        semgrep_report.run_settled(
            ({"path": ".", "checks": [gate]}, gate),
            gate["command"],
            tmp_path,
            LIMIT,
            (log, log),
            report,
            gate["command"],
            clock.runs(wrote=report),
        )
    assert clock.limits == [100, 70, 40]


def lint_gate() -> tuple[Group, Gate]:
    gate: Gate = {"name": "lint", "role": "lint", "command": ["lint", "."]}
    return {"path": ".", "checks": [gate]}, gate


def types_gate() -> tuple[Group, Gate]:
    gate: Gate = {"name": "types", "role": "types", "command": ["tsc", "--noEmit"]}
    return {"path": ".", "language": "javascript", "checks": [gate]}, gate


def test_each_typescript_project_takes_what_is_left(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
) -> None:
    group, gate = types_gate()
    projects = [["-p", name] for name in ("a", "b", "c")]
    monkeypatch.setattr(untrusted_input, "typescript_projects", always(projects))
    monkeypatch.setattr(gitleaks_scan, "run_gate_command", clock.checks)
    with (tmp_path / "log").open("w+") as log:
        runner.run_projects(group, gate, gate["command"], tmp_path, LIMIT, log, log)
    assert clock.limits == [100, 70, 40]


def test_a_project_with_no_time_left_does_not_start_and_names_the_limit(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
) -> None:
    group, gate = types_gate()
    projects = [["-p", str(number)] for number in range(9)]
    monkeypatch.setattr(untrusted_input, "typescript_projects", always(projects))
    monkeypatch.setattr(gitleaks_scan, "run_gate_command", clock.checks)
    with (
        (tmp_path / "log").open("w+") as log,
        pytest.raises(subprocess.TimeoutExpired, match="timed out after 100.0 seconds"),
    ):
        runner.run_projects(group, gate, gate["command"], tmp_path, LIMIT, log, log)
    assert clock.limits == [100, 70, 40, 10]


def test_each_read_of_a_typescript_config_takes_what_is_left(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, clock: Clock
) -> None:
    declarations = tmp_path / untrusted_input.DECLARATIONS
    listed = {"files": [str(declarations)]}
    needs = {".": ["./a", "./b"], "a": list[str](), "b": ["../a"]}
    for name, others in needs.items():
        (tmp_path / name).mkdir(exist_ok=True)
        references = [{"path": other} for other in others]
        (tmp_path / name / "tsconfig.json").write_text(
            json.dumps({**listed, "references": references})
        )

    def shown(_command: list[str], _directory: Path, limit: float) -> dict[str, object]:
        clock.ran(limit)
        return {**listed, "strict": True, "checkJs": True, "composite": True}

    def build(
        command: list[str], *, timeout: float, **_options: object
    ) -> subprocess.CompletedProcess[str]:
        clock.ran(timeout)
        return subprocess.CompletedProcess(command, 0, "", "")

    monkeypatch.setattr(untrusted_input, "shown_config", shown)
    monkeypatch.setattr(untrusted_input.subprocess, "run", build)
    untrusted_input.validate_typescript(tmp_path, ["tsc"], tmp_path, set(), 1000)
    assert len(clock.limits) > 3
    assert clock.limits == [
        1000 - SPENT * number for number in range(len(clock.limits))
    ]


def test_the_steps_of_one_gate_share_its_limit(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
) -> None:
    group, gate = lint_gate()

    def scoped(
        _root: Path, command: list[str], _group: Group, _groups: object, limit: float
    ) -> list[str]:
        clock.ran(limit)
        return command

    monkeypatch.setattr(runner, "prepared_command", always(gate["command"]))
    monkeypatch.setattr(runner, "leave_out_copies", scoped)
    monkeypatch.setattr(runner, "run_projects", clock.runs())
    assert not runner.run_limited_gate(group, gate, LIMIT, nullcontext(), [group])
    assert clock.limits == [100, 70]


def dart_analysis_limits(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
    prepare: Callable[..., list[str]],
) -> list[float]:
    """The limits of the run on the changed Dart files, which fails, and of the package analysis after it."""
    gate: Gate = {"name": "types", "command": dart_changed.DART_ANALYSIS[0]}
    group: Group = {"path": ".", "language": "dart", "checks": [gate]}
    monkeypatch.setitem(runner.CHANGED_DART, "./types", ["lib/a.dart"])
    monkeypatch.setattr(runner, "prepare_command", prepare)
    monkeypatch.setattr(runner, "prepared_command", prepare)
    monkeypatch.setattr(runner, "run_projects", clock.runs(code=1))
    runner.RECORDING.set()
    try:
        assert runner.run_gate(group, gate, LIMIT, nullcontext(), [group])
    finally:
        runner.RECORDING.clear()
    return clock.limits


def test_the_package_analysis_takes_what_the_changed_dart_files_left(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch, clock: Clock
) -> None:
    prepare = always(dart_changed.DART_ANALYSIS[0])
    assert dart_analysis_limits(runner, monkeypatch, clock, prepare) == [100, 70]


def test_the_preparation_of_the_changed_dart_files_takes_nothing_from_the_package_analysis(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch, clock: Clock
) -> None:
    prepare = slow(clock, dart_changed.DART_ANALYSIS[0])
    assert dart_analysis_limits(runner, monkeypatch, clock, prepare) == [100, 70]


def slow(clock: Clock, command: list[str]) -> Callable[..., list[str]]:
    """A stand-in for a preparation that takes most of a limit."""

    def prepare(*_arguments: object) -> list[str]:
        clock.now += 80
        return command

    return prepare


def test_the_layers_of_a_gate_add_nothing_to_its_limit(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    clock: Clock,
) -> None:
    group, gate = types_gate()

    def scoped(_root: Path, command: list[str], *_rest: object) -> list[str]:
        clock.now += 90.9
        return command

    def check(
        _role: object, command: list[str], _directory: Path, limit: float, *_: object
    ) -> subprocess.CompletedProcess[bytes]:
        clock.limits.append(limit)
        if len(clock.limits) == 1:
            clock.now += 5.95
            return subprocess.CompletedProcess(command, 0)
        clock.now += limit
        raise subprocess.TimeoutExpired(command, limit)

    monkeypatch.setattr(runner, "prepared_command", always(gate["command"]))
    monkeypatch.setattr(runner, "leave_out_copies", scoped)
    projects = [["-p", "a"], ["-p", "b"]]
    monkeypatch.setattr(untrusted_input, "typescript_projects", always(projects))
    monkeypatch.setattr(gitleaks_scan, "run_gate_command", check)
    began = clock.now
    assert runner.run_limited_gate(group, gate, LIMIT, nullcontext(), [group])
    assert clock.now - began == pytest.approx(LIMIT)
    assert clock.limits == pytest.approx([9.1, 3.15])
    assert "timed out after 4 seconds" in capsys.readouterr().out


def reporting_gate(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
    role: str,
) -> tuple[Group, Gate]:
    """A gate that writes a report and passes after `SPENT` seconds, with no change to its command."""
    gate: Gate = {"name": role, "role": role, "command": ["run"]}
    gate["report"] = {"type": "python-tests" if role == "tests" else "jscpd"}
    group: Group = {"path": ".", "language": "python", "checks": [gate]}
    root: Path = runner.ROOT
    coverage = root / "c.json" if role == "tests" else None

    def same(command: list[str], covers: Path | None, *_rest: object) -> object:
        return command, covers

    prepared = (root / "r.xml", coverage, root, set[Path](), gate["command"])
    monkeypatch.setattr(runner, "prepared_command", always(gate["command"]))
    monkeypatch.setattr(runner, "leave_out_copies", always(gate["command"]))
    monkeypatch.setattr(runner, "leave_out_tests", always(gate["command"]))
    monkeypatch.setattr(process_group, "prepare_reports", always(prepared))
    monkeypatch.setattr(reports, "related_command", same)
    monkeypatch.setattr(reports, "judge_test_reports", always(None))
    monkeypatch.setattr(runner, "run_projects", clock.runs())
    monkeypatch.setattr(runner, "keep", always((root, "HEAD")))
    return group, gate


def test_the_rerun_behind_utc_takes_what_is_left(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch, clock: Clock
) -> None:
    group, gate = reporting_gate(runner, monkeypatch, clock, "tests")
    narrowed = (["run", "test_a.py"], runner.ROOT)
    monkeypatch.setattr(zone_rerun, "changed_test_files", always(["test_a.py"]))
    monkeypatch.setattr(zone_rerun, "narrowed_command", always(narrowed))
    monkeypatch.setattr(gitleaks_scan, "run_gate_command", clock.checks)
    assert not runner.run_limited_gate(group, gate, LIMIT, nullcontext(), [group])
    assert clock.limits == [100, 70]


def test_the_second_coverage_run_takes_what_is_left(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch, clock: Clock
) -> None:
    group, gate = reporting_gate(runner, monkeypatch, clock, "tests")
    split = (["run"], ["test_speed.py"])
    monkeypatch.setattr(perf_split, "SPLIT", SimpleNamespace(left=split))
    monkeypatch.setattr(perf_split, "next_run", always((["run", "speed"], True)))

    def again(*arguments: object) -> subprocess.CompletedProcess[bytes]:
        clock.ran(float(str(arguments[-1])))
        return subprocess.CompletedProcess([], 0)

    monkeypatch.setattr(perf_split, "run_again", again)
    monkeypatch.setattr(
        reports, "judge_test_reports", Mock(side_effect=[ValueError("short"), None])
    )
    monkeypatch.setattr(zone_rerun, "changed_test_files", always([]))
    assert not runner.run_limited_gate(group, gate, LIMIT, nullcontext(), [group])
    assert clock.limits == [100, 70]


def test_a_gate_with_no_changed_test_file_keeps_its_pass_when_its_time_is_over(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    clock: Clock,
) -> None:
    group, gate = reporting_gate(runner, monkeypatch, clock, "tests")

    def judged(*_arguments: object) -> None:
        clock.now += LIMIT

    monkeypatch.setattr(reports, "judge_test_reports", judged)
    monkeypatch.setattr(zone_rerun, "changed_test_files", always([]))
    assert not runner.run_limited_gate(group, gate, LIMIT, nullcontext(), [group])
    assert "PASS tests (exit 0" in capsys.readouterr().out


def test_the_shard_command_takes_what_is_left(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch, clock: Clock
) -> None:
    group, gate = lint_gate()
    sharded: Mapping[str, object] = {**gate, "shards": 2}

    def scoped(_root: Path, command: list[str], *_rest: object) -> list[str]:
        clock.now += SPENT
        return command

    def split(
        _root: Path,
        _group: Group,
        _gate: Gate,
        command: list[str],
        coverage: Path | None,
        limit: float,
    ) -> tuple[list[str], Path | None]:
        clock.ran(limit)
        return command, coverage

    monkeypatch.setattr(runner, "prepared_command", always(gate["command"]))
    monkeypatch.setattr(runner, "leave_out_copies", scoped)
    monkeypatch.setattr(shards, "shard_command", split)
    monkeypatch.setattr(runner, "run_projects", clock.runs())
    assert not runner.run_limited_gate(group, sharded, LIMIT, nullcontext(), [group])
    assert clock.limits == [70, 40]


def test_the_scanner_check_takes_what_is_left(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch, clock: Clock
) -> None:
    group, gate = reporting_gate(runner, monkeypatch, clock, "duplicates")

    def judged(*arguments: object) -> bool:
        clock.limits.append(float(str(arguments[-1])))
        return False

    monkeypatch.setattr(runner, "gate_scanner", always("jscpd"))
    monkeypatch.setattr(reports, "scanner_result", judged)
    assert not runner.run_limited_gate(group, gate, LIMIT, nullcontext(), [group])
    assert clock.limits == [100, 70]


@pytest.fixture
def adopting(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> Path:
    git(tmp_path, "config", "user.name", "Fixture")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    (tmp_path / "a.txt").write_text("old\n")
    commit(tmp_path, "baseline")
    monkeypatch.setattr(gate_times, "STOPPED_AT_LIMIT", set())
    runner.FAILED_GATES.clear()
    monkeypatch.setattr(runner, "prepared_command", always(["lint", "."]))
    runner.RECORDING.set()
    return tmp_path


def settle(runner: ModuleType, root: Path, group: Group, gate: Gate) -> None:
    def run() -> None:
        runner.FAILED_GATES.clear()
        runner.run_gate(group, gate, LIMIT, threading.Lock())

    try:
        debt.settled_run(root, run)
    finally:
        runner.RECORDING.clear()


@pytest.mark.parametrize("probe", [False, True])
def test_a_gate_that_stopped_in_the_first_run_stays_stopped_after_the_second(
    runner: ModuleType,
    adopting: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    clock: Clock,
    probe: bool,
) -> None:
    group, gate = lint_gate()
    starts: list[str] = []

    def run(
        _group: Group,
        _gate: Gate,
        command: list[str],
        _directory: Path,
        limit: float,
        *_streams: object,
    ) -> subprocess.CompletedProcess[bytes]:
        starts.append("start")
        if len(starts) == 1:
            (adopting / "a.txt").write_text("fixed\n")
            clock.now += 1 if probe else limit
            raise subprocess.TimeoutExpired(command, limit)
        return subprocess.CompletedProcess(command, 0)

    monkeypatch.setattr(runner, "run_projects", run)
    settle(runner, adopting, group, gate)
    assert gate_times.STOPPED_AT_LIMIT == {"./lint"}
    assert runner.FAILED_GATES == ["./lint"]
    assert len(starts) == (2 if probe else 1)
    shown = capsys.readouterr().out
    assert shown.count("Hard Eng: lint stopped at its limit") == (1 if probe else 2)
    assert debt.record(adopting, [group], {"./lint"}, debt.OUTPUTS) == 1
    assert "fix them first: ./lint" in capsys.readouterr().out


def test_the_second_run_takes_what_the_first_run_left_and_the_next_check_starts_new(
    runner: ModuleType,
    adopting: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    clock: Clock,
) -> None:
    group, gate = lint_gate()
    monkeypatch.setattr(runner, "run_projects", clock.runs(wrote=adopting / "a.txt"))
    settle(runner, adopting, group, gate)
    assert clock.limits == [100, 70]
    assert runner.FAILED_GATES == []
    assert "elapsed 60.000s; limit 100s" in capsys.readouterr().out
    runner.run_gate(group, gate, LIMIT, nullcontext())
    assert clock.limits == [100, 70, 100]


def test_a_slow_preparation_takes_nothing_from_the_second_run(
    runner: ModuleType,
    adopting: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
) -> None:
    group, gate = lint_gate()
    monkeypatch.setattr(runner, "prepared_command", slow(clock, gate["command"]))
    monkeypatch.setattr(runner, "run_projects", clock.runs(wrote=adopting / "a.txt"))
    settle(runner, adopting, group, gate)
    assert clock.limits == [100, 70]
    assert runner.FAILED_GATES == []


def test_a_gate_that_stopped_fails_when_the_second_run_finds_a_recorded_pass(
    runner: ModuleType,
    adopting: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
) -> None:
    group, gate = lint_gate()
    found = iter([False, True])

    def cached(
        _root: Path, _check: object, command: list[str], *_rest: object
    ) -> list[str] | None:
        gate_cache.DECISION.hit = next(found)
        gate_cache.DECISION.record = None
        return None if gate_cache.DECISION.hit else command

    def run(
        _group: Group,
        _gate: Gate,
        command: list[str],
        _directory: Path,
        limit: float,
        *_streams: object,
    ) -> subprocess.CompletedProcess[bytes]:
        (adopting / "a.txt").write_text("fixed\n")
        clock.now += limit
        raise subprocess.TimeoutExpired(command, limit)

    # The stop at a limit below the budget gives the next run the whole budget, so time is left.
    monkeypatch.setattr(gate_times, "GATE_FLOOR_SECONDS", SPENT)
    gate_times.record_gate_time(adopting, "./lint", 5)
    monkeypatch.setattr(runner.gate_config, "cached_role", always(True))
    monkeypatch.setattr(gate_cache, "cached_command", cached)
    monkeypatch.setattr(runner, "run_projects", run)
    settle(runner, adopting, group, gate)
    assert next(found, None) is None
    assert gate_times.STOPPED_AT_LIMIT == {"./lint"}
    assert runner.FAILED_GATES == ["./lint"]


# The child leaves the group, so the kill does not reach it, and it holds the output pipe open.
HOLDS_THE_PIPE = (
    "import subprocess, sys, time\n"
    "child = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(12)'],"
    " start_new_session=True)\n"
    "print(child.pid, flush=True)\n"
    "time.sleep(60)\n"
)


@pytest.mark.parametrize("ends", ["limit", "watch"])
def test_the_wait_after_a_kill_ends_when_a_child_holds_the_pipe(
    monkeypatch: pytest.MonkeyPatch, ends: str
) -> None:
    monkeypatch.setattr(gate_times, "KILL_WAIT_SECONDS", 0.2, raising=False)
    child: list[int] = []

    def seen(out: str, _err: str) -> bool:
        if out.endswith("\n"):
            child[:] = [int(out)]
        return ends == "watch" and bool(child)

    command = [sys.executable, "-c", HOLDS_THE_PIPE]
    limit = 3 if ends == "limit" else 60
    started = time.monotonic()
    try:
        ran = process_group.run_in_group(
            command, timeout=limit, stdout=subprocess.PIPE, watch=seen, every=0.1
        )
    except subprocess.TimeoutExpired:
        assert ends == "limit"
    else:
        assert ends == "watch"
        assert ran.returncode == -signal.SIGKILL
        assert ran.stdout == f"{child[0]}\n"
    took = time.monotonic() - started
    subprocess.run(["kill", "-9", *map(str, child)], check=False, capture_output=True)
    assert child
    assert took < 9


def test_the_version_check_of_a_tool_ends_when_a_child_holds_the_pipe(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(gate_times, "KILL_WAIT_SECONDS", 0.2)
    version = tool_setup.TOOL_VERSIONS["shellcheck"]
    tool = tmp_path / "installs/shellcheck" / version / "bin/shellcheck"
    tool.parent.mkdir(parents=True)
    child = tmp_path / "child"
    tool.write_text(
        f"#!{sys.executable}\n"
        "import pathlib, subprocess, sys, time\n"
        "child = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(12)'],"
        " stdout=subprocess.DEVNULL, start_new_session=True)\n"
        f"pathlib.Path({str(child)!r}).write_text(str(child.pid))\n"
        "print('asked', file=sys.stderr, flush=True)\n"
        "time.sleep(60)\n"
    )
    tool.chmod(0o755)
    monkeypatch.setenv("PATH", str(tool.parent))
    spec = f"{tool_setup.PACKAGES['shellcheck']}@{version}"
    started = time.monotonic()
    broken = tool_setup.broken_tools([spec], tmp_path, 3)
    took = time.monotonic() - started
    subprocess.run(["/bin/kill", "-9", child.read_text()], check=False)
    assert broken[spec][1].endswith("no answer to --version")
    assert took < 9
