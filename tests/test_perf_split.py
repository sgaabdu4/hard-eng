"""A package with a performance gate runs each performance test once: its tests gate leaves those files out."""

import json
import subprocess
import threading
from pathlib import Path
from types import ModuleType
from typing import cast

import perf_split
import pytest
from gate_config import Gate, Group
from project_setup import DART_TESTS, FLUTTER_TESTS

PYTEST = ["uv", "run", "--no-sync", "pytest", "--cov", "--junitxml=coverage/junit.xml"]


def gate(role: str, command: list[str]) -> Gate:
    return cast(Gate, {"name": role, "role": role, "command": command})


def package(language: str, tests: list[str], performance: list[str]) -> Group:
    return cast(
        Group,
        {
            "path": ".",
            "language": language,
            "checks": [gate("tests", tests), gate("performance", performance)],
        },
    )


def write(root: Path, *names: str) -> None:
    for name in names:
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("x = 1\n")


def leave_out(
    root: Path, group: Group, related: bool = False, which: int = 0
) -> list[str]:
    check = group["checks"][which]
    return perf_split.leave_out_performance(
        root, check["command"], group, check, related
    )


def test_pytest_ignores_the_performance_folder(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    write(tmp_path, "tests/performance/test_speed.py")
    group = package("python", PYTEST, ["pytest", "tests/performance"])
    assert leave_out(tmp_path, group) == [
        *PYTEST[:4],
        "--ignore=tests/performance",
        *PYTEST[4:],
    ]
    assert "leaves out tests/performance" in capsys.readouterr().out


def test_deno_ignores_the_performance_folder(tmp_path: Path) -> None:
    write(tmp_path, "tests/performance/handlers_test.ts")
    tests = ["deno", "test", "--clean", "--coverage=coverage/deno"]
    group = package("deno", tests, ["deno", "test", "tests/performance"])
    assert leave_out(tmp_path, group) == [
        "deno",
        "test",
        "--ignore=tests/performance",
        "--clean",
        "--coverage=coverage/deno",
    ]


def test_bun_ignores_the_file_that_the_performance_script_runs(tmp_path: Path) -> None:
    scripts = {
        "test:coverage": "bun test --coverage",
        "test:performance": "bun test tests/bundle.test.ts",
    }
    (tmp_path / "package.json").write_text(json.dumps({"scripts": scripts}))
    write(tmp_path, "tests/bundle.test.ts")
    group = package(
        "javascript",
        ["bun", "run", "test:coverage"],
        ["bun", "run", "test:performance"],
    )
    assert leave_out(tmp_path, group) == [
        "bun",
        "run",
        "test:coverage",
        "--path-ignore-patterns=tests/bundle.test.ts",
    ]


def test_a_bun_script_that_is_not_plain_bun_test_is_left_alone_and_said_so(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    scripts = {
        "test:coverage": "vitest run --coverage",
        "test:performance": "vitest run tests/bundle.test.ts",
    }
    (tmp_path / "package.json").write_text(json.dumps({"scripts": scripts}))
    write(tmp_path, "tests/bundle.test.ts")
    tests = ["bun", "run", "test:coverage"]
    group = package("javascript", tests, ["bun", "run", "test:performance"])
    assert leave_out(tmp_path, group) == tests
    assert "run twice" in capsys.readouterr().out


@pytest.mark.parametrize("tests", [FLUTTER_TESTS, DART_TESTS], ids=["flutter", "dart"])
def test_dart_lists_the_other_test_files(tmp_path: Path, tests: list[str]) -> None:
    write(
        tmp_path,
        "test/a_test.dart",
        "test/b/c_test.dart",
        "test/performance/speed_perf_test.dart",
    )
    group = package(
        "dart", tests, ["dart", "test", "test/performance", "--reporter=json"]
    )
    assert leave_out(tmp_path, group) == [
        *tests,
        "test/a_test.dart",
        "test/b/c_test.dart",
    ]


def test_dart_with_no_test_file_left_runs_unchanged_and_says_so(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    write(tmp_path, "test/performance/speed_perf_test.dart")
    group = package("dart", FLUTTER_TESTS, ["dart", "test", "test/performance"])
    assert leave_out(tmp_path, group) == FLUTTER_TESTS
    assert "run twice" in capsys.readouterr().out


def test_dart_with_no_performance_file_among_the_tests_stays_silent(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    write(tmp_path, "test/a_test.dart")
    group = package("dart", FLUTTER_TESTS, ["dart", "test", "test/performance"])
    assert leave_out(tmp_path, group) == FLUTTER_TESTS
    assert capsys.readouterr().out == ""


def test_a_package_without_a_performance_gate_and_a_related_run_keep_their_command(
    tmp_path: Path,
) -> None:
    write(tmp_path, "tests/performance/test_speed.py")
    group = package("python", PYTEST, ["pytest", "tests/performance"])
    assert leave_out(tmp_path, group, related=True) == PYTEST
    alone = cast(Group, {**group, "checks": [group["checks"][0]]})
    assert leave_out(tmp_path, alone) == PYTEST
    assert leave_out(tmp_path, group, which=1) == ["pytest", "tests/performance"]


def test_the_runner_runs_the_tests_gate_without_the_performance_files(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    write(tmp_path, "tests/performance/test_speed.py", "main.py")
    report = {"type": "python-tests", "tests": "junit.xml", "coverage": "cov.json"}
    tests = cast(Gate, {**gate("tests", PYTEST), "report": report})
    group = cast(
        Group,
        {
            "path": ".",
            "language": "python",
            "sources": ["main.py"],
            "checks": [tests, gate("performance", ["pytest", "tests/performance"])],
        },
    )
    seen: list[list[str]] = []

    def fake(
        _names: object, command: list[str], *_rest: object, **_more: object
    ) -> subprocess.CompletedProcess[bytes]:
        seen.append(command)
        return subprocess.CompletedProcess(command, 0)

    monkeypatch.setattr(runner, "run_settled", fake)
    monkeypatch.setattr(runner, "ROOT", tmp_path)
    runner.run_gate(group, tests, 5, threading.Lock())
    assert "--ignore=tests/performance" in seen[0]
