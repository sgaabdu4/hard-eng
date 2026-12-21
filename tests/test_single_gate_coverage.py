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
if pathlib.Path("fails.txt").is_file():
    uncalled.append("a finding that needs no coverage")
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
READER = "web/dead-code-duplicates"
MERGE = process_group.MERGE_TAIL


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


def index(repository: Path) -> list[str]:
    return git(repository, "ls-files", "-s").splitlines()


def owner_of(root: Path, folder: str) -> Path:
    """The project, or a submodule `component` that holds the package `inner`."""
    if folder != "component/inner":
        return root
    upstream = root.parent / "upstream"
    git(root.parent, "init", "-q", "upstream")
    (upstream / "notes.txt").write_text("kept\n")
    commit(upstream, "a component")
    add = ["-c", "protocol.file.allow=always", "submodule", "add", "-q"]
    git(root, *add, str(upstream), "component")
    commit(root, "the component")
    return root / "component"


@pytest.mark.parametrize(
    ("fallow", "folder", "absent", "places"),
    [
        (True, "", False, "root-root"),
        (False, "", False, "root-root"),
        (True, "", True, "root-root"),
        (True, "web", False, "root-root"),
        (True, "component/inner", False, "root-root"),
        (True, "web", False, "package-root"),
        (True, "web", False, "package-package"),
        (True, "component/inner", False, "package-root"),
        (True, "component/inner", False, "package-package"),
    ],
    ids=[
        "fallow",
        "no-fallow",
        "absent-on-disk",
        "package-in-a-folder",
        "submodule",
        "folder-checked-inside-run-from-root",
        "folder-checked-inside-run-inside",
        "submodule-checked-inside-run-from-root",
        "submodule-checked-inside-run-inside",
    ],
)
def test_a_tracked_coverage_map_keeps_its_content_after_a_bun_lcov_run_without_function_records(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    fallow: bool,
    folder: str,
    absent: bool,
    places: str,
) -> None:
    """The check starts in the project root or in the package folder, and the printed `git rm` runs word for word from the project root or from the package folder: it names the package folder by its absolute path, so it untracks the map in the repository that holds it, a submodule too, and changes no other index entry."""
    started, ran = places.split("-")
    root = tmp_path / "project"
    git(tmp_path, "init", "-q", "project")
    monkeypatch.setenv("GIT_AUTHOR_NAME", "Fixture")
    monkeypatch.setenv("GIT_COMMITTER_NAME", "Fixture")
    monkeypatch.setenv("GIT_AUTHOR_EMAIL", "fixture@example.invalid")
    monkeypatch.setenv("GIT_COMMITTER_EMAIL", "fixture@example.invalid")
    (root / "README.md").write_text("project\n")
    commit(root, "a project")
    owner = owner_of(root, folder)
    package = root / folder
    (package / "src").mkdir(parents=True)
    (package / "src/grade.ts").write_text("export const grade = 1;\n")
    tracked = package / MAP
    tracked.parent.mkdir()
    tracked.write_text('{"project": "map"}')
    commit(owner, "a project that tracks its coverage map")
    if owner != root:
        commit(root, "the component with its map")
    before = {repository: index(repository) for repository in {root, owner}}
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
    monkeypatch.chdir(package if started == "package" else root)
    sources = {package / "src/grade.ts"}
    with pytest.raises(ValueError) as refused:
        line_coverage(lcov, "lcov-tests", package, sources)
    assert tracked.exists() is not absent
    assert absent or tracked.read_text() == '{"project": "map"}'
    assert str(refused.value) == (
        f"{package.resolve() / MAP} is tracked by Git, but Hard Eng writes this map "
        "from each Bun test run. Remove it from Git and ignore it: "
        f"`git -C {shlex.quote(str(package.resolve()))} rm --cached -- {MAP}`."
    )
    printed = shlex.split(str(refused.value).split("`")[1])
    where = package if ran == "package" else root
    subprocess.run(printed, cwd=where, check=True, capture_output=True)
    gone = f"{Path(folder).relative_to(owner.relative_to(root))}/{MAP}".lstrip("./")
    assert {repository: index(repository) for repository in before} == {
        repository: [e for e in entries if not e.endswith(f"\t{gone}")]
        if repository == owner
        else entries
        for repository, entries in before.items()
    }
    assert len(index(owner)) == len(before[owner]) - 1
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


OPTIONS: list[tuple[str, str]] = [
    ("", "reader"),
    ("--full", "reader"),
    ("--static", "reader"),
    ("--shard rest", "reader"),
    ("--shard 1", "none"),
    ("--shard merge", "none"),
    ("--only-language javascript", "reader"),
    ("--skip-language dart", "reader"),
    ("--without-dependents", "reader"),
    ("--related-tests", "reader"),
    ("--plan-stage Draft", "reader"),
    ("--quick", "none"),
    (f"--gate {READER}", "refusal"),
    ("--commit-secrets", "none"),
]
STOPS = {"--quick", "--static", "--full", "--shard", "--gate"}
ENVIRONMENTS: dict[str, dict[str, str]] = {
    "none": {},
    "ci-only": {"CI": "true"},
    "github": {"GITHUB_ACTIONS": "true", "CI": "true"},
    "gitlab": {"GITLAB_CI": "true", "CI": "true"},
}
ROWS = [
    (asked, runs, environment, based, kind)
    for asked, runs in OPTIONS
    for environment in ENVIRONMENTS
    for based in (True, False)
    for kind in ("keeps", "ci")
]


def expected_line(row: tuple[str, str, str, bool, str], base: str) -> str | None:
    """The one command that the row prints: the run's own words, and `--full` where a developer machine would leave the run to CI, which is after any run in CI and in a refusal where the project leaves it there; a refusal names the whole check; none where the reader does not run."""
    asked, runs, environment, based, kind = row
    words = [*asked.split(), *(["--base", base] if based else [])]
    if runs == "refusal":
        words: list[str] = []
    elif runs == "none" or (
        environment == "none" and kind == "ci" and not STOPS & set(words)
    ):
        return None
    left = environment != "none" or (runs == "refusal" and kind == "ci")
    full = ["--full"] if left and not STOPS & set(words) else []
    return " ".join([process_group.CHECK_CMD, *words, *full])


HISTORY_REPORT: dict[str, object] = {
    "version": "2.1.0",
    "runs": [
        {
            "results": [],
            "tool": {"driver": {"name": "gitleaks", "rules": [{"id": "generic"}]}},
        }
    ],
}
HISTORY_RUN = (
    "import pathlib; pathlib.Path('coverage').mkdir(exist_ok=True); "
    "pathlib.Path('coverage/gitleaks-history.sarif')"
    f".write_text({json.dumps(HISTORY_REPORT)!r})"
)


GITLAB_CI = (
    "hard-eng:\n  rules:\n"
    "    - if: '$CI_PIPELINE_SOURCE == \"merge_request_event\"'\n"
    '  script:\n    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n'
)


def ci_policy(root: Path, runner: ModuleType, monkeypatch: pytest.MonkeyPatch) -> None:
    """The shipping policy that leaves the full check to CI, with the history scan and the GitHub and GitLab CI files that it needs."""
    from conftest import default_policy
    from test_gate_runner_ci_owned import FILES
    from test_push_check import HISTORY_SCAN

    config = json.loads((root / "hard-eng.gates.json").read_text())
    config["shipping"] = default_policy() | {"pre_push_checks": "ci"}
    config["shared"] = [HISTORY_SCAN]
    (root / "hard-eng.gates.json").write_text(json.dumps(config))
    for name, text in {**FILES, ".gitlab-ci.yml": GITLAB_CI}.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text)
    stub = runner.prepare_command

    def prepare(group: Group, gate: Gate, *arguments: object) -> list[str]:
        if gate["name"] == "secrets-history":
            return [sys.executable, "-c", HISTORY_RUN]
        return stub(group, gate, *arguments)

    monkeypatch.setattr(runner, "prepare_command", prepare)


def pushed_project(
    root: Path,
    monkeypatch: pytest.MonkeyPatch,
    runner: ModuleType,
    kind: str,
    static: bool,
    lib: bool = False,
) -> tuple[Path, str]:
    """A project whose reader fails, in `static` mode with no coverage read, pushed to a local origin; `kind` "ci" leaves the full check to CI by the policy of the origin's main; `lib` adds a second package with a passing gate."""
    web = project(root, monkeypatch, runner, [*OTHER, TESTS, SCAN], coverage=not static)
    if lib:
        config = json.loads((root / "hard-eng.gates.json").read_text())
        lint: Gate = {"name": "lint", "command": [sys.executable, "-c", "pass"]}
        config["packages"].append({"path": "lib", "depends_on": [], "checks": [lint]})
        (root / "hard-eng.gates.json").write_text(json.dumps(config))
        (root / "lib").mkdir()
        (root / "lib/notes.txt").write_text("a package\n")
    (web / "calls.txt").write_text("1" if static else "0")
    if static:
        (web / "fails.txt").write_text("")
    (root / ".gitignore").write_text("coverage/\n")
    if kind == "ci":
        ci_policy(root, runner, monkeypatch)
    git(root, "config", "user.name", "Fixture")
    git(root, "config", "user.email", "fixture@example.invalid")
    git(root, "branch", "-M", "main")
    base = commit(root, "the package before the change")
    origin = root.parent / f"{root.name}-origin.git"
    git(root, "init", "--bare", "-q", str(origin))
    git(root, "remote", "add", "origin", str(origin))
    git(root, "push", "-q", "origin", "main")
    git(root, "switch", "-qc", "feature/reader")
    (web / "src/grade.ts").write_text("export const grade = 2;\n")
    commit(root, "the change")
    return web, base


def in_environment(monkeypatch: pytest.MonkeyPatch, environment: str) -> None:
    """The CI variables of this environment and no others; the reuse read is the one network read."""
    import ci_usage

    on_developer_machine(monkeypatch)
    for name, value in ENVIRONMENTS[environment].items():
        monkeypatch.setenv(name, value)
    monkeypatch.setattr(ci_usage, "reused_check", no_reuse)


def on_developer_machine(monkeypatch: pytest.MonkeyPatch) -> None:
    for name in ("GITHUB_ACTIONS", "GITLAB_CI", "CI"):
        monkeypatch.delenv(name, raising=False)


@pytest.fixture(autouse=True)
def developer_shell(monkeypatch: pytest.MonkeyPatch) -> None:
    """Each test starts with no CI variable, whatever the shell that runs pytest holds."""
    on_developer_machine(monkeypatch)


def commands(text: str) -> list[str]:
    """Each `check` command in this text, from its first word to the end of its line or its closing backtick."""
    found = []
    for line in text.splitlines():
        if (at := line.find(process_group.CHECK_CMD)) >= 0:
            found.append(line[at:].split("`")[0].split(MERGE)[0].strip())
    return found


@pytest.mark.parametrize(
    "row",
    ROWS,
    ids=[
        f"{a or 'whole'}-{e}-{'base' if b else 'no-base'}-{k}" for a, _, e, b, k in ROWS
    ],
)
def test_the_one_printed_command_of_a_failed_reader_runs_it_again_in_the_same_mode(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    row: tuple[str, str, str, bool, str],
) -> None:
    """Each row runs `check` with one option of the parser, with no CI variable, with `CI` only, or hosted, with a base or none, in a project that keeps its checks or one whose real policy leaves the full check to CI. A failed reader or a refusal prints exactly one command, with `--base` only when the run had one; a person who runs it word for word in a clean developer shell runs the reader again, in the same mode."""
    asked, _, environment, based, kind = row
    static = "--static" in asked
    web, base = pushed_project(tmp_path, monkeypatch, runner, kind, static)
    in_environment(monkeypatch, environment)
    words = [".hooks/hard-eng.py", "check", *asked.split()]
    words += ["--base", base] if based else []
    refusal = ""
    try:
        entry_point(runner, monkeypatch, words)
    except ValueError as error:
        refusal = str(error)
    seen = capsys.readouterr()
    printed = commands(f"{seen.out}\n{seen.err}\n{refusal}")
    expected = expected_line(row, base)
    if expected is None:
        assert printed == []
        assert fallow_runs(tmp_path).count(SCAN_RUN) == 0
        return
    assert printed == [expected]
    on_developer_machine(monkeypatch)
    junit = web / "coverage/junit.xml"
    junit.unlink(missing_ok=True)
    before = fallow_runs(tmp_path).count(SCAN_RUN)
    again = shlex.split(expected)
    assert entry_point(runner, monkeypatch, again[1:]) == 1
    assert fallow_runs(tmp_path).count(SCAN_RUN) == before + 1
    assert junit.is_file() is not static


@pytest.mark.parametrize("kind", ["keeps", "ci"])
@pytest.mark.parametrize("environment", list(ENVIRONMENTS))
def test_the_refusal_command_runs_the_reader_when_only_another_folder_changed(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    kind: str,
    environment: str,
) -> None:
    """The refusal names the whole check without the run's `--base`: with that base, a change outside the reader's package selects no reader."""
    web, base = pushed_project(tmp_path, monkeypatch, runner, kind, False, lib=True)
    (web / "src/grade.ts").write_text(
        "export function grade(score: number): string {\n"
        "  return score > 5 ? 'A' : 'F';\n}\n"
    )
    (tmp_path / "lib/notes.txt").write_text("a change in another package\n")
    in_environment(monkeypatch, environment)
    asked = ["check", "--gate", READER, "--base", base]
    with pytest.raises(ValueError) as refused:
        entry_point(runner, monkeypatch, [".hooks/hard-eng.py", *asked])
    (printed,) = commands(str(refused.value))
    on_developer_machine(monkeypatch)
    again = shlex.split(printed)
    assert entry_point(runner, monkeypatch, again[1:]) == 1
    assert fallow_runs(tmp_path).count(SCAN_RUN) == 1
    entry_point(runner, monkeypatch, [*again[1:], "--base", base])
    assert fallow_runs(tmp_path).count(SCAN_RUN) == 1


@pytest.mark.parametrize("environment", ["github", "gitlab"])
@pytest.mark.parametrize(
    ("asked", "line"),
    [
        ("--quick --base {base}", "--quick --base {base}"),
        ("--gate web/types --base {base}", "--gate web/types --base {base}"),
        ("--base main", "--base {base} --full"),
        ("--quick", "--quick"),
        ("", "--full"),
    ],
)
def test_the_ci_repro_line_of_a_failed_gate_runs_it_again_on_a_developer_machine(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    asked: str,
    line: str,
    environment: str,
) -> None:
    """A hosted run adds no `--full` to an option that stops the whole check, gives the commit that a named base resolves to, and gives no `--base` when the run had none; the line, run word for word on a developer machine, runs the failed gate again."""
    web, base = pushed_project(tmp_path, monkeypatch, runner, "keeps", False)
    (web / "calls.txt").write_text("1")
    failing_types(runner, monkeypatch)
    in_environment(monkeypatch, environment)
    words = [".hooks/hard-eng.py", "check", *asked.format(base=base).split()]
    assert entry_point(runner, monkeypatch, words) == 1
    repro = [
        command
        for text in capsys.readouterr().out.splitlines()
        if text.startswith("Hard Eng CI repro:")
        for command in commands(text)
    ]
    expected = f"{process_group.CHECK_CMD} {line.format(base=base)}"
    assert repro == [expected]
    on_developer_machine(monkeypatch)
    ran = web / "types-runs.txt"
    before = ran.read_text().count("run")
    assert entry_point(runner, monkeypatch, shlex.split(expected)[1:]) == 1
    assert ran.read_text().count("run") == before + 1


def test_every_option_of_the_check_parser_has_a_row_in_the_table(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    """The options come from the parser that `check` uses, so a new one fails here until the table gives it a row; the table runs each row in every environment, with a base and without one."""
    import argparse

    import ci_jobs

    parsers: list[argparse.ArgumentParser] = []
    real = ci_jobs.add_scope_options

    def keep(checks: argparse.ArgumentParser) -> None:
        parsers.append(checks)
        real(checks)

    monkeypatch.setattr(ci_jobs, "add_scope_options", keep)
    with pytest.raises(SystemExit):
        entry_point(runner, monkeypatch, [".hooks/hard-eng.py", "check", "--help"])
    (checks,) = parsers
    options = {
        option
        for action in checks._actions
        if not isinstance(action, argparse._HelpAction)
        for option in action.option_strings
    }
    named = {word for asked, _ in OPTIONS for word in asked.split()} | {"--base"}
    assert options - named == set()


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
