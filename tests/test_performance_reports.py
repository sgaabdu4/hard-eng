"""Deterministic performance budget, Xcode summary, and skip-rejection report contracts."""

import json
import subprocess
import sys
import threading
from collections.abc import Sequence
from pathlib import Path
from types import ModuleType

import debt
import gate_config
import pytest
import reports
from conftest import SOURCE
from gate_config import Gate, Group
from test_scan_findings import PRINTED_ELSEWHERE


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
        {
            "result": "Passed",
            "passedTests": 1,
            "failedTests": 0,
            "skippedTests": 0,
            "expectedFailures": 0,
        },
    )
    reports.SCANNERS["performance-xcode"](minimal)


@pytest.mark.parametrize("missing_field", ["skippedTests", "expectedFailures"])
def test_performance_xcode_requires_skipped_and_expected_failure_fields(
    tmp_path: Path, missing_field: str
) -> None:
    summary = xcode_summary()
    del summary[missing_field]
    path = write_json(tmp_path / "missing-field.json", summary)
    with pytest.raises(ValueError, match=f"missing required {missing_field}"):
        reports.SCANNERS["performance-xcode"](path)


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
        ({"skippedTests": True}, "skippedTests must be an integer"),
        ({"skippedTests": "0"}, "skippedTests must be an integer"),
        ({"expectedFailures": 1}, "expected failures"),
        ({"expectedFailures": True}, "expectedFailures must be an integer"),
        ({"expectedFailures": 0.0}, "expectedFailures must be an integer"),
    ],
)
def test_performance_xcode_rejects_failures_skips_and_invalid_counts(
    tmp_path: Path, overrides: dict[str, object], pattern: str
) -> None:
    path = write_json(tmp_path / "xcode.json", xcode_summary(**overrides))
    with pytest.raises((ValueError, TypeError), match=pattern):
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
        "perf: HE-PERFORMANCE-SUITE: Performance tests must not be skipped: 2 skipped",
    ]
    assert reports.FINDING_READERS["performance-xcode"](tmp_path / "absent.json") == []
    odd = write_json(tmp_path / "odd.json", {"results": 7})
    assert reports.FINDING_READERS["performance-xcode"](odd) == []


def test_performance_xcode_reports_schema_errors_and_test_failures_in_one_pass(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    summary = xcode_summary(
        result="Failed",
        failedTests=1,
        skippedTests="0",
        testFailures=[
            {
                "targetName": "RunnerPerformanceTests",
                "testName": "testDecodeBudget",
                "failureText": "Exceeded 10 ms budget",
                "testIdentifier": 1,
                "testIdentifierString": "RunnerPerformanceTests/testDecodeBudget",
            }
        ],
    )
    path = write_json(tmp_path / "xcode-mixed.json", summary)
    gate: Gate = {"name": "perf", "command": ["xcodebuild", "test"]}
    expected_lines = [
        "perf: RunnerPerformanceTests testDecodeBudget: Exceeded 10 ms budget",
        "perf: Xcode performance report skippedTests must be an integer",
    ]
    with pytest.raises(
        ValueError, match="testDecodeBudget.*skippedTests must be an integer"
    ):
        reports.scanner_result(
            0, "performance-xcode", gate, path, ["xcodebuild", "test"], tmp_path, 5
        )
    assert capsys.readouterr().out.splitlines() == expected_lines

    reports.scanner_result(
        1, "performance-xcode", gate, path, ["xcodebuild", "test"], tmp_path, 5
    )
    assert capsys.readouterr().out.splitlines() == expected_lines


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


def test_performance_budget_scaling_uses_exact_decimal_comparison(
    tmp_path: Path,
) -> None:
    exact = write_json(
        tmp_path / "exact.json",
        {
            "version": 1,
            "metrics": [
                budget_metric(
                    name="exact_ratio",
                    unit="cpu_ms",
                    actual=4.2,
                    budget=5.0,
                    scale_small={"n": 10, "actual": 3},
                    scale_large={"n": 100, "actual": 4.2, "max_ratio": 1.4},
                )
            ],
        },
    )
    reports.SCANNERS["performance-budget"](exact)

    over = write_json(
        tmp_path / "over.json",
        {
            "version": 1,
            "metrics": [
                budget_metric(
                    name="barely_over",
                    unit="cpu_ms",
                    actual=4.2001,
                    budget=5.0,
                    scale_small={"n": 10, "actual": 3},
                    scale_large={"n": 100, "actual": 4.2001, "max_ratio": 1.4},
                )
            ],
        },
    )
    with pytest.raises(ValueError, match="ratio 1.40003x exceeds max_ratio 1.4x"):
        reports.SCANNERS["performance-budget"](over)


def test_performance_budget_reports_schema_errors_and_budget_failures_in_one_pass(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    mixed = write_json(
        tmp_path / "mixed.json",
        {
            "version": 1,
            "metrics": [
                budget_metric(
                    name="malformed_metric",
                    actual="5",
                    budget=10,
                    scale_small={"n": 10, "actual": 2},
                    scale_large={"n": 100, "actual": 10, "max_ratio": 2.0},
                ),
                budget_metric(name="over_budget", actual=12, budget=5),
                budget_metric(
                    name="bad_scaling",
                    actual=3,
                    budget=50,
                    scale_small={"n": 10, "actual": 2},
                    scale_large={"n": 100, "actual": 20, "max_ratio": 1.5},
                ),
            ],
        },
    )
    gate: Gate = {"name": "perf", "command": ["pytest"]}
    expected_lines = [
        "perf: malformed_metric.actual must be a finite number",
        "perf: malformed_metric: scaling N=10->100 ratio 5.00x exceeds max_ratio 2.0x (2 -> 10 queries)",
        "perf: over_budget: 12 queries exceeds budget 5 queries",
        "perf: bad_scaling: scaling N=10->100 ratio 10.00x exceeds max_ratio 1.5x (2 -> 20 queries)",
    ]
    with pytest.raises(
        ValueError, match="malformed_metric.actual.*over_budget.*bad_scaling"
    ):
        reports.scanner_result(
            0, "performance-budget", gate, mixed, ["pytest"], tmp_path, 5
        )
    assert capsys.readouterr().out.splitlines() == expected_lines

    reports.scanner_result(
        1, "performance-budget", gate, mixed, ["pytest"], tmp_path, 5
    )
    assert capsys.readouterr().out.splitlines() == expected_lines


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
    assert report_type not in PRINTED_ELSEWHERE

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


@pytest.mark.parametrize(
    ("command", "pattern"),
    [
        (
            ["xcodebuild", "test", "-skip-testing", "RunnerTests/testSlow"],
            "Focused test selection is not allowed",
        ),
        (
            ["xcodebuild", "test", "-only-testing", "RunnerTests/testFast"],
            "Focused test selection is not allowed",
        ),
        (
            ["xcodebuild", "test", "-skip-testing:RunnerTests/testSlow"],
            "Focused test selection is not allowed",
        ),
        (
            ["xcodebuild", "test", "-only-testing:RunnerTests/testFast"],
            "Focused test selection is not allowed",
        ),
        (
            ["sh", "-c", "xcodebuild test -skip-testing:RunnerTests/testSlow"],
            "Focused test selection is not allowed",
        ),
        (
            ["sh", "-c", "xcodebuild test '-skip''-testing:RunnerTests/testSlow'"],
            "Focused test selection is not allowed",
        ),
        (
            [
                "sh",
                "-c",
                "xcodebuild test -scheme Perf && xcodebuild test -skip-testing:RunnerTests/testSlow",
            ],
            "Focused test selection is not allowed",
        ),
        (["./scripts/perf.sh"], "HE-NO-SWITCH-OFF"),
        (["./scripts/xcodebuild", "test"], "HE-NO-SWITCH-OFF"),
        (["bin/xcodebuild", "test"], "HE-NO-SWITCH-OFF"),
        (["/tmp/xcodebuild", "test"], "HE-NO-SWITCH-OFF"),
        (["./scripts/xcrun", "xcodebuild", "test"], "HE-NO-SWITCH-OFF"),
        (["bash", "scripts/perf.sh"], "HE-NO-SWITCH-OFF"),
        (["sh", "scripts/perf.sh"], "HE-NO-SWITCH-OFF"),
        (["zsh", "-c", "xcodebuild test"], "HE-NO-SWITCH-OFF"),
        (["python3", "scripts/perf.py"], "HE-NO-SWITCH-OFF"),
        (["sh", "-c", "./scripts/perf.sh"], "HE-NO-SWITCH-OFF"),
        (["sh", "-c", "./scripts/xcodebuild test"], "HE-NO-SWITCH-OFF"),
        (["sh", "-c", "/tmp/xcrun xcodebuild test"], "HE-NO-SWITCH-OFF"),
        (["sh", "-c", "xcodebuild test -scheme Perf && ./hide.sh"], "HE-NO-SWITCH-OFF"),
        (["sh", "-c", "F=-skip-testing; xcodebuild test $F"], "HE-NO-SWITCH-OFF"),
        (
            ["sh", "-c", "xcodebuild test -scheme Perf", "_", "-skip-testing"],
            "HE-NO-SWITCH-OFF",
        ),
        (
            [
                "sh",
                "-c",
                (
                    "rm -rf coverage/perf.xcresult; xcodebuild test -scheme Perf -resultBundlePath coverage/perf.xcresult; "
                    "xcrun xcresulttool get test-results summary --path coverage/perf.xcresult > coverage/perf.json"
                ),
            ],
            "must start with `set -e`",
        ),
        (
            [
                "sh",
                "-c",
                (
                    "xcodebuild test -scheme Perf -resultBundlePath coverage/perf.xcresult && "
                    "xcrun xcresulttool get test-results summary --path coverage/perf.xcresult > coverage/perf.json"
                ),
            ],
            "remove coverage/perf.xcresult with `rm -rf`",
        ),
        (
            [
                "sh",
                "-c",
                "rm coverage/perf.xcresult && xcodebuild test -scheme Perf -resultBundlePath coverage/perf.xcresult",
            ],
            "remove coverage/perf.xcresult with `rm -rf`",
        ),
        (
            [
                "sh",
                "-c",
                "rm -rf coverage/other.xcresult && xcodebuild test -scheme Perf -resultBundlePath coverage/perf.xcresult",
            ],
            "remove coverage/perf.xcresult with `rm -rf`",
        ),
        (
            [
                "sh",
                "-c",
                (
                    "rm -rf coverage/perf.xcresult && xcodebuild test -scheme Perf -resultBundlePath coverage/perf.xcresult && "
                    "xcrun xcresulttool get test-results summary --path coverage/stale.xcresult > coverage/perf.json"
                ),
            ],
            "must match a prior xcodebuild -resultBundlePath",
        ),
        (
            [
                "sh",
                "-c",
                (
                    "rm -rf coverage/perf.xcresult && "
                    "xcrun xcresulttool get test-results summary --path coverage/perf.xcresult > coverage/perf.json && "
                    "xcodebuild test -scheme Perf -resultBundlePath coverage/perf.xcresult"
                ),
            ],
            "must match a prior xcodebuild -resultBundlePath",
        ),
        (
            [
                "sh",
                "-c",
                (
                    "set -e; rm -rf coverage/perf.xcresult && "
                    "xcodebuild test -scheme Perf -resultBundlePath coverage/perf.xcresult; "
                    "xcrun xcresulttool get test-results summary --path coverage/perf.xcresult > coverage/perf.json"
                ),
            ],
            "must not mix",
        ),
        (
            ["xcodebuild", "test", "-resultBundlePath=coverage/perf.xcresult"],
            "use space-separated",
        ),
        (
            [
                "sh",
                "-c",
                "rm -rf coverage/perf.xcresult && xcodebuild test -scheme Perf -resultBundlePath=coverage/perf.xcresult",
            ],
            "use space-separated",
        ),
    ],
)
@pytest.mark.parametrize("language", ["swift", None])
def test_performance_xcode_rejects_focused_test_filters_and_wrapper_scripts(
    runner: ModuleType,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    command: list[str],
    pattern: str,
    language: str | None,
) -> None:
    gate: Gate = {
        "name": "performance",
        "role": "performance",
        "command": command,
        "report": {"type": "performance-xcode", "path": "coverage/perf.json"},
    }
    group: Group = {"path": ".", "checks": [gate]}
    if language is not None:
        group["language"] = language
    assert runner.run_gate(group, gate, 5, threading.Lock()) is True
    assert pattern in capsys.readouterr().out
    assert not (tmp_path / "coverage/perf.json").exists()


def test_performance_xcode_allows_and_pins_direct_and_inline_commands(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import performance_reports
    import suite_filters

    stub_dir = tmp_path / "sysbin"
    stub_dir.mkdir()
    pinned_map: dict[str, str] = {}
    for name in ("xcodebuild", "xcrun", "sh", "rm", "mkdir"):
        stub = stub_dir / name
        stub.write_text("#!/bin/sh\n")
        stub.chmod(0o755)
        pinned_map[name] = str(stub)
    monkeypatch.setattr(performance_reports, "XCODE_SYSTEM_BINARIES", pinned_map)

    inline_semicolon = (
        "set -e; mkdir -p coverage; rm -rf coverage/perf.xcresult; "
        "xcodebuild test -scheme Perf -resultBundlePath coverage/perf.xcresult; "
        "xcrun xcresulttool get test-results summary --path coverage/perf.xcresult > coverage/perf.json"
    )
    inline_and_system = (
        "/bin/mkdir -p coverage && /bin/rm -rf ./coverage/perf.xcresult/ && "
        "/usr/bin/xcodebuild test -scheme Perf -resultBundlePath coverage/perf.xcresult && "
        "/usr/bin/xcrun xcresulttool get test-results summary --path=coverage/perf.xcresult > coverage/perf.json"
    )
    expected_semicolon = (
        f"set -e; {pinned_map['mkdir']} -p coverage; {pinned_map['rm']} -rf coverage/perf.xcresult; "
        f"{pinned_map['xcodebuild']} test -scheme Perf -resultBundlePath coverage/perf.xcresult; "
        f"{pinned_map['xcrun']} xcresulttool get test-results summary --path coverage/perf.xcresult > coverage/perf.json"
    )
    fake_home = tmp_path / "home"
    monkeypatch.setenv("HOME", str(fake_home))
    inline_tilde_and_fd = (
        "rm -rf coverage/perf.xcresult && "
        "xcodebuild test -scheme Perf -resultBundlePath coverage/perf.xcresult 2>coverage/xcode.log && "
        "xcrun xcresulttool get test-results summary --path coverage/perf.xcresult > ~/project/coverage/perf.json"
    )
    expected_tilde_and_fd = (
        f"{pinned_map['rm']} -rf coverage/perf.xcresult && "
        f"{pinned_map['xcodebuild']} test -scheme Perf -resultBundlePath coverage/perf.xcresult 2>coverage/xcode.log && "
        f"{pinned_map['xcrun']} xcresulttool get test-results summary --path coverage/perf.xcresult > {fake_home}/project/coverage/perf.json"
    )
    cases = [
        (
            ["xcodebuild", "test", "-scheme", "Perf"],
            [pinned_map["xcodebuild"], "test", "-scheme", "Perf"],
        ),
        (
            ["/usr/bin/xcodebuild", "test", "-scheme", "Perf"],
            ["/usr/bin/xcodebuild", "test", "-scheme", "Perf"],
        ),
        (
            ["xcrun", "xcodebuild", "test", "-scheme", "Perf"],
            [pinned_map["xcrun"], "xcodebuild", "test", "-scheme", "Perf"],
        ),
        (
            ["/usr/bin/xcrun", "xcodebuild", "test", "-scheme", "Perf"],
            ["/usr/bin/xcrun", "xcodebuild", "test", "-scheme", "Perf"],
        ),
        (
            ["sh", "-c", inline_semicolon],
            [pinned_map["sh"], "-c", expected_semicolon],
        ),
        (["/bin/sh", "-c", inline_and_system], ["/bin/sh", "-c", inline_and_system]),
        (
            ["sh", "-c", inline_tilde_and_fd],
            [pinned_map["sh"], "-c", expected_tilde_and_fd],
        ),
    ]
    seen_segments: list[list[str]] = []

    def capture_filters(cmd: list[str], directory: Path, language: str | None) -> None:
        seen_segments.append(cmd)
        suite_filters.reject_test_filters(cmd, directory, language)

    for command, expected in cases:
        result = performance_reports.prepare_performance_gate(
            "performance-xcode",
            command,
            tmp_path,
            "swift",
            capture_filters,
        )
        assert result == expected
    assert seen_segments[-1] == [
        "xcodebuild",
        "test",
        "-scheme",
        "Perf",
        "-resultBundlePath",
        "coverage/perf.xcresult",
    ]


def test_performance_xcode_rejects_repo_local_path_shadowing(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import os

    import performance_reports
    import suite_filters

    (tmp_path / "hard-eng.gates.json").write_text("{}")
    package = tmp_path / "ios"
    other_cwd = tmp_path / "elsewhere"
    for folder in (tmp_path / "bin", package / "bin", other_cwd):
        folder.mkdir(parents=True)
    for target in (
        tmp_path / "bin/xcodebuild",
        tmp_path / "bin/xcrun",
        package / "xcodebuild",
        package / "bin/xcodebuild",
    ):
        target.write_text("#!/bin/sh\nexit 0\n")
        target.chmod(0o755)

    monkeypatch.setenv("HOME", str(tmp_path))
    monkeypatch.chdir(other_cwd)
    base_path = f"/usr/bin{os.pathsep}/bin"
    shadow_cases = [
        (f"{tmp_path / 'bin'}{os.pathsep}{base_path}", ["xcodebuild", "test"]),
        (
            f"{tmp_path / 'bin'}{os.pathsep}{base_path}",
            [
                "sh",
                "-c",
                "rm -rf p.xcresult && xcodebuild test -resultBundlePath p.xcresult",
            ],
        ),
        (f"{tmp_path / 'bin'}{os.pathsep}{base_path}", ["xcrun", "xcodebuild", "test"]),
        (f".{os.pathsep}{base_path}", ["xcodebuild", "test"]),
        (f"bin{os.pathsep}{base_path}", ["xcodebuild", "test"]),
        (f"~+/bin{os.pathsep}{base_path}", ["xcodebuild", "test"]),
        (f"~/ios/bin{os.pathsep}{base_path}", ["xcodebuild", "test"]),
    ]
    for path_value, command in shadow_cases:
        monkeypatch.setenv("PATH", path_value)
        with pytest.raises(ValueError, match="resolves inside the repository"):
            performance_reports.prepare_performance_gate(
                "performance-xcode",
                command,
                package,
                "swift",
                suite_filters.reject_test_filters,
            )


def test_skipped_performance_tests_are_never_recorded_or_forgiven_as_debt(
    tmp_path: Path,
) -> None:
    junit_gate: Gate = {
        "name": "performance",
        "role": "performance",
        "command": ["pytest", "tests/performance"],
        "report": {"type": "performance-junit", "path": "perf.xml"},
    }
    group: Group = {"path": ".", "checks": [junit_gate]}
    skip_error = (
        "HE-PERFORMANCE-SUITE: Performance tests must not be skipped: test_slow\n"
    )
    assert (
        debt.record(tmp_path, [group], {"./performance"}, {"./performance": skip_error})
        == 1
    )
    assert not (tmp_path / debt.DEBT_FILE).exists()

    (tmp_path / debt.DEBT_FILE).write_text(
        json.dumps({"version": 1, "gates": {"./performance": {skip_error.strip(): 1}}})
    )
    assert debt.judge(tmp_path, group, junit_gate, True, skip_error) is True
    (tmp_path / debt.DEBT_FILE).unlink()

    (tmp_path / "perf.xml").write_text(
        '<testsuite><testcase name="test_budget"><failure/></testcase>'
        '<testcase name="test_slow"><skipped/></testcase></testsuite>'
    )
    budget_fail = "FAILED tests/performance/test_budget.py - over budget\n"
    assert (
        debt.record(
            tmp_path, [group], {"./performance"}, {"./performance": budget_fail}
        )
        == 1
    )
    assert not (tmp_path / debt.DEBT_FILE).exists()

    (tmp_path / debt.DEBT_FILE).write_text(
        json.dumps({"version": 1, "gates": {"./performance": {budget_fail.strip(): 1}}})
    )
    assert debt.judge(tmp_path, group, junit_gate, True, budget_fail) is True

    xcode_path = write_json(tmp_path / "xcode.json", xcode_summary(skippedTests=1))
    xcode_gate: Gate = {
        "name": "performance",
        "role": "performance",
        "command": ["xcodebuild", "test"],
        "report": {"type": "performance-xcode", "path": xcode_path.name},
    }
    assert (
        debt.judge(
            tmp_path,
            {"path": ".", "checks": [xcode_gate]},
            xcode_gate,
            True,
            budget_fail,
        )
        is True
    )
    dart_path = dart_report(
        tmp_path / "dart.jsonl",
        [
            {"type": "testStart", "test": {"id": 1, "name": "skipped bench"}},
            {"type": "testDone", "testID": 1, "skipped": True, "hidden": False},
            {"type": "done", "success": True},
        ],
    )
    dart_gate: Gate = {
        "name": "performance",
        "role": "performance",
        "command": ["flutter", "test"],
        "report": {"type": "performance-dart", "path": dart_path.name},
    }
    assert (
        debt.judge(
            tmp_path,
            {"path": ".", "checks": [dart_gate]},
            dart_gate,
            True,
            budget_fail,
        )
        is True
    )

    custom_role_gate: Gate = {
        "name": "extra-perf",
        "role": "benchmarks",
        "command": ["pytest", "tests/benchmarks"],
        "report": {"type": "performance-junit", "path": "perf.xml"},
    }
    custom_group: Group = {"path": ".", "checks": [custom_role_gate]}
    (tmp_path / debt.DEBT_FILE).unlink()
    assert (
        debt.record(
            tmp_path, [custom_group], {"./extra-perf"}, {"./extra-perf": skip_error}
        )
        == 1
    )
    assert not (tmp_path / debt.DEBT_FILE).exists()
    assert (
        debt.record(
            tmp_path, [custom_group], {"./extra-perf"}, {"./extra-perf": budget_fail}
        )
        == 1
    )
    assert not (tmp_path / debt.DEBT_FILE).exists()
    (tmp_path / debt.DEBT_FILE).write_text(
        json.dumps({"version": 1, "gates": {"./extra-perf": {budget_fail.strip(): 1}}})
    )
    assert (
        debt.judge(tmp_path, custom_group, custom_role_gate, True, budget_fail) is True
    )
