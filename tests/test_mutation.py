import configparser
import fnmatch
import json
import signal
import subprocess
import sys
import textwrap
import time
from pathlib import Path
from unittest.mock import Mock

import mutation
import pytest
from conftest import SOURCE, commit, gone, init, spawner
from gate_config import Group
from tool_setup import TOOL_VERSIONS

PRICE = """\
def discount(total: float, member: bool) -> float:
    if total >= 100 and member:
        return total * 0.9
    return total


class Basket:
    def label(self, total: float) -> str:
        if total >= 50:
            raise ValueError("too large for a small basket")
        return "small order"
"""


def project(root: Path, tests: list[str], module: str = "src/shop/price.py") -> None:
    init(root)
    checks = [{"name": "tests", "role": "tests", "command": tests}]
    package = {"path": ".", "language": "python", "sources": ["src"], "checks": checks}
    config = {"packages": [{"name": "shop", **package}], "shared": list[str]()}
    (root / "hard-eng.gates.json").write_text(json.dumps(config))
    if (package := (root / module).parent) != root:
        package.mkdir(parents=True)
        (package / "__init__.py").write_text("")
    (root / module).write_text(PRICE.replace("total >= 100 and ", ""))
    (root / "tests").mkdir()
    (root / "tests/test_price.py").write_text(
        textwrap.dedent(f"""\
            import pytest
            from {mutation.module_name(module)} import Basket, discount


            def test_members_over_100_get_ten_percent_off() -> None:
                assert discount(200, True) == 180


            def test_label() -> None:
                assert Basket().label(10) == "small order"
                with pytest.raises(ValueError):
                    Basket().label(60)
        """)
    )
    (root / "pyproject.toml").write_text(
        '[project]\nname = "shop"\nversion = "0"\nrequires-python = ">=3.12"\n'
    )
    commit(root, "base")
    (root / module).write_text(PRICE)
    commit(root, "require a total of 100")


def package_testing(command: list[str]) -> Group:
    check = {"name": "tests", "role": "tests", "command": command}
    return {"path": ".", "language": "python", "checks": [check]}


def sources(directory: Path, group: Group) -> set[Path]:
    return {
        path.resolve() for path in directory.rglob("*.py") if "tests" not in path.parts
    }


def test_changed_lines_become_the_ranges_the_tools_mutate() -> None:
    diff = textwrap.dedent("""\
        diff --git a/src/a b.ts b/src/a b.ts
        --- a/src/a b.ts\t
        +++ b/src/a b.ts\t
        @@ -2 +2,3 @@ export function discount() {
        @@ -9,2 +11,0 @@
        @@ -20 +22 @@
        --- a/src/gone.ts
        +++ /dev/null
        @@ -1,4 +0,0 @@
    """)
    changed = mutation.changed_lines(diff)
    assert changed == {"src/a b.ts": {2, 3, 4, 22}}
    assert mutation.ranges(changed["src/a b.ts"]) == [(2, 4), (22, 22)]


def test_python_changes_select_the_functions_and_methods_that_hold_them() -> None:
    source = "import os\n\n# helper\n@cache\ndef first():\n    return 1\n\n\ndef second():\n    return 2\n\n\nclass Box:\n    def open(self):\n        return 'open'\n"
    selected = mutation.changed_functions("src/shop/__init__.py", source, {4, 15})
    assert selected == {
        "shop.x_first__mutmut_*": ("src/shop/__init__.py", {"@cache": 4}),
        "shop.xǁBoxǁopen__mutmut_*": ("src/shop/__init__.py", {"return 'open'": 15}),
    }
    with pytest.raises(ValueError, match="not an importable module path"):
        mutation.changed_functions(".hooks/update.py", source, {6})


@pytest.mark.parametrize(
    ("original", "mutated", "noise"),
    [
        ('return "small order"', 'return "XXsmall orderXX"', True),
        ('raise ValueError("too large")', "raise ValueError(None)", True),
        ('print(f"total {total}")', 'print(f"XXtotal XX{total}")', True),
        ("if total >= 100 and member:", "if total > 100 and member:", False),
        ('raise ValueError("too large")', "raise ValueError()", True),
        (
            "raise HTTPException(status_code=403)",
            "raise HTTPException(status_code=404)",
            False,
        ),
        ('return label("a")', 'return None("a")', False),
    ],
)
def test_text_only_python_mutants_are_not_reported(
    original: str, mutated: str, noise: bool
) -> None:
    assert mutation.text_only(original, mutated) is noise


def test_mutmut_statuses_count_only_checked_mutants_of_changed_functions() -> None:
    results = """\
    shop.price.x_discount__mutmut_1: killed
    shop.price.x_discount__mutmut_2: survived
    shop.price.x_discount__mutmut_3: no tests
    shop.price.x_discount__mutmut_4: not checked
    shop.price.xǁBasketǁlabel__mutmut_1: survived
"""
    assert mutation.mutmut_statuses(results, ["shop.price.x_discount__mutmut_*"]) == {
        "shop.price.x_discount__mutmut_1": "killed",
        "shop.price.x_discount__mutmut_2": "survived",
        "shop.price.x_discount__mutmut_3": "no tests",
    }


def test_each_python_survivor_is_read_from_its_own_diff(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    (tmp_path / "src/shop").mkdir(parents=True)
    (tmp_path / "src/shop/price.py").write_text(PRICE)
    boundary = ("if total >= 100 and member:", "if total > 100 and member:")
    diffs = {
        "shop.price.x_discount__mutmut_1": ("return total", "return None"),
        "shop.price.x_discount__mutmut_2": boundary,
    }

    def run(
        command: list[str], _directory: Path, _deadline: float | None, output: Path
    ) -> int:
        if "results" in command:
            output.write_text("".join(f"    {name}: survived\n" for name in diffs))
        elif "show" in command:
            original, mutated = diffs[command[-1]]
            with output.open("a") as log:
                log.write(
                    f"--- a\n+++ b\n@@ -1 +1 @@\n-    {original}\n+    {mutated}\n"
                )
        return 0

    monkeypatch.setattr(mutation, "run", run)
    changed = {"src/shop/price.py": {2}}
    assert mutation.python(
        tmp_path, changed, package_testing(["pytest"]), None, tmp_path
    ) == (
        2,
        [("src/shop/price.py", 2, " → ".join(boundary), False)],
    )


def test_a_mutant_that_no_test_ran_is_not_reported_as_passing_tests(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    (tmp_path / "src/shop").mkdir(parents=True)
    (tmp_path / "src/shop/price.py").write_text(PRICE)
    states = {
        "shop.price.x_discount__mutmut_1": (
            "survived",
            "if total >= 100 and member:",
            "if total > 100 and member:",
        ),
        "shop.price.x_discount__mutmut_2": (
            "no tests",
            "return total * 0.9",
            "return total * 1.9",
        ),
    }

    def run(
        command: list[str], _directory: Path, _deadline: float | None, output: Path
    ) -> int:
        if "results" in command:
            output.write_text(
                "".join(f"    {name}: {state[0]}\n" for name, state in states.items())
            )
        elif "show" in command:
            _, original, mutated = states[command[-1]]
            output.write_text(
                f"--- a\n+++ b\n@@ -1 +1 @@\n-    {original}\n+    {mutated}\n"
            )
        return 0

    monkeypatch.setattr(mutation, "run", run)
    tested, survivors = mutation.python(
        tmp_path,
        {"src/shop/price.py": {2, 3}},
        package_testing(["pytest"]),
        None,
        tmp_path,
    )
    mutation.summary("python", tested, survivors, Path("."))
    lines = capsys.readouterr().out.splitlines()
    passing = lines.index("the tests still pass with these changes:")
    unreached = lines.index("no test ran the code where these changes are:")
    assert "if total >= 100 and member: → " in lines[passing + 1]
    assert "if total >= 100" not in "".join(lines[unreached:])
    assert "return total * 0.9 → " in lines[unreached + 1]
    assert passing < unreached
    mutation.summary("python", 1, [survivors[1]], Path("."))
    assert "the tests still pass" not in capsys.readouterr().out


def test_failed_mutmut_run_is_reported_instead_of_a_clean_result(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    (tmp_path / "src/shop").mkdir(parents=True)
    (tmp_path / "src/shop/price.py").write_text(PRICE)

    def run(
        command: list[str], _directory: Path, _deadline: object, output: Path
    ) -> int:
        if "results" in command:
            output.write_text("    shop.price.x_discount__mutmut_1: not checked\n")
            return 0
        output.write_text("ERROR: fixture 'client' not found\n")
        return 1

    monkeypatch.setattr(mutation, "run", run)
    with pytest.raises(ValueError, match="fixture 'client' not found"):
        mutation.python(
            tmp_path,
            {"src/shop/price.py": {2}},
            package_testing(["pytest"]),
            None,
            tmp_path,
        )


def test_changed_functions_with_no_mutants_are_reported_as_no_mutants(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    (tmp_path / "src/shop").mkdir(parents=True)
    (tmp_path / "src/shop/price.py").write_text(PRICE)
    traceback = """\
Traceback (most recent call last):
  File "/cache/mutmut/__main__.py", line 983, in _run
    mutants, data = collect_source_file_mutation_data(mutant_names=mutant_names)
  File "/cache/mutmut/__main__.py", line 815, in collect_source_file_mutation_data
    assert filtered_mutants, f"Filtered for specific mutants, but nothing matches\\n\\nFilter: {mutant_names}"
           ^^^^^^^^^^^^^^^^
AssertionError: Filtered for specific mutants, but nothing matches

Filter: ('shop.price.x_discount__mutmut_*',)
"""

    def run(
        command: list[str], _directory: Path, _deadline: object, output: Path
    ) -> int:
        if "results" in command:
            return 0
        output.write_text(traceback)
        return 1

    monkeypatch.setattr(mutation, "run", run)
    tested, survivors = mutation.python(
        tmp_path,
        {"src/shop/price.py": {2}},
        package_testing(["pytest"]),
        None,
        tmp_path,
    )
    mutation.summary("python", tested, survivors, tmp_path)
    assert capsys.readouterr().out == "python: no mutants on the changed lines.\n"


def test_node_failure_keeps_its_error_above_the_stack_frames(tmp_path: Path) -> None:
    log = tmp_path / "log"
    frames = [
        f"    at frame{index} (file:///stryker/core.js:{index}:1)"
        for index in range(20)
    ]
    log.write_text(
        "Error [ERR_MODULE_NOT_FOUND]: Cannot find package 'typescript'\n"
        + "\n".join(frames)
        + " {\n  code: 'ERR_MODULE_NOT_FOUND'\n}\n\nNode.js v26.10.0\n"
    )
    message = str(mutation.failed("Stryker", log))
    assert "Cannot find package 'typescript'" in message
    assert "code: 'ERR_MODULE_NOT_FOUND'" in message


def write_stryker_config(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, name: str
) -> Path:
    import tool_setup

    monkeypatch.setattr(tool_setup, "provision_batch", Mock())

    package, work = tmp_path / "package", tmp_path / "work"
    package.mkdir()
    work.mkdir()

    def run(_command: list[str], *_arguments: object) -> int:
        (work / "report.json").write_text('{"files": {}}')
        return 0

    monkeypatch.setattr(mutation, "run", run)
    mutation.javascript(
        package, {name: {2}}, package_testing(["pnpm", "test"]), None, work
    )
    return work / "stryker.json"


def test_stryker_patterns_match_route_files_literally(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    route = "app/(shop)/[...slug]/route.ts"
    config = json.loads(write_stryker_config(tmp_path, monkeypatch, route).read_text())
    assert not Path(config["tempDirName"]).is_relative_to(tmp_path / "package")
    [pattern] = config["mutate"]
    path, _, lines = pattern.rpartition(":")
    assert lines == "2-2"
    assert fnmatch.fnmatchcase(route, path)
    assert not fnmatch.fnmatchcase("app/(shop)/s/route.ts", path)


def test_a_stryker_mutant_without_coverage_is_listed_as_not_run(
    capsys: pytest.CaptureFixture[str],
) -> None:
    first = {"start": {"line": 2, "column": 7}, "end": {"line": 2, "column": 19}}
    second = {"start": {"line": 3, "column": 3}, "end": {"line": 3, "column": 9}}
    source = "function f() {\n  if (total >= 100) {\n  return a;\n"
    report = {
        "files": {
            "src/f.ts": {
                "source": source,
                "mutants": [
                    {"status": "Survived", "location": first, "replacement": "true"},
                    {"status": "NoCoverage", "location": second, "replacement": "b"},
                ],
            }
        }
    }
    tested, survivors = mutation.stryker_survivors(report)
    mutation.summary("javascript", tested, survivors, Path("."))
    lines = capsys.readouterr().out.splitlines()
    passing = lines.index("the tests still pass with these changes:")
    unreached = lines.index("no test ran the code where these changes are:")
    assert passing < unreached
    assert "src/f.ts:2" in lines[passing + 1]
    assert "src/f.ts:3" in lines[unreached + 1]


def test_stryker_and_mutation_test_reports_list_what_survived() -> None:
    location = {"start": {"line": 2, "column": 7}, "end": {"line": 2, "column": 19}}
    stryker = {
        "files": {
            "src/price.ts": {
                "source": "export function discount() {\n  if (total >= 100 && member) {\n",
                "mutants": [
                    {"status": "Killed", "location": location, "replacement": "true"},
                    {
                        "status": "Survived",
                        "location": location,
                        "replacement": "total > 100",
                    },
                    {"status": "Ignored", "location": location, "replacement": "x"},
                ],
            }
        }
    }
    assert mutation.stryker_survivors(stryker) == (
        2,
        [
            (
                "src/price.ts",
                2,
                "if (total >= 100 && member) { → if (total > 100 && member) {",
                False,
            )
        ],
    )
    xunit = """<?xml version="1.0"?><testsuites><testsuite name="op">
        <testcase name="Line2_0" classname="lib/price.dart"/>
        <testcase name="Line2_1" classname="lib/price.dart">
          <failure type="undetected" message="All tests passed despite changing the code!">
File: lib/price.dart
Line: 2
Original line:   if (total &gt;= 100 &amp;&amp; member) {
Mutation:   if (total &gt; 100 &amp;&amp; member) {
</failure></testcase></testsuite></testsuites>"""
    assert mutation.xunit_survivors(xunit) == (
        2,
        [
            (
                "lib/price.dart",
                2,
                "if (total >= 100 && member) { → if (total > 100 && member) {",
                False,
            )
        ],
    )


def test_mutation_report_never_fails_when_a_tool_errors_or_hits_the_limit(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    root = tmp_path / "repo"
    project(root, ["pytest"])
    outcomes = iter([ValueError("mutmut did not finish"), mutation.Capped()])

    def adapter(*_arguments: object) -> mutation.Result:
        raise next(outcomes)

    monkeypatch.setitem(mutation.ADAPTERS, "python", adapter)
    assert mutation.report(root, "HEAD~1", 180, sources) == 0
    assert mutation.report(root, "HEAD~1", 180, sources) == 0
    output = capsys.readouterr().out
    assert "could not run for shop: mutmut did not finish" in output
    assert "stopped at its 180s limit before shop finished" in output
    assert "mutation --base HEAD~1` for the full result" in output


def test_interrupted_mutation_stops_the_tool_it_started(tmp_path: Path) -> None:
    root, marker = tmp_path / "repo", tmp_path / "tool.pid"
    project(root, ["pytest"])
    stubborn = f"import os, pathlib, signal, time; signal.signal(signal.SIGTERM, signal.SIG_IGN); pathlib.Path({str(marker)!r}).write_text(str(os.getpid())); time.sleep(60)"
    script = f"""
import sys
from pathlib import Path
from unittest.mock import Mock
sys.path.insert(0, {str(SOURCE / ".hooks")!r})
import mutation, ship_actions
def adapter(directory, files, tests, deadline, work):
    mutation.run([sys.executable, "-c", {stubborn!r}], directory, None, work / "log")
mutation.ADAPTERS["python"] = adapter
production = lambda directory, group: set((directory / "src").rglob("*.py"))
ship_actions.mutate(Path({str(root)!r}), "HEAD~1", None, True, production)
"""
    runner = subprocess.Popen([sys.executable, "-c", script], cwd=root)
    deadline = time.monotonic() + 30
    while not marker.exists() and time.monotonic() < deadline:
        time.sleep(0.1)
    runner.send_signal(signal.SIGTERM)
    assert runner.wait(timeout=30) != 0
    assert gone(marker)


def test_the_mutation_run_starts_poetry_the_way_the_gates_do() -> None:
    """A machine with no Poetry on its path still runs the gates, through uvx."""
    command = mutation.mutmut("poetry", "run")
    assert command[0] == "uvx" and f"poetry@{TOOL_VERSIONS['poetry']}" in command
    assert command[-2:] == ["mutmut", "run"]
    assert mutation.mutmut("uv", "run")[:3] == ["uv", "run", "--no-sync"]


def test_mutmut_settings_keep_the_rest_of_setup_cfg(tmp_path: Path) -> None:
    original = "[tool:pytest]\nDJANGO_SETTINGS_MODULE = app.settings\n"
    (tmp_path / "setup.cfg").write_text(original)
    mutation.configure_mutmut(tmp_path, ["main.py"], [])
    written = (tmp_path / "setup.cfg").read_text()
    assert written.startswith(original)
    assert "[mutmut]\nsource_paths =\n\tmain.py\n" in written
    assert "also_copy" not in written


def test_mutmut_settings_leave_out_each_performance_suite_of_the_package(
    tmp_path: Path,
) -> None:
    original = "[tool:pytest]\nDJANGO_SETTINGS_MODULE = app.settings\n"
    (tmp_path / "setup.cfg").write_text(original)
    suites = ["tests/performance", "tests/api/performance"]
    mutation.configure_mutmut(tmp_path, ["main.py"], suites)
    written = (tmp_path / "setup.cfg").read_text()
    assert written.startswith(original)
    assert (
        "pytest_add_cli_args =\n"
        "\t--ignore=tests/api/performance\n\t--ignore=tests/performance\n"
    ) in written
    (tmp_path / "setup.cfg").unlink()
    mutation.configure_mutmut(tmp_path, ["main.py"], ["tests/100%/performance"])
    plain = configparser.ConfigParser()
    plain.read(tmp_path / "setup.cfg")
    assert plain["mutmut"]["pytest_add_cli_args"].split() == [
        "--ignore=tests/100%/performance"
    ]
    (tmp_path / "setup.cfg").unlink()
    mutation.configure_mutmut(tmp_path, ["main.py"], [])
    assert "pytest_add_cli_args" not in (tmp_path / "setup.cfg").read_text()
    package: Group = {
        "path": ".",
        "language": "python",
        "checks": [
            {"name": "t", "role": "tests", "command": ["pytest"]},
            {"name": "p", "role": "performance", "command": ["pytest", *suites]},
        ],
    }
    assert mutation.package_suites(package) == suites


def test_mutmut_keeps_the_projects_own_source_paths(tmp_path: Path) -> None:
    (tmp_path / "pyproject.toml").write_text('[tool.mutmut]\nsource_paths = ["app"]\n')
    mutation.configure_mutmut(tmp_path, ["main.py"], [])
    assert not (tmp_path / "setup.cfg").exists()
    (tmp_path / "pyproject.toml").unlink()
    for own in ("[mutmut]\n", "[mutmut] # settings\n", "  [mutmut]\n"):
        (tmp_path / "setup.cfg").write_text(f"{own}source_paths = app\n")
        mutation.configure_mutmut(tmp_path, ["main.py"], [])
        assert (tmp_path / "setup.cfg").read_text() == f"{own}source_paths = app\n"


@pytest.mark.parametrize("module", ["src/shop/price.py", "price.py"])
def test_python_mutation_reports_real_survivors_on_changed_lines(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], module: str
) -> None:
    root = tmp_path / "repo"
    project(root, ["uv", "run", "--no-sync", "pytest"], module)
    assert mutation.report(root, "HEAD~1", None, sources) == 0
    output = capsys.readouterr().out
    assert f"{module}:2  if total >= 100 and member: → " in output
    assert "label" not in output


@pytest.mark.parametrize(
    ("tests", "command"),
    [
        (["dart", "test"], "dart test"),
        (
            [
                "env",
                "PHONE=+15550100001",
                "KEY=local",
                "dart",
                "run",
                "coverage:test_with_coverage",
            ],
            "env PHONE=+15550100001 KEY=local dart test",
        ),
        (
            ["env", "MODE=ci", "flutter", "test", "--coverage"],
            "env MODE=ci flutter test --no-pub",
        ),
        (["flutter", "test"], "flutter test --no-pub"),
    ],
)
def test_dart_mutation_runs_tests_with_the_gate_settings(
    tests: list[str], command: str
) -> None:
    assert mutation.dart_test_command(tests) == command


def test_a_capped_tool_raises_capped_and_leaves_no_process_behind(
    tmp_path: Path,
) -> None:

    pid_file = tmp_path / "child.pid"
    with pytest.raises(mutation.Capped):
        mutation.run(
            spawner(pid_file), tmp_path, time.monotonic() + 2, tmp_path / "log"
        )
    assert gone(pid_file)


def test_the_python_mutation_report_runs_when_a_performance_test_fails_under_mutmut(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    root = tmp_path / "repo"
    project(root, ["uv", "run", "--no-sync", "pytest"])
    config = json.loads((root / "hard-eng.gates.json").read_text())
    config["packages"][0]["checks"].append(
        {
            "name": "performance",
            "role": "performance",
            "command": ["uv", "run", "--no-sync", "pytest", "tests/performance"],
        }
    )
    (root / "hard-eng.gates.json").write_text(json.dumps(config))
    (root / "tests/performance").mkdir()
    (root / "tests/performance/test_speed.py").write_text(
        "from pathlib import Path\n\n\n"
        "def test_runs_outside_mutmut() -> None:\n"
        '    assert "mutants" not in Path(__file__).parts\n'
    )
    assert mutation.report(root, "HEAD~1", None, sources) == 0
    output = capsys.readouterr().out
    assert "could not run" not in output
    assert "src/shop/price.py:2  if total >= 100 and member: → " in output


def run_dart_mutation(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, listed: str
) -> list[list[str]]:
    calls: list[list[str]] = []

    def run(
        command: list[str], _directory: Path, _deadline: object, output: Path
    ) -> int:
        calls.append(command)
        if command[:4] == ["dart", "pub", "global", "list"]:
            output.write_text(listed)
        if "run" in command:
            report = Path(command[-2]) / "mutation-test.xunit.xml"
            report.parent.mkdir(parents=True, exist_ok=True)
            report.write_text("<testsuites/>")
        return 0

    monkeypatch.setattr(mutation, "run", run)
    group = package_testing(["dart", "test"])
    mutation.dart(tmp_path, {"lib/price.dart": {2}}, group, None, tmp_path)
    return calls


def test_an_active_dart_mutation_tool_is_not_activated_again(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    calls = run_dart_mutation(
        tmp_path, monkeypatch, "coverage 1.15.1\nmutation_test 1.7.0\n"
    )
    assert [c for c in calls if "activate" in c] == []


def test_a_missing_dart_mutation_tool_is_activated_once(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    calls = run_dart_mutation(tmp_path, monkeypatch, "coverage 1.15.1\n")
    assert calls[:2] == [
        ["dart", "pub", "global", "list"],
        ["dart", "pub", "global", "activate", "mutation_test"],
    ]
    assert [c for c in calls if "activate" in c] == [calls[1]]


def ci_groups() -> list[Group]:
    """A package `split` whose pytest gate runs in two shards, and a package `whole` whose tests run in one job."""
    pytest_report = {"type": "python-tests", "path": "report.xml"}
    split: Group = {
        "path": "split",
        "checks": [
            {
                "name": "tests",
                "role": "tests",
                "command": ["pytest"],
                "report": pytest_report,
                "shards": 2,
            },
            {"name": "lint", "role": "lint", "command": ["ruff"]},
        ],
    }
    whole: Group = {
        "path": "whole",
        "checks": [{"name": "tests", "role": "tests", "command": ["pytest"]}],
    }
    return [split, whole]


def ci_policy(
    monkeypatch: pytest.MonkeyPatch, policy: dict[str, float | str] | None = None
) -> None:
    """In CI, with a base policy of "ci", a 600 s job and a 120 s mutation limit unless `policy` changes them."""
    import process_group
    from conftest import default_policy

    held = {**default_policy(), "pre_push_checks": "ci", "ci_seconds": 600.0}
    held |= policy or {}

    def policy_at(_root: Path, _base: str) -> dict[str, object]:
        return dict(held)

    monkeypatch.setenv("CI", "true")
    monkeypatch.setattr(process_group, "policy_at", policy_at)


def ci_run(
    monkeypatch: pytest.MonkeyPatch,
    shard: str | None,
    elapsed: float = 0.0,
    policy: dict[str, float | str] | None = None,
) -> list[tuple[set[str], float]]:
    """The packages and time limit of each mutation report that a CI check job of this shard prints."""
    import shards

    ci_policy(monkeypatch, policy)
    calls: list[tuple[set[str], float]] = []

    def report(
        _root: Path, _base: str, seconds: float, _production: object, packages: set[str]
    ) -> int:
        calls.append((set(packages), seconds))
        return 0

    monkeypatch.setattr(mutation, "report", report)
    groups = ci_groups() if shard is None else shards.shard_groups(ci_groups(), shard)
    mutation.ci_report(
        Path(), "b" * 40, groups, time.monotonic() - elapsed, lambda *_: set()
    )
    return calls


def test_the_ci_jobs_print_the_mutation_report_once_for_each_package(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    layout = {
        shard: ci_run(monkeypatch, shard) for shard in ("rest", "1", "2", "merge")
    }
    assert layout == {
        "rest": [({"whole"}, 120.0)],
        "1": [({"split"}, 120.0)],
        "2": [],
        "merge": [],
    }
    assert ci_run(monkeypatch, None) == [({"split", "whole"}, 120.0)]


@pytest.mark.parametrize(
    "policy",
    [{"pre_push_checks": "local"}, {"pre_push_mutation_seconds": 0.0}],
    ids=["local", "off"],
)
def test_the_ci_job_prints_no_mutation_report_unless_the_base_leaves_checks_to_ci(
    monkeypatch: pytest.MonkeyPatch, policy: dict[str, float | str]
) -> None:
    assert ci_run(monkeypatch, "rest", policy=policy) == []


def test_a_local_check_prints_no_ci_mutation_report(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    calls = Mock()
    monkeypatch.delenv("CI", raising=False)
    monkeypatch.setattr(mutation, "report", calls)
    mutation.ci_report(Path(), "b" * 40, ci_groups(), time.monotonic(), Mock())
    calls.assert_not_called()


def test_the_ci_mutation_report_stops_before_the_job_time_limit(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    ((packages, seconds),) = ci_run(monkeypatch, "rest", elapsed=400.0)
    assert packages == {"whole"}
    assert seconds == pytest.approx(80.0, abs=1.0)
    assert ci_run(monkeypatch, "rest", elapsed=500.0) == []
    assert "too little of the CI job time is left" in capsys.readouterr().out


@pytest.mark.parametrize(
    ("owned", "edits", "failed", "fails", "reports"),
    [
        (True, False, False, False, True),
        (True, True, False, True, False),
        (True, False, True, False, False),
        (False, True, False, False, False),
    ],
    ids=["gates-pass", "gate-edits", "gates-fail", "local-base"],
)
def test_the_ci_job_prints_the_report_only_after_its_gates_pass_and_edit_nothing(
    monkeypatch: pytest.MonkeyPatch,
    owned: bool,
    edits: bool,
    failed: bool,
    fails: bool,
    reports: bool,
) -> None:
    import process_group

    monkeypatch.setattr(process_group, "ci_owns_checks", Mock(return_value=owned))
    monkeypatch.setattr(process_group, "report_gate_edits", Mock(return_value=edits))
    printed = Mock()
    monkeypatch.setattr(mutation, "ci_report", printed)
    groups = ci_groups()
    assert process_group.ci_duties(Path(), "b" * 40, groups, failed, Mock()) is fails
    assert printed.called is reports


def test_a_failing_ci_mutation_report_never_fails_the_job(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    ci_policy(monkeypatch)
    failing = Mock(side_effect=subprocess.CalledProcessError(128, ["git", "diff"]))
    monkeypatch.setattr(mutation, "report", failing)
    mutation.ci_report(Path(), "b" * 40, ci_groups(), time.monotonic(), Mock())
    assert "Mutation testing could not run" in capsys.readouterr().out
