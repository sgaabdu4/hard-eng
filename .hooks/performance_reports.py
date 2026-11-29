"""Validate performance test and deterministic budget reports."""

import json
import math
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
        raise ValueError(f"Performance tests must not be skipped: {', '.join(names)}")


def validate_performance_junit(path: Path) -> None:
    _validate_test_performance(path, "junit")


def validate_performance_dart(path: Path) -> None:
    _validate_test_performance(path, "dart-tests")


def validate_performance_xcode(path: Path) -> None:
    summary = _load_json_object(path, "Xcode performance report")
    skipped = summary.get("skippedTests", 0)
    if type(skipped) is not int or skipped < 0:
        raise ValueError("Xcode performance report has invalid skippedTests count")
    expected = summary.get("expectedFailures", 0)
    if type(expected) is not int or expected != 0:
        raise ValueError("Xcode performance report must not contain expected failures")
    _validate_test_performance(path, "xcode-tests")


def _finite_number(value: object, field: str, *, positive: bool = False) -> float:
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        raise TypeError(f"{field} must be a finite number")
    number = float(value)
    if not math.isfinite(number):
        raise ValueError(f"{field} must be a finite number")
    if positive and number <= 0:
        raise ValueError(f"{field} must be positive")
    if number < 0:
        raise ValueError(f"{field} must be non-negative")
    return number


def _scale_ratio_violation(
    name: str,
    unit: str,
    small_n: float,
    small_actual: float,
    large_n: float,
    large_actual: float,
    max_ratio: float,
) -> list[str]:
    prefix = f"{name}: scaling N={small_n:g}->{large_n:g}"
    if small_actual == 0:
        if large_actual > 0:
            return [
                f"{prefix} grew from 0 to {large_actual:g} {unit} (max_ratio {max_ratio:g}x)"
            ]
        if 1.0 > max_ratio:
            return [
                f"{prefix} ratio 1.00x exceeds max_ratio {max_ratio:g}x (0 -> 0 {unit})"
            ]
        return []
    ratio = large_actual / small_actual
    if not math.isfinite(ratio) or ratio > max_ratio:
        return [
            f"{prefix} ratio {ratio:.2f}x exceeds max_ratio {max_ratio:g}x ({small_actual:g} -> {large_actual:g} {unit})"
        ]
    return []


def _scale_violations(name: str, unit: str, entry: dict[str, object]) -> list[str]:
    has_small, has_large = "scale_small" in entry, "scale_large" in entry
    if not has_small and not has_large:
        return []
    if has_small != has_large:
        raise ValueError(f"{name}: scale_small and scale_large must both be present")
    small, large = entry["scale_small"], entry["scale_large"]
    if not isinstance(small, dict) or not isinstance(large, dict):
        raise TypeError(f"{name}: scale_small and scale_large must be objects")
    small_n = _finite_number(small.get("n"), f"{name}.scale_small.n", positive=True)
    small_actual = _finite_number(small.get("actual"), f"{name}.scale_small.actual")
    large_n = _finite_number(large.get("n"), f"{name}.scale_large.n", positive=True)
    large_actual = _finite_number(large.get("actual"), f"{name}.scale_large.actual")
    max_ratio = _finite_number(
        large.get("max_ratio"), f"{name}.scale_large.max_ratio", positive=True
    )
    if large_n <= small_n:
        raise ValueError(f"{name}: scale_large.n must exceed scale_small.n")
    return _scale_ratio_violation(
        name, unit, small_n, small_actual, large_n, large_actual, max_ratio
    )


def _metric_violations(entry: object, seen: set[str]) -> list[str]:
    if not isinstance(entry, dict):
        raise TypeError("Each performance budget metric must be an object")
    raw_name = entry.get("name")
    if not isinstance(raw_name, str) or not (name := raw_name.strip()):
        raise ValueError("Performance budget metric requires a nonblank name")
    if name in seen:
        raise ValueError(f"Duplicate performance budget metric: {name}")
    seen.add(name)
    unit = entry.get("unit")
    if not isinstance(unit, str) or unit not in BUDGET_UNITS:
        raise ValueError(f"{name}: unsupported performance budget unit {unit!r}")
    actual = _finite_number(entry.get("actual"), f"{name}.actual")
    budget = _finite_number(entry.get("budget"), f"{name}.budget")
    violations: list[str] = []
    if actual > budget:
        violations.append(f"{name}: {actual:g} {unit} exceeds budget {budget:g} {unit}")
    violations.extend(_scale_violations(name, unit, entry))
    return violations


def validate_performance_budget(path: Path) -> None:
    report = _load_json_object(path, "Performance budget report")
    version = report.get("version")
    if type(version) is not int or version != 1:
        raise ValueError("Performance budget report requires version 1")
    metrics = report.get("metrics")
    if not isinstance(metrics, list) or not metrics:
        raise ValueError("Performance budget report requires a nonempty metrics list")
    seen: set[str] = set()
    violations: list[str] = []
    for entry in metrics:
        violations.extend(_metric_violations(entry, seen))
    if violations:
        raise ValueError("Performance budget failed: " + "; ".join(violations))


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
    if not isinstance(metrics, list):
        return []
    seen: set[str] = set()
    findings: list[str] = []
    for entry in metrics:
        try:
            findings.extend(_metric_violations(entry, seen))
        except (ValueError, TypeError):
            continue
    return findings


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
