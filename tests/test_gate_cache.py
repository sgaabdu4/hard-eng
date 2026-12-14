"""A gate whose exact inputs already passed does not run again: its key names the command, the rules, the tool, the environment and every input file, and any change or earlier failure runs it."""

import json
import threading
from collections.abc import Callable
from pathlib import Path
from types import ModuleType, SimpleNamespace
from typing import IO

import gate_cache
import gate_config
import gate_times
import pytest
from conftest import CACHED_ROLES
from gate_config import Gate, Group, JsonObject, JsonValue
from test_semgrep_rescan import report, timeout

SCAN = [
    "semgrep",
    "scan",
    "--config",
    "p/secrets",
    "--config",
    "rules.yml",
    "--jobs",
    "2",
    "--error",
    "--time",
    "--json",
    "--output",
    "coverage/semgrep.json",
    ".",
]
SECURITY: Gate = {
    "name": "security",
    "role": "security",
    "command": SCAN,
    "report": {"type": "semgrep", "path": "coverage/semgrep.json"},
}
SOURCES = {"a.py": "A = 1\n", "b.py": "B = 22\n", "c.py": "C = 333333\n"}
SEMGREP_TOOL = gate_cache.semgrep_tool


class Semgrep:
    """A stand-in for Semgrep, its rule packs and its tool: each scan reports every source file that no exclude names."""

    def __init__(self, runner: ModuleType, monkeypatch: pytest.MonkeyPatch) -> None:
        import gate_cache

        monkeypatch.setattr(gate_config, "CACHED_ROLES", CACHED_ROLES)
        self.root: Path = runner.ROOT
        self.scans: list[list[str]] = []
        self.findings: list[JsonValue] = []
        self.errors: list[JsonValue] = []
        self.late: set[str] = set()
        self.unnamed = False
        self.log = "Scan Status\nScan Summary\n"
        self.code = 0
        self.packs = {"p/secrets": b"rules: [{id: one}]\n"}
        self.tool = "tool one"
        self.fetched = 0
        self.sources = SOURCES
        self.peak: int | None = None
        for name, text in SOURCES.items():
            (self.root / name).write_text(text)
        (self.root / "rules.yml").write_text("rules: []\n")
        monkeypatch.setattr(runner, "run_projects", self.scan)
        monkeypatch.setattr(gate_cache, "semgrep_tool", self.identity)
        monkeypatch.setattr(gate_cache, "registry_pack", self.pack)

    def identity(self, _launcher: list[str], _directory: Path) -> str:
        return self.tool

    def pack(self, name: str, _version: str) -> bytes:
        self.fetched += 1
        return self.packs[name]

    def scan(
        self,
        _group: Group,
        _gate: Gate,
        command: list[str],
        directory: Path,
        _timeout: float,
        _stdout: object,
        log: IO[str],
    ) -> object:
        self.scans.append(command)
        left_out = {
            part.removeprefix("--exclude=/")
            for part in command
            if part.startswith("--exclude=/")
        }
        asked = {
            part.removeprefix("--include=/")
            for part in command
            if part.startswith("--include=/")
        }
        scanned = [
            name
            for name in self.sources
            if name not in left_out and (not asked or name in asked)
        ]
        late: list[JsonValue] = [timeout(name) for name in scanned if name in self.late]
        if self.unnamed:
            late.append(timeout(None))
        document = report(
            scanned,
            late,
            results=self.findings,
            errors=self.errors,
            directory=directory,
        )
        if self.peak:
            gate_times.MEASURED["./security"] = self.peak
        path = directory / command[command.index("--output") + 1]
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps(document))
        log.write(self.log)
        return SimpleNamespace(returncode=1 if self.findings else self.code)

    def run(self, runner: ModuleType) -> bool:
        group: Group = {"path": ".", "checks": [SECURITY]}
        return runner.run_gate(group, SECURITY, 60, threading.Lock(), [group], None)

    def excluded(self) -> list[str]:
        return [part for part in self.scans[-1] if part.startswith("--exclude=/")]


def store(root: Path) -> Path:
    return root / ".git/hard-eng/gate-cache"


@pytest.fixture
def semgrep(runner: ModuleType, monkeypatch: pytest.MonkeyPatch) -> Semgrep:
    for name in list(__import__("os").environ):
        if name.startswith("SEMGREP_"):
            monkeypatch.delenv(name)
    return Semgrep(runner, monkeypatch)


def test_an_unchanged_tree_skips_the_scan_and_prints_the_gate_and_its_key(
    runner: ModuleType, semgrep: Semgrep, capsys: pytest.CaptureFixture[str]
) -> None:
    assert not semgrep.run(runner)
    assert not semgrep.run(runner)
    printed = capsys.readouterr().out
    assert len(semgrep.scans) == 1
    line = next(row for row in printed.splitlines() if "cache key" in row)
    key = line.split("cache key ")[1].split(";")[0]
    assert line.startswith("PASS security (inputs unchanged since a passing run")
    assert (store(runner.ROOT) / f"{key}.json").is_file()


def test_a_changed_file_is_scanned_and_each_unchanged_file_but_the_smallest_is_left_out(
    runner: ModuleType, semgrep: Semgrep
) -> None:
    assert not semgrep.run(runner)
    (runner.ROOT / "a.py").write_text("A = 2\n")
    assert not semgrep.run(runner)
    assert len(semgrep.scans) == 2
    assert semgrep.excluded() == ["--exclude=/c.py"]


def test_a_scan_that_leaves_files_out_keeps_the_time_and_memory_record_of_full_scans(
    runner: ModuleType, semgrep: Semgrep
) -> None:
    semgrep.peak = 10_000
    assert not semgrep.run(runner)
    record = gate_times.gate_times(runner.ROOT)
    before = json.loads(record.read_text())
    (runner.ROOT / "a.py").write_text("A = 2\n")
    assert not semgrep.run(runner)
    assert semgrep.excluded()
    assert json.loads(record.read_text()) == before


def test_a_file_that_changes_a_finding_fails_after_a_cached_pass(
    runner: ModuleType, semgrep: Semgrep
) -> None:
    assert not semgrep.run(runner)
    (runner.ROOT / "a.py").write_text("eval(input())\n")
    semgrep.findings = [
        {
            "check_id": "rule",
            "path": "a.py",
            "start": {"line": 1},
            "extra": {"message": "No eval"},
        }
    ]
    assert semgrep.run(runner)
    assert semgrep.excluded() == ["--exclude=/c.py"]
    semgrep.findings = []
    (runner.ROOT / "a.py").write_text("A = 3\n")
    assert not semgrep.run(runner)
    assert len(semgrep.scans) == 3
    assert semgrep.excluded() == ["--exclude=/c.py"]


def test_a_file_put_back_as_it_was_skips_the_gate(
    runner: ModuleType, semgrep: Semgrep
) -> None:
    assert not semgrep.run(runner)
    (runner.ROOT / "a.py").write_text("A = 2\n")
    assert not semgrep.run(runner)
    (runner.ROOT / "a.py").write_text(SOURCES["a.py"])
    assert not semgrep.run(runner)
    assert len(semgrep.scans) == 2


def hook_change(monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> Callable[[], None]:
    """Hook modules of their own, and the step that changes one of them."""
    import gate_cache

    hooks = tmp_path / "hooks"
    hooks.mkdir()
    for name in ("gate_cache.py", "semgrep_report.py", "reports.py"):
        (hooks / name).write_text(f"NAME = {name!r}\n")
    monkeypatch.setattr(gate_cache, "HOOKS", hooks)
    monkeypatch.setattr(gate_cache, "VERDICTS", {})

    def change() -> None:
        (hooks / "reports.py").write_text("NAME = 'stricter'\n")
        gate_cache.VERDICTS.clear()

    return change


def test_a_changed_hook_module_runs_the_gate_but_leaves_out_files_that_passed(
    runner: ModuleType,
    semgrep: Semgrep,
    monkeypatch: pytest.MonkeyPatch,
    tmp_path: Path,
) -> None:
    change = hook_change(monkeypatch, tmp_path)
    assert not semgrep.run(runner)
    change()
    assert not semgrep.run(runner)
    assert len(semgrep.scans) == 2
    assert semgrep.excluded() == ["--exclude=/b.py", "--exclude=/c.py"]


def no_excludes(monkeypatch: pytest.MonkeyPatch) -> None:
    """A project with more files than the exclude limit takes: each scan reads every file."""
    import gate_cache

    monkeypatch.setattr(gate_cache, "MAX_EXCLUDE_BYTES", 0)


@pytest.mark.parametrize("hooks", ["same hook code", "changed hook code"])
def test_a_time_out_on_a_file_with_a_stored_clean_result_passes_and_names_the_file(
    runner: ModuleType,
    semgrep: Semgrep,
    monkeypatch: pytest.MonkeyPatch,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    hooks: str,
) -> None:
    change = hook_change(monkeypatch, tmp_path)
    no_excludes(monkeypatch)
    assert not semgrep.run(runner)
    if hooks == "changed hook code":
        change()
    (runner.ROOT / "a.py").write_text("A = 2\n")
    semgrep.late = {"b.py"}
    capsys.readouterr()
    assert not semgrep.run(runner)
    printed = capsys.readouterr().out
    assert len(semgrep.scans) == 2
    assert (
        "Semgrep ran out of time on b.py; a complete scan of the same bytes" in printed
    )
    assert "scan 2 of 3" not in printed


@pytest.mark.parametrize(
    "miss",
    ["none", "file", "rule file", "tool", "stored time-out", "stored finding"],
)
def test_a_time_out_fails_without_a_stored_clean_result_for_the_same_bytes_and_rules(
    runner: ModuleType, semgrep: Semgrep, monkeypatch: pytest.MonkeyPatch, miss: str
) -> None:
    no_excludes(monkeypatch)
    if miss == "stored time-out":
        semgrep.late = {"b.py"}
    if miss == "stored finding":
        semgrep.findings = [
            {
                "check_id": "rule",
                "path": "b.py",
                "start": {"line": 1},
                "extra": {"message": "No eval"},
            }
        ]
    assert semgrep.run(runner) == miss.startswith("stored")
    semgrep.findings = []
    semgrep.late = {"b.py"}
    (runner.ROOT / "a.py").write_text("A = 2\n")
    if miss == "file":
        (runner.ROOT / "b.py").write_text("B = 23\n")
    elif miss == "rule file":
        (runner.ROOT / "rules.yml").write_text("rules: [one]\n")
    elif miss == "tool":
        semgrep.tool = "tool two"
    assert semgrep.run(runner) == (miss != "none")


def test_a_run_that_failed_only_on_time_outs_records_its_clean_files(
    runner: ModuleType, semgrep: Semgrep
) -> None:
    semgrep.late = {"b.py"}
    assert semgrep.run(runner)
    semgrep.late = set()
    assert not semgrep.run(runner)
    assert semgrep.excluded() == ["--exclude=/c.py"]


def test_changed_tool_bytes_scan_every_file(
    runner: ModuleType, semgrep: Semgrep
) -> None:
    assert not semgrep.run(runner)
    semgrep.tool = "tool two"
    assert not semgrep.run(runner)
    assert len(semgrep.scans) == 2
    assert semgrep.excluded() == []


@pytest.mark.parametrize("change", ["registry pack", "rules file"])
def test_a_rule_file_edit_changes_the_rules_key(
    runner: ModuleType, semgrep: Semgrep, change: str
) -> None:
    assert not semgrep.run(runner)
    if change == "registry pack":
        semgrep.packs["p/secrets"] = b"rules: [{id: two}]\n"
    else:
        (runner.ROOT / "rules.yml").write_text("rules: [one]\n")
    assert not semgrep.run(runner)
    assert len(semgrep.scans) == 2
    assert semgrep.excluded() == []


def test_a_changed_semgrep_variable_scans_every_file(
    runner: ModuleType, semgrep: Semgrep, monkeypatch: pytest.MonkeyPatch
) -> None:
    assert not semgrep.run(runner)
    monkeypatch.setenv("SEMGREP_RULES_SOURCE", "mirror")
    assert not semgrep.run(runner)
    assert len(semgrep.scans) == 2
    assert semgrep.excluded() == []


def cache_entries(root: Path) -> list[Path]:
    folder = store(root)
    if not folder.exists():
        return []
    return [
        entry
        for entry in folder.iterdir()
        if not entry.name.startswith("hard-eng-gate-times.")
    ]


def test_a_failed_run_records_nothing_so_the_next_run_scans_every_file(
    runner: ModuleType, semgrep: Semgrep
) -> None:
    semgrep.findings = [
        {
            "check_id": "rule",
            "path": "a.py",
            "start": {"line": 1},
            "extra": {"message": "No eval"},
        }
    ]
    assert semgrep.run(runner)
    assert not cache_entries(runner.ROOT)
    semgrep.findings = []
    assert not semgrep.run(runner)
    assert len(semgrep.scans) == 2
    assert semgrep.excluded() == []


def test_a_corrupt_or_foreign_entry_is_ignored(
    runner: ModuleType, semgrep: Semgrep
) -> None:
    assert not semgrep.run(runner)
    for entry in cache_entries(runner.ROOT):
        text = entry.read_text()
        entry.write_text(
            text[:7]
            if entry.name.startswith("files-")
            else text.replace('"key": "', '"key": "0')
        )
    assert not semgrep.run(runner)
    assert len(semgrep.scans) == 2
    assert semgrep.excluded() == []


def test_rules_that_change_during_the_scan_record_nothing(
    runner: ModuleType, semgrep: Semgrep, monkeypatch: pytest.MonkeyPatch
) -> None:
    def moving(name: str, _version: str) -> bytes:
        semgrep.fetched += 1
        return f"rules: [{{id: {name}-{semgrep.fetched}}}]\n".encode()

    import gate_cache

    monkeypatch.setattr(gate_cache, "registry_pack", moving)
    assert not semgrep.run(runner)
    assert not cache_entries(runner.ROOT)


def test_a_partly_parsed_file_is_never_left_out_and_never_skips_the_gate(
    runner: ModuleType, semgrep: Semgrep, capsys: pytest.CaptureFixture[str]
) -> None:
    span: JsonObject = {
        "path": "c.py",
        "start": {"line": 1, "col": 1},
        "end": {"line": 1, "col": 2},
    }
    semgrep.errors = [{"type": ["PartialParsing", [span]]}]
    for _ in range(2):
        assert not semgrep.run(runner)
        assert "Semgrep partly scanned c.py:1" in capsys.readouterr().out
    assert len(semgrep.scans) == 2
    assert semgrep.excluded() == ["--exclude=/b.py"]


def test_a_debt_record_or_a_login_token_runs_the_whole_scan(
    runner: ModuleType, semgrep: Semgrep, monkeypatch: pytest.MonkeyPatch
) -> None:
    assert not semgrep.run(runner)
    monkeypatch.setenv("SEMGREP_APP_TOKEN", "token")
    assert not semgrep.run(runner)
    assert semgrep.excluded() == []
    assert len(semgrep.scans) == 2


def built_site(folder: Path, packages: dict[str, str]) -> Path:
    """A uvx environment's site folder: each package's RECORD lists one built file with its hash and size."""
    site = folder / "lib/python3.15/site-packages"
    for name, built in packages.items():
        (site / f"{name}.dist-info").mkdir(parents=True)
        (site / f"{name}.dist-info/RECORD").write_text(
            f"{built}\n{name}.dist-info/RECORD,,\n"
        )
    return site


def uvx_answers(
    monkeypatch: pytest.MonkeyPatch, sites: list[Path]
) -> Callable[[], None]:
    """Answer the uvx site question with the next site, as a new gate process would after uv built a new environment."""
    import gate_cache

    answers = iter(sites)

    def run(*_arguments: object, **_options: object) -> SimpleNamespace:
        return SimpleNamespace(returncode=0, stdout=f"{next(answers)}\n3.15.3\n")

    monkeypatch.setattr(gate_cache, "semgrep_tool", SEMGREP_TOOL)
    monkeypatch.setattr(gate_cache, "subprocess", SimpleNamespace(run=run))
    return gate_cache.TOOL_IDENTITIES.clear


SEMGREP_1_187 = {
    "semgrep-1.187.0": "semgrep/__init__.py,sha256=47DEQpj8HBSa-_TImW-5JCeuQeRkm5NMpJWZG3hSuFU,0",
    "sse_starlette-3.8.0": "sse_starlette/sse.py,sha256=b2,1",
}
CLIB_BUILDS = (
    "_ruamel_yaml.cpython-315-darwin.so,sha256=963-XyQOflRbqEN93urQlhDqWDLrB-WMAgm_Y_VHt9o,415712",
    "_ruamel_yaml.cpython-315-darwin.so,sha256=igQ5_WIoM7AwCjJjB7S5tM662awALT3M0M9BxKfISDU,415696",
)


def test_the_rules_key_holds_when_only_the_changing_input_moves(
    runner: ModuleType,
    semgrep: Semgrep,
    monkeypatch: pytest.MonkeyPatch,
    tmp_path_factory: pytest.TempPathFactory,
) -> None:
    folder = tmp_path_factory.mktemp("uvx")
    sites = [
        built_site(
            folder / f"env-{build}",
            {**SEMGREP_1_187, "ruamel_yaml_clib-0.2.15": built},
        )
        for build, built in enumerate(CLIB_BUILDS)
    ]
    new_process = uvx_answers(monkeypatch, sites)
    assert not semgrep.run(runner)
    new_process()
    assert not semgrep.run(runner)
    assert len(semgrep.scans) == 1


def package_change_scans(
    runner: ModuleType,
    semgrep: Semgrep,
    monkeypatch: pytest.MonkeyPatch,
    folder: Path,
    change: tuple[str, str],
) -> None:
    first = {**SEMGREP_1_187, "ruamel_yaml_clib-0.2.15": CLIB_BUILDS[0]}
    second = {
        change[1] if name == change[0] else name: built for name, built in first.items()
    }
    new_process = uvx_answers(
        monkeypatch,
        [built_site(folder / "env-0", first), built_site(folder / "env-1", second)],
    )
    assert not semgrep.run(runner)
    new_process()
    assert not semgrep.run(runner)
    assert len(semgrep.scans) == 2
    assert semgrep.excluded() == []


def test_a_new_semgrep_version_changes_the_rules_key(
    runner: ModuleType,
    semgrep: Semgrep,
    monkeypatch: pytest.MonkeyPatch,
    tmp_path_factory: pytest.TempPathFactory,
) -> None:
    package_change_scans(
        runner,
        semgrep,
        monkeypatch,
        tmp_path_factory.mktemp("uvx"),
        ("semgrep-1.187.0", "semgrep-1.189.0"),
    )


def test_a_changed_scanner_dependency_changes_the_rules_key(
    runner: ModuleType,
    semgrep: Semgrep,
    monkeypatch: pytest.MonkeyPatch,
    tmp_path_factory: pytest.TempPathFactory,
) -> None:
    folder = tmp_path_factory.mktemp("uvx")
    package_change_scans(
        runner,
        semgrep,
        monkeypatch,
        folder,
        ("sse_starlette-3.8.0", "sse_starlette-3.8.1"),
    )
    assert gate_cache.environment_identity(folder / "missing", "3.15.3") is None


def test_changed_built_pack_rules_change_the_rules_key(
    runner: ModuleType,
    semgrep: Semgrep,
    monkeypatch: pytest.MonkeyPatch,
    tmp_path_factory: pytest.TempPathFactory,
) -> None:
    pack = (
        tmp_path_factory.mktemp("tmp") / "hard-eng-packs/0123abcd/a86ade6b8eb7b995.yaml"
    )
    pack.parent.mkdir(parents=True)
    pack.write_text("rules: [{id: one}]\n")
    monkeypatch.setitem(
        SECURITY, "command", [*SCAN[:2], "--config", str(pack), *SCAN[2:]]
    )
    assert not semgrep.run(runner)
    pack.write_text("rules: [{id: two}]\n")
    assert not semgrep.run(runner)
    assert len(semgrep.scans) == 2
    assert semgrep.excluded() == []


FRESHNESS: Gate = {
    "name": "freshness",
    "role": "freshness",
    "command": ["uv", "tree", "--frozen", "--outdated", "--depth", "1"],
    "report": {"type": "freshness", "path": "coverage/freshness.txt", "stdout": True},
}


class Freshness:
    """A stand-in for `uv tree --outdated` that lists no outdated package."""

    def __init__(self, runner: ModuleType, monkeypatch: pytest.MonkeyPatch) -> None:
        import gate_cache

        monkeypatch.setattr(gate_config, "CACHED_ROLES", CACHED_ROLES)
        self.runs = 0
        self.day = "2026-12-06"
        (runner.ROOT / "pyproject.toml").write_text("[project]\nname = 'x'\n")
        (runner.ROOT / "uv.lock").write_text("version = 1\n")
        monkeypatch.setattr(runner, "run_projects", self.tree)
        monkeypatch.setattr(gate_cache, "today", lambda: self.day)

    def tree(self, *arguments: object) -> object:
        self.runs += 1
        output = arguments[5]
        assert hasattr(output, "write")
        output.write("x v0.1.0\n")
        return SimpleNamespace(returncode=0)

    def run(self, runner: ModuleType, path: str = ".") -> bool:
        group: Group = {"path": path, "checks": [FRESHNESS]}
        return runner.run_gate(group, FRESHNESS, 60, threading.Lock(), [group], None)


@pytest.mark.parametrize("change", ["none", "lockfile", "day", "index"])
def test_freshness_runs_again_on_a_new_day_or_a_changed_lockfile_or_index(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch, change: str
) -> None:
    monkeypatch.delenv("UV_INDEX_URL", raising=False)
    tree = Freshness(runner, monkeypatch)
    assert not tree.run(runner)
    if change == "lockfile":
        (runner.ROOT / "uv.lock").write_text("version = 2\n")
    elif change == "day":
        tree.day = "2026-12-07"
    elif change == "index":
        monkeypatch.setenv("UV_INDEX_URL", "https://mirror.example.invalid/simple")
    assert not tree.run(runner)
    assert tree.runs == (1 if change == "none" else 2)


@pytest.mark.parametrize("role", ["secrets-files", "secrets-history", "lint"])
def test_a_role_outside_the_cached_set_always_runs(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, role: str
) -> None:
    import gate_cache

    monkeypatch.setattr(gate_config, "CACHED_ROLES", CACHED_ROLES)

    def planned(*_arguments: object) -> None:
        pytest.fail("a role outside the cached set was planned")

    monkeypatch.setattr(gate_cache, "plan", planned)
    gate: Gate = {"name": role, "role": role, "command": ["tool", "."]}
    group: Group = {"path": ".", "checks": [gate]}
    for _ in range(2):
        command = gate_cache.cached_command(
            tmp_path, (group, gate), ["tool", "."], (tmp_path, None), False, 0.0
        )
        assert command == ["tool", "."]
    assert gate_cache.DECISION.record is None


PROBE = """
import sys, threading
from pathlib import Path
sys.path.insert(0, sys.argv[1])
import gate_runner
loaded = ["gate_cache" in sys.modules]
gate_runner.ROOT = Path(sys.argv[2])
gate = {"name": "probe", "role": "format", "command": ["ruff", "format", "--check", "."]}
group = {"path": ".", "checks": [gate]}
gate_runner.run_gate(group, gate, 60, threading.Lock(), [group], None)
loaded.append("gate_cache" in sys.modules)
print(loaded)
"""


def test_a_hook_that_runs_no_cached_gate_never_loads_the_cache(tmp_path: Path) -> None:
    import subprocess
    import sys

    hooks = Path(__file__).resolve().parents[1] / ".hooks"
    subprocess.run(["git", "init", "-q", str(tmp_path)], check=True)
    loaded = subprocess.run(
        [sys.executable, "-c", PROBE, str(hooks), str(tmp_path)],
        cwd=tmp_path,
        capture_output=True,
        text=True,
        check=True,
    ).stdout.splitlines()[-1]
    assert loaded == "[False, False]"


def test_a_change_behind_a_listed_link_runs_the_gate(
    runner: ModuleType, semgrep: Semgrep
) -> None:
    hidden = runner.ROOT / "hidden"
    hidden.mkdir()
    (runner.ROOT / ".gitignore").write_text("hidden/\n")
    (hidden / "real.py").write_text("R = 1\n")
    (runner.ROOT / "d.py").symlink_to("hidden/real.py")
    assert not semgrep.run(runner)
    (hidden / "real.py").write_text("R = 2\n")
    assert not semgrep.run(runner)
    assert len(semgrep.scans) == 2


def test_an_unchanged_scanned_link_skips_the_gate(
    runner: ModuleType, semgrep: Semgrep
) -> None:
    (runner.ROOT / "d.py").symlink_to("a.py")
    semgrep.sources = {**SOURCES, "d.py": SOURCES["a.py"]}
    assert not semgrep.run(runner)
    assert not semgrep.run(runner)
    assert len(semgrep.scans) == 1


def test_a_root_ignore_change_scans_a_sub_package_again(
    runner: ModuleType, semgrep: Semgrep
) -> None:
    package = runner.ROOT / "pkg"
    package.mkdir()
    for name, text in SOURCES.items():
        (package / name).write_text(text)
    (package / "rules.yml").write_text("rules: []\n")
    (runner.ROOT / ".semgrepignore").write_text("pkg/c.py\n")
    group: Group = {"path": "pkg", "checks": [SECURITY]}

    def run() -> bool:
        return runner.run_gate(group, SECURITY, 60, threading.Lock(), [group], None)

    assert not run()
    assert not run()
    assert len(semgrep.scans) == 1
    (runner.ROOT / ".semgrepignore").write_text("")
    assert not run()
    assert len(semgrep.scans) == 2
    assert semgrep.excluded() == []


def test_a_docs_change_keeps_a_file_with_content_in_the_scan(
    runner: ModuleType, semgrep: Semgrep
) -> None:
    (runner.ROOT / "__init__.py").write_text("")
    semgrep.sources = {**SOURCES, "__init__.py": ""}
    assert not semgrep.run(runner)
    (runner.ROOT / "README.md").write_text("Notes\n")
    assert not semgrep.run(runner)
    assert len(semgrep.scans) == 2
    assert sorted(semgrep.excluded()) == [
        "--exclude=/__init__.py",
        "--exclude=/b.py",
        "--exclude=/c.py",
    ]


def test_freshness_of_a_workspace_member_runs_again_when_the_workspace_lockfile_changes(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    tree = Freshness(runner, monkeypatch)
    member = runner.ROOT / "member"
    member.mkdir()
    (member / "pyproject.toml").write_text("[project]\nname = 'member'\n")
    assert not tree.run(runner, "member")
    (runner.ROOT / "uv.lock").write_text("version = 2\n")
    assert not tree.run(runner, "member")
    assert tree.runs == 2


@pytest.mark.parametrize(
    "option", ["--baseline-commit=main", "--pro", "--project-root=sub"]
)
def test_a_scan_whose_result_reads_more_than_the_named_inputs_is_not_cached(
    tmp_path: Path, option: str
) -> None:
    import gate_cache

    with pytest.raises(ValueError, match="cannot name"):
        gate_cache.rule_material([option, "--json"], tmp_path, "1.187.0")


def test_a_skip_belongs_to_the_gate_run_that_decided_it(
    runner: ModuleType, semgrep: Semgrep
) -> None:
    import gate_cache

    assert not semgrep.run(runner)
    (runner.ROOT / "coverage/semgrep.json").unlink()
    group: Group = {"path": ".", "checks": [SECURITY]}
    decided: list[bool] = []

    def decide() -> None:
        command = gate_cache.cached_command(
            runner.ROOT,
            (group, SECURITY),
            list(semgrep.scans[0]),
            (runner.ROOT, None),
            False,
            0.0,
        )
        decided.append(command is None)

    other = threading.Thread(target=decide)
    other.start()
    other.join()
    assert decided == [True]
    assert not gate_cache.skipped()


def test_a_run_with_a_time_out_that_names_no_file_records_nothing(
    runner: ModuleType, semgrep: Semgrep
) -> None:
    semgrep.unnamed = True
    assert semgrep.run(runner)
    semgrep.unnamed = False
    assert not semgrep.run(runner)
    assert semgrep.excluded() == []


@pytest.mark.parametrize("fault", ["refused log", "non-zero exit"])
def test_a_run_that_failed_with_a_clean_report_for_another_reason_records_nothing(
    runner: ModuleType, semgrep: Semgrep, fault: str
) -> None:
    if fault == "refused log":
        semgrep.log = "Scan Status\nScan Summary\nsemgrep-core rule validation failed\n"
    else:
        semgrep.code = 2
    assert semgrep.run(runner)
    semgrep.log, semgrep.code = "Scan Status\nScan Summary\n", 0
    assert not semgrep.run(runner)
    assert semgrep.excluded() == []


def past_the_exclude_limit(
    runner: ModuleType, semgrep: Semgrep, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Forty more sources that pass in a first scan and forty notes that it does not scan, then a byte limit that the excludes and an include for each note pass, but a short include list does not."""
    import gate_cache

    more = {f"d{number:02}.py": f"D = {number:02}\n" for number in range(40)}
    notes = {f"n{number:02}.md": "Note\n" for number in range(40)}
    for name, text in (more | notes).items():
        (runner.ROOT / name).write_text(text)
    semgrep.sources = {**SOURCES, **more}
    assert not semgrep.run(runner)
    monkeypatch.setattr(gate_cache, "MAX_EXCLUDE_BYTES", 300)


def scans_every_file_after_an_edit(runner: ModuleType, semgrep: Semgrep) -> None:
    (runner.ROOT / "a.py").write_text("A = 2\n")
    assert not semgrep.run(runner)
    assert not any(part.startswith("--include") for part in semgrep.scans[-1])
    assert semgrep.excluded() == []


def test_past_the_exclude_limit_the_scan_names_only_files_not_yet_passed(
    runner: ModuleType,
    semgrep: Semgrep,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    past_the_exclude_limit(runner, semgrep, monkeypatch)
    (runner.ROOT / "a.py").write_text("A = 2\n")
    (runner.ROOT / "x[1].py").write_text("X = 1\n")
    assert not semgrep.run(runner)
    included = [part for part in semgrep.scans[-1] if part.startswith("--include")]
    assert sorted(included) == [
        "--include=/a.py",
        "--include=/b.py",
        "--include=/x\\[1\\].py",
    ]
    assert semgrep.excluded() == []
    printed = capsys.readouterr().out
    assert "Semgrep cache: 41 of 88 listed files passed before" in printed
    assert "44 more were offered before and not scanned" in printed
    assert "this scan names only the other 3" in printed
    assert not semgrep.run(runner)
    assert len(semgrep.scans) == 2


def test_past_the_exclude_limit_a_changed_ignore_file_scans_every_file(
    runner: ModuleType, semgrep: Semgrep, monkeypatch: pytest.MonkeyPatch
) -> None:
    past_the_exclude_limit(runner, semgrep, monkeypatch)
    (runner.ROOT / ".semgrepignore").write_text("n00.md\n")
    scans_every_file_after_an_edit(runner, semgrep)


def test_past_the_exclude_limit_a_listed_name_that_is_no_file_scans_every_file(
    runner: ModuleType, semgrep: Semgrep, monkeypatch: pytest.MonkeyPatch
) -> None:
    import subprocess

    past_the_exclude_limit(runner, semgrep, monkeypatch)
    (runner.ROOT / "gone.py").write_text("G = 1\n")
    subprocess.run(["git", "add", "gone.py"], cwd=runner.ROOT, check=True)
    (runner.ROOT / "gone.py").unlink()
    scans_every_file_after_an_edit(runner, semgrep)


@pytest.mark.parametrize("option", ["--include=*.py", "--no-git-ignore"])
def test_past_the_exclude_limit_a_scan_with_its_own_include_or_unlisted_reach_scans_every_file(
    runner: ModuleType, semgrep: Semgrep, monkeypatch: pytest.MonkeyPatch, option: str
) -> None:
    gate: Gate = {**SECURITY, "command": [*SCAN[:2], option, *SCAN[2:]]}
    group: Group = {"path": ".", "checks": [gate]}

    def run() -> bool:
        return runner.run_gate(group, gate, 60, threading.Lock(), [group], None)

    import gate_cache

    more = {f"d{number:02}.py": f"D = {number:02}\n" for number in range(40)}
    for name, text in more.items():
        (runner.ROOT / name).write_text(text)
    semgrep.sources = {**SOURCES, **more}
    assert not run()
    monkeypatch.setattr(gate_cache, "MAX_EXCLUDE_BYTES", 300)
    (runner.ROOT / "a.py").write_text("A = 2\n")
    assert not run()
    included = [part for part in semgrep.scans[-1] if part.startswith("--include")]
    assert included == [option][: option.startswith("--include")]
    assert semgrep.excluded() == []


def test_a_kept_store_folder_holds_one_folder_per_repository(
    runner: ModuleType,
    semgrep: Semgrep,
    monkeypatch: pytest.MonkeyPatch,
    tmp_path_factory: pytest.TempPathFactory,
) -> None:
    import subprocess

    import gate_cache

    kept = tmp_path_factory.mktemp("kept")
    monkeypatch.setenv("HARD_ENG_GATE_STORE", str(kept))

    def origin(root: Path, url: str) -> None:
        subprocess.run(["git", "remote", "remove", "origin"], cwd=root, check=False)
        subprocess.run(["git", "remote", "add", "origin", url], cwd=root, check=True)

    origin(runner.ROOT, "https://github.com/owner/project.git")
    assert not semgrep.run(runner)
    assert not store(runner.ROOT).exists()
    assert gate_cache.store(runner.ROOT).parent.parent == kept
    assert not semgrep.run(runner)
    assert len(semgrep.scans) == 1
    other = tmp_path_factory.mktemp("other")
    subprocess.run(["git", "init", "-q", str(other)], check=True)
    origin(other, "https://x-access-token:secret@github.com/owner/project.git/")
    assert gate_cache.store(other) == gate_cache.store(runner.ROOT)
    origin(other, "https://github.com/owner/other.git")
    assert gate_cache.store(other).parent.parent == kept
    assert gate_cache.store(other) != gate_cache.store(runner.ROOT)
    subprocess.run(["git", "remote", "remove", "origin"], cwd=other, check=True)
    assert gate_cache.store(other) == store(other)


def test_one_pack_served_as_yaml_or_as_json_gives_one_key(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import gate_cache

    rule = {"id": "no-eval", "languages": ["python"], "pattern": "eval(...)"}
    bodies = [
        b"rules:\n- id: no-eval\n  languages:\n  - python\n  pattern: eval(...)\n",
        json.dumps({"rules": [rule], "missed": 923}).encode(),
        json.dumps({"rules": [{**rule, "pattern": "exec(...)"}]}).encode(),
    ]
    keys = []
    for body in bodies:

        def served(_name: str, _version: str, body: bytes = body) -> bytes:
            return body

        monkeypatch.setattr(gate_cache, "registry_pack", served)
        keys.append(gate_cache.rule_material(["--config", "p/secrets"], tmp_path, "1"))
    assert keys[0] == keys[1] != keys[2]


@pytest.mark.parametrize("change", ["ignore file", "included ignore file"])
def test_a_changed_ignore_file_in_the_package_scans_every_file(
    runner: ModuleType, semgrep: Semgrep, change: str
) -> None:
    (runner.ROOT / ".semgrepignore").write_text(":include more-ignores\n")
    (runner.ROOT / "more-ignores").write_text("")
    assert not semgrep.run(runner)
    if change == "ignore file":
        (runner.ROOT / ".semgrepignore").write_text(":include more-ignores\nb.py\n")
    else:
        (runner.ROOT / "more-ignores").write_text("b.py\n")
    (runner.ROOT / "a.py").write_text("A = 2\n")
    assert not semgrep.run(runner)
    assert len(semgrep.scans) == 2
    assert semgrep.excluded() == []


def test_a_time_out_retry_after_an_include_cut_names_only_the_late_file(
    runner: ModuleType, semgrep: Semgrep, monkeypatch: pytest.MonkeyPatch
) -> None:
    past_the_exclude_limit(runner, semgrep, monkeypatch)
    (runner.ROOT / "a.py").write_text("A = 2\n")
    (runner.ROOT / "e.py").write_text("E = 1\n")
    semgrep.sources = {**semgrep.sources, "e.py": "E = 1\n"}
    semgrep.late = {"a.py"}
    semgrep.run(runner)
    first, retry = semgrep.scans[1:3]
    assert "--include=/e.py" in first
    assert [part for part in retry if part.startswith("--include")] == [
        "--include=/a.py"
    ]


def scans_in_two_runs(runner: ModuleType, semgrep: Semgrep, command: list[str]) -> int:
    gate: Gate = {**SECURITY, "command": command}
    group: Group = {"path": ".", "checks": [gate]}
    for _ in range(2):
        assert not runner.run_gate(group, gate, 60, threading.Lock(), [group], None)
    return len(semgrep.scans)


@pytest.mark.parametrize(
    "command",
    [
        [*SCAN[:2], "--no-git-ignore", *SCAN[2:]],
        [SCAN[0], "--no-git-ignore", *SCAN[2:]],
        [*SCAN[:-1], "../outside"],
    ],
    ids=["ignored-files", "no-scan-word-ignored-files", "outside-target"],
)
def test_a_scan_that_reads_files_git_does_not_list_is_never_skipped(
    runner: ModuleType, semgrep: Semgrep, command: list[str]
) -> None:
    assert scans_in_two_runs(runner, semgrep, command) == 2


def test_a_scan_with_no_scan_word_that_reads_only_listed_files_reuses_its_pass(
    runner: ModuleType, semgrep: Semgrep
) -> None:
    assert scans_in_two_runs(runner, semgrep, [SCAN[0], *SCAN[2:]]) == 1


def test_a_config_given_with_its_short_flag_is_a_rule_source_not_a_target(
    runner: ModuleType, semgrep: Semgrep
) -> None:
    command = [part if part != "--config" else "-f" for part in SCAN]
    assert scans_in_two_runs(runner, semgrep, command) == 1


def test_past_the_exclude_limit_the_include_list_counts_bytes_not_characters(
    runner: ModuleType, semgrep: Semgrep, monkeypatch: pytest.MonkeyPatch
) -> None:
    past_the_exclude_limit(runner, semgrep, monkeypatch)
    folder = runner.ROOT / ("é" * 100) / ("é" * 100)
    folder.mkdir(parents=True)
    (folder / "e.py").write_text("E = 1\n")
    (runner.ROOT / "a.py").write_text("A = 2\n")
    assert not semgrep.run(runner)
    assert not any(part.startswith("--include") for part in semgrep.scans[-1])


def test_the_exclude_list_limit_counts_bytes_not_characters(
    runner: ModuleType, semgrep: Semgrep, monkeypatch: pytest.MonkeyPatch
) -> None:
    import gate_cache

    wide = {f"{'é' * 60}{number}.py": f"W = {number}\n" for number in range(3)}
    for name, text in wide.items():
        (runner.ROOT / name).write_text(text)
    semgrep.sources = {**SOURCES, **wide}
    assert not semgrep.run(runner)
    (runner.ROOT / "a.py").write_text("A = 2\n")
    assert not semgrep.run(runner)
    excludes = [part for part in semgrep.scans[-1] if part.startswith("--exclude=/")]
    characters = sum(len(part) + 1 for part in excludes)
    assert characters < sum(len(part.encode()) + 1 for part in excludes)
    monkeypatch.setattr(gate_cache, "MAX_EXCLUDE_BYTES", characters)
    (runner.ROOT / "a.py").write_text("A = 3\n")
    assert not semgrep.run(runner)
    last = [part for part in semgrep.scans[-1] if part.startswith("--exclude=/")]
    assert sum(len(part.encode()) + 1 for part in last) <= characters


def test_an_include_line_in_a_git_ignore_file_is_a_pattern_not_a_named_file(
    runner: ModuleType, semgrep: Semgrep
) -> None:
    (runner.ROOT / ".gitignore").write_text(":include notes\n")
    (runner.ROOT / "notes").write_text("one\n")
    semgrep.sources = {**SOURCES, "notes": "one\n"}
    assert not semgrep.run(runner)
    (runner.ROOT / "notes").write_text("two\n")
    semgrep.sources = {**SOURCES, "notes": "two\n"}
    (runner.ROOT / "a.py").write_text("A = 2\n")
    assert not semgrep.run(runner)
    assert semgrep.excluded() == ["--exclude=/c.py"]
