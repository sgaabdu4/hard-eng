"""A direct scanner gate is judged and recorded from the tool's own report (#1332)."""

import json
import os
import re
import sys
import threading
from collections import Counter
from pathlib import Path
from types import ModuleType
from typing import cast, override

import debt
import pytest
import update
from conftest import commit, git
from debt import Record
from gate_config import DEBT_FILE, SOURCE_FILE, Gate, Group
from gate_schedule import reads_coverage
from project_setup import adapt_boundaries, strict_scanner_flags
from test_basic_mode import no_provisioning
from test_debt_schedule import made_up_release
from test_debt_update import answers
from test_updates import select_release
from update_runner import UPDATE_BRANCH

FIXTURES = Path(__file__).parent / "fixtures"
DEAD_CODE = "dead-code-duplicates"
REPORT = "coverage/fallow-lint-boundaries.json"
BOUNDARIES: Gate = {
    "name": "lint:boundaries",
    "command": [
        *("fallow", "--only", "dead-code,health", "--max-file-size", "0"),
        *("--fail-on-issues", "--format", "json", "--output-file", REPORT),
    ],
    "report": {"type": "fallow", "path": REPORT},
}
TOOL = """#!{python}
import pathlib, sys
fixture = pathlib.Path({fixture!r})
arguments = sys.argv[1:]
if arguments[:1] in (["config"], ["list"]):
    print({config!r} if arguments[0] == "config" else '{{"files": []}}')
    sys.exit(0)
if "--output-file" in arguments:
    target = pathlib.Path(arguments[arguments.index("--output-file") + 1])
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(fixture.with_suffix(".json").read_text())
    print(fixture.with_suffix(".txt").read_text())
else:
    print(fixture.with_suffix(".json").read_text())
sys.exit({code})
"""


CONFIGS = {
    "fallow": "{}",
    "dart-decimate": json.dumps(
        {
            "config": {
                "boundaries": [{"from": "lib/domain", "disallow": "lib/ui"}],
                "health": {"max_crap": 30},
            }
        }
    ),
}


def fake_tool(
    root: Path, monkeypatch: pytest.MonkeyPatch, name: str, fixture: Path, code: int
) -> None:
    """The tool answers its config read, then prints the text and report of one real scan."""
    tool = root / "bin" / name
    tool.parent.mkdir(exist_ok=True)
    tool.write_text(
        TOOL.format(
            python=sys.executable, fixture=str(fixture), code=code, config=CONFIGS[name]
        )
    )
    tool.chmod(0o755)
    monkeypatch.setenv("PATH", f"{tool.parent}{os.pathsep}{os.environ['PATH']}")


def over_limit(report: Path, folder: Path) -> Path:
    """The clean scan with one function above Fallow's cyclomatic limit."""
    data = json.loads(report.with_suffix(".json").read_text())
    summary = data["health"]["summary"]
    finding = {"path": "src/index.ts", "name": "total", "line": 1, "cyclomatic": 21}
    data["health"]["findings"] = [{**finding, "exceeded": "cyclomatic"}]
    summary["functions_above_threshold"] = 1
    summary["severity_high_count"] = 1
    changed = folder / "over-limit"
    changed.with_suffix(".json").write_text(json.dumps(data))
    changed.with_suffix(".txt").write_text(report.with_suffix(".txt").read_text())
    return changed


SCRIPTED: Gate = {
    "name": "lint:boundaries",
    "command": ["bun", "run", "lint:boundaries"],
    "report": {"type": "fallow", "path": REPORT},
}


@pytest.mark.parametrize("gate", [BOUNDARIES, SCRIPTED], ids=["direct", "script"])
def test_a_clean_boundary_scan_passes_and_the_same_scan_over_a_limit_fails(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, gate: Gate
) -> None:
    """Fallow writes no clone section when the command, or the package script it runs, selects no clone analysis; a clean scan still passes, and a finding at the same limits fails (#1332)."""
    scripts = {"lint:boundaries": " ".join(BOUNDARIES["command"])}
    (tmp_path / "package.json").write_text(json.dumps({"scripts": scripts}))
    (tmp_path / "bun.lock").touch()
    group: Group = {"path": ".", "checks": [gate]}
    clean = FIXTURES / "fallow/combined-clean"
    fake_tool(tmp_path, monkeypatch, "fallow", clean, 0)
    assert runner.run_gate(group, gate, 30, threading.Lock()) is False
    (tmp_path / "bin/fallow").unlink()
    fake_tool(tmp_path, monkeypatch, "fallow", over_limit(clean, tmp_path), 1)
    runner.RECORDING.set()
    try:
        assert runner.run_gate(group, gate, 30, threading.Lock()) is True
    finally:
        runner.RECORDING.clear()
    found = debt.fingerprints(tmp_path, group, gate, "")
    assert found == Counter(
        {"src/index.ts:N complexity total (exceeded cyclomatic; cyclomatic N)": 1}
    )


def text_count(text: str) -> int:
    """The findings Fallow's own text counts, one heading each."""
    return sum(int(n) for n in re.findall(r"(?m)^● .*\((\d+)\)$", text))


@pytest.mark.parametrize(
    ("scan", "files", "finding"),
    [
        (
            "combined-no-install",
            {"package.json": '{"dependencies": {"photos": "1.0.0"}}'},
            "package.json:N unused_dependencies photos",
        ),
        (
            "combined-sdk-binary",
            {"package.json": "{}", "pubspec.yaml": "name: app\n"},
            "package.json:N unlisted_binaries dart",
        ),
    ],
)
def test_the_record_keeps_every_finding_fallow_counts_in_its_text(
    tmp_path: Path, scan: str, files: dict[str, str], finding: str
) -> None:
    """A note about a missing install or a command from a required SDK no longer hides the scan's findings (#1332)."""
    git(tmp_path, "init", "-q")
    (tmp_path / "hard-eng.gates.json").write_text("{}")
    for name, text in files.items():
        (tmp_path / name).write_text(text)
    git(tmp_path, "add", ".")
    fixture = FIXTURES / "fallow" / scan
    report = tmp_path / REPORT
    report.parent.mkdir()
    report.write_text(fixture.with_suffix(".json").read_text())
    found = debt.placed_findings("fallow", report, tmp_path)
    kept = {line for line in found if line != debt.UNREADABLE}
    kept = {line for line in kept if "analysis-note" not in line}
    assert kept == {finding}
    assert len(kept) == text_count(fixture.with_suffix(".txt").read_text()) == 1


def test_the_dart_boundary_gate_records_the_violation_by_rule_and_both_files(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """The generated gate keeps its boundary check and records the rule, the importing file and the file it must not import (#1332)."""
    group: Group = {"path": ".", "language": "dart", "checks": []}
    adapt_boundaries(group)
    (gate,) = group["checks"]
    assert "--boundary-violations" in gate["command"]
    for name in ("lib/domain/use.dart", "lib/ui/page.dart"):
        (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / name).write_text("void main() {}\n")
    violation = FIXTURES / "dart-decimate/boundary-violation"
    fake_tool(tmp_path, monkeypatch, "dart-decimate", violation, 1)
    runner.RECORDING.set()
    try:
        assert runner.run_gate(group, gate, 30, threading.Lock()) is True
    finally:
        runner.RECORDING.clear()
    assert debt.fingerprints(tmp_path, group, gate, "") == Counter(
        {
            "lib/domain/use.dart:N dart-decimate/boundary-violation "
            "lib/domain/use.dart must not depend on lib/ui/page.dart": 1
        }
    )
    assert not reads_coverage(gate), "a boundary scan reads no coverage"
    assert reads_coverage({**BOUNDARIES, "role": "boundaries"})


@pytest.mark.parametrize(
    ("launcher", "only", "output"),
    [
        ([], "dupes,health", []),
        ([], "dead-code,health", []),
        (
            [],
            "dead-code,health",
            ["--output-file", "coverage/--only=dead-code,dupes,lint.json"],
        ),
        (["uv", "run", "--no-sync"], "dupes,health", []),
    ],
)
def test_only_an_extra_scan_may_leave_out_an_analysis(
    tmp_path: Path, launcher: list[str], only: str, output: list[str]
) -> None:
    """A package's required dead-code scan must run dead code and clones, whatever its `--only`, launcher or file names say, and its report must hold both; an extra scan is judged on what its command selects (#1332)."""
    from fallow_report import not_run
    from fallow_settings import checked_fallow
    from tool_setup import require_role_tool

    command = [*launcher, "fallow", *output, "--only", only, "--fail-on-issues"]
    required: Gate = {"name": "scan", "role": DEAD_CODE, "command": command}
    with pytest.raises(ValueError, match="dead-code and dupes analyses"):
        require_role_tool("javascript", required, command)
    report = tmp_path / REPORT
    report.parent.mkdir()
    clean = json.loads((FIXTURES / "fallow/combined-clean.json").read_text())
    clean["dupes"] = not_run("dupes")
    analyses = {"dead-code": "check", "dupes": "dupes"}
    for analysis in analyses.keys() - set(only.split(",")):
        del clean[analyses[analysis]]
    report.write_text(json.dumps(clean))
    with pytest.raises(ValueError, match="incomplete"):
        checked_fallow(report, tmp_path, required, command)
    extra: Gate = {**required, "role": "lint"}
    assert checked_fallow(report, tmp_path, extra, command) == 0


OLD_FALLOW: Gate = {
    "name": "lint:boundaries",
    "command": [
        *("fallow", "--only", "dead-code,health", "--max-file-size", "0"),
        "--fail-on-issues",
    ],
}


def test_a_scan_that_selects_dead_code_needs_an_entry_point_count(
    tmp_path: Path,
) -> None:
    """A selected dead-code analysis with no entry-point count proves no scope (#1332)."""
    from fallow_settings import checked_fallow

    report = tmp_path / REPORT
    report.parent.mkdir()
    clean = json.loads((FIXTURES / "fallow/combined-clean.json").read_text())
    clean["check"]["entry_points"]["total"] = None
    report.write_text(json.dumps(clean))
    with pytest.raises(ValueError, match="valid analysis scope"):
        checked_fallow(report, tmp_path, BOUNDARIES, BOUNDARIES["command"])


OLD_DART: Gate = {
    "name": "lint:boundaries",
    "role": "boundaries",
    "parallel": True,
    "command": ["dart-decimate", "check", ".", "--boundary-violations", "--strict"],
}


def record_after_update(
    runner: ModuleType,
    root: Path,
    monkeypatch: pytest.MonkeyPatch,
    old: Gate,
    new: list[Gate],
    before: Record,
) -> Record:
    """The record of an installed project after an update changes its shared gate `old` to `new`; the update PR check accepts it."""
    gates = root / "hard-eng.gates.json"
    gates.write_text(json.dumps({"packages": [], "shared": [old]}))
    git(root, "config", "user.name", "Fixture")
    git(root, "config", "user.email", "fixture@example.invalid")
    (root / ".hooks").mkdir()
    (root / SOURCE_FILE).write_text(json.dumps({"revision": "a" * 40}))
    (root / ".hooks/tool_setup.py").write_text("TOOL_VERSIONS: dict[str, str] = {}\n")
    (root / DEBT_FILE).write_text(before.text())
    base = commit(root, "an older release recorded the scan text")
    git(root, "branch", "-f", "main", "HEAD")
    git(root, "switch", "-qc", UPDATE_BRANCH)
    (root / SOURCE_FILE).write_text(json.dumps({"revision": "b" * 40}))
    gates.write_text(json.dumps({"packages": [], "shared": new}))
    (root / DEBT_FILE).write_text(Record(before.gates, {}, None, "main").text())
    commit(root, "Update Hard Eng to b")
    made_up_release(monkeypatch, frozenset({"hard-eng.gates.json"}))
    monkeypatch.setattr(update, "verified_revision", answers(True))
    monkeypatch.setattr(runner, "provision_tools", no_provisioning)
    assert runner.adopt(update=True) == 0
    record = debt.load_record(root)
    assert record is not None
    git(root, "add", "--", DEBT_FILE)
    git(root, "commit", "-q", "--amend", "--no-edit", "--only", "--", DEBT_FILE)
    with monkeypatch.context() as judge:
        judge.setenv("GITHUB_ACTIONS", "true")
        assert runner.adopt(judged=base) == 0
    return record


@pytest.mark.parametrize(
    ("old", "tool", "raw", "found"),
    [
        (
            OLD_FALLOW,
            "fallow",
            {"N.Ns WARN Cache format upgraded, rebuilding": 1, "Failed: health": 1},
            "src/index.ts:N complexity total (exceeded cyclomatic; cyclomatic N)",
        ),
        (
            OLD_DART,
            "dart-decimate",
            {"Dart Decimate check: FAIL": 1, "Files: N | Edges: N | Findings: N": 1},
            (
                "lib/domain/use.dart:N dart-decimate/boundary-violation "
                "lib/domain/use.dart must not depend on lib/ui/page.dart"
            ),
        ),
    ],
)
def test_an_update_moves_a_raw_line_record_to_the_report_lines_and_ci_accepts_it(
    runner: ModuleType,
    tmp_path: Path,
    tmp_path_factory: pytest.TempPathFactory,
    monkeypatch: pytest.MonkeyPatch,
    old: Gate,
    tool: str,
    raw: dict[str, int],
    found: str,
) -> None:
    """An installed project's record from the scan text is replaced by the findings of the report when the update gives the gate its report, and the update PR check passes (#1332)."""
    tools = tmp_path_factory.mktemp("tools")
    scan = FIXTURES / "dart-decimate/boundary-violation"
    if tool == "fallow":
        scan = over_limit(FIXTURES / "fallow/combined-clean", tools)
    fake_tool(tools, monkeypatch, tool, scan, 1)
    for name in ("lib/domain/use.dart", "lib/ui/page.dart"):
        (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / name).write_text("void main() {}\n")
    key = "./lint:boundaries"
    before = Record({key: Counter(raw)}, {})
    language = "dart" if tool == "dart-decimate" else "javascript"
    updated: Group = {"path": ".", "language": language, "checks": [{**old}]}
    strict_scanner_flags(updated)
    adapt_boundaries(updated)
    record = record_after_update(
        runner, tmp_path, monkeypatch, old, updated["checks"], before
    )
    assert record.gates == {key: Counter({found: 1})}
    assert record.schedules == [(2, 0), (1, 0)]


def test_update_gives_a_shared_direct_fallow_gate_its_native_report(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    """The check runs the shared gates as a group of their own, so an update gives a direct Fallow gate there its report as it does in a package (#1332)."""
    source, target, _ = release
    path = target / "hard-eng.gates.json"
    config = json.loads(path.read_text())
    config["shared"].append({**OLD_FALLOW})
    path.write_text(json.dumps(config))
    commit(target, "shared Fallow gate")
    select_release(source, monkeypatch)
    update.update(target)
    shared = json.loads(path.read_text())["shared"]
    (gate,) = [gate for gate in shared if gate["name"] == "lint:boundaries"]
    assert gate.get("report") == BOUNDARIES["report"]
    assert gate["command"] == BOUNDARIES["command"]


class Asked(dict[str, object]):
    def __init__(self, gate: Gate) -> None:
        super().__init__(gate)
        self.asked: list[str] = []

    @override
    def get(self, key: str, default: object = None) -> object:
        self.asked.append(key)
        return super().get(key, default)


def named_gate(kind: str | None, role: str | None, command: list[str]) -> Gate:
    gate: Gate = {"name": "gate", "command": command}
    if kind:
        gate["report"] = {"type": kind, "path": "report.json"}
    if role:
        gate["role"] = role
    return gate


@pytest.mark.parametrize(
    ("kind", "role", "reads"),
    [
        ("fallow", "lint", True),
        ("fallow", None, True),
        ("dart-decimate", "boundaries", False),
        ("dart-decimate", "lint", True),
        ("dart-decimate", None, True),
        ("freshness", "freshness", False),
        (None, "boundaries", False),
        (None, None, False),
    ],
)
def test_a_gate_reads_coverage_from_its_report_and_asks_no_call_for_report_or_role(
    kind: str | None, role: str | None, reads: bool
) -> None:
    """The stop hook counts every call, so the report and the role come by membership and subscript (#1332)."""
    gate = Asked(named_gate(kind, role, []))
    assert reads_coverage(cast(Gate, gate)) is reads
    assert gate.asked == []


@pytest.mark.parametrize(
    ("role", "tool", "no_cache"),
    [
        ("freshness", "bun", True),
        ("freshness", "uv", False),
        ("lint", "bun", False),
        (None, "bun", False),
    ],
)
def test_the_freshness_run_of_bun_skips_the_cache_with_no_added_role_call(
    runner: ModuleType, role: str | None, tool: str, no_cache: bool
) -> None:
    """A prepared gate asks for its role four times without the cache flag, and it asks no more with it (#1386)."""
    gate = Asked(named_gate(None, role, [tool, "outdated"]))
    command = runner.prepare_command({"path": ".", "checks": []}, gate, 5)
    assert ("--no-cache" in command) is no_cache
    assert gate.asked.count("role") <= 4
