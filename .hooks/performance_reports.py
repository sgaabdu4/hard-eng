"""Validate performance test and deterministic budget reports."""

import json
import math
import xml.etree.ElementTree as ET
from collections.abc import Callable
from decimal import Decimal
from pathlib import Path

BUDGET_UNITS = frozenset(
    {
        "queries",
        "requests",
        "ops",
        "bytes",
        "allocations",
        "calls",
        "ratio",
        "cpu_ms",
        "wall_ms",
    }
)
PERFORMANCE_TEST_REPORTS = {
    "performance-junit": "junit",
    "performance-dart": "dart-tests",
    "performance-xcode": "xcode-tests",
}


def prepare_performance_gate(
    scanner: str,
    command: list[str],
    directory: Path,
    language: str | None,
    reject_filters: Callable[[list[str], Path, str | None], None],
) -> None:
    target_language = "swift" if scanner == "performance-xcode" else language
    reject_filters(command, directory, target_language)
    if scanner == "performance-xcode":
        return
    from gate_config import performance_suites

    for suite in performance_suites(command):
        if not (directory / suite).is_dir():
            raise ValueError(
                f"HE-PERFORMANCE-SUITE: {suite} does not exist; add a test there "
                "with a real workload and a time budget, or, after review, record a "
                "performance_exception and remove this check "
                "(.agents/skills/he/references/gates.md). "
                "A new project starts without one: the first code change adds it"
            )


def has_skipped_performance_tests(path: Path, report_type: str) -> bool:
    kind = PERFORMANCE_TEST_REPORTS.get(report_type)
    if kind is None or not path.is_file():
        return False
    from reports import reported_skips

    try:
        return bool(reported_skips(path, kind))
    except (OSError, ValueError, ET.ParseError):
        return False


def _load_json_object(path: Path, label: str) -> dict[str, object]:
    try:
        raw = path.read_text()
    except FileNotFoundError:
        raise ValueError(f"{label} is missing: {'/'.join(path.parts[-2:])}") from None
    data = json.loads(raw)
    if not isinstance(data, dict):
        raise TypeError(f"{label} must be a JSON object")
    return data


def _validate_test_performance(path: Path, kind: str) -> None:
    from reports import completed_tests, reported_skips

    if not completed_tests(path, kind):
        raise ValueError("No performance tests ran")
    if skipped := sorted(reported_skips(path, kind)):
        names = [name or "<unnamed>" for name in skipped]
        raise ValueError(
            f"HE-PERFORMANCE-SUITE: Performance tests must not be skipped: {', '.join(names)}"
        )


def validate_performance_junit(path: Path) -> None:
    _validate_test_performance(path, "junit")


def validate_performance_dart(path: Path) -> None:
    _validate_test_performance(path, "dart-tests")


def _require_xcode_int(summary: dict[str, object], field: str) -> int:
    if field not in summary:
        raise ValueError(f"Xcode performance report is missing required {field}")
    value = summary[field]
    if type(value) is not int:
        raise TypeError(f"Xcode performance report {field} must be an integer")
    return value


def validate_performance_xcode(path: Path) -> None:
    summary = _load_json_object(path, "Xcode performance report")
    if _require_xcode_int(summary, "skippedTests") < 0:
        raise ValueError("Xcode performance report has invalid skippedTests count")
    if _require_xcode_int(summary, "expectedFailures") != 0:
        raise ValueError("Xcode performance report must not contain expected failures")
    _validate_test_performance(path, "xcode-tests")


def _parse_number(
    value: object, field: str, *, positive: bool = False
) -> tuple[Decimal | None, str | None]:
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        return None, f"{field} must be a finite number"
    if isinstance(value, float) and not math.isfinite(value):
        return None, f"{field} must be a finite number"
    number = Decimal(str(value))
    if positive and number <= 0:
        return None, f"{field} must be positive"
    if number < 0:
        return None, f"{field} must be non-negative"
    return number, None


def _format_ratio(ratio: Decimal, max_ratio: Decimal) -> str:
    rounded = f"{ratio:.2f}"
    return rounded if Decimal(rounded) > max_ratio else f"{ratio:.6g}"


def _scale_ratio_violation(
    name: str,
    unit: str,
    small_n: Decimal,
    small_actual: Decimal,
    large_n: Decimal,
    large_actual: Decimal,
    max_ratio: Decimal,
) -> list[str]:
    prefix = f"{name}: scaling N={small_n:g}->{large_n:g}"
    if small_actual == 0:
        if large_actual > 0:
            return [
                f"{prefix} grew from 0 to {large_actual:g} {unit} (max_ratio {max_ratio:g}x)"
            ]
        if Decimal(1) > max_ratio:
            return [
                f"{prefix} ratio 1.00x exceeds max_ratio {max_ratio:g}x (0 -> 0 {unit})"
            ]
        return []
    if large_actual > small_actual * max_ratio:
        shown = _format_ratio(large_actual / small_actual, max_ratio)
        return [
            f"{prefix} ratio {shown}x exceeds max_ratio {max_ratio:g}x ({small_actual:g} -> {large_actual:g} {unit})"
        ]
    return []


def _collect_scale_issues(name: str, unit: str, entry: dict[str, object]) -> list[str]:
    has_small, has_large = "scale_small" in entry, "scale_large" in entry
    if not has_small and not has_large:
        return []
    if has_small != has_large:
        return [f"{name}: scale_small and scale_large must both be present"]
    small, large = entry["scale_small"], entry["scale_large"]
    if not isinstance(small, dict) or not isinstance(large, dict):
        return [f"{name}: scale_small and scale_large must be objects"]
    parsed = (
        _parse_number(small.get("n"), f"{name}.scale_small.n", positive=True),
        _parse_number(small.get("actual"), f"{name}.scale_small.actual"),
        _parse_number(large.get("n"), f"{name}.scale_large.n", positive=True),
        _parse_number(large.get("actual"), f"{name}.scale_large.actual"),
        _parse_number(
            large.get("max_ratio"), f"{name}.scale_large.max_ratio", positive=True
        ),
    )
    errors = [error for _, error in parsed if error is not None]
    if errors:
        return errors
    small_n, small_actual, large_n, large_actual, max_ratio = (
        value for value, _ in parsed if value is not None
    )
    if large_n <= small_n:
        return [f"{name}: scale_large.n must exceed scale_small.n"]
    return _scale_ratio_violation(
        name, unit, small_n, small_actual, large_n, large_actual, max_ratio
    )


def _metric_identity(
    entry: dict[str, object], index: int, seen: set[str]
) -> tuple[str, list[str]]:
    raw_name = entry.get("name")
    if not isinstance(raw_name, str) or not (name := raw_name.strip()):
        return f"metric[{index}]", [
            "Performance budget metric requires a nonblank name"
        ]
    if name in seen:
        return name, [f"Duplicate performance budget metric: {name}"]
    seen.add(name)
    return name, []


def _collect_metric_issues(entry: object, index: int, seen: set[str]) -> list[str]:
    if not isinstance(entry, dict):
        return ["Each performance budget metric must be an object"]
    name, issues = _metric_identity(entry, index, seen)
    unit = entry.get("unit")
    if isinstance(unit, str) and unit in BUDGET_UNITS:
        unit_text = unit
    else:
        issues.append(f"{name}: unsupported performance budget unit {unit!r}")
        unit_text = "units"
    actual, actual_error = _parse_number(entry.get("actual"), f"{name}.actual")
    budget, budget_error = _parse_number(entry.get("budget"), f"{name}.budget")
    if actual_error is not None:
        issues.append(actual_error)
    if budget_error is not None:
        issues.append(budget_error)
    if actual is not None and budget is not None and actual > budget:
        issues.append(
            f"{name}: {actual:g} {unit_text} exceeds budget {budget:g} {unit_text}"
        )
    issues.extend(_collect_scale_issues(name, unit_text, entry))
    return issues


def _collect_budget_issues(metrics: list[object]) -> list[str]:
    seen: set[str] = set()
    issues: list[str] = []
    for index, entry in enumerate(metrics):
        issues.extend(_collect_metric_issues(entry, index, seen))
    return issues


def validate_performance_budget(path: Path) -> None:
    report = _load_json_object(path, "Performance budget report")
    version = report.get("version")
    if type(version) is not int or version != 1:
        raise ValueError("Performance budget report requires version 1")
    metrics = report.get("metrics")
    if not isinstance(metrics, list) or not metrics:
        raise ValueError("Performance budget report requires a nonempty metrics list")
    if issues := _collect_budget_issues(metrics):
        raise ValueError("Performance budget failed: " + "; ".join(issues))


def performance_budget_findings(path: Path) -> list[str]:
    try:
        report = json.loads(path.read_text())
    except (OSError, ValueError):
        return []
    if (
        not isinstance(report, dict)
        or type(report.get("version")) is not int
        or report["version"] != 1
    ):
        return []
    metrics = report.get("metrics")
    return _collect_budget_issues(metrics) if isinstance(metrics, list) else []


def _xcode_failure_line(item: object) -> str | None:
    if not isinstance(item, dict):
        return None
    name = str(item.get("testName") or item.get("testIdentifierString") or "").strip()
    target = str(item.get("targetName") or "").strip()
    text = " ".join(str(item.get("failureText") or "").split())
    label = f"{target} {name}".strip() or "XCTest failure"
    return f"{label}: {text}" if text else label


def performance_xcode_findings(path: Path) -> list[str]:
    try:
        summary = json.loads(path.read_text())
    except (OSError, ValueError):
        return []
    if not isinstance(summary, dict):
        return []
    lines: list[str] = []
    failures = summary.get("testFailures")
    if isinstance(failures, list):
        lines.extend(line for item in failures if (line := _xcode_failure_line(item)))
    skipped = summary.get("skippedTests", 0)
    if type(skipped) is int and skipped > 0:
        lines.append(f"skipped tests: {skipped}")
    failed = summary.get("failedTests", 0)
    if not lines and type(failed) is int and failed > 0:
        lines.append(f"failed tests: {failed}")
    return lines
