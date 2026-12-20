"""The Gitleaks config variables cannot replace the project's config."""

import json
import os
import re
import subprocess
import sys
import threading
from pathlib import Path
from types import ModuleType

import pytest
import test_shards
from conftest import SOURCE
from gate_config import Gate, Group, validate_gate
from gate_schedule import CI_LEAVES, STATIC_RUN
from gitleaks_entries import ensure_gitleaks, scan
from gitleaks_scan import run_current_files, run_gate_command
from project_files import KEPT
from reports import quick_groups
from test_shards import log_lines, run_part
from test_strict_refusals import project, refusal
from whole_project import validate_whole_project

shard_project = test_shards.shard_project

NAMES = ["GITLEAKS_CONFIG", "GITLEAKS_CONFIG_TOML"]
KEY = "AKIA" + "IOSFODNN7EXAMPLQ\n"
ALLOW_ALL = "[extend]\nuseDefault = true\n[[allowlists]]\npaths = ['''.*''']\n"


def script(directory: Path) -> Path:
    scanner = directory / "gitleaks"
    scanner.write_text(
        f"#!{sys.executable}\n"
        "import json, os, sys\n"
        "from pathlib import Path\n"
        "names = ['GITLEAKS_CONFIG', 'GITLEAKS_CONFIG_TOML']\n"
        "Path(os.environ['SEEN']).write_text(json.dumps([n for n in names if n in os.environ]))\n"
        "if '--report-path' in sys.argv:\n"
        "    report = Path(sys.argv[sys.argv.index('--report-path') + 1])\n"
        "    report.parent.mkdir(parents=True, exist_ok=True)\n"
        '    report.write_text(\'{"version":"2.1.0","runs":[{"results":[],"tool":{"driver":{"name":"gitleaks","rules":[]}}}]}\')\n'
    )
    scanner.chmod(0o755)
    return scanner


@pytest.fixture
def seen(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    bin_dir = tmp_path / "bin"
    bin_dir.mkdir()
    script(bin_dir)
    result = tmp_path / "seen.json"
    monkeypatch.setenv("PATH", f"{bin_dir}{os.pathsep}{os.environ['PATH']}")
    monkeypatch.setenv("SEEN", str(result))
    for name in NAMES:
        monkeypatch.setenv(name, "hidden.toml")
    return result


def test_gitleaks_runs_without_the_config_variables(tmp_path: Path, seen: Path) -> None:
    """HE-NO-SWITCH-OFF: the gate runs Gitleaks with both variables unset, whichever role runs it."""
    repo = project(tmp_path / "p", {"a.txt": "x\n"})
    command = ["gitleaks", "dir", ".", "--report-path", "reports/g.sarif"]
    run_current_files(command, repo, 30, None, sys.stderr)
    assert json.loads(seen.read_text()) == []
    seen.unlink()
    run_gate_command("secrets-history", command, repo, 30, None, sys.stderr)
    assert json.loads(seen.read_text()) == []


def offset_in_gate(role: str, directory: Path) -> str:
    """The UTC offset that a command run by this gate role prints."""
    command = [sys.executable, "-c", "import time; print(time.strftime('%z'))"]
    with (directory / "out.txt").open("w+") as out:
        run_gate_command(role, command, directory, 30, out, sys.stderr)
        out.seek(0)
        return out.read().strip()


def test_a_tests_gate_runs_in_a_far_off_zone(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delenv("TZ", raising=False)
    assert offset_in_gate("tests", tmp_path) == "+1400"


def test_a_zone_set_in_the_environment_is_replaced(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("TZ", "UTC")
    assert offset_in_gate("tests", tmp_path) == "+1400"
    assert offset_in_gate("lint", tmp_path) == "+0000"


ZONE_HOOKS = """
import json
import os
import time


def pytest_sessionstart(session):
    with open("zones.txt", "a") as zones:
        zones.write(time.strftime("%z") + "\\n")


def pytest_sessionfinish(session):
    covered = 0 if os.path.exists("low-coverage") else 1
    with open("c.json", "w") as report:
        report.write(json.dumps({"files": {"lib.py": {"summary": {"covered_lines": covered, "num_statements": 1}}}}))
"""
READS_LOCAL_DATE = (
    "import datetime\n\n\ndef test_date() -> None:\n"
    "    when = datetime.datetime.fromtimestamp(1773122400)\n"
    "    assert when.date() == datetime.date(2026, 3, 10)\n"
)
READS_UTC_DATE = READS_LOCAL_DATE.replace(
    "(1773122400)", "(1773122400, tz=datetime.UTC)"
)
READS_PINNED_ZONE = READS_LOCAL_DATE.replace(
    "import datetime\n", "import datetime\nimport os\nimport time\n"
).replace(
    "    when =",
    "    os.environ['TZ'] = 'UTC'\n    time.tzset()\n    when =",
)


def commit_baseline(root: Path) -> None:
    subprocess.run(["git", "add", "."], cwd=root, check=True)
    subprocess.run(
        ["git", "-c", "user.name=F", "-c", "user.email=f@example.invalid"]
        + ["commit", "-qm", "baseline"],
        cwd=root,
        check=True,
    )


def zone_project(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch, new_test: str
) -> tuple[Group, Gate]:
    """A repository whose baseline has one test; the changed test is new in the working tree."""
    root = runner.ROOT
    for name in [*os.environ]:
        if name.startswith(("COV_CORE_", "COVERAGE_")):
            monkeypatch.delenv(name)
    monkeypatch.delenv("PYTEST_ADDOPTS", raising=False)
    monkeypatch.delenv("TZ", raising=False)
    (root / "tests").mkdir()
    (root / "lib.py").write_text("value = 1\n")
    (root / "conftest.py").write_text(ZONE_HOOKS)
    (root / "tests/test_old.py").write_text("def test_old() -> None:\n    pass\n")
    (root / "tests/test_unchanged.py").write_text(READS_LOCAL_DATE)
    commit_baseline(root)
    (root / "tests/test_new.py").write_text(new_test)
    check: Gate = {
        "name": "tests",
        "role": "tests",
        "command": [sys.executable, "-m", "pytest", "-p", "no:cacheprovider"]
        + ["--junitxml=j.xml"],
        "report": {"type": "python-tests", "tests": "j.xml", "coverage": "c.json"},
    }
    group: Group = {
        "path": ".",
        "language": "python",
        "sources": ["lib.py"],
        "checks": [check],
    }
    monkeypatch.setitem(KEPT, "references", {("freshness base",): (root, "HEAD")})
    return group, check


def test_a_changed_test_runs_again_behind_utc_and_a_local_date_read_fails(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    group, check = zone_project(runner, monkeypatch, READS_LOCAL_DATE)
    zones = tmp_path / "zones.txt"
    assert runner.run_gate(group, check, 120, threading.Lock(), [group]) is True
    printed = capsys.readouterr().out
    assert zones.read_text().split() == ["+1400", "-1200"]
    assert "Etc/GMT+12" in printed
    assert "tests/test_new.py" in printed
    assert "tests/test_old.py" not in printed.split("Etc/GMT+12", 1)[1]
    assert "tests/test_unchanged.py" not in printed.split("Etc/GMT+12", 1)[1]
    assert "test_old" in (tmp_path / "j.xml").read_text()
    for passing in (READS_UTC_DATE, READS_PINNED_ZONE):
        zones.unlink()
        (tmp_path / "tests/test_new.py").write_text(passing)
        assert runner.run_gate(group, check, 120, threading.Lock(), [group]) is False
        assert zones.read_text().split() == ["+1400", "-1200"]
        timed = capsys.readouterr().out
        assert re.search(
            r"ZONE-RERUN \./tests passed at TZ=Etc/GMT\+12 .*; elapsed \d+\.\d{3}s",
            timed,
        )
    from zone_rerun import rerun_behind_utc

    (tmp_path / "tests/perf").mkdir()
    (tmp_path / "tests/perf/test_speed.py").write_text(READS_UTC_DATE)
    split = [*check["command"], "--ignore=tests/perf"]
    rerun_behind_utc(tmp_path, group, check, split, (120, "HEAD"))
    assert "for 1 changed test file(s)" in capsys.readouterr().out


def test_no_second_zone_run_in_quick_checks_pre_push_or_without_changed_tests(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    group, check = zone_project(runner, monkeypatch, READS_LOCAL_DATE)
    zones = tmp_path / "zones.txt"
    assert runner.run_gate(group, check, 120, threading.Lock(), [group]) is True
    assert zones.read_text().split() == ["+1400", "-1200"]
    try:
        for quick, ci_owned in ((True, False), (False, True)):
            kept = quick_groups(tmp_path, [group], quick, ci_owned=ci_owned)
            assert [gate for part in kept for gate in part["checks"]] == []
    finally:
        CI_LEAVES.clear()
        STATIC_RUN.clear()
    zones.unlink()
    monkeypatch.delitem(sys.modules, "zone_rerun", raising=False)
    assert (
        runner.run_gate(group, check, 120, threading.Lock(), [group], "HEAD") is False
    )
    assert zones.read_text().split() == ["+1400"]
    zones.unlink()
    monkeypatch.setitem(KEPT, "references", {("freshness base",): (tmp_path, "")})
    assert runner.run_gate(group, check, 120, threading.Lock(), [group]) is False
    assert zones.read_text().split() == ["+1400"]
    assert "zone_rerun" not in sys.modules
    monkeypatch.setitem(KEPT, "references", {("freshness base",): (tmp_path, "HEAD")})
    zones.unlink()
    (tmp_path / "low-coverage").write_text("")
    assert runner.run_gate(group, check, 120, threading.Lock(), [group]) is True
    assert zones.read_text().split() == ["+1400"]
    (tmp_path / "low-coverage").unlink()
    zones.unlink()
    (tmp_path / "tests/test_new.py").unlink()
    (tmp_path / "lib.py").write_text("value = 2\n")
    assert runner.run_gate(group, check, 120, threading.Lock(), [group]) is False
    assert zones.read_text().split() == ["+1400"]
    loaded = subprocess.run(
        [
            sys.executable,
            "-c",
            "import gate_runner, sys; print('zone_rerun' in sys.modules)",
        ],
        cwd=SOURCE / ".hooks",
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    assert loaded == "False\n"


def narrowed(
    kind: str, ran: list[str], files: list[str], directory: Path
) -> list[str] | None:
    from zone_rerun import narrowed_command

    found = narrowed_command(kind, ran, files, directory, directory / "z.xml")
    return None if found is None else found[0]


def test_the_second_zone_run_narrows_each_runner_or_says_it_skips(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    from zone_rerun import rerun_behind_utc

    bins = tmp_path / "node_modules/.bin"
    bins.mkdir(parents=True)
    for name in ("vitest", "jest"):
        (bins / name).write_text("")
    (tmp_path / "tests").mkdir()
    (tmp_path / "package.json").write_text(
        json.dumps({"scripts": {"cover": "bun test --coverage --reporter=junit"}})
    )
    web, dart = ["src/a.test.ts"], ["test/a_test.dart"]
    report = tmp_path / "z.xml"
    pytest_command = narrowed(
        "python-tests",
        [sys.executable, "-m", "pytest", "--junitxml=j.xml", "--cov=lib", "tests"],
        ["tests/test_a.py"],
        tmp_path,
    )
    assert pytest_command is not None
    assert "tests" not in pytest_command
    assert "--junitxml=j.xml" not in pytest_command
    assert pytest_command[-3:] == [
        f"--junitxml={report}",
        "--no-cov",
        "tests/test_a.py",
    ]
    vitest = narrowed(
        "lcov-tests",
        ["vitest", "run", "--coverage", "--reporter=junit", "--outputFile=junit.xml"],
        web,
        tmp_path,
    )
    assert vitest == [
        str(bins / "vitest"),
        "run",
        "--coverage.enabled=false",
        "--reporter=default",
        "--passWithNoTests",
        str(tmp_path / "src/a.test.ts"),
    ]
    jest = narrowed("lcov-tests", ["jest", "--coverage", "--json"], web, tmp_path)
    assert jest == [
        str(bins / "jest"),
        "--coverage=false",
        "--reporters=default",
        "--passWithNoTests",
        "--runTestsByPath",
        "src/a.test.ts",
    ]
    bun = ["bun", "test", "./src/a.test.ts"]
    assert (
        narrowed(
            "lcov-tests",
            [
                "bun",
                "test",
                "--coverage",
                "--coverage-reporter=lcov",
                "--reporter-outfile=j.xml",
            ],
            web,
            tmp_path,
        )
        == bun
    )
    assert narrowed("lcov-tests", ["bun", "run", "cover"], web, tmp_path) == bun
    assert narrowed(
        "dart-tests",
        ["dart", "test", "--coverage=coverage", "--reporter=json"],
        dart,
        tmp_path,
    ) == ["dart", "test", "--reporter=expanded", "test/a_test.dart"]
    assert narrowed(
        "dart-tests",
        ["flutter", "test", "--no-pub", "--coverage", "--machine"],
        dart,
        tmp_path,
    ) == ["flutter", "test", "--no-pub", "--reporter=expanded", "test/a_test.dart"]
    assert narrowed("lcov-tests", ["npm", "test"], web, tmp_path) is None
    assert (
        narrowed("dart-tests", ["flutter", "test", "test/unit"], dart, tmp_path) is None
    )
    capsys.readouterr()
    (tmp_path / "src").mkdir()
    (tmp_path / "src/a.test.ts").write_text("")
    commit_baseline(tmp_path)
    (tmp_path / "src/a.test.ts").write_text("changed")
    wrapper: Gate = {
        "name": "tests",
        "role": "tests",
        "command": ["npm", "test"],
        "report": {"type": "lcov-tests", "tests": "j.xml", "coverage": "c.info"},
    }
    group: Group = {"path": ".", "checks": [wrapper]}
    rerun_behind_utc(tmp_path, group, wrapper, ["npm", "test"], (60, "HEAD"))
    assert (
        "ZONE-RERUN skipped for ./tests: the runner of this gate cannot take the changed test files safely"
        in capsys.readouterr().out
    )


def test_a_zone_rerun_that_collects_no_test_says_so(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    group, check = zone_project(runner, monkeypatch, "value = 1\n")
    assert runner.run_gate(group, check, 120, threading.Lock(), [group]) is False
    out = capsys.readouterr().out
    assert "ZONE-RERUN ./tests collected no test in 1 changed file" in out
    assert "passed at TZ" not in out


ENDED_BEHIND_UTC = (
    "import os\nimport signal\n\n\ndef test_ends() -> None:\n"
    "    if os.environ.get('TZ') == 'Etc/GMT+12':\n"
    "        os.killpg(0, signal.SIGKILL)\n"
)


def four_gib() -> int:
    return 4 * 1024**3


def eight_cpus() -> int:
    return 8


def test_a_killed_rerun_behind_utc_names_the_signal_and_its_cap_not_the_clock(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import gate_schedule
    import process_group
    from zone_rerun import rerun_behind_utc

    group, check = zone_project(runner, monkeypatch, ENDED_BEHIND_UTC)
    monkeypatch.delenv("PYTEST_XDIST_AUTO_NUM_WORKERS", raising=False)
    monkeypatch.setenv(
        "PATH", f"{Path(sys.executable).parent}{os.pathsep}{os.environ['PATH']}"
    )
    monkeypatch.setattr(gate_schedule, "available_memory_bytes", four_gib)
    monkeypatch.setattr(os, "cpu_count", eight_cpus)
    ran = ["pytest", "-n", "auto", "-p", "no:cacheprovider", "--junitxml=j.xml"]
    with pytest.raises(ValueError, match="did not finish") as ended:
        rerun_behind_utc(tmp_path, group, check, ran, (120, "HEAD"))
    assert str(ended.value) == (
        "the rerun of ./tests at TZ=Etc/GMT+12 (UTC-12) did not finish. This gate was "
        "ended by SIGKILL (signal 9) (exit -9). The gate ran with at most 2 pytest "
        "workers, as the available memory allowed."
    )
    assert "local date" not in str(ended.value)
    assert getattr(process_group.TRACKING, "cap", None) is None


def test_the_second_zone_run_reads_setup_forms_and_the_paths_a_command_names(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from project_setup import DART_TESTS

    for name in (
        "test/unit/a_test.dart",
        "test/perf/c_test.dart",
        "test/unit/b_test.dart",
        "src/a.test.ts",
        "scripts/b.test.ts",
        "tests/a.test.ts",
    ):
        (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / name).write_text("")
    unit = ["test/unit/a_test.dart"]
    assert narrowed("dart-tests", DART_TESTS, unit, tmp_path) == [
        "dart",
        "test",
        "--reporter=expanded",
        *unit,
    ]
    split = [
        "flutter",
        "test",
        "--no-pub",
        "--coverage",
        *unit,
        "test/unit/b_test.dart",
    ]
    assert narrowed(
        "dart-tests", split, [*unit, "test/perf/c_test.dart"], tmp_path
    ) == [
        "flutter",
        "test",
        "--no-pub",
        "--reporter=expanded",
        *unit,
    ]
    folders = ["bun", "test", "./src", "--coverage"]
    assert narrowed(
        "lcov-tests", folders, ["src/a.test.ts", "scripts/b.test.ts"], tmp_path
    ) == ["bun", "test", "./src/a.test.ts"]
    glob = ["bun", "test", "./tests/*.test.ts"]
    assert narrowed("lcov-tests", glob, ["tests/a.test.ts"], tmp_path) == [
        "bun",
        "test",
        "./tests/a.test.ts",
    ]
    assert narrowed("lcov-tests", folders, ["scripts/b.test.ts"], tmp_path) == []
    changed = ["examples/test_x.py", "tests/perf/test_speed.py", "tests/test_a.py"]
    for name in changed:
        (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / name).write_text("def test_a() -> None:\n    pass\n")
    report = [sys.executable, "-m", "pytest", "--junitxml", "coverage/j.xml"]
    found = narrowed("python-tests", report, ["tests/test_a.py"], tmp_path)
    assert found is not None
    assert "coverage/j.xml" not in found
    pytest = [sys.executable, "-m", "pytest"]
    for selection in (["--ignore=tests/perf", "tests"], ["--ignore=tests/perf"]):
        if selection == ["--ignore=tests/perf"]:
            (tmp_path / "pytest.ini").write_text("[pytest]\ntestpaths = tests\n")
        found = narrowed("python-tests", [*pytest, *selection], changed, tmp_path)
        assert found is not None
        assert found[-1] == "tests/test_a.py"
        assert "examples/test_x.py" not in found
        assert "tests/perf/test_speed.py" not in found
    _assert_pytest_option_selection(tmp_path, monkeypatch, changed)


def _assert_pytest_option_selection(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, changed: list[str]
) -> None:
    pytest = [sys.executable, "-m", "pytest"]
    for extra in (["--cov", "src"], ["--cov", "src", "tests"]):
        cov = narrowed(
            "python-tests",
            [*pytest, *extra],
            ["examples/test_x.py", "tests/test_a.py"],
            tmp_path,
        )
        assert cov is not None
        assert cov[-2:] == ["--no-cov", "tests/test_a.py"]
        assert "src" in cov
        assert "examples/test_x.py" not in cov
    for skipped in (
        ["-c", "pytest-ci.ini"],
        ["-o", "testpaths=checks"],
        ["tests", "-o", "python_files=test_*.py"],
    ):
        assert narrowed("python-tests", [*pytest, *skipped], changed, tmp_path) is None
    cache = narrowed(
        "python-tests",
        [*pytest, "-o", "cache_dir=c", "tests/test_a.py"],
        changed,
        tmp_path,
    )
    assert cache is not None
    assert cache[-1] == "tests/test_a.py"
    temp = narrowed(
        "python-tests",
        [*pytest, "--basetemp", "coverage/tmp", "tests"],
        ["tests/test_a.py"],
        tmp_path,
    )
    assert temp is not None
    assert "--basetemp" not in temp
    assert "coverage/tmp" not in temp
    (tmp_path / "pytest.ini").write_text(
        "[pytest]\ntestpaths = tests\naddopts = --cov src\n"
    )
    monkeypatch.setenv("PYTEST_ADDOPTS", "-q")
    configured = narrowed("python-tests", pytest, ["tests/test_a.py"], tmp_path)
    assert configured is not None
    assert configured[-1] == "tests/test_a.py"
    (tmp_path / "pytest.ini").write_text("[pytest]\ntestpaths = tests\n")
    monkeypatch.setenv("PYTEST_ADDOPTS", "--cov=src")
    env_cov = narrowed("python-tests", pytest, ["tests/test_a.py"], tmp_path)
    assert env_cov is not None
    assert "--no-cov" in env_cov


def test_the_second_zone_run_selects_runner_test_names_outside_nested_packages(
    tmp_path: Path,
) -> None:
    from zone_rerun import changed_test_files

    names = [
        "src/__tests__/clock.ts",
        "lib/clock_test.ts",
        "src/clock.ts",
        "pkg/tests/test_x.py",
        "tests/test_y.py",
    ]
    for name in names:
        (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / name).write_text("")
    (tmp_path / "pkg/pyproject.toml").write_text("")
    subprocess.run(["git", "init", "-q"], cwd=tmp_path, check=True)
    commit_baseline(tmp_path)
    for name in names:
        (tmp_path / name).write_text("changed\n")
    group: Group = {"path": ".", "checks": []}
    assert changed_test_files(tmp_path, group, "HEAD", tmp_path, "lcov-tests") == [
        "lib/clock_test.ts",
        "src/__tests__/clock.ts",
    ]
    assert changed_test_files(tmp_path, group, "HEAD", tmp_path, "python-tests") == [
        "tests/test_y.py"
    ]


def test_the_second_zone_run_takes_only_the_shard_s_own_changed_files(
    runner: ModuleType, shard_project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setitem(
        KEPT, "references", {("freshness base",): (shard_project, "HEAD")}
    )
    assert run_part(runner, "1") is False
    assert (
        sorted(line for line in log_lines(shard_project) if line.startswith("ran "))
        == ["ran tests/test_a.py"] * 2
    )
    assert run_part(runner, "2") is False
    assert (
        sorted(line for line in log_lines(shard_project) if line.startswith("ran "))
        == ["ran tests/check_c.py"] * 2 + ["ran tests/test_b.py"] * 2
    )


def test_the_entry_judge_scans_without_the_config_variables(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    ensure_gitleaks(900)
    (tmp_path / "hidden.toml").write_text(ALLOW_ALL)
    (tmp_path / "live.py").write_text(KEY)
    for name in NAMES:
        monkeypatch.setenv(name, str(tmp_path / "hidden.toml"))
    found = scan(["dir", "."], tmp_path, tmp_path / "r.json", [], 900)
    assert len(found) == 1


@pytest.mark.parametrize("name", NAMES)
@pytest.mark.parametrize(
    ("file", "text"),
    [
        (".github/workflows/ci.yml", "env:\n  @N@: hidden.toml\n"),
        ("scripts/scan.sh", "export @N@=hidden.toml\n"),
        ("Makefile", "scan:\n\t@N@=hidden.toml gitleaks dir .\n"),
        (".env", "@N@=hidden.toml\n"),
    ],
)
def test_a_workflow_or_script_that_sets_the_config_variable_is_refused(
    tmp_path: Path, name: str, file: str, text: str
) -> None:
    """HE-NO-SWITCH-OFF: a variable that swaps the Gitleaks config is a switch-off wherever the project sets it."""
    message = refusal(project(tmp_path, {file: text.replace("@N@", name)}))
    assert f"{file}:" in message
    assert name in message


def test_prose_that_names_the_config_variable_passes(tmp_path: Path) -> None:
    validate_whole_project(
        project(
            tmp_path,
            {"README.md": "Set GITLEAKS_CONFIG=x on your machine.\n"},
        )
    )


@pytest.mark.parametrize("name", NAMES)
@pytest.mark.parametrize(
    "command",
    [
        ["env", "@N@=x.toml", "gitleaks", "dir", "."],
        ["sh", "-c", "@N@=x.toml gitleaks dir ."],
        ["@N@=x.toml", "gitleaks", "dir", "."],
    ],
)
def test_a_gate_command_that_sets_the_config_variable_fails(
    tmp_path: Path, name: str, command: list[str]
) -> None:
    gate: Gate = {
        "name": "secrets",
        "role": "security",
        "command": [word.replace("@N@", name) for word in command],
    }
    with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
        validate_gate(gate, tmp_path, set())
