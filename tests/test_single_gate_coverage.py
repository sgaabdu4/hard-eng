"""#1454: a single-gate run of a gate that reads coverage gives the verdict of the whole check, and the report step keeps a tracked coverage map."""

import json
import os
import sys
from pathlib import Path
from types import ModuleType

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
clean = json.loads(pathlib.Path({clean!r}).read_text())
stats = {{"clone_groups": 0, "duplication_percentage": 0, "total_files": 1}}
stats |= {{"total_lines": 3, "total_tokens": 30}}
clean["dupes"] = {{"clone_groups": [], "stats": stats}}
if arguments[:1] == ["health"]:
    span = {{"path": "src/grade.ts", "name": "grade", "line": 1, "line_count": 3}}
    print(json.dumps({{"findings": [span]}}))
    sys.exit(1)
coverage = pathlib.Path({map!r})
if not coverage.is_file():
    print("coverage file not found: " + str(coverage), file=sys.stderr)
    sys.exit(2)
uncalled = [
    name
    for name, entry in json.loads(coverage.read_text()).items()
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
LINE = (
    "Hard Eng: --gate web/dead-code-duplicates reads coverage, "
    "so this run also runs web/tests first."
)


def nothing(*_arguments: object) -> None:
    return None


def no_defaults(*_arguments: object) -> dict[str, object]:
    return {}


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
) -> Path:
    """A package whose Fallow stand-in reads the coverage map and finds a CRAP score when the map shows an uncalled function."""
    import resolved_settings

    tools = root.parent / f"{root.name}-tools"
    tools.mkdir()
    fallow = tools / "fallow"
    fallow.write_text(
        FALLOW.format(
            python=sys.executable,
            clean=str(FIXTURES / "fallow/combined-clean.json"),
            map=MAP,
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
    monkeypatch.setattr(resolved_settings, "fallow_hits", coverage_judge)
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
def test_a_single_gate_run_of_a_coverage_reader_gives_the_verdict_of_the_whole_check(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    calls: str,
    code: int,
    seen: list[str],
) -> None:
    web = project(tmp_path, monkeypatch, runner, [*OTHER, TESTS, SCAN])
    (web / "calls.txt").write_text(calls)
    old_map(web)
    whole = runner.check()
    whole_out = capsys.readouterr().out
    whole_failed = list(runner.FAILED_GATES)
    runner.FAILED_GATES.clear()
    old_map(web)
    single = runner.check(gate="web/dead-code-duplicates")
    single_out = capsys.readouterr().out
    assert verdict(whole_out) == seen
    assert verdict(single_out) == seen
    assert (whole, single) == (code, code)
    assert runner.FAILED_GATES == whole_failed
    assert LINE in single_out.splitlines()
    assert LINE not in whole_out
    assert "CHECK web/types" not in single_out


@pytest.mark.parametrize("static", [False, True], ids=["other-gate", "static"])
def test_a_single_gate_run_of_a_gate_that_reads_no_coverage_adds_no_gate(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    static: bool,
) -> None:
    web = project(tmp_path, monkeypatch, runner, [*OTHER, TESTS, SCAN])
    (web / "calls.txt").write_text("1")
    name = "web/dead-code-duplicates" if static else "web/types"
    runner.check(gate=name, quick=static, static=static)
    out = capsys.readouterr().out
    assert [line for line in out.splitlines() if line.startswith("CHECK ")] == [
        f"CHECK {name}"
    ]
    assert "reads coverage" not in out


@pytest.mark.parametrize("home", ["web", "."], ids=["package", "shared"])
def test_a_coverage_reader_whose_group_has_no_tests_gate_is_refused_by_name(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    home: str,
) -> None:
    project(tmp_path, monkeypatch, runner, [SCAN], language=None)
    if home == ".":
        config: dict[str, list[Gate]] = {"packages": [], "shared": [SCAN]}
        (tmp_path / "hard-eng.gates.json").write_text(json.dumps(config))
    refusal = (
        f"--gate {home}/dead-code-duplicates reads coverage, but {home} has no tests "
        "gate that writes it in this run. Run python3 .hooks/hard-eng.py check to "
        "judge it in the whole check."
    )
    with pytest.raises(ValueError) as refused:
        runner.check(gate=f"{home}/dead-code-duplicates")
    assert str(refused.value) == refusal
    assert "CHECK " not in capsys.readouterr().out


def gates(*names: str, role: str = "tests") -> list[Gate]:
    return [{"name": name, "role": role, "command": ["true"]} for name in names]


def test_each_coverage_reader_form_keeps_every_tests_gate_of_its_group(
    capsys: pytest.CaptureFixture[str],
) -> None:
    from check_scope import select_gate

    install: Gate = {"name": "install", "role": "lockfiles", "command": ["bun", "i"]}
    scan: Gate = {**SCAN, "name": "scan"}
    decimate: Gate = {
        "name": "decimate",
        "role": "dead-code-duplicates",
        "command": ["dart-decimate", "check", "."],
        "report": {"type": "dart-decimate", "path": "coverage/decimate.json"},
    }
    boundaries: Gate = {**decimate, "name": "boundaries", "role": "boundaries"}
    groups: list[Group] = [
        {
            "path": "web",
            "checks": [install, *gates("unit"), *gates("lint", role="lint")]
            + [*gates("browser"), scan],
        },
        {"path": "app", "checks": [*gates("tests"), decimate, boundaries]},
    ]
    cases = {
        "web/scan": (
            ["install", "unit", "browser", "scan"],
            (
                "Hard Eng: --gate web/scan reads coverage, so this run also runs "
                "web/unit and web/browser first.\n"
            ),
        ),
        "app/decimate": (
            ["tests", "decimate"],
            (
                "Hard Eng: --gate app/decimate reads coverage, so this run also runs "
                "app/tests first.\n"
            ),
        ),
        "app/boundaries": (["boundaries"], ""),
    }
    for name, (kept, printed) in cases.items():
        selected = select_gate(groups, name)
        assert [gate["name"] for g in selected for gate in g["checks"]] == kept
        assert capsys.readouterr().out == printed


@pytest.mark.parametrize("fallow", [True, False], ids=["fallow", "no-fallow"])
def test_a_tracked_coverage_map_keeps_its_content_after_a_bun_lcov_run_without_function_records(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, fallow: bool
) -> None:
    git(tmp_path, "init", "-q")
    git(tmp_path, "config", "user.name", "Fixture")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    (tmp_path / "src").mkdir()
    (tmp_path / "src/grade.ts").write_text("export const grade = 1;\n")
    tracked = tmp_path / MAP
    tracked.parent.mkdir()
    tracked.write_text('{"project": "map"}')
    commit(tmp_path, "a project that tracks its coverage map")
    os.utime(tracked, (1, 1))
    lcov = tmp_path / "coverage/lcov.info"
    lcov.write_text("TN:\nSF:src/grade.ts\nDA:1,1\nend_of_record\n")
    if fallow:
        span: dict[str, object] = {"path": "src/grade.ts", "name": "grade"}
        span |= {"line": 1, "line_count": 1}
        fake_fallow(tmp_path, monkeypatch, [span])
    else:
        monkeypatch.setenv("PATH", "/usr/bin:/bin")
    refused = ""
    try:
        line_coverage(lcov, "lcov-tests", tmp_path, {tmp_path / "src/grade.ts"})
    except ValueError as error:
        refused = str(error)
    assert tracked.is_file()
    assert tracked.read_text() == '{"project": "map"}'
    assert refused == (
        "coverage/coverage-final.json is tracked by Git, but Hard Eng writes this map "
        "from each Bun test run. Remove it from Git and ignore it: "
        "`git rm --cached coverage/coverage-final.json`."
    )


@pytest.mark.parametrize(
    ("home", "tests", "rerun"),
    [
        (".", False, "Rerun: python3 .hooks/hard-eng.py check"),
        ("web", False, "Rerun: python3 .hooks/hard-eng.py check"),
        (
            "web",
            True,
            "Rerun: python3 .hooks/hard-eng.py check --gate web/dead-code-duplicates",
        ),
    ],
    ids=["shared", "no-tests-gate", "tests-gate"],
)
def test_the_rerun_line_of_a_failed_coverage_reader_is_a_command_that_runs(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    home: str,
    tests: bool,
    rerun: str,
) -> None:
    checks = [*OTHER, TESTS, SCAN] if tests else [SCAN]
    web = project(
        tmp_path, monkeypatch, runner, checks, "javascript" if tests else None
    )
    (web / "calls.txt").write_text("0")
    if home == ".":
        config: dict[str, list[Gate]] = {"packages": [], "shared": [SCAN]}
        (tmp_path / "hard-eng.gates.json").write_text(json.dumps(config))
    assert runner.check() == 1
    printed = capsys.readouterr().out.splitlines()
    assert [line for line in printed if line.startswith("Rerun:")] == [rerun]
    words = rerun.split()
    named = words[words.index("--gate") + 1] if "--gate" in words else None
    runner.FAILED_GATES.clear()
    assert runner.check(gate=named) == 1


@pytest.mark.parametrize("shard", ["rest", "1"])
def test_a_coverage_reader_asked_with_a_shard_is_refused_by_name(
    capsys: pytest.CaptureFixture[str], shard: str
) -> None:
    from check_scope import select_gate

    pytest_tests: Gate = {
        "name": "tests",
        "role": "tests",
        "command": ["uv", "run", "pytest"],
        "shards": 2,
        "report": {
            "type": "python-tests",
            "tests": "coverage/junit.xml",
            "coverage": "coverage/coverage.json",
        },
    }
    groups: list[Group] = [{"path": "web", "checks": [pytest_tests, SCAN]}]
    with pytest.raises(ValueError) as refused:
        select_gate(groups, "web/dead-code-duplicates", shard)
    assert str(refused.value) == (
        "--gate web/dead-code-duplicates reads coverage, so it runs with the tests "
        "gates of web, which --shard can leave out. Run it without --shard."
    )
    assert capsys.readouterr().out == ""
