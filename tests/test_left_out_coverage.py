"""A source that only a left-out test covers: the tests gate runs the files that it left out and adds their coverage."""

import json
import shutil
import subprocess
import sys
import threading
from pathlib import Path
from types import ModuleType
from typing import cast

import gitleaks_scan
import pytest
import reports
from gate_config import Group
from project_setup import DART_TESTS, FLUTTER_TESTS
from tool_setup import TOOL_VERSIONS

BUN = "bun test --coverage --coverage-reporter=lcov --reporter=junit --reporter-outfile=coverage/junit.xml"
BUN_REPORT = {
    "type": "lcov-tests",
    "tests": "coverage/junit.xml",
    "coverage": "coverage/lcov.info",
}
SOURCE_TEXT = "export function {name}() {{\n  return 1;\n}}\n"
TEST_TEXT = """import {{ appendFileSync }} from "node:fs";
import {{ expect, test }} from "bun:test";
import {{ {name} }} from "{source}";

test("{name}", () => {{
  appendFileSync("ran.log", "{name}\\n");
  expect({name}()).toBe({wanted});
}});
"""
MISSED = "Hard Eng: ./tests did not pass without tests/bundle.test.ts; "
ADDED = MISSED + "it now runs only their tests, to add that coverage."
WHOLE = MISSED + "it runs again with nothing left out, and that run gives the result."


def write(root: Path, name: str, text: str) -> None:
    path = root / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


def use_bun_store(root: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    """A tool store whose pinned Bun is the Bun on PATH, as CI installs it."""
    bun = shutil.which("bun")
    assert bun is not None
    folder = root / ".store" / "installs" / "bun" / TOOL_VERSIONS["bun"] / "bin"
    folder.mkdir(parents=True)
    (folder / "bun").symlink_to(Path(bun).resolve())
    monkeypatch.setenv("HARD_ENG_NATIVE_DATA_DIR", str(root / ".store"))


def bun_project(
    root: Path,
    monkeypatch: pytest.MonkeyPatch,
    *,
    shared: bool = False,
    orphan: bool = False,
    wanted: int = 1,
    lines: int = 0,
    measured: int = 1,
) -> Group:
    """`config` is loaded only by the performance test, unless `shared`; `lines` adds lines that only that test runs to a source that another test loads."""
    use_bun_store(root, monkeypatch)
    app = SOURCE_TEXT.format(name="app")
    if lines:
        body = "".join(f"  value += {n};\n" for n in range(lines))
        app += (
            f"export function heavy() {{\n  let value = 0;\n{body}  return value;\n}}\n"
        )
    write(root, "src/app.ts", app)
    write(
        root,
        "tests/app.test.ts",
        TEST_TEXT.format(name="app", source="../src/app", wanted=wanted),
    )
    write(root, "vite.config.ts", SOURCE_TEXT.format(name="config"))
    bundle = TEST_TEXT.format(name="config", source="../vite.config", wanted=measured)
    if lines:
        bundle += (
            'import { heavy } from "../src/app";\ntest("heavy", () => void heavy());\n'
        )
    write(root, "tests/bundle.test.ts", bundle)
    if shared:
        write(
            root,
            "tests/config.test.ts",
            TEST_TEXT.format(name="config", source="../vite.config", wanted=1),
        )
    if orphan:
        write(root, "src/orphan.ts", SOURCE_TEXT.format(name="orphan"))
    scripts = {"test": BUN, "test:performance": "bun test tests/bundle.test.ts"}
    write(root, "package.json", json.dumps({"name": "p", "scripts": scripts}))
    return package(
        "javascript",
        ["bun", "run", "test"],
        ["bun", "run", "test:performance"],
        BUN_REPORT,
        ["src", "vite.config.ts"],
    )


def package(
    language: str,
    tests: list[str],
    performance: list[str],
    report: dict[str, str],
    sources: list[str],
) -> Group:
    checks = [
        {"name": "tests", "role": "tests", "command": tests, "report": report},
        {"name": "performance", "role": "performance", "command": performance},
    ]
    return cast(
        Group,
        {"path": ".", "language": language, "sources": sources, "checks": checks},
    )


def run_tests_gate(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch, root: Path, group: Group
) -> bool:
    monkeypatch.setattr(runner, "ROOT", root)
    return runner.run_gate(group, group["checks"][0], 120, threading.Lock())


def ran(root: Path) -> list[str]:
    return sorted((root / "ran.log").read_text().split())


def test_a_source_that_only_a_left_out_test_loads_passes(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    group = bun_project(tmp_path, monkeypatch)
    kept: list[list[str]] = []

    def keep(_group: Group, _gate: object, command: list[str], *_rest: object) -> None:
        kept.append(command)

    monkeypatch.setattr(runner, "after_run", keep)
    assert run_tests_gate(runner, monkeypatch, tmp_path, group) is False
    out = capsys.readouterr().out
    assert ADDED in out
    assert "PASS tests (exit 0;" in out
    assert "FAIL" not in out
    assert ran(tmp_path) == ["app", "config"]
    report = (tmp_path / "coverage/junit.xml").read_text()
    assert "app.test.ts" in report
    assert "bundle.test.ts" not in report
    assert kept == [
        ["bun", "run", "test", "--path-ignore-patterns=tests/bundle.test.ts"]
    ]


def test_a_source_that_the_left_out_tests_mostly_cover_passes(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    group = bun_project(tmp_path, monkeypatch, shared=True, lines=30)
    assert run_tests_gate(runner, monkeypatch, tmp_path, group) is False
    assert ADDED in capsys.readouterr().out
    assert ran(tmp_path) == ["app", "config", "config"]


def test_a_source_that_no_test_loads_still_fails(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    """The performance command names the source too: a path that is no test file covers nothing."""
    group = bun_project(tmp_path, monkeypatch, orphan=True)
    group["checks"][1]["command"] += ["src/orphan.ts"]
    assert run_tests_gate(runner, monkeypatch, tmp_path, group) is True
    out = capsys.readouterr().out
    assert "Coverage report omits production files: src/orphan.ts. " in out
    assert out.count("Hard Eng: ./tests did not pass without") == 1
    assert ran(tmp_path) == ["app", "config"]


def test_low_coverage_for_another_reason_runs_only_the_left_out_file_and_fails(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    group = bun_project(tmp_path, monkeypatch, shared=True, lines=30)
    bundle = tmp_path / "tests/bundle.test.ts"
    bundle.write_text(bundle.read_text().replace("void heavy()", "undefined"))
    assert run_tests_gate(runner, monkeypatch, tmp_path, group) is True
    out = capsys.readouterr().out
    assert ADDED in out
    assert "Line coverage is below 70%" in out
    assert ran(tmp_path) == ["app", "config", "config"]


def test_a_run_with_nothing_missing_runs_each_test_once(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    group = bun_project(tmp_path, monkeypatch, shared=True)
    assert run_tests_gate(runner, monkeypatch, tmp_path, group) is False
    assert "did not pass" not in capsys.readouterr().out
    assert ran(tmp_path) == ["app", "config"]


def test_a_run_with_a_failed_test_runs_once_and_fails(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    group = bun_project(tmp_path, monkeypatch, wanted=2)
    assert run_tests_gate(runner, monkeypatch, tmp_path, group) is True
    assert "did not pass" not in capsys.readouterr().out
    assert ran(tmp_path) == ["app"]


def test_a_failed_performance_test_is_left_to_the_performance_gate(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    group = bun_project(tmp_path, monkeypatch, measured=2)
    assert run_tests_gate(runner, monkeypatch, tmp_path, group) is False
    out = capsys.readouterr().out
    assert (
        "Hard Eng: that run ended with exit 1. The tests gate takes only its coverage; "
        "the performance gate gives the result of its tests." in out
    )


def test_a_bun_coverage_minimum_is_judged_on_a_whole_run(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    group = bun_project(tmp_path, monkeypatch, shared=True, lines=30)
    write(tmp_path, "bunfig.toml", "[test]\ncoverageThreshold = 0.8\n")
    assert run_tests_gate(runner, monkeypatch, tmp_path, group) is False
    assert WHOLE in capsys.readouterr().out
    assert ran(tmp_path) == ["app", "app", "config", "config", "config"]


def test_a_bun_command_with_a_path_of_its_own_runs_whole(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    group = bun_project(tmp_path, monkeypatch)
    manifest = tmp_path / "package.json"
    manifest.write_text(manifest.read_text().replace(BUN, f"{BUN} tests"))
    assert run_tests_gate(runner, monkeypatch, tmp_path, group) is False
    assert ran(tmp_path) == ["app", "app", "config"]


def test_a_package_with_only_performance_tests_runs_them(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    group = bun_project(tmp_path, monkeypatch)
    (tmp_path / "tests/app.test.ts").unlink()
    group["sources"] = ["vite.config.ts"]
    assert run_tests_gate(runner, monkeypatch, tmp_path, group) is False
    assert WHOLE in capsys.readouterr().out
    assert ran(tmp_path) == ["config"]


def python_project(root: Path, *options: str) -> Group:
    write(root, "pkg/__init__.py", "")
    body = "".join(f"    value += {n}\n" for n in range(20))
    heavy = f"def heavy():\n    value = 0\n{body}    return value\n"
    write(root, "pkg/heavy.py", heavy)
    ran = "    open('ran.log', 'a').write('{0}\\n')\n"
    write(
        root,
        "tests/test_app.py",
        "def test_app():\n    import pkg\n" + ran.format("app"),
    )
    write(
        root,
        "tests/bench/test_heavy.py",
        "from pkg.heavy import heavy\n\n\ndef test_heavy():\n    assert heavy()\n"
        + ran.format("heavy"),
    )
    write(root, "pytest.ini", "[pytest]\npythonpath = .\ntestpaths = tests\n")
    tests = [
        *(sys.executable, "-m", "pytest", "-p", "no:cacheprovider", "--cov=pkg"),
        "--cov-report=json:coverage/coverage.json",
        "--junitxml=coverage/junit.xml",
        *options,
    ]
    report = {
        "type": "python-tests",
        "tests": "coverage/junit.xml",
        "coverage": "coverage/coverage.json",
    }
    performance = ["pytest", "tests/bench", "pkg/heavy.py"]
    return package("python", tests, performance, report, ["pkg"])


@pytest.mark.parametrize(
    "option",
    ["--cov-fail-under=0", "--cov-fail-under=90"],
    ids=["no-minimum", "minimum-of-pytest"],
)
def test_pytest_adds_the_coverage_of_the_left_out_files(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    option: str,
) -> None:
    group = python_project(tmp_path, option)
    assert run_tests_gate(runner, monkeypatch, tmp_path, group) is False
    out = capsys.readouterr().out
    assert "it now runs only their tests, to add that coverage." in out
    assert "PASS tests" in out
    assert ran(tmp_path) == ["app", "heavy"]


def test_a_minimum_of_pytest_that_both_runs_miss_fails(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    group = python_project(tmp_path, "--cov-fail-under=90")
    write(tmp_path, "pkg/more.py", "".join(f"v{n} = {n}\n" for n in range(9)))
    assert run_tests_gate(runner, monkeypatch, tmp_path, group) is True
    assert ran(tmp_path) == ["app", "heavy"]


@pytest.mark.parametrize("minimum", [10, 90], ids=["reached", "missed"])
def test_a_run_that_failed_for_a_cause_of_its_own_stays_failed(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, minimum: int
) -> None:
    """A plugin, such as one for snapshots, can fail a run whose tests all pass."""
    group = python_project(tmp_path, f"--cov-fail-under={minimum}")
    ends = (
        "def pytest_sessionfinish(session):\n"
        "    if any('test_app' in item.nodeid for item in session.items):\n"
        "        session.exitstatus = 1\n"
    )
    write(tmp_path, "conftest.py", ends)
    write(tmp_path, "pkg/heavy.py", "def heavy():\n    return 1\n")
    write(
        tmp_path,
        "tests/test_heavy_loads.py",
        "import pkg.heavy\n\n\ndef test_a():\n    assert pkg.heavy\n",
    )
    assert run_tests_gate(runner, monkeypatch, tmp_path, group) is True
    assert ran(tmp_path) == ["app"]


LCOV_TESTS = {"type": "lcov-tests", "tests": "junit.xml", "coverage": "lcov.info"}
DART_REPORT = {"type": "dart-tests", "tests": "tests.jsonl", "coverage": "lcov.info"}
DENO = ["deno", "test", "--clean", "--coverage=coverage"]
PERFORMANCE = ["./perf", "bench/y_test.ts", "lib/b.ts"]
RUNNERS = {
    "deno": ("deno", DENO, [*DENO, "perf", "bench/y_test.ts"]),
    "dart": ("dart", DART_TESTS, [*DART_TESTS, "test/perf/x_test.dart"]),
    "flutter": ("dart", FLUTTER_TESTS, [*FLUTTER_TESTS, "test/perf/x_test.dart"]),
}
JUNIT = '<testsuite><testcase name="a"/></testsuite>'
EVENTS = '{"type":"testDone","hidden":false,"skipped":false,"result":"success"}\n{"type":"done","success":true}\n'


def no_file(_files: set[Path]) -> set[Path]:
    return set()


@pytest.mark.parametrize("name", list(RUNNERS))
def test_deno_and_dart_run_only_the_left_out_test_files(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    name: str,
) -> None:
    language, tests, wanted = RUNNERS[name]
    dart = language == "dart"
    suffix = "dart" if dart else "ts"
    for file in (
        "test/a_test.dart",
        "test/perf/x_test.dart",
        "perf/x_test.ts",
        "bench/y_test.ts",
        f"lib/a.{suffix}",
        f"lib/b.{suffix}",
    ):
        write(tmp_path, file, "int x() {\n  return 1;\n}\n")
    write(tmp_path, "pubspec.yaml", "name: p\n")
    performance = ["dart", "test", "test/perf"] if dart else ["deno", *PERFORMANCE]
    report = DART_REPORT if dart else LCOV_TESTS
    group = package(language, tests, performance, report, ["lib"])
    seen: list[list[str]] = []

    def fake(
        _role: object, command: list[str], directory: Path, *_rest: object
    ) -> subprocess.CompletedProcess[bytes]:
        seen.append(command)
        write(directory, report["tests"], EVENTS if dart else JUNIT)
        records = "".join(
            f"SF:lib/{file}.{suffix}\nFN:1,x\nDA:1,1\nBRDA:1,0,0,{hit}\nend_of_record\n"
            for file, hit in (("a", "-"), ("b", 1))[: 1 if len(seen) == 1 else 2]
        )
        write(directory, "lcov.info", records)
        return subprocess.CompletedProcess(command, 0)

    monkeypatch.setattr(gitleaks_scan, "run_gate_command", fake)
    monkeypatch.setattr(reports, "erased_dart", no_file)
    assert run_tests_gate(runner, monkeypatch, tmp_path, group) is False
    assert seen[0] != tests
    assert seen[1:] == [wanted]
    assert "Branch coverage: 1/2 (" in capsys.readouterr().out


def test_the_join_of_the_shards_names_the_files_whose_coverage_it_lacks(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    group = python_project(tmp_path)
    gate = group["checks"][0]
    gate["shards"] = 1
    for part, failed in (("1", False), ("merge", True)):
        gate["part"] = part
        assert run_tests_gate(runner, monkeypatch, tmp_path, group) is failed
    out = capsys.readouterr().out
    assert (
        "This sharded gate leaves out tests/bench, pkg/heavy.py and does not count "
        "their coverage, so cover the sources in a test that it runs" in out
    )
    assert ran(tmp_path) == ["app"]
