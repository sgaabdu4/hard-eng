"""#1454: `--gate` of a gate that reads coverage is refused with a whole-check command that gives its verdict, and the report step never writes a tracked coverage map."""

import json
import os
import shlex
import subprocess
import sys
from pathlib import Path
from types import ModuleType

import process_group
import pytest
from conftest import commit, git, line_coverage
from fallow_resolved import proved_hits
from gate_config import Gate, Group
from test_gate_speed import packages
from test_reports import fake_fallow

FIXTURES = Path(__file__).parent / "fixtures"
MAP = "coverage/coverage-final.json"
SCAN_REPORT = "coverage/fallow.json"
SCAN: Gate = {
    "name": "dead-code-duplicates",
    "role": "dead-code-duplicates",
    "command": [
        *("fallow", "--only", "dead-code,dupes,health", "--max-file-size", "0"),
        *("--fail-on-issues", "--format", "json", "--output-file", SCAN_REPORT),
    ],
    "report": {"type": "fallow", "path": SCAN_REPORT},
}
TESTS_RUN = """
import pathlib
calls = pathlib.Path("calls.txt").read_text().strip()
out = pathlib.Path("coverage")
out.mkdir(exist_ok=True)
(out / "junit.xml").write_text(
    '<testsuite tests="1"><testcase classname="grade" name="grades"/></testsuite>'
)
(out / "lcov.info").write_text(
    f"TN:\\nSF:src/grade.ts\\nFNF:1\\nFNH:{calls}\\nDA:1,1\\nDA:2,1\\nDA:3,1\\nend_of_record\\n"
)
"""
TESTS: Gate = {
    "name": "tests",
    "role": "tests",
    "command": [sys.executable, "-c", TESTS_RUN],
    "report": {
        "type": "lcov-tests",
        "tests": "coverage/junit.xml",
        "coverage": "coverage/lcov.info",
    },
}
FALLOW = """#!{python}
import json, pathlib, sys
arguments = sys.argv[1:]
with open({log!r}, "a") as log:
    log.write(" ".join(arguments) + "\\n")
clean = json.loads(pathlib.Path({clean!r}).read_text())
stats = {{"clone_groups": 0, "duplication_percentage": 0, "total_files": 1}}
stats |= {{"total_lines": 3, "total_tokens": 30}}
clean["dupes"] = {{"clone_groups": [], "stats": stats}}
if arguments[:1] == ["health"]:
    span = {{"path": "src/grade.ts", "name": "grade", "line": 1, "line_count": 3}}
    print(json.dumps({{"findings": [span]}}))
    sys.exit(1)
named = {map!r}
coverage = pathlib.Path(named)
if named and not coverage.is_file():
    print("coverage file not found: " + str(coverage), file=sys.stderr)
    sys.exit(2)
uncalled = [
    name
    for name, entry in (json.loads(coverage.read_text()) if named else {{}}).items()
    if 0 in entry["f"].values()
]
if uncalled:
    finding = {{"path": "src/grade.ts", "name": "grade", "line": 1, "crap": 31.0}}
    clean["health"]["findings"] = [{{**finding, "exceeded": "crap"}}]
    clean["health"]["summary"]["functions_above_threshold"] = 1
    clean["health"]["summary"]["severity_high_count"] = 1
target = pathlib.Path(arguments[arguments.index("--output-file") + 1])
target.parent.mkdir(parents=True, exist_ok=True)
target.write_text(json.dumps(clean))
sys.exit(1 if uncalled else 0)
"""
TEMPLATE = json.loads(
    (
        Path(__file__).parents[1]
        / ".agents/skills/he/templates/hard-eng.javascript.json"
    ).read_text()
)
OTHER: list[Gate] = [
    gate
    for gate in TEMPLATE["packages"][0]["checks"]
    if gate["role"] in {"format-lint", "focused-tests", "types", "typing-style"}
]
PERFORMANCE = next(
    gate for gate in TEMPLATE["packages"][0]["checks"] if gate["role"] == "performance"
)
REFUSAL = (
    "--gate {name} reads the coverage that the tests gates of the whole check "
    "write, so only the whole check judges it. Run `python3 .hooks/hard-eng.py "
    "check{full}`."
)
SCAN_RUN = " ".join(SCAN["command"][1:])


def nothing(*_arguments: object) -> None:
    return None


def no_defaults(*_arguments: object) -> dict[str, object]:
    return {}


def no_hits(*_arguments: object) -> list[str]:
    return []


def ci_owned(
    _root: Path, quick: bool, full: bool, shard: str | None, gate: str | None = None
) -> bool:
    """A project whose remote base leaves the full check to CI."""
    return not (quick or full or shard or gate)


def fallow_runs(root: Path) -> list[str]:
    """The arguments of each run of the Fallow stand-in."""
    log = root.parent / f"{root.name}-tools/fallow-runs.txt"
    return log.read_text().splitlines() if log.is_file() else []


def entry_point(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch, words: list[str]
) -> int:
    """The words after `python3`, parsed by the entry point."""
    import tool_setup

    monkeypatch.setattr(tool_setup, "ensure_python_runtime", nothing)
    monkeypatch.setattr(sys, "argv", words)
    return runner.main()


def coverage_judge(
    directory: Path,
    _config: object,
    _children: object,
    _defaults: object,
    _timeout: object,
    proof: tuple[list[str], str | None] = ([], None),
) -> list[str]:
    """The real coverage proof judge, for a Fallow config whose `health.coverage` names the map that the tests gate writes."""
    return proved_hits({"health": {"coverage": MAP}}, directory, proof)


def project(
    root: Path,
    monkeypatch: pytest.MonkeyPatch,
    runner: ModuleType,
    checks: list[Gate],
    language: str | None = "javascript",
    coverage: bool = True,
) -> Path:
    """A package whose Fallow stand-in reads the coverage map and finds a CRAP score when the map shows an uncalled function; without `coverage`, its Fallow settings name no map, as a static run needs."""
    import resolved_settings

    tools = root.parent / f"{root.name}-tools"
    tools.mkdir()
    fallow = tools / "fallow"
    fallow.write_text(
        FALLOW.format(
            python=sys.executable,
            clean=str(FIXTURES / "fallow/combined-clean.json"),
            map=MAP if coverage else "",
            log=str(tools / "fallow-runs.txt"),
        )
    )
    fallow.chmod(0o755)
    monkeypatch.setenv("PATH", f"{tools}{os.pathsep}{os.environ['PATH']}")
    monkeypatch.setattr(runner, "provision_tools", nothing)
    real = runner.prepare_command

    def prepare(group: Group, gate: Gate, *arguments: object) -> list[str]:
        if gate in OTHER:
            return [sys.executable, "-c", "pass"]
        return real(group, gate, *arguments)

    monkeypatch.setattr(runner, "prepare_command", prepare)
    monkeypatch.setattr(resolved_settings, "_cached_defaults", no_defaults)
    monkeypatch.setattr(
        resolved_settings, "fallow_hits", coverage_judge if coverage else no_hits
    )
    group: dict[str, object] = {"path": "web", "depends_on": [], "checks": checks}
    if language:
        group |= {"language": language, "sources": ["src"]}
        group |= {"performance_exception": "fixture"}
    packages(root, monkeypatch, group)
    web = root / "web"
    (web / "src").mkdir()
    (web / "src/grade.ts").write_text(
        "export function grade(score: number): string {\n"
        "  return score > 5 ? 'A' : 'F';\n}\n"
    )
    (web / "package.json").write_text('{"name": "web"}')
    (web / "bun.lock").write_text("")
    return web


def verdict(out: str) -> list[str]:
    """The lines that give the Fallow gate's verdict, without times."""
    return [
        line.split(" (exit")[0].split("; elapsed")[0]
        for line in out.splitlines()
        if line.startswith(
            (
                "PASS dead-code-duplicates",
                "FAIL dead-code-duplicates",
                "dead-code-duplicates: ",
            )
        )
    ]


def old_map(web: Path) -> None:
    """A map from an earlier run in which every function was called."""
    called = {"src/grade.ts": {"f": {"0": 1}, "s": {"0": 1}}}
    (web / "coverage").mkdir(exist_ok=True)
    (web / MAP).write_text(json.dumps(called))
    os.utime(web / MAP, (1, 1))


@pytest.mark.parametrize(
    ("calls", "code", "seen"),
    [
        ("1", 0, ["PASS dead-code-duplicates"]),
        (
            "0",
            1,
            [
                "dead-code-duplicates: src/grade.ts:1 complexity grade (exceeded crap; crap 31.0)",
                "FAIL dead-code-duplicates",
            ],
        ),
    ],
    ids=["passing", "finding"],
)
@pytest.mark.parametrize(
    "ci", [False, True], ids=["local-full-check", "full-check-in-ci"]
)
def test_a_single_gate_run_of_a_coverage_reader_gives_the_verdict_of_the_whole_check(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    calls: str,
    code: int,
    seen: list[str],
    ci: bool,
) -> None:
    if ci:
        monkeypatch.setattr(process_group, "leaves_full_check_to_ci", ci_owned)
    web = project(tmp_path, monkeypatch, runner, [*OTHER, TESTS, SCAN])
    (web / "calls.txt").write_text(calls)
    old_map(web)
    asked = [".hooks/hard-eng.py", "check", "--gate", "web/dead-code-duplicates"]
    with pytest.raises(ValueError) as refused:
        entry_point(runner, monkeypatch, asked)
    full = " --full" if ci else ""
    assert str(refused.value) == REFUSAL.format(
        name="web/dead-code-duplicates", full=full
    )
    assert capsys.readouterr().out == ""
    assert fallow_runs(tmp_path) == []
    assert not (web / "coverage/junit.xml").exists()
    words = shlex.split(str(refused.value).split("`")[1])
    assert words[0] == "python3"
    assert entry_point(runner, monkeypatch, words[1:]) == code
    assert verdict(capsys.readouterr().out) == seen
    assert SCAN_RUN in fallow_runs(tmp_path)
    assert (web / "coverage/junit.xml").is_file()


@pytest.mark.parametrize("static", [False, True], ids=["other-gate", "static"])
def test_a_single_gate_run_of_a_gate_that_reads_no_coverage_adds_no_gate(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    static: bool,
) -> None:
    web = project(
        tmp_path, monkeypatch, runner, [*OTHER, TESTS, SCAN], coverage=not static
    )
    (web / "calls.txt").write_text("1")
    name = "web/dead-code-duplicates" if static else "web/types"
    code = runner.check(gate=name, quick=static, static=static)
    out = capsys.readouterr().out
    assert [line for line in out.splitlines() if line.startswith("CHECK ")] == [
        f"CHECK {name}"
    ]
    assert fallow_runs(tmp_path) == ([SCAN_RUN] if static else [])
    assert code == 0
    assert not (web / "coverage/junit.xml").exists()


@pytest.mark.parametrize(
    ("layout", "home"),
    [
        ("fallow-first", "web"),
        ("performance", "web"),
        ("two-packages", "web"),
        ("no-tests-gate", "web"),
        ("shared", "."),
    ],
)
def test_a_single_gate_run_of_a_coverage_reader_is_refused_in_every_layout(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    layout: str,
    home: str,
) -> None:
    checks = {
        "fallow-first": [SCAN, *OTHER, TESTS],
        "performance": [PERFORMANCE, *OTHER, TESTS, SCAN],
        "two-packages": [*OTHER, TESTS, SCAN],
        "no-tests-gate": [SCAN],
        "shared": [SCAN],
    }[layout]
    language = None if layout == "no-tests-gate" else "javascript"
    web = project(tmp_path, monkeypatch, runner, checks, language)
    (web / "calls.txt").write_text("1")
    config = json.loads((tmp_path / "hard-eng.gates.json").read_text())
    if layout == "two-packages":
        (tmp_path / "lib").mkdir()
        (tmp_path / "lib/calls.txt").write_text("1")
        lib: dict[str, object] = {"path": "lib", "depends_on": [], "checks": [TESTS]}
        config["packages"] = [lib, {**config["packages"][0], "depends_on": ["lib"]}]
    if layout == "performance":
        scripts = {"scripts": {"test:performance": "bun test tests/performance"}}
        (web / "package.json").write_text(json.dumps({"name": "web", **scripts}))
    if layout == "shared":
        shared: dict[str, list[Gate]] = {"packages": [], "shared": [SCAN]}
        config = shared
    (tmp_path / "hard-eng.gates.json").write_text(json.dumps(config))
    name = f"{home}/dead-code-duplicates"
    with pytest.raises(ValueError) as refused:
        runner.check(gate=name)
    assert str(refused.value) == REFUSAL.format(name=name, full="")
    assert capsys.readouterr().out == ""
    assert fallow_runs(tmp_path) == []
    assert not (web / "coverage/junit.xml").exists()


@pytest.mark.parametrize(
    ("fallow", "folder", "absent"),
    [(True, "", False), (False, "", False), (True, "", True), (True, "web", False)],
    ids=["fallow", "no-fallow", "absent-on-disk", "package-in-a-folder"],
)
def test_a_tracked_coverage_map_keeps_its_content_after_a_bun_lcov_run_without_function_records(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    fallow: bool,
    folder: str,
    absent: bool,
) -> None:
    git(tmp_path, "init", "-q")
    git(tmp_path, "config", "user.name", "Fixture")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    package = tmp_path / folder
    (package / "src").mkdir(parents=True)
    (package / "src/grade.ts").write_text("export const grade = 1;\n")
    tracked = package / MAP
    tracked.parent.mkdir()
    tracked.write_text('{"project": "map"}')
    commit(tmp_path, "a project that tracks its coverage map")
    if absent:
        tracked.unlink()
    else:
        os.utime(tracked, (1, 1))
    lcov = package / "coverage/lcov.info"
    lcov.write_text("TN:\nSF:src/grade.ts\nDA:1,1\nend_of_record\n")
    if fallow:
        span: dict[str, object] = {"path": "src/grade.ts", "name": "grade"}
        span |= {"line": 1, "line_count": 1}
        fake_fallow(tmp_path, monkeypatch, [span])
    else:
        monkeypatch.setenv("PATH", "/usr/bin:/bin")
    sources = {package / "src/grade.ts"}
    with pytest.raises(ValueError) as refused:
        line_coverage(lcov, "lcov-tests", package, sources)
    assert tracked.exists() is not absent
    assert absent or tracked.read_text() == '{"project": "map"}'
    name = f"{folder}/{MAP}".lstrip("/")
    assert str(refused.value) == (
        f"{name} is tracked by Git, but Hard Eng writes this map from each Bun "
        "test run. Remove it from Git and ignore it: "
        f"`git rm --cached -- {name}`."
    )
    printed = shlex.split(str(refused.value).split("`")[1])
    subprocess.run(printed, cwd=tmp_path, check=True, capture_output=True)
    assert line_coverage(lcov, "lcov-tests", package, sources) == (1, 1)
    assert tracked.is_file() is fallow
    assert not fallow or "src/grade.ts" in tracked.read_text()


TYPES_RUN = "open('types-runs.txt', 'a').write('run\\n'); raise SystemExit(1)"


def failing_types(runner: ModuleType, monkeypatch: pytest.MonkeyPatch) -> None:
    """The types gate fails, and each run of it adds a line to `types-runs.txt`."""
    stub = runner.prepare_command

    def prepare(group: Group, gate: Gate, *arguments: object) -> list[str]:
        if gate["name"] == "types":
            return [sys.executable, "-c", TYPES_RUN]
        return stub(group, gate, *arguments)

    monkeypatch.setattr(runner, "prepare_command", prepare)


@pytest.mark.parametrize(
    ("case", "asked", "rerun"),
    [
        ("shared", "", "check"),
        ("no-tests-gate", "", "check"),
        ("tests-gate", "", "check"),
        ("full-check-in-ci", " --full", "check --full"),
        ("base", " --base {base}", "check --base {base}"),
        ("other-gate", "", "check --gate web/types"),
    ],
)
def test_the_rerun_line_of_a_failed_coverage_reader_is_a_command_that_runs(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    case: str,
    asked: str,
    rerun: str,
) -> None:
    tests = case not in {"shared", "no-tests-gate"}
    checks = [*OTHER, TESTS, SCAN] if tests else [SCAN]
    web = project(
        tmp_path, monkeypatch, runner, checks, "javascript" if tests else None
    )
    (web / "calls.txt").write_text("1" if case == "other-gate" else "0")
    if case == "shared":
        config: dict[str, list[Gate]] = {"packages": [], "shared": [SCAN]}
        (tmp_path / "hard-eng.gates.json").write_text(json.dumps(config))
    if case == "full-check-in-ci":
        monkeypatch.setattr(process_group, "leaves_full_check_to_ci", ci_owned)
    if case == "other-gate":
        failing_types(runner, monkeypatch)
    base = ""
    if case == "base":
        git(tmp_path, "config", "user.name", "Fixture")
        git(tmp_path, "config", "user.email", "fixture@example.invalid")
        base = commit(tmp_path, "the package before the change")
        (web / "src/grade.ts").write_text("export const grade = 2;\n")
    words = [
        "python3",
        ".hooks/hard-eng.py",
        *f"check{asked}".format(base=base).split(),
    ]
    assert entry_point(runner, monkeypatch, words[1:]) == 1
    printed = [
        line
        for line in capsys.readouterr().out.splitlines()
        if line.startswith("Rerun:")
    ]
    assert printed == [f"Rerun: python3 .hooks/hard-eng.py {rerun.format(base=base)}"]
    name = "types" if case == "other-gate" else "dead-code-duplicates"
    ran = (web / "types-runs.txt") if case == "other-gate" else None
    before = (
        ran.read_text().count("run") if ran else fallow_runs(tmp_path).count(SCAN_RUN)
    )
    again = shlex.split(printed[0].removeprefix("Rerun: "))
    assert entry_point(runner, monkeypatch, again[1:]) == 1
    out = capsys.readouterr().out.splitlines()
    assert f"CHECK {'.' if case == 'shared' else 'web'}/{name}" in out
    assert any(line.startswith(f"FAIL {name}") for line in out)
    after = (
        ran.read_text().count("run") if ran else fallow_runs(tmp_path).count(SCAN_RUN)
    )
    assert after == before + tests


def no_reuse(*_arguments: object) -> bool:
    return False


@pytest.mark.parametrize(
    ("case", "asked", "rerun"),
    [
        ("local-full", " --full", "check --full"),
        ("local", "", "check"),
        ("hosted", " --base {base}", "check --full --base {base}"),
        (
            "hosted-rest-shard",
            " --base {base} --shard rest",
            "check --full --base {base}",
        ),
        ("hosted-merge-shard", " --base {base} --shard merge", None),
    ],
)
def test_the_rerun_line_of_a_failed_reader_runs_it_on_a_developer_machine(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    case: str,
    asked: str,
    rerun: str | None,
) -> None:
    import ci_usage

    web = project(tmp_path, monkeypatch, runner, [*OTHER, TESTS, SCAN])
    (web / "calls.txt").write_text("0")
    git(tmp_path, "config", "user.name", "Fixture")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    base = commit(tmp_path, "the package before the change")
    (web / "src/grade.ts").write_text("export const grade = 2;\n")
    if case.startswith("hosted"):
        monkeypatch.setenv("GITHUB_ACTIONS", "true")
        monkeypatch.setattr(ci_usage, "reused_check", no_reuse)
    elif case == "local-full":
        monkeypatch.setattr(process_group, "leaves_full_check_to_ci", ci_owned)
    words = f"check{asked}".format(base=base).split()
    entry_point(runner, monkeypatch, [".hooks/hard-eng.py", *words])
    printed = [
        line
        for line in capsys.readouterr().out.splitlines()
        if line.startswith("Rerun:")
    ]
    if rerun is None:
        assert printed == []
        assert fallow_runs(tmp_path) == []
        return
    assert printed == [f"Rerun: python3 .hooks/hard-eng.py {rerun.format(base=base)}"]
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    if case != "local":
        monkeypatch.setattr(process_group, "leaves_full_check_to_ci", ci_owned)
    before = fallow_runs(tmp_path).count(SCAN_RUN)
    again = shlex.split(printed[0].removeprefix("Rerun: "))
    assert entry_point(runner, monkeypatch, again[1:]) == 1
    assert fallow_runs(tmp_path).count(SCAN_RUN) == before + 1


@pytest.mark.parametrize("shard", ["merge", "rest", "1"])
def test_a_coverage_reader_asked_with_a_shard_is_refused_before_any_early_success(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    shard: str,
) -> None:
    import shards

    web = project(tmp_path, monkeypatch, runner, [*OTHER, TESTS, SCAN])
    (web / "calls.txt").write_text("1")
    proven = tmp_path / shards.KEPT / "1" / shards.PROVEN
    proven.parent.mkdir(parents=True)
    proven.write_text("downloaded from the job of shard 1\n")
    name = "web/dead-code-duplicates"
    with pytest.raises(ValueError) as refused:
        runner.check(gate=name, shard=shard)
    assert str(refused.value) == REFUSAL.format(name=name, full="")
    assert capsys.readouterr().out == ""
    assert fallow_runs(tmp_path) == []
