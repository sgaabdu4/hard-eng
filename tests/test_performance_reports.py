"""Deterministic performance budget, Xcode summary, and skip-rejection report contracts."""

import json
import subprocess
import sys
from collections.abc import Sequence
from pathlib import Path

import debt
import gate_config
import pytest
import reports
import scan_findings
from conftest import SOURCE
from gate_config import Gate, Group


def write_json(path: Path, data: object) -> Path:
    path.write_text(json.dumps(data, allow_nan=True))
    return path


def budget_metric(**overrides: object) -> dict[str, object]:
    metric: dict[str, object] = {
        "name": "list_orders_queries",
        "unit": "queries",
        "actual": 3,
        "budget": 5,
    }
    metric.update(overrides)
    return metric


def xcode_summary(**overrides: object) -> dict[str, object]:
    summary: dict[str, object] = {
        "title": "PerformanceTests",
        "environmentDescription": "macOS",
        "topInsights": [],
        "result": "Passed",
        "totalTestCount": 2,
        "passedTests": 2,
        "failedTests": 0,
        "skippedTests": 0,
        "expectedFailures": 0,
        "statistics": [],
        "devicesAndConfigurations": {},
        "testFailures": [],
        "runtimeWarnings": [],
    }
    summary.update(overrides)
    return summary


def dart_report(path: Path, events: Sequence[object]) -> Path:
    path.write_text("\n".join(json.dumps(event) for event in events) + "\n")
    return path


def test_performance_junit_passes_clean_and_rejects_skipped_alongside_passing(
    tmp_path: Path,
) -> None:
    path = tmp_path / "perf.xml"
    path.write_text('<testsuite><testcase name="test_fast"/></testsuite>')
    reports.SCANNERS["performance-junit"](path)

    path.write_text(
        '<testsuite><testcase name="test_fast"/>'
        '<testcase name="test_slow"><skipped message="too slow"/></testcase></testsuite>'
    )
    with pytest.raises(ValueError, match="must not be skipped: test_slow"):
        reports.SCANNERS["performance-junit"](path)

    path.write_text(
        '<testsuite><testcase name="test_fast"/>'
        "<testcase><skipped/></testcase></testsuite>"
    )
    with pytest.raises(ValueError, match="must not be skipped: <unnamed>"):
        reports.SCANNERS["performance-junit"](path)


def test_performance_dart_passes_clean_and_rejects_skipped_alongside_passing(
    tmp_path: Path,
) -> None:
    clean = [
        {"type": "testStart", "test": {"id": 1, "name": "fast workload"}},
        {
            "type": "testDone",
            "testID": 1,
            "result": "success",
            "hidden": False,
            "skipped": False,
        },
        {"type": "done", "success": True},
    ]
    path = dart_report(tmp_path / "perf.jsonl", clean)
    reports.SCANNERS["performance-dart"](path)

    with_skip = [
        *clean[:-1],
        {"type": "testStart", "test": {"id": 2, "name": "skipped workload"}},
        {
            "type": "testDone",
            "testID": 2,
            "result": "success",
            "hidden": False,
            "skipped": True,
        },
        {"type": "done", "success": True},
    ]
    dart_report(path, with_skip)
    with pytest.raises(ValueError, match="must not be skipped: skipped workload"):
        reports.SCANNERS["performance-dart"](path)


def test_performance_xcode_accepts_passing_reports(tmp_path: Path) -> None:
    path = write_json(tmp_path / "xcode.json", xcode_summary())
    reports.SCANNERS["performance-xcode"](path)
    assert reports.reported_skips(path, "xcode-tests") == set()

    minimal = write_json(
        tmp_path / "minimal.json",
        {"result": "Passed", "passedTests": 1, "failedTests": 0},
    )
    reports.SCANNERS["performance-xcode"](minimal)


@pytest.mark.parametrize(
    ("overrides", "pattern"),
    [
        ({"passedTests": 0}, "No performance tests ran"),
        ({"passedTests": -1}, "successful completed run"),
        ({"passedTests": True}, "successful completed run"),
        ({"result": "Failed", "failedTests": 1}, "successful completed run"),
        ({"failedTests": 1}, "successful completed run"),
        ({"failedTests": False}, "successful completed run"),
        ({"skippedTests": 1}, "must not be skipped: 1 skipped"),
        ({"skippedTests": -1}, "invalid skippedTests"),
        ({"skippedTests": True}, "invalid skippedTests"),
        ({"expectedFailures": 1}, "expected failures"),
        ({"expectedFailures": True}, "expected failures"),
    ],
)
def test_performance_xcode_rejects_failures_skips_and_invalid_counts(
    tmp_path: Path, overrides: dict[str, object], pattern: str
) -> None:
    path = write_json(tmp_path / "xcode.json", xcode_summary(**overrides))
    with pytest.raises(ValueError, match=pattern):
        reports.SCANNERS["performance-xcode"](path)


@pytest.mark.parametrize("raw", ["", "null", "[]", "{}", "not json"])
def test_performance_xcode_and_budget_reject_malformed_and_missing_files(
    tmp_path: Path, raw: str
) -> None:
    for kind in ("performance-xcode", "performance-budget"):
        with pytest.raises(ValueError, match="is missing"):
            reports.SCANNERS[kind](tmp_path / "missing.json")
        path = tmp_path / f"{kind}.json"
        path.write_text(raw)
        with pytest.raises((ValueError, TypeError)):
            reports.SCANNERS[kind](path)


def test_performance_xcode_findings_report_failures_and_skips(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    summary = xcode_summary(
        result="Failed",
        failedTests=1,
        skippedTests=2,
        testFailures=[
            {
                "targetName": "RunnerPerformanceTests",
                "testName": "testDecodeBudget",
                "failureText": "Exceeded 10 ms\n  budget",
                "testIdentifier": 1,
                "testIdentifierString": "RunnerPerformanceTests/testDecodeBudget",
            }
        ],
    )
    path = write_json(tmp_path / "xcode.json", summary)
    gate: Gate = {"name": "perf", "command": ["xcodebuild"]}
    reports.scanner_result(
        1, "performance-xcode", gate, path, ["xcodebuild"], tmp_path, 5
    )
    assert capsys.readouterr().out.splitlines() == [
        "perf: RunnerPerformanceTests testDecodeBudget: Exceeded 10 ms budget",
        "perf: skipped tests: 2",
    ]
    assert reports.FINDING_READERS["performance-xcode"](tmp_path / "absent.json") == []
    odd = write_json(tmp_path / "odd.json", {"results": 7})
    assert reports.FINDING_READERS["performance-xcode"](odd) == []


def test_performance_budget_accepts_all_units_and_boundary_values(
    tmp_path: Path,
) -> None:
    units = (
        "queries",
        "requests",
        "ops",
        "bytes",
        "allocations",
        "calls",
        "ratio",
        "cpu_ms",
        "wall_ms",
    )
    metrics = [
        {"name": f"m_{unit}", "unit": unit, "actual": index, "budget": index}
        for index, unit in enumerate(units)
    ]
    path = write_json(tmp_path / "budget.json", {"version": 1, "metrics": metrics})
    reports.SCANNERS["performance-budget"](path)
    assert reports.FINDING_READERS["performance-budget"](path) == []


def test_performance_budget_reports_over_budget_and_scaling_failures(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    report = {
        "version": 1,
        "metrics": [
            budget_metric(name="ok", actual=3, budget=5),
            budget_metric(name="too_many_queries", actual=12, budget=5),
            budget_metric(
                name="n_plus_one",
                unit="queries",
                actual=4,
                budget=50,
                scale_small={"n": 10, "actual": 2},
                scale_large={"n": 100, "actual": 20, "max_ratio": 1.5},
            ),
        ],
    }
    path = write_json(tmp_path / "budget.json", report)
    with pytest.raises(ValueError, match="too_many_queries.*n_plus_one"):
        reports.SCANNERS["performance-budget"](path)

    gate: Gate = {"name": "perf", "command": ["pytest"]}
    reports.scanner_result(1, "performance-budget", gate, path, ["pytest"], tmp_path, 5)
    assert capsys.readouterr().out.splitlines() == [
        "perf: too_many_queries: 12 queries exceeds budget 5 queries",
        "perf: n_plus_one: scaling N=10->100 ratio 10.00x exceeds max_ratio 1.5x (2 -> 20 queries)",
    ]


def test_performance_budget_scaling_passes_and_handles_zero_baselines(
    tmp_path: Path,
) -> None:
    passing = {
        "version": 1,
        "metrics": [
            budget_metric(
                name="constant_queries",
                scale_small={"n": 10, "actual": 3},
                scale_large={"n": 100, "actual": 3, "max_ratio": 1.2},
            ),
            budget_metric(
                name="zero_allocs",
                unit="allocations",
                actual=0,
                budget=0,
                scale_small={"n": 10, "actual": 0},
                scale_large={"n": 100, "actual": 0, "max_ratio": 1.0},
            ),
        ],
    }
    path = write_json(tmp_path / "pass.json", passing)
    reports.SCANNERS["performance-budget"](path)

    zero_to_nonzero = {
        "version": 1,
        "metrics": [
            budget_metric(
                name="leaked_queries",
                scale_small={"n": 10, "actual": 0},
                scale_large={"n": 100, "actual": 1, "max_ratio": 2.0},
            )
        ],
    }
    grew = write_json(tmp_path / "grew.json", zero_to_nonzero)
    with pytest.raises(ValueError, match="grew from 0 to 1 queries"):
        reports.SCANNERS["performance-budget"](grew)

    strict_zero = {
        "version": 1,
        "metrics": [
            budget_metric(
                name="impossible_ratio",
                scale_small={"n": 10, "actual": 0},
                scale_large={"n": 100, "actual": 0, "max_ratio": 0.5},
            )
        ],
    }
    too_tight = write_json(tmp_path / "tight.json", strict_zero)
    with pytest.raises(ValueError, match="ratio 1.00x exceeds max_ratio 0.5x"):
        reports.SCANNERS["performance-budget"](too_tight)


@pytest.mark.parametrize(
    ("payload", "pattern"),
    [
        ({"version": 2, "metrics": [budget_metric()]}, "version 1"),
        ({"version": True, "metrics": [budget_metric()]}, "version 1"),
        ({"version": 1.0, "metrics": [budget_metric()]}, "version 1"),
        ({"version": 1, "metrics": []}, "nonempty metrics"),
        ({"version": 1, "metrics": {}}, "nonempty metrics"),
        ({"version": 1, "metrics": ["bad"]}, "must be an object"),
        ({"version": 1, "metrics": [budget_metric(name="   ")]}, "nonblank name"),
        (
            {
                "version": 1,
                "metrics": [budget_metric(name="dup"), budget_metric(name=" dup ")],
            },
            "Duplicate performance budget metric: dup",
        ),
        ({"version": 1, "metrics": [budget_metric(unit="seconds")]}, "unsupported"),
        ({"version": 1, "metrics": [budget_metric(actual=True)]}, "finite number"),
        ({"version": 1, "metrics": [budget_metric(budget=False)]}, "finite number"),
        ({"version": 1, "metrics": [budget_metric(actual=-1)]}, "non-negative"),
        ({"version": 1, "metrics": [budget_metric(budget=-0.1)]}, "non-negative"),
        (
            {"version": 1, "metrics": [budget_metric(actual=float("nan"))]},
            "finite number",
        ),
        (
            {"version": 1, "metrics": [budget_metric(budget=float("inf"))]},
            "finite number",
        ),
        (
            {
                "version": 1,
                "metrics": [budget_metric(scale_small={"n": 10, "actual": 1})],
            },
            "both be present",
        ),
        (
            {
                "version": 1,
                "metrics": [
                    budget_metric(scale_large={"n": 100, "actual": 1, "max_ratio": 2.0})
                ],
            },
            "both be present",
        ),
        (
            {
                "version": 1,
                "metrics": [
                    budget_metric(
                        scale_small={"n": 100, "actual": 1},
                        scale_large={"n": 100, "actual": 1, "max_ratio": 2.0},
                    )
                ],
            },
            "scale_large.n must exceed scale_small.n",
        ),
        (
            {
                "version": 1,
                "metrics": [
                    budget_metric(
                        scale_small={"n": 0, "actual": 1},
                        scale_large={"n": 10, "actual": 1, "max_ratio": 2.0},
                    )
                ],
            },
            "must be positive",
        ),
        (
            {
                "version": 1,
                "metrics": [
                    budget_metric(
                        scale_small={"n": 10, "actual": 1},
                        scale_large={"n": 100, "actual": 1, "max_ratio": 0},
                    )
                ],
            },
            "must be positive",
        ),
    ],
)
def test_performance_budget_rejects_invalid_schema_and_numbers(
    tmp_path: Path, payload: dict[str, object], pattern: str
) -> None:
    path = write_json(tmp_path / "bad.json", payload)
    with pytest.raises((ValueError, TypeError), match=pattern):
        reports.SCANNERS["performance-budget"](path)


@pytest.mark.parametrize("report_type", ["performance-budget", "performance-xcode"])
def test_gate_config_accepts_new_performance_reports_serially_and_debt_refuses_them(
    report_type: str,
) -> None:
    gate: Gate = {
        "name": "performance",
        "role": "performance",
        "command": ["python3", "bench.py"],
        "report": {"type": report_type, "path": "coverage/perf.json"},
    }
    group: Group = {"path": ".", "language": "python", "checks": [gate]}
    gate_config.validate_performance(group)
    assert debt.recordable(gate) is False
    assert report_type in reports.FINDING_READERS
    assert report_type not in scan_findings.PRINTED_ELSEWHERE

    gate["parallel"] = True
    with pytest.raises(ValueError, match="serially"):
        gate_config.validate_performance(group)


def test_importing_reports_and_gate_config_loads_no_performance_reports_module() -> (
    None
):
    probe = (
        "import sys; sys.path.insert(0, sys.argv[1]); "
        "import gate_config, reports, scan_findings; "
        "print('performance_reports' in sys.modules)"
    )
    run = subprocess.run(
        [sys.executable, "-c", probe, str(SOURCE / ".hooks")],
        capture_output=True,
        text=True,
        check=True,
    )
    assert run.stdout.strip() == "False"
