"""A folder that Hard Eng proves to be a byte copy of a package that another gate group judges in full is judged once, at its source."""

import copy
import json
import os
import shutil
import stat
import subprocess
import sys
import threading
import time
from collections.abc import Callable
from concurrent.futures import ThreadPoolExecutor
from contextlib import nullcontext
from pathlib import Path
from types import ModuleType, SimpleNamespace
from typing import TextIO

import decimate_resolved
import pytest
import yaml
from conftest import commit
from dart_boundaries import DART_TYPING, judged_copies, validate_dart_boundaries
from gate_config import Gate, Group
from project_files import keeping
from test_reports import REPORTS
from test_strict_refusals import project

OPTIONS = yaml.safe_dump(DART_TYPING)
SOURCE_FILES = {
    "pubspec.yaml": "name: lib_a\nversion: 1.0.0\n",
    "analysis_options.yaml": OPTIONS,
    "lib/a.dart": "int a() => 1;\n",
    "lib/src/b.dart": "int b() => 2;\n",
}
MARK = "functions/*/shared_copy/** linguist-generated\n"
NESTED = "A nested Dart settings file must include the package settings"
TYPES: Gate = {"name": "types", "role": "types", "command": ["dart", "analyze", "."]}
TESTS: Gate = {
    "name": "tests",
    "role": "tests",
    "command": ["dart", "test"],
    "report": {
        "type": "dart-tests",
        "tests": "coverage/tests.json",
        "coverage": "coverage/lcov.info",
    },
}
SCAN: Gate = {
    "name": "dead-code",
    "role": "dead-code-duplicates",
    "command": [
        "dart-decimate",
        "check",
        ".",
        "--threshold",
        "0",
        "--format",
        "json",
        "--strict",
    ],
    "report": {
        "type": "dart-decimate",
        "path": "coverage/decimate.json",
        "stdout": True,
    },
}
FINDING = {
    "rule_id": "dart-decimate/high-crap-score",
    "message": "a has CRAP score 56 with 0% line coverage",
    "line": 1,
}


def source_group(*gates: Gate) -> Group:
    return {
        "path": "packages/lib_a",
        "language": "dart",
        "sources": ["lib"],
        "checks": [copy.deepcopy(gate) for gate in gates],
    }


def function_group() -> Group:
    return {
        "path": "functions/f",
        "language": "dart",
        "sources": ["lib", "shared_copy"],
        "checks": [copy.deepcopy(TYPES), copy.deepcopy(SCAN)],
    }


def full_source() -> Group:
    return source_group(TYPES, TESTS, SCAN)


def packages_of(cwd: Path, command: list[str]) -> str:
    """The tool's package listing: each folder with a pubspec, narrowed by the `--workspace` roots."""
    chosen = [command[i + 1] for i, word in enumerate(command) if word == "--workspace"]
    roots = sorted(
        pubspec.parent.relative_to(cwd).as_posix()
        for pubspec in cwd.rglob("pubspec.yaml")
        if ".dart_tool" not in pubspec.parts
    )
    return json.dumps(
        {
            "workspaces": [
                {"root": "" if root == "." else root}
                for root in roots
                if not chosen or root in chosen or (root == "." and "." in chosen)
            ]
        }
    )


def boundary_rules(directory: Path) -> list[dict[str, str]]:
    return [
        {"from": "lib/main.dart", "disallow": "shared_copy"}
        if directory.name == "f"
        else {"from": "lib/a.dart", "disallow": "lib/src"}
    ]


FAKE_DECIMATE = """#!{python}
import fnmatch, json, os, sys
args = sys.argv[1:]
cwd = os.getcwd()
open({log!r}, "a").write(json.dumps([cwd, args]) + "\\n")
if args[0] == "config":
    name = os.path.basename(cwd)
    if "--config" in args:
        config = json.load(open(args[args.index("--config") + 1]))
    elif name.startswith("hard-eng-decimate-"):
        config = {{"health": {{"max_crap": 30}}}}
    elif os.path.exists(".dart-decimaterc.json"):
        config = json.load(open(".dart-decimaterc.json"))
    else:
        rule = (
            {{"from": "lib/main.dart", "disallow": "shared_copy"}}
            if name == "f"
            else {{"from": "lib/a.dart", "disallow": "lib/src"}}
        )
        config = {{"boundaries": [rule], "health": {{"max_crap": 30}}}}
    print(json.dumps({{"config": config}}))
else:
    chosen = [args[i + 1] for i, word in enumerate(args) if word == "--workspace"]
    roots = []
    for folder, dirs, names in os.walk("."):
        dirs[:] = [name for name in dirs if name != ".dart_tool"]
        if "pubspec.yaml" in names:
            roots.append(os.path.normpath(folder))
    roots = {roots!r} or sorted(roots)
    shown = [root for root in roots if not chosen or any(fnmatch.fnmatchcase(root, name) for name in chosen)]
    print(json.dumps({{"workspaces": [{{"root": "" if r == "." else r}} for r in shown]}}))
"""


def fake_decimate(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, roots: list[str] | None = None
) -> Path:
    """A `dart-decimate` on the path that logs each start as (folder, arguments); `roots` fixes its package listing."""
    folder = tmp_path.parent / f"{tmp_path.name}-tool"
    folder.mkdir(exist_ok=True)
    log = folder / "starts.jsonl"
    program = folder / "dart-decimate"
    program.write_text(
        FAKE_DECIMATE.format(python=sys.executable, log=str(log), roots=roots or [])
    )
    program.chmod(program.stat().st_mode | stat.S_IEXEC)
    monkeypatch.setenv("PATH", f"{folder}{os.pathsep}{os.environ['PATH']}")
    return log


def tool_starts(log: Path, folder: Path, name: str) -> list[list[str]]:
    """The arguments of each start of the fake tool for one subcommand in one folder."""
    rows = (
        [json.loads(line) for line in log.read_text().splitlines()]
        if log.exists()
        else []
    )
    return [
        args
        for where, args in rows
        if args[0] == name and Path(where).resolve() == folder.resolve()
    ]


def decimate_settings(monkeypatch: pytest.MonkeyPatch, max_crap: int = 30) -> None:
    real = subprocess.check_output

    def settings(
        command: list[str],
        cwd: Path,
        text: bool,
        timeout: float | None = None,
        stderr: int | None = None,
    ) -> str:
        if "dart-decimate" not in " ".join(command):
            return str(real(command, cwd=cwd, text=text))
        if "workspaces" in command:
            return packages_of(cwd, command)
        health = {"max_crap": max_crap}
        return json.dumps(
            {"config": {"boundaries": boundary_rules(cwd), "health": health}}
        )

    def printed(
        directory: Path, _config: str | None, _timeout: float
    ) -> dict[str, object]:
        fresh = directory.name.startswith("hard-eng-decimate-")
        return {
            "boundaries": boundary_rules(directory),
            "health": {"max_crap": 30 if fresh else max_crap},
        }

    monkeypatch.setattr(subprocess, "check_output", settings)
    monkeypatch.setattr(decimate_resolved, "printed_config", printed)


def layout(
    tmp_path: Path,
    runner: ModuleType,
    mark: str = MARK,
    changed: dict[str, str] | None = None,
    source_options: str = OPTIONS,
    shared_name: str = "lib_a",
) -> Path:
    source = {
        **SOURCE_FILES,
        "pubspec.yaml": f"name: {shared_name}\nversion: 1.0.0\n",
        "analysis_options.yaml": source_options,
    }
    files = {f"packages/lib_a/{name}": text for name, text in source.items()}
    files |= {
        f"functions/f/shared_copy/{name}": text
        for name, text in {**source, **(changed or {})}.items()
    }
    files |= {
        "functions/f/pubspec.yaml": "name: f\nversion: 1.0.0\n",
        "functions/f/analysis_options.yaml": OPTIONS,
        "functions/f/lib/main.dart": "void main() {}\n",
        ".gitattributes": mark,
    }
    root = project(tmp_path, files)
    runner.__dict__["ROOT"] = root
    return root


def build(
    tmp_path: Path,
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    mark: str = MARK,
    changed: dict[str, str] | None = None,
    source_options: str = OPTIONS,
    shared_name: str = "lib_a",
) -> Path:
    root = layout(tmp_path, runner, mark, changed, source_options, shared_name)
    decimate_settings(monkeypatch)
    return root


def refused(runner: ModuleType, group: Group, groups: list[Group]) -> str | None:
    try:
        runner.prepare_command(group, group["checks"][0], 60, groups)
    except ValueError as error:
        return str(error)
    return None


def test_a_proven_copy_with_a_source_group_skips_the_nested_settings_rule(
    tmp_path: Path, runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    build(tmp_path, runner, monkeypatch)
    group = function_group()
    assert refused(runner, group, [group, full_source()]) is None


@pytest.mark.parametrize(
    "gates",
    [
        pytest.param((TESTS, SCAN), id="no types gate"),
        pytest.param((TYPES, SCAN), id="no tests with coverage"),
        pytest.param((TYPES, TESTS), id="no Dart Decimate gate"),
        pytest.param(
            (
                TYPES,
                TESTS,
                {
                    **SCAN,
                    "command": [*SCAN["command"][:-1], "--no-boundary-violations"],
                },
            ),
            id="a Dart Decimate gate that is not the strict form",
        ),
        pytest.param(
            (
                TYPES,
                {**TESTS, "report": {"type": "dart-tests", "tests": "coverage/t.json"}},
                SCAN,
            ),
            id="tests without a coverage report",
        ),
    ],
)
def test_a_copy_is_judged_in_place_unless_every_condition_holds(
    tmp_path: Path,
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    gates: tuple[Gate, ...],
) -> None:
    build(tmp_path, runner, monkeypatch)
    group = function_group()
    assert NESTED in (refused(runner, group, [group, source_group(*gates)]) or "")
    assert NESTED in (refused(runner, group, [group]) or "")


def test_a_copy_with_one_changed_file_or_no_mark_is_judged_in_place(
    tmp_path: Path, runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    group = function_group()
    groups = [group, full_source()]
    build(tmp_path, runner, monkeypatch, changed={"lib/a.dart": "int a() => 9;\n"})
    assert NESTED in (refused(runner, group, groups) or "")
    build(tmp_path / "other", runner, monkeypatch, mark="")
    assert NESTED in (refused(runner, group, groups) or "")


@pytest.mark.parametrize(
    "edit",
    [
        "functions/f/shared_copy/lib/a.dart",
        "packages/lib_a/lib/a.dart",
        "functions/f/shared_copy/lib/new.dart",
    ],
)
def test_a_copy_with_an_edit_not_yet_committed_is_judged_in_place(
    tmp_path: Path, runner: ModuleType, monkeypatch: pytest.MonkeyPatch, edit: str
) -> None:
    root = build(tmp_path, runner, monkeypatch)
    (root / edit).write_text("int a() => 9;\n")
    group = function_group()
    assert NESTED in (refused(runner, group, [group, full_source()]) or "")
    _, scoped, _ = scan_run(runner, monkeypatch, [group, full_source()])
    assert scoped == []


@pytest.mark.parametrize("staged", [False, True])
def test_a_copy_synced_to_an_edit_not_yet_committed_stays_left_to_its_source(
    tmp_path: Path, runner: ModuleType, monkeypatch: pytest.MonkeyPatch, staged: bool
) -> None:
    root = build(tmp_path, runner, monkeypatch)
    for folder in ("packages/lib_a", "functions/f/shared_copy"):
        (root / folder / "lib/a.dart").write_text("int a() => 9;\n")
        (root / folder / "lib/c.dart").write_text("int c() => 3;\n")
    if staged:
        subprocess.run(["git", "add", "-A"], cwd=root, check=True)
    group = function_group()
    assert refused(runner, group, [group, full_source()]) is None
    _, scoped, _ = scan_run(runner, monkeypatch, [group, full_source()])
    assert scoped == ["."]


def test_an_unmarked_nested_settings_file_without_the_include_is_still_refused(
    tmp_path: Path, runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = build(tmp_path, runner, monkeypatch)
    (root / "functions/f/lib/tool").mkdir()
    (root / "functions/f/lib/tool/analysis_options.yaml").write_text(OPTIONS)
    commit(root, "a nested file that is no copy")
    group = function_group()
    message = refused(runner, group, [group, full_source()]) or ""
    assert NESTED in message
    assert "functions/f/lib/tool/analysis_options.yaml" in message


@pytest.mark.parametrize(
    ("source_options", "max_crap"),
    [
        pytest.param("analyzer: {}\n", 30, id="strict typing settings fail"),
        pytest.param(OPTIONS, 31, id="the CRAP limit is above 30"),
    ],
)
def test_a_source_that_fails_its_own_settings_does_not_excuse_its_copy(
    tmp_path: Path,
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    source_options: str,
    max_crap: int,
) -> None:
    build(tmp_path, runner, monkeypatch, source_options=source_options)
    decimate_settings(monkeypatch, max_crap)
    group = function_group()
    assert NESTED in (refused(runner, group, [group, full_source()]) or "")


def test_a_source_with_a_raised_limit_in_its_settings_does_not_excuse_its_copy(
    tmp_path: Path, runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    """HE-NO-SWITCH-OFF: the settings judge of the source group runs before its copy is left out."""
    build(tmp_path, runner, monkeypatch)

    def printed(
        directory: Path, _config: str | None, _timeout: float
    ) -> dict[str, object]:
        return {
            "boundaries": boundary_rules(directory),
            "health": {
                "max_crap": 30,
                "max_cognitive": 99 if directory.name == "lib_a" else 15,
            },
        }

    monkeypatch.setattr(decimate_resolved, "printed_config", printed)
    group = function_group()
    assert NESTED in (refused(runner, group, [group, full_source()]) or "")


def test_a_run_with_only_the_function_group_still_finds_the_source(
    tmp_path: Path, runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    build(tmp_path, runner, monkeypatch)
    group = function_group()
    runner.CONFIGURED[:] = [group, full_source()]
    try:
        assert refused(runner, group, [group]) is None
    finally:
        runner.CONFIGURED.clear()


def scan_run(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    groups: list[Group],
    outside: bool = False,
) -> tuple[bool, list[str], str]:
    """The tool is faked as it behaves: `--workspace` leaves the other packages out of its report."""
    commands: list[list[str]] = []

    def decimate(
        _group: Group,
        _gate: Gate,
        command: list[str],
        _directory: Path,
        _timeout: float,
        stdout: TextIO,
        _stderr: TextIO,
    ) -> SimpleNamespace:
        commands.append(command)
        report = json.loads(REPORTS["dart-decimate"])
        found = [{**FINDING, "path": "lib/main.dart"}] if outside else []
        if "--workspace" not in command:
            found.append({**FINDING, "path": "shared_copy/lib/a.dart"})
        report["findings"] = found
        report["verdict"] = "fail" if found else "pass"
        stdout.write(json.dumps(report))
        return SimpleNamespace(returncode=1 if found else 0)

    monkeypatch.setattr(runner, "run_projects", decimate)

    def unjudged(*_arguments: object) -> None:
        return None

    monkeypatch.setattr("resolved_settings.judge_before_run", unjudged)
    group = groups[0]
    failed = runner.run_limited_gate(
        group, group["checks"][1], 60, nullcontext(), groups
    )
    scoped = [
        command[index + 1]
        for command in commands
        for index, word in enumerate(command)
        if word == "--workspace"
    ]
    return failed, scoped, " ".join(commands[0])


def test_the_decimate_gate_leaves_out_a_proven_copy(
    tmp_path: Path, runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = build(tmp_path, runner, monkeypatch)
    (root / "functions/f/other").mkdir()
    (root / "functions/f/other/pubspec.yaml").write_text("name: other\n")
    commit(root, "another package in the function")
    group = function_group()
    failed, scoped, _ = scan_run(runner, monkeypatch, [group, full_source()])
    assert (failed, scoped) == (False, [".", "other"])


def test_findings_outside_a_copy_still_fail_the_gate(
    tmp_path: Path, runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    build(tmp_path, runner, monkeypatch)
    group = function_group()
    failed, scoped, _ = scan_run(runner, monkeypatch, [group, full_source()], True)
    assert (failed, scoped) == (True, ["."])


def test_a_copy_that_is_not_proven_keeps_the_whole_scan(
    tmp_path: Path, runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    build(tmp_path, runner, monkeypatch, changed={"lib/a.dart": "int a() => 9;\n"})
    group = function_group()
    failed, scoped, _ = scan_run(runner, monkeypatch, [group, full_source()])
    assert (failed, scoped) == (True, [])


def test_a_copy_without_a_source_group_keeps_the_whole_scan(
    tmp_path: Path, runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    build(tmp_path, runner, monkeypatch)
    group = function_group()
    failed, scoped, _ = scan_run(runner, monkeypatch, [group])
    assert (failed, scoped) == (True, [])


def need_decimate() -> None:
    if shutil.which("dart-decimate") is None:
        from tool_setup import PACKAGES, provision_batch

        provision_batch([PACKAGES["dart-decimate"] + "@latest"], 900)


BRANCHY = """int branchy(int a) {
  if (a > 1) { return 1; } else if (a > 2) { return 2; } else if (a > 3) { return 3; }
  else if (a > 4) { return 4; } else if (a > 5) { return 5; } else if (a > 6) { return 6; }
  return 0;
}
"""


@pytest.mark.parametrize(
    ("function_name", "other_name", "other_folder", "inner"),
    [
        pytest.param("'f'", "other # helper", "other", "", id="quoted and commented"),
        pytest.param("f", "example", "example", "example", id="same name in the copy"),
    ],
)
def test_the_real_tool_still_reports_the_code_of_the_function_and_its_other_packages(
    tmp_path: Path,
    runner: ModuleType,
    function_name: str,
    other_name: str,
    other_folder: str,
    inner: str,
) -> None:
    """A package name read from its text is no selector, and a copied package that shares a name with a kept one must not fail the scan: the scan is scoped by package folder."""
    need_decimate()
    source = {
        **SOURCE_FILES,
        "lib/a.dart": BRANCHY,
        ".dart-decimaterc.json": json.dumps(
            {
                "boundaries": [{"from": "lib/a.dart", "disallow": "lib/src"}],
                "health": {"max_crap": 30},
            }
        ),
    }
    if inner:
        source[f"{inner}/pubspec.yaml"] = f"name: {inner}\nversion: 1.0.0\n"
    files = {f"packages/lib_a/{name}": text for name, text in source.items()}
    files |= {f"functions/f/shared_copy/{name}": text for name, text in source.items()}
    sdk = "environment:\n  sdk: ^3.0.0\n"
    files |= {
        "functions/f/pubspec.yaml": f"name: {function_name}\nversion: 1.0.0\n{sdk}",
        "functions/f/analysis_options.yaml": OPTIONS,
        "functions/f/lib/main.dart": "void main() {}\n",
        "functions/f/lib/dead.dart": BRANCHY,
        f"functions/f/{other_folder}/pubspec.yaml": f"name: {other_name}\nversion: 1.0.0\n{sdk}",
        f"functions/f/{other_folder}/lib/src/unused.dart": "int o() => 1;\n",
        "functions/f/.dart-decimaterc.json": json.dumps(
            {
                "boundaries": [{"from": "lib/main.dart", "disallow": "shared_copy"}],
                "health": {"max_crap": 30},
            }
        ),
        ".gitattributes": MARK,
    }
    root = project(tmp_path, files)
    runner.__dict__["ROOT"] = root
    (root / "functions/f/coverage").mkdir()
    (root / "functions/f/coverage/lcov.info").write_text(
        "SF:lib/main.dart\nDA:1,1\nend_of_record\n"
    )
    group = function_group()
    groups = [group, full_source()]
    assert runner.run_limited_gate(
        group, group["checks"][1], 600, nullcontext(), groups
    )
    report = json.loads((root / "functions/f/coverage/decimate.json").read_text())
    paths = {finding["path"] for finding in report["findings"]}
    assert {"lib/dead.dart", f"{other_folder}/lib/src/unused.dart"} <= paths
    assert not any(path.startswith("shared_copy/") for path in paths)


def test_the_real_tool_selects_each_literal_package_folder_by_its_own_name(
    tmp_path: Path,
) -> None:
    """The second listing may be skipped only for names that the tool reads as plain paths; a bracket name selects another package."""
    from dart_boundaries import literal, package_roots

    need_decimate()
    names = ["examples/plain", "examples/plain2", "examples/a_b-c.d", "examples/s[o]"]
    sdk = "environment:\n  sdk: ^3.6.0\n"
    files = {
        "pubspec.yaml": f"name: top\n{sdk}workspace:\n"
        + "".join(f"  - {name}\n" for name in names),
        "examples/so/pubspec.yaml": f"name: so\nresolution: workspace\n{sdk}",
    }
    for number, name in enumerate(names):
        files[f"{name}/pubspec.yaml"] = (
            f"name: member{number}\nresolution: workspace\n{sdk}"
        )
    files["examples/so/pubspec.yaml"] = f"name: so\nresolution: workspace\n{sdk}"
    root = project(tmp_path, files)
    for name in names:
        picked = package_roots(root, [name], 60)
        assert literal(name) == (picked == [name]), (name, picked)
    assert package_roots(root, [n for n in names if literal(n)], 60) == sorted(
        n for n in names if literal(n)
    )


def test_a_project_with_no_mark_under_the_group_never_asks_git_about_copies(
    tmp_path: Path, runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Every Dart types gate runs this, the quick checks of the hooks too: with no folder mark below the group it must read nothing."""
    import generated_marks
    from dart_boundaries import typing_scope

    def asked(*_arguments: object) -> object:
        raise AssertionError("the proof of a copy was asked for")

    group = function_group()
    for mark in (
        "",
        "other/*/elsewhere/** linguist-generated\n",
        "*.g.dart linguist-generated\n",
    ):
        build(tmp_path / str(len(mark)), runner, monkeypatch, mark=mark)
        monkeypatch.setattr(generated_marks, "claims", asked)
        monkeypatch.setattr(generated_marks, "proven_copy", asked)
        assert typing_scope(runner.ROOT, group, [group], 60)[1] == frozenset()


def test_the_settings_of_a_source_are_judged_once_for_all_its_copies(
    tmp_path: Path, runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    import dart_boundaries

    build(tmp_path, runner, monkeypatch)
    calls: list[Path] = []
    real = dart_boundaries.validate_dart_boundaries

    def counted(command: list[str], directory: Path, timeout: float) -> None:
        calls.append(directory)
        real(command, directory, timeout)

    monkeypatch.setattr(dart_boundaries, "validate_dart_boundaries", counted)
    group = function_group()
    groups = [group, full_source()]
    for _ in range(3):
        assert dart_boundaries.judged_copies(runner.ROOT, group, groups, 60)
    assert calls == [runner.ROOT / "packages/lib_a"]


def test_gates_in_parallel_judge_a_shared_source_once(
    tmp_path: Path, runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    import dart_boundaries

    build(tmp_path, runner, monkeypatch)
    calls: list[Path] = []
    real = dart_boundaries.validate_dart_boundaries

    def slow(command: list[str], directory: Path, timeout: float) -> None:
        calls.append(directory)
        time.sleep(0.5)
        real(command, directory, timeout)

    monkeypatch.setattr(dart_boundaries, "validate_dart_boundaries", slow)
    group = function_group()
    groups = [group, full_source()]

    def judge(_: int) -> frozenset[str]:
        return dart_boundaries.judged_copies(runner.ROOT, group, groups, 60)

    with ThreadPoolExecutor(2) as pool:
        found = list(pool.map(judge, range(2)))
    assert all(found)
    assert calls == [runner.ROOT / "packages/lib_a"]


def test_a_quick_check_does_not_start_the_tool_to_judge_a_source(
    tmp_path: Path, runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    """The hooks add no time: the quick check skips the copy on the gates of the source group, and the full check starts the tool."""
    import dart_boundaries

    build(tmp_path, runner, monkeypatch)

    def started(*_arguments: object) -> None:
        raise AssertionError("the quick check started Dart Decimate")

    def asked(*_arguments: object) -> None:
        raise AssertionError("the quick check asked git for the state on disk")

    monkeypatch.setattr(dart_boundaries, "validate_dart_boundaries", started)
    monkeypatch.setattr(dart_boundaries, "same_on_disk", asked)
    monkeypatch.setattr("sys.argv", ["hard-eng.py", "check", "--quick"])
    group = function_group()
    assert dart_boundaries.judged_copies(
        runner.ROOT, group, [group, full_source()], 60
    ) == frozenset({"shared_copy"})


def test_a_check_that_leaves_the_scan_to_ci_does_not_start_the_tool_to_judge_a_source(
    tmp_path: Path, runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A local check with pre_push_checks "ci" prepares no Dart Decimate, so the types gate must not start it (#926)."""
    import dart_boundaries
    import gate_schedule

    build(tmp_path, runner, monkeypatch)

    def started(*_arguments: object) -> None:
        raise AssertionError("a check that leaves the scan to CI started Dart Decimate")

    leaves = threading.Event()
    leaves.set()
    monkeypatch.setattr(gate_schedule, "CI_LEAVES", leaves)
    monkeypatch.setattr(dart_boundaries, "validate_dart_boundaries", started)
    monkeypatch.setattr("resolved_settings.validate_resolved", started)
    monkeypatch.setattr("sys.argv", ["hard-eng.py", "check"])
    group = function_group()
    assert dart_boundaries.judged_copies(
        runner.ROOT, group, [group, full_source()], 60
    ) == frozenset({"shared_copy"})


def test_a_package_inside_a_proven_copy_is_left_out_with_it(
    tmp_path: Path, runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A copy of a package that holds an example package keeps it out of the function's scan."""
    root = build(
        tmp_path,
        runner,
        monkeypatch,
        changed=None,
    )
    for folder in ("packages/lib_a", "functions/f/shared_copy"):
        (root / folder / "example").mkdir()
        (root / folder / "example/pubspec.yaml").write_text("name: example\n")
    commit(root, "an example package in the source and its copy")
    group = function_group()
    failed, scoped, _ = scan_run(runner, monkeypatch, [group, full_source()])
    assert (failed, scoped) == (False, ["."])


def test_a_scan_of_dot_slash_leaves_out_a_proven_copy(
    tmp_path: Path, runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    build(tmp_path, runner, monkeypatch)
    group = function_group()
    group["checks"][1]["command"][2] = "./"
    failed, scoped, _ = scan_run(runner, monkeypatch, [group, full_source()])
    assert (failed, scoped) == (False, ["."])


def test_an_attributes_file_without_a_double_star_is_not_parsed_for_copies(
    tmp_path: Path, runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A folder mark ends in `/**`, so a file without `**` needs no parse, and no import of the parser, on a cold hook."""
    import generated_marks
    from dart_boundaries import typing_scope

    def parsed(*_arguments: object) -> list[str]:
        raise AssertionError("the attributes file was parsed")

    build(tmp_path, runner, monkeypatch, mark="*.g.dart linguist-generated\n")
    monkeypatch.setattr(generated_marks, "marks", parsed)
    group = function_group()
    assert typing_scope(runner.ROOT, group, [group], 60)[1] == frozenset()


def test_a_copy_and_its_source_package_share_one_dart_tool_config_read(
    tmp_path: Path, runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = layout(tmp_path, runner)
    log = fake_decimate(tmp_path, monkeypatch)
    group = function_group()
    source = root / "packages/lib_a"
    with keeping("freshness"):
        assert judged_copies(root, group, [group, full_source()], 60)
        validate_dart_boundaries(SCAN["command"], source, 60)
        decimate_resolved.printed_config(source, None, 60)
    assert len(tool_starts(log, source, "config")) == 1


def test_a_package_whose_copies_hold_no_workspace_skips_the_second_workspace_listing(
    tmp_path: Path, runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = layout(tmp_path, runner)
    log = fake_decimate(tmp_path, monkeypatch, ["."])
    group = function_group()
    command = runner.leave_out_copies(
        root, SCAN["command"], group, [group, full_source()], 60
    )
    assert command[-2:] == ["--workspace", "."]
    assert len(tool_starts(log, root / "functions/f", "workspaces")) == 1


def test_a_workspace_name_with_a_glob_character_keeps_the_second_workspace_listing(
    tmp_path: Path, runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = layout(tmp_path, runner)
    log = fake_decimate(tmp_path, monkeypatch, [".", "examples/sample[one]"])
    group = function_group()
    with pytest.raises(ValueError, match="does not select exactly"):
        runner.leave_out_copies(
            root, SCAN["command"], group, [group, full_source()], 60
        )
    assert len(tool_starts(log, root / "functions/f", "workspaces")) == 2


def test_a_second_gate_in_the_same_folder_reuses_the_workspace_listing(
    tmp_path: Path, runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = layout(tmp_path, runner)
    log = fake_decimate(tmp_path, monkeypatch)
    group = function_group()
    groups = [group, full_source()]
    boundaries = ["dart-decimate", "check", ".", "--boundary-violations", "--strict"]
    with keeping("freshness"):
        for command in (SCAN["command"], boundaries):
            scoped = runner.leave_out_copies(root, command, group, groups, 60)
            assert scoped[-2:] == ["--workspace", "."]
    assert len(tool_starts(log, root / "functions/f", "workspaces")) == 2


def listed_after(
    tmp_path: Path,
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    change: Callable[[Path], None],
) -> tuple[list[str], int]:
    """The scoped command of a second gate and the workspace listing starts, after `change` ran between two gates of one check."""
    root = layout(tmp_path, runner)
    log = fake_decimate(tmp_path, monkeypatch)
    group = function_group()
    groups = [group, full_source()]
    with keeping("freshness"):
        runner.leave_out_copies(root, SCAN["command"], group, groups, 60)
        change(root)
        scoped = runner.leave_out_copies(root, SCAN["command"], group, groups, 60)
    return scoped, len(tool_starts(log, root / "functions/f", "workspaces"))


def add_package(root: Path) -> None:
    (root / "functions/f/other").mkdir()
    (root / "functions/f/other/pubspec.yaml").write_text("name: other\n")


def ignore_folder(root: Path) -> None:
    (root / ".gitignore").write_text("functions/f/other/\n")


def test_a_new_package_in_a_folder_lists_the_workspaces_again(
    tmp_path: Path, runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    scoped, starts = listed_after(tmp_path, runner, monkeypatch, add_package)
    assert scoped[-4:] == ["--workspace", ".", "--workspace", "other"]
    assert starts == 4


def test_a_gitignore_above_a_folder_lists_the_workspaces_again(
    tmp_path: Path, runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    assert listed_after(tmp_path, runner, monkeypatch, ignore_folder)[1] == 4
