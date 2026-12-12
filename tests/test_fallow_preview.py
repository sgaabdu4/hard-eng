"""#1048: a Fallow gate that the failed tests block still shows its coverage-free findings, and stays blocked."""

from pathlib import Path

import gate_schedule
import pytest
from gate_config import Gate, Group
from project_files import KEPT, keeping

FALLOW: Gate = {
    "name": "fallow",
    "role": "dead-code-duplicates",
    "command": [
        "bunx",
        "fallow",
        "--coverage",
        "coverage/lcov.info",
        "--format",
        "json",
    ],
    "report": {"type": "fallow", "path": "coverage/fallow.json"},
}


def blocked_run(root: Path, gate: Gate) -> tuple[bool, list[tuple[Gate, bool]]]:
    group: Group = {"path": "web", "checks": [gate]}
    (root / "web").mkdir(exist_ok=True)
    seen: list[tuple[Gate, bool]] = []

    def run(_group: Group, ran: Gate) -> bool:
        seen.append((ran, gate_schedule.STATIC_RUN.is_set()))
        return True

    with keeping("references"):
        KEPT["references"][("freshness base",)] = (root, "")
        blocked = gate_schedule.start(run, "web/tests")(group, gate)
    return blocked, seen


def test_a_blocked_fallow_gate_prints_a_coverage_free_preview(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    blocked, seen = blocked_run(tmp_path, FALLOW)
    shown = capsys.readouterr().out
    assert blocked is True
    assert "BLOCKED fallow: it reads the coverage of web/tests, which failed" in shown
    assert "fallow: preview; coverage scores not checked" in shown
    [(preview, static)] = seen
    assert "--coverage" not in preview["command"]
    assert static and not gate_schedule.STATIC_RUN.is_set()


def test_a_coverage_reader_that_needs_coverage_gets_no_preview(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    decimate: Gate = {
        "name": "decimate",
        "command": ["dart-decimate"],
        "report": {"type": "dart-decimate", "path": "coverage/decimate.json"},
    }
    blocked, seen = blocked_run(tmp_path, decimate)
    assert blocked is True and seen == []
    assert "preview" not in capsys.readouterr().out
