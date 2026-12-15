"""A required check that writes no report must name the tool of its role."""

import json
import re
import subprocess
from pathlib import Path

import gate_config
import pytest
import reports
import update
from conftest import SOURCE
from dart_boundaries import validate_dart_boundaries
from fallow_report import Report, validate_scanner_command
from gate_config import Gate, Group, JsonObject, JsonValue
from project_setup import strict_scanner_flags

from setup import configure_dart_scanner

TEMPLATES = SOURCE / ".agents/skills/he/templates"
SCRIPTS = {
    "lint": "biome ci . --error-on-warnings",
    "noop": "true",
    "test:coverage": "bun test --coverage",
    "test:performance": "bun test performance",
}


def template_group(root: Path, language: str) -> Group:
    template = json.loads((TEMPLATES / f"hard-eng.{language}.json").read_text())
    (group,) = template["packages"]
    folder = root / group["path"]
    folder.mkdir(exist_ok=True)
    (folder / "package.json").write_text(json.dumps({"scripts": SCRIPTS}))
    if language == "swift":
        group["performance_exception"] = "Fixture shell code with no workload."
    return group


def swap(group: Group, role: str, command: list[str]) -> Group:
    swapped = group.copy()
    swapped["checks"] = [gate.copy() for gate in group["checks"]]
    for gate in swapped["checks"]:
        if gate.get("role") == role:
            gate["command"] = command
    return swapped


@pytest.mark.parametrize(
    ("language", "role", "command", "tool"),
    [
        ("python", "format", ["true"], "ruff format"),
        ("python", "types", ["sh", "-c", "exit 0"], "pyrefly check"),
        ("python", "dead-code", ["echo", "ruffian", "check"], "vulture"),
        ("python", "dead-code", ["true"], "vulture"),
        ("python", "dead-code", ["skylos", "src", "--strict"], "vulture"),
        ("python", "dead-code", ["uvx", "skylos@latest", "src", "--json"], "vulture"),
        ("python", "dead-code", ["uvx", "skylos-lint@latest", "--strict"], "vulture"),
        ("python", "lint", ["uvx", "skylos@latest", "--strict"], "ruff check"),
        ("javascript", "format-lint", ["bun", "run", "noop"], "biome ci"),
        ("javascript", "types", ["biome", "lint"], "tsc"),
        ("dart", "types", ["dart", "--version"], "dart analyze"),
        ("swift", "format-lint", ["swift", "--version"], "swift format lint"),
    ],
)
def test_required_check_must_name_its_tool(
    tmp_path: Path, language: str, role: str, command: list[str], tool: str
) -> None:
    group = swap(template_group(tmp_path, language), role, command)
    with pytest.raises(ValueError) as refusal:
        gate_config.validate_group(tmp_path, group, set())
    message = str(refusal.value)
    assert f"the {role} check must run `{tool}`" in message
    assert " ".join(command) in message
    unowned: Group = {
        "path": ".",
        "checks": [gate for gate in group["checks"] if gate.get("role") == role],
    }
    assert gate_config.validate_group(tmp_path, unowned, set()) == 1


def test_a_shared_scan_must_name_its_tool() -> None:
    config = gate_config.parse_config((SOURCE / "hard-eng.gates.json").read_text())
    gate_config.validate_required_checks(SOURCE, config)
    for gate in config["shared"]:
        if gate["role"] == "workflows":
            gate["command"] = ["true"]
    with pytest.raises(ValueError, match="the workflows check must run `actionlint`"):
        gate_config.validate_required_checks(SOURCE, config)


@pytest.mark.parametrize(
    ("language", "role", "command"),
    [
        ("python", "lint", ["uvx", "ruff@latest", "check", "."]),
        ("python", "format", ["uvx", "ruff@0.14.0", "format", "--check", "."]),
        (
            "python",
            "dead-code",
            [
                "bash",
                "-c",
                "shopt -s globstar; exec uvx skylos@latest src/**/*.py --strict",
            ],
        ),
        ("javascript", "format-lint", ["bun", "run", "lint"]),
        ("javascript", "types", ["bunx", "tsc", "--noEmit"]),
        ("dart", "types", ["fvm", "dart", "analyze", "--fatal-infos", "."]),
    ],
)
def test_wrapped_tool_commands_load(
    tmp_path: Path, language: str, role: str, command: list[str]
) -> None:
    group = swap(template_group(tmp_path, language), role, command)
    assert gate_config.validate_group(tmp_path, group, set()) == len(group["checks"])


@pytest.mark.parametrize("language", ["python", "javascript", "dart", "swift"])
def test_shipped_templates_name_their_tools(tmp_path: Path, language: str) -> None:
    group = template_group(tmp_path, language)
    assert gate_config.validate_group(tmp_path, group, set()) == len(group["checks"])


def test_this_repository_gates_name_their_tools() -> None:
    assert gate_config.load_groups(SOURCE)


def test_fixture_gh_ignores_the_developers_sign_in(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.delenv("GH_TOKEN", raising=False)
    monkeypatch.delenv("GITHUB_TOKEN", raising=False)
    # A failed assert on the value itself would print a real token.
    signed_in = bool(update.github_token())
    assert not signed_in


def javascript_group() -> Group:
    template = json.loads((TEMPLATES / "hard-eng.javascript.json").read_text())
    typing = next(
        gate["command"]
        for gate in template["packages"][0]["checks"]
        if gate["role"] == "typing-style"
    )
    return {
        "path": ".",
        "language": "javascript",
        "sources": ["src"],
        "checks": [
            {"name": "types", "role": "types", "command": ["tsc"]},
            {"name": "typing", "role": "typing-style", "command": typing},
            {"name": "format", "role": "format-lint", "command": ["biome", "ci"]},
            {"name": "focused", "role": "focused-tests", "command": ["biome", "lint"]},
            {"name": "tests", "role": "tests", "command": ["node", "test.js"]},
            {
                "name": "dead-code",
                "role": "dead-code-duplicates",
                "command": ["fallow", "--fail-on-issues"],
            },
            {
                "name": "performance",
                "role": "performance",
                "command": ["node", "test.js"],
                "report": {
                    "type": "performance-junit",
                    "path": "coverage/performance.xml",
                },
            },
        ],
    }


def test_gate_validation_rejects_javascript_package_manager_drift(
    tmp_path: Path,
) -> None:
    """HE-PERFORMANCE-SUITE: a package needs a performance suite or a reviewed exception."""
    (tmp_path / "package.json").write_text('{"packageManager":"bun@1.3.0"}')
    (tmp_path / "bun.lock").touch()
    group = javascript_group()
    assert gate_config.validate_group(tmp_path, group, set()) == 7
    performance = group["checks"].pop()
    with pytest.raises(ValueError, match="mandatory performance"):
        gate_config.validate_group(tmp_path, group, set())
    group["performance_exception"] = "Reviewed fixture: no product workload."
    assert gate_config.validate_group(tmp_path, group, set()) == 6
    group["checks"].append(performance)
    performance["parallel"] = True
    with pytest.raises(ValueError, match="serially"):
        gate_config.validate_group(tmp_path, group, set())
    performance["parallel"] = False
    report = performance.pop("report")
    with pytest.raises(ValueError, match="supported native report"):
        gate_config.validate_group(tmp_path, group, set())
    performance["report"] = report
    (tmp_path / "package-lock.json").touch()
    with pytest.raises(ValueError, match="Bun is required"):
        gate_config.validate_group(tmp_path, group, set())
    (tmp_path / "package-lock.json").unlink()
    group["checks"][0]["command"] = ["npm", "run", "typecheck"]
    with pytest.raises(ValueError, match="must use Bun"):
        gate_config.validate_group(tmp_path, group, set())
    (tmp_path / "package.json").write_text(
        json.dumps(
            {
                "packageManager": "bun@1.3.0",
                "scripts": {"typecheck": "bun run unit", "unit": "npx c8 test"},
            }
        )
    )
    group["checks"][0]["command"] = ["bun", "run", "typecheck"]
    with pytest.raises(ValueError, match="must use Bun, not: npx"):
        gate_config.validate_group(tmp_path, group, set())


def test_a_react_package_without_its_react_gate_is_refused(tmp_path: Path) -> None:
    (tmp_path / "package.json").write_text(
        json.dumps({"packageManager": "bun@1.3.0", "dependencies": {"react": "19"}})
    )
    (tmp_path / "bun.lock").touch()
    group = javascript_group()
    shared = {"lockfiles", "vulnerabilities", "freshness", "security"}
    with pytest.raises(ValueError, match="missing mandatory checks: react;"):
        gate_config.validate_package_services(tmp_path, group, {}, {}, shared)
    group["checks"].append(
        {
            "name": "react-doctor",
            "role": "react",
            "command": [
                "react-doctor",
                "--blocking",
                "warning",
                "--no-respect-inline-disables",
                "--json-out",
                "coverage/react-doctor.json",
            ],
            "report": {"type": "react-doctor", "path": "coverage/react-doctor.json"},
        }
    )
    gate_config.validate_package_services(tmp_path, group, {}, {}, shared)


def test_the_shipped_format_gate_covers_each_installed_workflow() -> None:
    gates = json.loads((SOURCE / "hard-eng.gates.json").read_text())
    named = {check["name"]: check["command"] for check in gates["shared"]}
    installed = set(
        re.findall(
            r"\.github/(?:workflows/)?[\w-]+\.yml",
            (SOURCE / ".hooks/ci_setup.py").read_text(),
        )
    )
    assert ".github/workflows/hard-eng.yml" in installed
    assert ".github/hard-eng.yml" in installed
    for path in installed - {".github/workflows/hard-eng-bump.yml"}:
        assert path in named["shipped-format"], path


@pytest.mark.parametrize("reports_folder", [False, True])
def test_the_import_order_of_the_coverage_package_does_not_depend_on_the_reports_folder(
    tmp_path: Path, reports_folder: bool
) -> None:
    name = "tests/test_shard_coverage_minimum.py"
    for source in ("pyproject.toml", name):
        (tmp_path / source).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / source).write_text((SOURCE / source).read_text())
    if reports_folder:
        (tmp_path / "coverage").mkdir()
    gates = json.loads((SOURCE / "hard-eng.gates.json").read_text())
    (command,) = (
        check["command"]
        for group in gates["packages"]
        for check in group["checks"]
        if check["name"] == "lint"
    )
    result = subprocess.run(
        [*command[:3], "--select", "I001", name],
        cwd=tmp_path,
        capture_output=True,
        text=True,
        check=False,
    )
    assert result.returncode == 0, result.stdout


def clean_typescript_report(health: JsonObject | None) -> JsonObject:
    summary: JsonObject = {"files_analyzed": 4, "functions_analyzed": 3}
    summary |= {
        "max_cyclomatic_threshold": 20,
        "max_cognitive_threshold": 15,
        "max_unit_size_threshold": 60,
    }
    summary |= {"max_crap_threshold": 30.0, "functions_above_threshold": 0}
    summary |= {"severity_critical_count": 0, "severity_high_count": 0}
    summary |= {"severity_moderate_count": 0}
    clean: JsonObject = {"findings": [], "summary": summary}
    check: JsonObject = {"total_issues": 0, "summary": {"total_issues": 0}}
    check["entry_points"] = {"total": 1}
    stats: JsonObject = {"clone_groups": 0, "duplication_percentage": 0}
    groups: list[JsonValue] = []
    stats |= {"total_files": 1, "total_lines": 5, "total_tokens": 30}
    report: JsonObject = {"kind": "combined", "check": check}
    report["dupes"] = {"clone_groups": groups, "stats": stats}
    report["health"] = clean if health is None else {**clean, **health}
    kinds = ("rule-packs-not-configured", "coverage-auto-detected", "shallow-clone")
    kinds += ("change-coupling-skipped", "hotspots-skipped")
    notes: list[JsonValue] = [{"path": ".", "kind": kind} for kind in kinds]
    report["workspace_diagnostics"] = notes
    return report


def test_the_typescript_scanner_gate_fails_complex_and_crap_code(
    tmp_path: Path,
) -> None:
    """The TypeScript Fallow gate asks for health, so it fails the complexity and CRAP code that the Dart gate fails."""
    group = template_group(tmp_path, "javascript")
    (gate,) = [g for g in group["checks"] if g["role"] == "dead-code-duplicates"]
    command = gate["command"]
    assert command[command.index("--only") + 1] == "dead-code,dupes,health"

    old = ["fallow", "--only", "dead-code,dupes", "--fail-on-issues"]
    report: Report = {"type": "fallow", "path": "coverage/fallow.json"}
    with pytest.raises(ValueError, match="health"):
        validate_scanner_command(old, report)
    package: Group = {
        "path": ".",
        "checks": [{"name": "scan", "command": [*old], "report": report}],
    }
    strict_scanner_flags(package)
    assert package["checks"][0]["command"] == [*old[:2], "dead-code,dupes,health"] + [
        "--fail-on-issues"
    ]
    validate_scanner_command(package["checks"][0]["command"], report)

    path = tmp_path / "fallow.json"
    path.write_text(json.dumps(clean_typescript_report(None)))
    reports.validate_fallow(path)
    found: JsonObject = {"findings": [{"path": "a.ts", "exceeded": "crap"}]}
    off: JsonObject = {"summary": {"max_crap_threshold": 0}}
    for health in (found, off):
        path.write_text(json.dumps(clean_typescript_report(health)))
        with pytest.raises(ValueError, match="CRAP|complexity"):
            reports.validate_fallow(path)
    for key in (
        "max_cyclomatic_threshold",
        "max_cognitive_threshold",
        "max_crap_threshold",
        "max_unit_size_threshold",
    ):
        raised = clean_typescript_report(None)
        health = raised["health"]
        assert isinstance(health, dict)
        summary = health["summary"]
        assert isinstance(summary, dict)
        summary[key] = 1000.0
        path.write_text(json.dumps(raised))
        with pytest.raises(ValueError, match=rf"{key} is above"):
            reports.validate_fallow(path)
    skipped = ["fallow", "--skip", "health", "--fail-on-issues"]
    with pytest.raises(ValueError, match="health"):
        validate_scanner_command(skipped, report)


@pytest.mark.parametrize(
    "key",
    [
        "max_cyclomatic_threshold",
        "max_cognitive_threshold",
        "max_crap_threshold",
        "max_unit_size_threshold",
    ],
)
def test_a_fallow_audit_with_a_raised_health_limit_fails(
    tmp_path: Path, key: str
) -> None:
    """An audit gate is held to the same health limits as a health scan."""
    combined = clean_typescript_report(None)
    audit: JsonObject = {"kind": "audit", "command": "audit", "verdict": "pass"}
    audit |= {"dead_code": combined["check"], "duplication": combined["dupes"]}
    audit["complexity"] = combined["health"]
    path = tmp_path / "audit.json"
    path.write_text(json.dumps(audit))
    reports.validate_fallow(path)
    health = combined["health"]
    assert isinstance(health, dict)
    summary = health["summary"]
    assert isinstance(summary, dict)
    summary[key] = 1000
    path.write_text(json.dumps(audit))
    with pytest.raises(ValueError, match=rf"{key} is above"):
        reports.validate_fallow(path)


def test_a_dart_scanner_gate_needs_the_fallow_equal_settings(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Dart Decimate 0.0.76 fails a CRAP score equal to its limit, so 30 fails what Fallow's 30 fails."""
    for folder in ("domain", "ui"):
        (tmp_path / "lib" / folder).mkdir(parents=True)
        (tmp_path / "lib" / folder / "page.dart").write_text("void main() {}\n")
    boundaries: list[JsonValue] = [{"from": "lib/domain", "disallow": "lib/ui"}]
    command = ["dart-decimate", "check", ".", "--strict"]

    def check_with(health: JsonObject) -> None:
        config: JsonObject = {"boundaries": boundaries, "health": health}

        def native_config(*_args: object, **_kwargs: object) -> str:
            return json.dumps({"config": config})

        monkeypatch.setattr(subprocess, "check_output", native_config)
        validate_dart_boundaries(command, tmp_path, 5)

    refused: list[JsonObject] = [{}, {"max_crap": None}, {"max_crap": 31}]
    refused.append({"max_crap": 0})
    for health in refused:
        with pytest.raises(ValueError, match=r'"health": \{"max_crap": 30\}'):
            check_with(health)
    for limit in (30, 12):
        check_with({"max_crap": limit})

    changes: dict[str, str] = {}
    configure_dart_scanner(tmp_path, tmp_path, changes)
    written = json.loads(changes[".dart-decimaterc.json"])
    assert written["health"] == {"max_crap": 30}
    starter = SOURCE / ".agents/starters/flutter/.dart-decimaterc.json"
    assert json.loads(starter.read_text())["health"] == {"max_crap": 30}


@pytest.mark.parametrize(
    "command",
    [
        ["fallow", "dead-code", "--fail-on-issues"],
        ["fallow", "dupes", "--fail-on-issues"],
        ["fallow", "flags", "--fail-on-issues"],
        ["fallow", "security", "--fail-on-issues"],
        ["fallow", "similar-code", "--fail-on-issues"],
        ["fallow", "--fail-on-issues", "dead-code"],
        ["fallow", "--quiet", "dead-code", "--fail-on-issues"],
        ["bunx", "fallow@latest", "dead-code", "--fail-on-issues"],
    ],
)
def test_a_fallow_subcommand_without_health_fails(command: list[str]) -> None:
    """HE-NO-SWITCH-OFF: a Fallow analysis subcommand other than health or audit skips the complexity analysis, like `--only dead-code`."""
    report: Report = {"type": "fallow", "path": "coverage/fallow.json"}
    with pytest.raises(
        ValueError, match=r"Fallow scans must check health[\s\S]*delete this gate"
    ):
        validate_scanner_command(command, report)
    for passing in (
        ["fallow", "--fail-on-issues"],
        ["fallow", "health", "--fail-on-issues"],
        ["fallow", "--only", "dead-code,health", "--fail-on-issues"],
        ["fallow", "--quiet", "--fail-on-issues"],
    ):
        validate_scanner_command(passing, report)


BOUNDARIES = ["fallow", "--only", "dead-code,health", "--max-file-size", "0"]
OWN_REPORT = "coverage/own.json"


def test_a_direct_fallow_gate_without_a_report_gets_its_native_report() -> None:
    """Setup and update give a project's direct Fallow gate Fallow's own report, so its record holds findings (#1332)."""
    reported = [*BOUNDARIES, "--format", "json", "--output-file", OWN_REPORT]
    package: Group = {
        "path": ".",
        "checks": [
            {"name": "lint:boundaries", "command": [*BOUNDARIES, "--fail-on-issues"]},
            {
                "name": "scan",
                "command": [*reported, "--fail-on-issues"],
                "report": {"type": "fallow", "path": OWN_REPORT},
            },
            {"name": "script", "command": ["bun", "run", "lint"]},
        ],
    }
    kept = json.loads(json.dumps(package["checks"][1:]))
    strict_scanner_flags(package)
    gate = package["checks"][0]
    path = "coverage/fallow-lint-boundaries.json"
    assert gate["command"] == [
        *BOUNDARIES,
        "--fail-on-issues",
        *("--format", "json", "--output-file", path),
    ]
    assert gate["report"] == {"type": "fallow", "path": path}
    validate_scanner_command(gate["command"], gate["report"])
    assert package["checks"][1:] == kept
    strict_scanner_flags(package)
    assert package["checks"][0] == gate


NAMED = "coverage/fallow-own.json"


@pytest.mark.parametrize(
    ("options", "added", "path"),
    [
        (["-fcompact"], ["--format", "json", "--output-file", NAMED], NAMED),
        (["--format", "human"], ["--format", "json", "--output-file", NAMED], NAMED),
        (["--format=json"], ["--format=json", "--output-file", NAMED], NAMED),
        (
            ["--output-file", OWN_REPORT],
            ["--output-file", OWN_REPORT, "--format", "json"],
            OWN_REPORT,
        ),
        (
            ["-fcompact", f"--output-file={OWN_REPORT}"],
            [f"--output-file={OWN_REPORT}", "--format", "json"],
            OWN_REPORT,
        ),
    ],
)
def test_a_direct_fallow_gate_keeps_its_output_file_and_names_one_format(
    options: list[str], added: list[str], path: str
) -> None:
    """Fallow refuses a second format option, and a project may read the file its gate already writes (#1332)."""
    gate: Gate = {"name": "own", "command": [*BOUNDARIES, "--fail-on-issues", *options]}
    strict_scanner_flags({"path": ".", "checks": [gate]})
    assert gate["command"] == [*BOUNDARIES, "--fail-on-issues", *added]
    assert gate.get("report") == {"type": "fallow", "path": path}
    validate_scanner_command(gate["command"], gate["report"])


@pytest.mark.parametrize("analysis", ["dead-code", "dupes", "health", "audit"])
def test_a_fallow_subcommand_gate_keeps_its_command(analysis: str) -> None:
    """Only the combined scan writes the combined report that the gate reads; a subcommand's report has another form (#1332)."""
    gate: Gate = {"name": "scan", "command": ["fallow", analysis, "--fail-on-issues"]}
    strict_scanner_flags({"path": ".", "checks": [gate]})
    assert "report" not in gate
    assert "--output-file" not in gate["command"]


FOUND = "src/order.ts:12 total cyclomatic 31\n"


def scanned_boundaries(root: Path) -> tuple[Group, Gate]:
    """A direct Fallow gate after setup, whose scan found one function over a limit."""
    group: Group = {
        "path": ".",
        "checks": [{"name": "lint:boundaries", "command": [*BOUNDARIES]}],
    }
    strict_scanner_flags(group)
    gate = group["checks"][0]
    report = root / gate.get("report", {}).get("path", "coverage/fallow.json")
    report.parent.mkdir(parents=True, exist_ok=True)
    finding: JsonObject = {
        "path": "src/order.ts",
        "line": 12,
        "name": "total",
        "cyclomatic": 31,
    }
    health: JsonObject = {"findings": [finding]}
    report.write_text(json.dumps({"kind": "combined", "check": {}, "health": health}))
    return group, gate


def test_a_direct_fallow_gate_records_the_same_lines_when_only_its_log_lines_change(
    tmp_path: Path,
) -> None:
    """The update record and the update PR judge derive one record for one tree, whatever Fallow printed about its cache or Git history (#1332)."""
    from debt import fingerprints

    group, gate = scanned_boundaries(tmp_path)
    cache = "  0.03s  WARN Cache format upgraded, rebuilding\n"
    churn = "note: git churn analysis took 1.0s (cached for next run at same HEAD)\n"
    recorded = fingerprints(tmp_path, group, gate, cache + FOUND)
    assert recorded == fingerprints(tmp_path, group, gate, churn + FOUND)
    assert [line for line in recorded if "WARN" in line or "churn" in line] == []


def test_a_direct_fallow_gate_records_no_suppression_advice(tmp_path: Path) -> None:
    """Fallow's text says how to suppress a finding; recorded as debt, that advice put Fallow's suppression marker in the debt file, which HE-NO-SWITCH-OFF refuses (#1332)."""
    from comments import SECURITY_OFF
    from debt import fingerprints

    group, gate = scanned_boundaries(tmp_path)
    tool = "fallow"
    marker = f"{tool}-ignore-next-line"
    advice = f"To suppress: // {marker} complexity\n"
    recorded = fingerprints(tmp_path, group, gate, FOUND + advice)
    assert sum(recorded.values()) == 1
    assert [line for line in recorded if SECURITY_OFF.search(line)] == []


DART_SCAN = {
    "name": "dead-code-duplicates",
    "role": "dead-code-duplicates",
    "command": [
        *("dart-decimate", "check", ".", "--threshold", "0", "--strict"),
        *("--format", "json"),
    ],
    "report": {
        "type": "dart-decimate",
        "path": "coverage/dart-decimate.json",
        "stdout": True,
    },
}


def test_the_dart_boundary_gate_carries_its_native_report() -> None:
    """The boundary gate that setup adds records dart-decimate's findings, an older one gets the report on update, a project's own one stays, and a covered one is still removed (#1332)."""
    from project_setup import adapt_boundaries

    added: Group = {"path": ".", "language": "dart", "checks": []}
    adapt_boundaries(added)
    (gate,) = added["checks"]
    assert gate.get("report") == {
        "type": "dart-decimate",
        "path": "coverage/dart-decimate-lint-boundaries.json",
        "stdout": True,
    }
    assert gate["command"][-2:] == ["--format", "json"]
    validate_scanner_command(gate["command"], gate["report"])
    command = ["dart-decimate", "check", ".", "--boundary-violations", "--strict"]
    old: Gate = {
        "name": "lint:boundaries",
        "role": "boundaries",
        "parallel": True,
        "command": command,
    }
    own: Gate = {**old, "name": "architecture", "command": [*command]}
    older: Group = {"path": ".", "language": "dart", "checks": [{**old}, own]}
    strict_scanner_flags(older)
    adapt_boundaries(older)
    assert older["checks"] == [gate, {**old, "name": "architecture"}]
    for boundary in (gate, old):
        covered: Group = {
            "path": ".",
            "language": "dart",
            "checks": [DART_SCAN, {**boundary}],
        }
        adapt_boundaries(covered)
        assert covered["checks"] == [DART_SCAN]
