"""A gate that stops at its time limit is not judged, so it adds no debt and keeps its recorded lines (#1195)."""

import json
import sys
import threading
from pathlib import Path
from types import ModuleType

import debt
import gate_times
import pytest
from conftest import commit, git
from gate_config import Gate, Group
from test_basic_mode import no_provisioning

PROGRESS = "Scanning 3 files tracked by git with 2 Code rules:"
STOPS = f"import time; print({PROGRESS!r}, flush=True); time.sleep(30)"


def finds(*lines: str) -> str:
    return f"import sys; print({chr(10).join(lines)!r}); sys.exit(1)"


def check(name: str, code: str, role: str = "lint") -> Gate:
    return {"name": name, "role": role, "command": [sys.executable, "-c", code]}


def one_second(_root: Path) -> float:
    return 1.0


def test_a_first_adopt_writes_no_record_when_a_gate_stops_at_its_limit(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    (tmp_path / "hard-eng.gates.json").write_text(
        json.dumps({"packages": [], "shared": [check("security", STOPS)]})
    )
    git(tmp_path, "config", "user.name", "Fixture")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    commit(tmp_path, "baseline")
    monkeypatch.setattr(gate_times, "STOPPED_AT_LIMIT", set())
    monkeypatch.setattr(runner, "provision_tools", no_provisioning)
    monkeypatch.setattr(gate_times, "gate_budget", one_second)
    debt.OUTPUTS.clear()
    assert runner.adopt() == 1
    assert gate_times.STOPPED_AT_LIMIT == {"./security"}
    assert not (tmp_path / debt.DEBT_FILE).exists()
    out = capsys.readouterr().out
    assert "fix them first: ./security" in out
    assert "security stopped at its limit" in out
    assert "; run it alone: `" in out


@pytest.mark.parametrize("role", ["lint", "performance"])
def test_a_record_stays_as_it_is_when_a_gate_stops_at_its_limit(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    role: str,
) -> None:
    monkeypatch.setattr(gate_times, "STOPPED_AT_LIMIT", set())
    security = check("security", STOPS, role)
    lint = check("lint", finds("b.py:1 kept"))
    group: Group = {"path": ".", "checks": [security, lint]}
    recorded = {"./security": "a.py:1 old\n", "./lint": "b.py:1 kept\nc.py:1 fixed\n"}
    assert debt.record(tmp_path, [group], set(recorded), recorded) == 0
    before = (tmp_path / debt.DEBT_FILE).read_bytes()
    debt.OUTPUTS.clear()
    runner.FAILED_GATES.clear()
    runner.RECORDING.set()
    try:
        for gate in (security, lint):
            runner.run_gate(group, gate, 1.0, threading.Lock())
    finally:
        runner.RECORDING.clear()
    assert gate_times.STOPPED_AT_LIMIT == {"./security"}
    failed = set(runner.FAILED_GATES)
    assert debt.record(tmp_path, [group], failed, debt.OUTPUTS) == 1
    assert (tmp_path / debt.DEBT_FILE).read_bytes() == before
    assert "fix them first: ./security" in capsys.readouterr().out
