"""#1048: a Fallow gate that the failed tests block still shows its coverage-free findings, and stays blocked."""

import json
import sys
from pathlib import Path
from types import ModuleType

import gate_schedule
import pytest
from conftest import gate
from gate_config import Gate, Group
from project_files import KEPT, keeping
from test_gate_speed import packages
from tool_setup import TOOL_VERSIONS

FALLOW: Gate = {
    "name": "fallow",
    "role": "dead-code-duplicates",
    "command": [
        "bunx",
        f"fallow@{TOOL_VERSIONS['fallow']}",
        "--coverage",
        "coverage/lcov.info",
        "--only",
        "dead-code,dupes,health",
        "--fail-on-issues",
    ],
    "report": {"type": "fallow", "path": "coverage/fallow.json"},
}
FINDING = "src/main.ts:3 unused export: helper"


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


def test_a_fallow_gate_run_as_a_bun_script_gets_a_preview(tmp_path: Path) -> None:
    """`bun <script>` is a gate form the check accepts, as `bun run <script>` is."""
    (tmp_path / "web").mkdir()
    script = "fallow --coverage coverage/lcov.info --only dead-code --fail-on-issues"
    (tmp_path / "web/package.json").write_text(
        json.dumps({"scripts": {"audit:fallow": script}})
    )
    blocked, seen = blocked_run(
        tmp_path, {**FALLOW, "command": ["bun", "audit:fallow"]}
    )
    assert blocked is True
    [(preview, _static)] = seen
    assert preview["command"] == ["fallow", "--only", "dead-code", "--fail-on-issues"]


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


def nothing(*_arguments: object) -> None:
    return None


def test_a_full_check_prints_the_preview_findings_and_fails_only_on_the_tests(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    real = runner.prepare_command

    def prepare(group: Group, gate: Gate, *arguments: object) -> list[str]:
        if gate["name"] == "fallow-preview":
            return [sys.executable, "-c", f"print({FINDING!r});raise SystemExit(1)"]
        return real(group, gate, *arguments)

    monkeypatch.setattr(runner, "prepare_command", prepare)
    monkeypatch.setattr(runner, "judge_settings", nothing)
    monkeypatch.setattr(runner, "provision_tools", nothing)
    tests = gate(
        "tests",
        "raise SystemExit(1)",
        role="tests",
        report={
            "type": "python-tests",
            "tests": "coverage/junit.xml",
            "coverage": "coverage/coverage.json",
        },
    )
    packages(
        tmp_path,
        monkeypatch,
        {"path": "web", "depends_on": [], "checks": [tests, FALLOW]},
    )
    assert runner.check() == 1
    assert FINDING in capsys.readouterr().out
    assert set(runner.FAILED_GATES) == {"web/tests"}
