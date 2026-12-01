"""A Semgrep scan that ran out of time on named files runs again, unchanged, and a file fails the gate only when every scan ran out of time on it."""

import json
from contextlib import nullcontext
from pathlib import Path
from types import ModuleType, SimpleNamespace
from typing import IO, NamedTuple

import pytest
from gate_config import Gate, Group, JsonObject, JsonValue

SCAN = [
    "semgrep",
    "scan",
    "--config",
    "p/default",
    "--jobs",
    "2",
    "--error",
    "--strict",
    "--time",
    "--json",
    "--output",
    "coverage/semgrep.json",
    ".",
]
FINDING: JsonObject = {
    "check_id": "rule",
    "path": "a.py",
    "start": {"line": 3},
    "extra": {"message": "Compile this constant regex"},
}


def report(
    scanned: list[str],
    timed_out: list[JsonValue] | None = None,
    results: list[JsonValue] | None = None,
    errors: list[JsonValue] | None = None,
    skipped_rules: list[JsonValue] | None = None,
) -> JsonObject:
    return {
        "results": results or [],
        "errors": errors or [],
        "skipped_rules": skipped_rules or [],
        "paths": {"scanned": [name for name in scanned]},
        "time": {
            "rules": ["rule"],
            "targets": [{"path": name, "num_bytes": 10} for name in scanned],
            "fixpoint_timeouts": timed_out or [],
        },
    }


def timeout(name: str | None) -> JsonObject:
    return {"error_type": "Fixpoint timeout", "location": {"path": name}}


class Scan(NamedTuple):
    """What the stand-in for Semgrep does in one scan: the report that it writes, or None for no report, its exit code and its log."""

    document: JsonObject | None
    code: int = 0
    log: str = "Scan Status\nScan Summary\n"


def gate_run(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch, script: list[Scan]
) -> tuple[bool, list[list[str]]]:
    """Run the security gate with a stand-in for Semgrep that answers each scan from the script."""
    seen: list[list[str]] = []

    def scan(
        _group: Group,
        _gate: Gate,
        command: list[str],
        directory: Path,
        _timeout: float,
        _stdout: object,
        log: IO[str],
    ) -> object:
        seen.append(command)
        step = script[len(seen) - 1]
        if step.document is not None:
            path = directory / command[command.index("--output") + 1]
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(json.dumps(step.document))
        log.write(step.log)
        return SimpleNamespace(returncode=step.code)

    gate: Gate = {
        "name": "security",
        "role": "security",
        "command": SCAN,
        "report": {"type": "semgrep", "path": "coverage/semgrep.json"},
    }
    group: Group = {"path": ".", "checks": [gate]}
    monkeypatch.setattr(runner, "run_projects", scan)
    return runner.run_limited_gate(group, gate, 60, nullcontext(), [group]), seen


def kept_timeouts(runner: ModuleType) -> JsonValue:
    kept = json.loads((runner.ROOT / "coverage/semgrep.json").read_text())
    return kept["time"]["fixpoint_timeouts"]


BOTH = ["a.py", "b.py"]
ON_A = Scan(report(BOTH, [timeout("a.py")]))
ON_B = Scan(report(BOTH, [timeout("b.py")]))
CLEAN = Scan(report(BOTH))


def test_a_file_that_one_scan_ran_out_of_time_on_passes_when_the_next_scan_analyses_it(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    failed, seen = gate_run(runner, monkeypatch, [ON_A, CLEAN])
    printed = capsys.readouterr().out
    assert not failed
    assert seen == [seen[0], seen[0]]
    assert (
        "Semgrep ran out of time on a.py; scan 2 of 3 with the same command" in printed
    )
    assert printed.count("Scan Summary") == 1


def test_scans_that_run_out_of_time_on_different_files_settle_each_other(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    failed, seen = gate_run(runner, monkeypatch, [ON_A, ON_B])
    assert not failed
    assert len(seen) == 2
    assert kept_timeouts(runner) == []


def test_a_file_that_every_scan_ran_out_of_time_on_fails_and_the_message_counts_the_scans(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    on_both = Scan(report(BOTH, [timeout("a.py"), timeout("b.py")]))
    failed, seen = gate_run(runner, monkeypatch, [ON_A, on_both, ON_A])
    assert failed
    assert len(seen) == 3
    assert kept_timeouts(runner) == [timeout("a.py")]
    assert "Semgrep ran out of time on a.py in all 3 scans" in capsys.readouterr().out


def test_a_file_that_an_earlier_scan_did_not_scan_is_not_settled_by_that_scan(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    only_a = Scan(report(["a.py"], [timeout("a.py")]))
    failed, seen = gate_run(runner, monkeypatch, [only_a, ON_B, ON_B])
    assert failed
    assert len(seen) == 3
    assert kept_timeouts(runner) == [timeout("b.py")]


def test_a_finding_in_a_later_scan_fails_the_gate_with_that_finding(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    found = Scan(report(BOTH, results=[FINDING]), 1)
    failed, seen = gate_run(runner, monkeypatch, [ON_A, found])
    assert failed
    assert len(seen) == 2
    assert "a.py:3 rule Compile this constant regex" in capsys.readouterr().out


ON_A_ONLY: list[JsonValue] = [timeout("a.py")]


@pytest.mark.parametrize(
    "first",
    [
        pytest.param(Scan(report(BOTH, [timeout(None)])), id="a-timeout-with-no-file"),
        pytest.param(Scan(report(BOTH, ON_A_ONLY, [FINDING]), 1), id="a-finding-too"),
        pytest.param(Scan(report(BOTH, ON_A_ONLY), 2), id="a-scan-that-failed"),
        pytest.param(
            Scan(
                report(
                    BOTH, ON_A_ONLY, errors=[{"type": "OutOfMemory", "path": "b.py"}]
                )
            ),
            id="a-scan-error-too",
        ),
        pytest.param(
            Scan(report(BOTH, ON_A_ONLY, skipped_rules=["rule"])),
            id="a-skipped-rule-too",
        ),
        pytest.param(Scan(report(BOTH, ON_A_ONLY), log=""), id="a-log-with-no-summary"),
    ],
)
def test_a_scan_that_one_more_scan_cannot_settle_fails_with_no_second_scan(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch, first: Scan
) -> None:
    failed, seen = gate_run(runner, monkeypatch, [first])
    assert failed
    assert len(seen) == 1


def test_a_later_scan_that_stops_early_leaves_no_report_or_log_of_the_scan_before(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    failed, seen = gate_run(runner, monkeypatch, [ON_A, Scan(None, 2, "crash\n")])
    assert failed
    assert len(seen) == 2
    assert not (runner.ROOT / "coverage/semgrep.json").exists()
    assert "Scan Summary" not in capsys.readouterr().out


def test_a_scan_with_no_timeout_runs_once(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    failed, seen = gate_run(runner, monkeypatch, [CLEAN])
    assert not failed
    assert len(seen) == 1
