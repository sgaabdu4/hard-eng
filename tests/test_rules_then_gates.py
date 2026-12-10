"""#1074: rule findings wait until the gates have run, so one check shows both."""

from pathlib import Path
from types import ModuleType

import pytest
from conftest import configure, gate

NEW_FAULT = "print('late.py:1:1: F1 a new fault'); raise SystemExit(1)"


def test_the_full_check_runs_the_gates_when_rule_findings_exist(
    runner: ModuleType, tmp_path: Path, capfd: pytest.CaptureFixture[str]
) -> None:
    configure(tmp_path, [gate("lint", NEW_FAULT, role="lint")])
    (tmp_path / "old.py").write_text("value = 1  # TODO old\n")
    assert runner.check(quick=False) == 1
    shown = capfd.readouterr()
    assert "late.py:1:1: F1 a new fault" in shown.out
    assert "old.py:1 holds a TODO marker" in shown.err


def test_a_gate_configuration_that_does_not_load_still_stops_first(
    runner: ModuleType, tmp_path: Path
) -> None:
    (tmp_path / "hard-eng.gates.json").write_text("{")
    (tmp_path / "old.py").write_text("value = 1  # TODO old\n")
    with pytest.raises(ValueError, match="hard-eng.gates.json"):
        runner.check(quick=False)
