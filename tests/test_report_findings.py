"""A failed gate prints what its report found, and a run with no tests gets no hint."""

import json
import subprocess
from pathlib import Path

import fallow_settings
import pytest
import reports
from gate_config import Gate, JsonObject, JsonValue
from process_group import parallel_hint
from test_gate_tools import clean_typescript_report as clean_fallow_report
from test_reports import REPORTS

PARALLEL = ["uv", "run", "pytest", "-n", "auto"]
NO_GATE: Gate = {"name": "scan", "command": []}


def failed(
    scanner: str, path: Path, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> str:
    reports.scanner_result(1, scanner, NO_GATE, path, [], tmp_path, 1.0)
    return capsys.readouterr().out


def test_a_run_with_no_tests_gets_no_parallel_hint() -> None:
    assert parallel_hint(5, True, PARALLEL) == ""
    assert "-n 0" in parallel_hint(1, True, PARALLEL)


def test_a_parallel_run_where_no_test_failed_gets_no_parallel_hint(
    tmp_path: Path,
) -> None:
    """A coverage minimum that fails the gate is no sign of shared state."""
    report = tmp_path / "junit.xml"
    report.write_text(
        '<testsuites><testsuite><testcase name="a"/></testsuite></testsuites>'
    )
    assert parallel_hint(1, True, PARALLEL, report) == ""
    report.write_text(
        '<testsuites><testsuite><testcase name="a"><failure message="no"/>'
        "</testcase></testsuite></testsuites>"
    )
    assert "-n 0" in parallel_hint(1, True, PARALLEL, report)
    report.write_text("<testsuites>")
    assert "-n 0" in parallel_hint(1, True, PARALLEL, report)
    assert "-n 0" in parallel_hint(1, True, PARALLEL, tmp_path / "none.xml")


def test_a_failed_secret_scan_names_rule_file_and_line(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    token = "ghp_" + "A1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q7r8"
    result = {
        "ruleId": "github-pat",
        "message": {"text": f"github-pat has detected secret for file main.py {token}"},
        "locations": [
            {
                "physicalLocation": {
                    "artifactLocation": {"uri": "main.py"},
                    "region": {"startLine": 5, "snippet": {"text": token}},
                }
            }
        ],
        "partialFingerprints": {"commitSha": "0" * 40},
    }
    report = json.loads(
        '{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"gitleaks","rules":[]}}}]}'
    )
    report["runs"][0]["results"] = [result]
    path = tmp_path / "gitleaks.sarif"
    path.write_text(json.dumps(report))
    output = failed("gitleaks", path, tmp_path, capsys)
    assert output == "scan: github-pat main.py:5 in commit 000000000000\n"
    assert token not in output
    assert "ghp_" not in output


def test_a_failed_react_doctor_gate_prints_its_findings(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    report = json.loads(REPORTS["react-doctor"])
    report["ok"] = False
    report["diagnostics"] = [
        {
            "filePath": "src/List.tsx",
            "plugin": "react-doctor",
            "rule": "no-derived-state",
            "severity": "warning",
            "message": "Do not copy a prop into state",
            "line": 6,
        },
        {
            "filePath": "src/List.tsx",
            "rule": "no-array-index-as-key",
            "message": "Do not use the index as key",
        },
    ]
    path = tmp_path / "react-doctor.json"
    path.write_text(json.dumps(report))
    output = failed("react-doctor", path, tmp_path, capsys)
    assert "scan: src/List.tsx:6 no-derived-state" in output
    assert "src/List.tsx no-array-index-as-key" in output
    assert "no-derived-state" in output
    assert "Do not copy a prop into state" in output
    assert "no-array-index-as-key" in output


def test_a_failed_fallow_gate_prints_its_findings(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    no_files: list[object] = []
    report = {
        "kind": "combined",
        "check": {
            "total_issues": 2,
            "unused_exports": [
                {
                    "path": "src/math.ts",
                    "export_name": "quadruple",
                    "is_type_only": False,
                    "line": 3,
                    "col": 0,
                }
            ],
            "unused_dependencies": [
                {
                    "package_name": "is-odd",
                    "location": "dependencies",
                    "path": "package.json",
                    "line": 9,
                }
            ],
            "unused_files": no_files,
        },
    }
    path = tmp_path / "fallow.json"
    path.write_text(json.dumps(report))
    output = failed("fallow", path, tmp_path, capsys)
    assert "src/math.ts:3 unused_exports quadruple" in output
    assert "package.json:9 unused_dependencies is-odd" in output


SLOW: JsonObject = {
    "path": "src/a.ts",
    "name": "route",
    "line": 3,
    "exceeded": "crap",
    "cyclomatic": 21,
    "cognitive": 16,
    "crap": 40.0,
    "coverage_pct": 12.5,
    "coverage_source": "istanbul",
}
SLOW_LINE = "scan: src/a.ts:3 complexity route (exceeded crap; cyclomatic 21, cognitive 16, crap 40.0, coverage_pct 12.5, coverage_source istanbul)"
ESTIMATED: JsonObject = {
    **{k: v for k, v in SLOW.items() if k not in ("coverage_pct", "coverage_source")},
    "coverage_tier": "low",
}
ESTIMATED_LINE = "scan: src/a.ts:3 complexity route (exceeded crap; cyclomatic 21, cognitive 16, crap 40.0, coverage_tier low)"


@pytest.mark.parametrize("form", ["combined", "audit"])
def test_a_failed_fallow_gate_prints_its_complexity_and_crap_findings(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], form: str
) -> None:
    missing: list[object] = []
    nothing: dict[str, object] = {}
    report: dict[str, object]
    if form == "combined":
        report = {
            "kind": "combined",
            "check": {"unused_files": missing},
            "dupes": nothing,
            "health": {"findings": [SLOW, ESTIMATED]},
        }
    else:
        report = {
            "kind": "audit",
            "dead_code": {"unused_files": missing},
            "duplication": nothing,
            "complexity": {"findings": [SLOW, ESTIMATED]},
        }
    path = tmp_path / "fallow.json"
    path.write_text(json.dumps(report))
    assert failed("fallow", path, tmp_path, capsys).splitlines() == [
        SLOW_LINE,
        ESTIMATED_LINE,
    ]


def test_a_fallow_gate_that_exits_zero_with_a_finding_prints_it(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    findings: list[JsonValue] = [SLOW]
    report = clean_fallow_report({"findings": findings})
    path = tmp_path / "fallow.json"
    path.write_text(json.dumps(report))
    with pytest.raises(ValueError, match="complexity"):
        reports.scanner_result(0, "fallow", NO_GATE, path, [], tmp_path, 1.0)
    assert SLOW_LINE in capsys.readouterr().out


def one_finding(exceeded: str, source: str) -> JsonObject:
    """A health section with one finding over a limit, counted in its summary."""
    finding: JsonObject = {**SLOW, "exceeded": exceeded, "coverage_source": source}
    finding["severity"] = "moderate"
    health = clean_fallow_report({"findings": [finding]})["health"]
    assert isinstance(health, dict)
    summary = health["summary"]
    assert isinstance(summary, dict)
    summary |= {"functions_above_threshold": 1, "severity_moderate_count": 1}
    return health


@pytest.mark.parametrize(
    ("exceeded", "source", "static", "passes"),
    [
        ("crap", "estimated", True, True),
        ("crap", "estimated", False, False),
        ("crap", "istanbul", True, False),
        ("cyclomatic", "estimated", True, False),
    ],
)
def test_a_static_fallow_run_leaves_only_crap_scores_from_estimated_coverage_to_the_full_check(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    exceeded: str,
    source: str,
    static: bool,
    passes: bool,
) -> None:
    report = clean_fallow_report(one_finding(exceeded, source))
    path = tmp_path / "fallow.json"
    path.write_text(json.dumps(report))
    listed: list[Path] = []
    monkeypatch.setattr(fallow_settings, "sdk_binaries", listed.append)
    reports.quick_groups(tmp_path, [], static=static)
    result = reports.scanner_result(1, "fallow", NO_GATE, path, [], tmp_path, 1.0)
    out = capsys.readouterr().out
    note = "Fallow: 1 CRAP findings from estimated coverage are left to the full check"
    assert listed == []
    assert result is passes
    assert (note in out) is passes
    assert ("scan: src/a.ts:3 complexity route (exceeded" in out) is not passes


def test_a_static_fallow_run_that_exits_1_and_left_nothing_to_the_full_check_fails(
    tmp_path: Path,
) -> None:
    path = tmp_path / "fallow.json"
    path.write_text(json.dumps(clean_fallow_report(None)))
    reports.quick_groups(tmp_path, [], static=True)
    assert not reports.scanner_result(1, "fallow", NO_GATE, path, [], tmp_path, 1.0)


def test_a_failed_fallow_gate_prints_findings_that_have_no_path_of_their_own(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    site = {"path": "src/a.ts", "line": 2, "col": 7}
    script = {"path": "package.json", "line": 11, "col": 0, "script_name": "lint"}
    edge = {"path": "src/b.ts", "line": 1, "col": 9}
    check = {
        "unlisted_dependencies": [
            {"package_name": "left-pad", "imported_from": [site]}
        ],
        "unlisted_binaries": [{"binary_name": "fallow", "used_in": [script]}],
        "circular_dependencies": [
            {"files": ["src/a.ts", "src/b.ts"], "length": 2, "line": 1, "edges": [edge]}
        ],
    }
    path = tmp_path / "fallow.json"
    path.write_text(json.dumps({"kind": "combined", "check": check, "dupes": {}}))
    assert failed("fallow", path, tmp_path, capsys).splitlines() == [
        "scan: src/a.ts:2 unlisted_dependencies left-pad",
        "scan: package.json:11 unlisted_binaries fallow",
        "scan: src/a.ts:1 circular_dependencies src/a.ts -> src/b.ts",
    ]


def test_a_fallow_workspace_note_that_fails_the_gate_is_named(
    tmp_path: Path,
) -> None:
    note = {
        "path": "node_modules",
        "kind": "node-modules-missing",
        "message": "'node_modules' does not exist. Run bun install first.",
        "degrades_analysis": True,
    }
    report = json.loads(REPORTS["fallow"])
    report["workspace_diagnostics"] = [note]
    path = tmp_path / "fallow.json"
    path.write_text(json.dumps(report))
    with pytest.raises(ValueError, match="node-modules-missing") as error:
        reports.validate_fallow(path)
    assert note["message"] in str(error.value)


def test_a_failed_fallow_audit_prints_its_findings_and_no_workspace_note(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    copies = [
        {"file": "src/alpha.ts", "start_line": 1, "end_line": 33, "fragment": "x"},
        {"file": "src/beta.ts", "start_line": 1, "end_line": 33, "fragment": "x"},
    ]
    report = {
        "kind": "audit",
        "command": "audit",
        "verdict": "fail",
        "dead_code": {
            "unused_files": [{"path": "src/List.tsx", "introduced": True}],
            "workspace_diagnostics": [
                {"path": ".", "kind": "rule-packs-not-configured", "message": "note"}
            ],
        },
        "duplication": {"clone_groups": [{"instances": copies}]},
    }
    path = tmp_path / "fallow.json"
    path.write_text(json.dumps(report))
    assert failed("fallow", path, tmp_path, capsys).splitlines() == [
        "scan: src/List.tsx unused_files",
        "scan: copied code src/alpha.ts:1-33 src/beta.ts:1-33",
    ]


def test_a_failed_fallow_gate_names_every_copy_without_its_code(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    group = {
        "instances": [
            {
                "file": "src/alpha.ts",
                "start_line": 1,
                "end_line": 33,
                "fragment": "SECRET_BODY",
            },
            {
                "file": "src/beta.ts",
                "start_line": 4,
                "end_line": 36,
                "fragment": "SECRET_BODY",
            },
        ]
    }
    path = tmp_path / "fallow.json"
    path.write_text(json.dumps({"check": {}, "dupes": {"clone_groups": [group]}}))
    output = failed("fallow", path, tmp_path, capsys)
    assert "src/alpha.ts:1-33" in output
    assert "src/beta.ts:4-36" in output
    assert output.count("\n") == 1
    assert "SECRET_BODY" not in output


def test_a_secret_found_in_history_names_its_commit(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    def result(sha: str) -> dict[str, object]:
        place = {"artifactLocation": {"uri": "a.py"}, "region": {"startLine": 2}}
        return {
            "ruleId": "github-pat",
            "locations": [{"physicalLocation": place}],
            "partialFingerprints": {"commitSha": sha},
        }

    sarif = {"runs": [{"results": [result("0123456789abcdef0123"), result("")]}]}
    path = tmp_path / "history.sarif"
    path.write_text(json.dumps(sarif))
    lines = failed("gitleaks", path, tmp_path, capsys).splitlines()
    assert lines == [
        "scan: github-pat a.py:2 in commit 0123456789ab",
        "scan: github-pat a.py:2",
    ]


@pytest.mark.parametrize("form", ["combined", "audit"])
def test_a_health_only_fallow_report_prints_its_complexity_findings(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], form: str
) -> None:
    key = "health" if form == "combined" else "complexity"
    path = tmp_path / "fallow.json"
    path.write_text(json.dumps({"kind": form, key: {"findings": [SLOW]}}))
    assert failed("fallow", path, tmp_path, capsys).splitlines() == [SLOW_LINE]


def test_a_standalone_fallow_health_report_prints_its_findings(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    path = tmp_path / "fallow.json"
    path.write_text(json.dumps({"kind": "health", "findings": [SLOW]}))
    assert failed("fallow", path, tmp_path, capsys).splitlines() == [SLOW_LINE]


def test_a_boundary_violation_prints_where_it_imports_from_and_to(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    item = {"from_path": "src/ui/u.ts", "to_path": "src/db/q.ts", "line": 1, "col": 8}
    path = tmp_path / "fallow.json"
    path.write_text(json.dumps({"check": {"boundary_violations": [item]}}))
    assert failed("fallow", path, tmp_path, capsys).splitlines() == [
        "scan: src/ui/u.ts:1 boundary_violations src/db/q.ts"
    ]


def test_a_boundary_violation_through_a_re_export_names_the_file_it_passes(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    item = {
        "from_path": "src/ui/u.ts",
        "to_path": "src/db/q.ts",
        "via_path": "src/index.ts",
        "line": 1,
    }
    path = tmp_path / "fallow.json"
    path.write_text(json.dumps({"check": {"boundary_violations": [item]}}))
    assert failed("fallow", path, tmp_path, capsys).splitlines() == [
        "scan: src/ui/u.ts:1 boundary_violations src/db/q.ts via src/index.ts"
    ]


def test_the_findings_of_all_kinds_are_all_printed(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    exports = [{"path": f"s{n}.ts", "export_name": "x"} for n in range(30)]
    clones = [{"instances": [{"file": "d.ts", "start_line": 1, "end_line": 2}]}] * 30
    path = tmp_path / "fallow.json"
    path.write_text(
        json.dumps(
            {"check": {"unused_exports": exports}, "dupes": {"clone_groups": clones}}
        )
    )
    lines = failed("fallow", path, tmp_path, capsys).splitlines()
    assert len(lines) == 60
    assert lines[29] == "scan: s29.ts unused_exports x"
    assert not any("more findings" in line for line in lines)


@pytest.mark.parametrize("scanner", ["gitleaks", "react-doctor", "fallow"])
def test_a_missing_or_unreadable_report_names_the_read_error(
    scanner: str, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    missing = failed(scanner, tmp_path / "missing.json", tmp_path, capsys)
    assert missing.startswith("scan: its report missing.json could not be read: ")
    broken = tmp_path / "broken.json"
    broken.write_text("{")
    assert failed(scanner, broken, tmp_path, capsys).startswith(
        "scan: its report broken.json could not be read: "
    )


def stdout_gate(name: str, kind: str) -> Gate:
    report = {"type": kind, "path": f"coverage/{kind}.json", "stdout": True}
    return {"name": name, "command": [], "report": report}


def captured(
    code: int,
    scanner: str,
    text: str,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> str:
    path = tmp_path / "coverage" / f"{scanner}.json"
    path.parent.mkdir(exist_ok=True)
    path.write_text(text)
    gate = stdout_gate("scan", scanner)
    reports.scanner_result(code, scanner, gate, path, [], tmp_path, 1.0)
    return capsys.readouterr().out


DECIMATE_ERROR = {
    "error": True,
    "message": "coverage data not found under app;\n"
    "pass --coverage PATH or create coverage/lcov.info",
    "exit_code": 2,
}
TOKEN = "ghp_" + "Z9y8X7w6V5u4T3s2R1q0P9o8N7m6L5k4J3i2"
REPORT_LINE = "scan: the tool wrote its output to coverage/{}.json\n"


def test_a_failed_report_gate_prints_the_tools_error_and_never_other_report_text(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    error = json.dumps(DECIMATE_ERROR)
    assert captured(2, "dart-decimate", error, tmp_path, capsys) == (
        "scan: coverage data not found under app; "
        "pass --coverage PATH or create coverage/lcov.info\n"
    )
    leaked = json.dumps({"leak": TOKEN})
    assert captured(1, "gitleaks", leaked, tmp_path, capsys) == REPORT_LINE.format(
        "gitleaks"
    )
    for text in (
        json.dumps({"error": True, "message": ["no"], "secret": TOKEN}),
        json.dumps({"error": False, "message": TOKEN}),
        json.dumps([TOKEN]),
        TOKEN,
    ):
        assert captured(2, "dart-decimate", text, tmp_path, capsys) == (
            REPORT_LINE.format("dart-decimate")
        )


def test_a_report_gate_that_printed_findings_or_passed_prints_nothing_new(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    finding = {"path": "lib/a.dart", "line": 3, "rule_id": "dead", "message": "unused"}
    found = json.dumps({"findings": [finding]})
    assert captured(1, "dart-decimate", found, tmp_path, capsys) == (
        "scan: lib/a.dart:3 dead unused\n"
    )
    clean = REPORTS["dart-decimate"]
    assert captured(0, "dart-decimate", clean, tmp_path, capsys) == ""
    missing = failed("dart-decimate", tmp_path / "missing.json", tmp_path, capsys)
    assert missing.startswith("scan: its report missing.json could not be read: ")


@pytest.mark.parametrize(
    "timeout,named,step",
    [
        (
            {"location": {"path": "src/a.py"}},
            "ran out of time on src/a.py (12.3 s in the first scan).",
            "move them to a data module",
        ),
        (
            {"error_type": "Fixpoint timeout"},
            "ran out of time and named no file.",
            "run the same check again",
        ),
    ],
)
def test_a_semgrep_timeout_names_each_file_its_scan_time_machine_load_and_the_step(
    timeout: dict[str, object], named: str, step: str, tmp_path: Path
) -> None:
    report = json.loads(REPORTS["semgrep"])
    report["time"]["fixpoint_timeouts"] = [timeout]
    report["time"]["targets"][0]["run_time"] = 12.34
    path = tmp_path / "semgrep.json"
    path.write_text(json.dumps(report))
    with pytest.raises(ValueError, match="ran out of time") as error:
        reports.validate_semgrep(path)
    assert named in str(error.value)
    assert "machine load" in str(error.value)
    assert str(error.value).endswith(step)
    assert "None" not in str(error.value)
    assert ("data module" in str(error.value)) == ("src/a.py" in named)


def fallow_repository(tmp_path: Path) -> Path:
    repository = tmp_path / "repo"
    member = repository / "packages/web"
    (member / "src").mkdir(parents=True)
    subprocess.run(["git", "init", "-q"], cwd=repository, check=True)
    (repository / ".gitattributes").write_text(
        "packages/web/src/routes.gen.ts linguist-generated=true\n"
    )
    for name in ("routes.gen.ts", "app.ts"):
        (member / "src" / name).write_text("export const value = 1;\n")
    subprocess.run(["git", "add", "-A"], cwd=repository, check=True)
    return member


def clones_in(kind: str, *groups: list[str], dead: int = 0) -> dict[str, object]:
    report = json.loads(REPORTS["fallow"])
    report["dupes"]["clone_groups"] = [
        {
            "instances": [
                {"file": file, "start_line": 1, "end_line": 9, "fragment": "BODY"}
                for file in files
            ]
        }
        for files in groups
    ]
    stats = report["dupes"]["stats"]
    stats |= {"clone_groups": len(groups), "duplication_percentage": 40.0}
    stats |= {"clone_instances": 2 * len(groups), "duplicated_lines": 18}
    if kind == "combined":
        return report
    check = report["check"]
    check |= {"total_issues": dead, "unused_files": ["src/dead.ts"] * dead}
    check["summary"] |= {"total_issues": dead, "unused_files": dead}
    no_findings: list[object] = []
    complexity = {"findings": no_findings, "summary": json.loads(AUDIT_COMPLEXITY)}
    summary = {"dead_code_issues": dead, "dead_code_has_errors": False}
    summary |= {"complexity_findings": 0, "duplication_clone_groups": len(groups)}
    return {
        "kind": "audit",
        "command": "audit",
        "verdict": "warn",
        "summary": summary,
        "dead_code": check,
        "duplication": report["dupes"],
        "complexity": complexity,
    }


AUDIT_COMPLEXITY = (
    '{"files_analyzed":1,"functions_analyzed":3,"functions_above_threshold":0,'
    '"max_cyclomatic_threshold":20,"max_cognitive_threshold":15,'
    '"max_crap_threshold":30.0,"max_unit_size_threshold":60,"severity_critical_count":0,'
    '"severity_high_count":0,"severity_moderate_count":0}'
)
SET_ASIDE = "1 clone group(s) only in generated files set aside"
GENERATED = ["src/routes.gen.ts", "src/routes.gen.ts"]
MIXED = ["src/routes.gen.ts", "src/app.ts"]
KINDS = pytest.mark.parametrize("kind", ["combined", "audit"])


@KINDS
def test_a_clone_group_in_generated_files_only_is_set_aside(
    kind: str, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    member = fallow_repository(tmp_path)
    path = tmp_path / "fallow.json"
    path.write_text(json.dumps(clones_in(kind, GENERATED)))
    reports.validate_fallow(path, set(), member)
    assert SET_ASIDE in capsys.readouterr().out


@KINDS
def test_a_clone_group_with_one_hand_written_instance_still_fails(
    kind: str, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    member = fallow_repository(tmp_path)
    path = tmp_path / "fallow.json"
    path.write_text(json.dumps(clones_in(kind, GENERATED, MIXED)))
    with pytest.raises(ValueError, match="findings|passing native audit"):
        reports.validate_fallow(path, set(), member)
    assert SET_ASIDE in capsys.readouterr().out
    output = failed("fallow", path, member, capsys)
    assert output == "scan: copied code src/routes.gen.ts:1-9 src/app.ts:1-9\n"


def test_an_audit_with_generated_clones_and_a_dead_code_finding_still_fails(
    tmp_path: Path,
) -> None:
    member = fallow_repository(tmp_path)
    path = tmp_path / "fallow.json"
    path.write_text(json.dumps(clones_in("audit", GENERATED, dead=1)))
    with pytest.raises(ValueError, match="passing native audit"):
        reports.validate_fallow(path, set(), member)


def test_a_static_fallow_run_that_also_found_a_generated_clone_fails(
    tmp_path: Path,
) -> None:
    member = fallow_repository(tmp_path)
    report = clones_in("combined", GENERATED)
    report["health"] = one_finding("crap", "estimated")
    path = tmp_path / "fallow.json"
    path.write_text(json.dumps(report))
    reports.quick_groups(tmp_path, [], static=True)
    assert not reports.scanner_result(1, "fallow", NO_GATE, path, [], member, 1.0)
