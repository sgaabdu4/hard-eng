import io
import sys
import time
from pathlib import Path
from types import ModuleType
from typing import override

import pytest
from conftest import configure, gate
from gate_config import Gate, Group

NAMES = [f"quick-{number}" for number in range(6)]
NO_NEWLINE = "import sys; sys.stdout.write('done')"


class SlowOutput(io.StringIO):
    """A terminal that takes a moment for each write, as a busy runner's log does."""

    @override
    def write(self, text: str) -> int:
        time.sleep(0.005)
        return super().write(text)


def test_gates_that_run_at_once_print_each_status_on_its_own_line(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    checks: list[Gate] = [
        {"name": name, "command": [sys.executable, "-c", NO_NEWLINE], "parallel": True}
        for name in NAMES
    ]
    configure(tmp_path, [dict(check) for check in checks])
    group: Group = {"path": ".", "checks": checks}
    shown = SlowOutput()
    monkeypatch.setattr(sys, "stdout", shown)
    runner.run_gates([group], 60, None)
    lines = shown.getvalue().splitlines()
    status = [line for line in lines if line.startswith(("CHECK ", "PASS ", "FAIL "))]
    assert [
        line for line in status if line.count(" @ ") + line.count("CHECK ") > 1
    ] == []
    assert (
        sorted(line.split()[1] for line in status if line.startswith("PASS ")) == NAMES
    )


class Writes(io.StringIO):
    """A terminal that keeps each write call apart."""

    def __init__(self) -> None:
        super().__init__()
        self.calls: list[str] = []

    @override
    def write(self, text: str) -> int:
        self.calls.append(text)
        return super().write(text)


def test_a_gate_output_block_reaches_the_terminal_in_one_write(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    (runner.ROOT / "lib").mkdir()
    (runner.ROOT / "lib" / "fixture.dart").write_text("void main() {}\n")
    events = (
        '{"type":"testStart","test":{"id":1,"name":"rejects malformed input"}}\n'
        '{"type":"error","testID":1,"error":"Expected valid input"}\n'
        '{"type":"testDone","testID":1,"result":"failure"}'
    )
    check = gate(
        "tests",
        f"import sys;print({events!r});sys.stderr.write('boom\\n');raise SystemExit(1)",
        role="tests",
        report={
            "type": "dart-tests",
            "tests": "coverage/tests.jsonl",
            "coverage": "coverage/lcov.info",
        },
    )
    configure(tmp_path, [check])
    shown = Writes()
    monkeypatch.setattr(sys, "stdout", shown)
    group = {"path": ".", "language": "dart", "sources": ["lib"], "checks": [check]}
    runner.run_gates([group], 60, None)
    [block] = [call for call in shown.calls if "OUTPUT " in call]
    assert block.startswith("OUTPUT ./tests\nboom\n")
    assert "Dart test failure: rejects malformed input: Expected valid input" in block


def test_plain_prints_of_gates_that_run_at_once_stand_on_their_own_lines(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    from gate_schedule import run_checks

    group: Group = {
        "path": ".",
        "checks": [
            {"name": name, "command": ["true"], "parallel": True} for name in NAMES
        ],
    }
    shown = SlowOutput()
    monkeypatch.setattr(sys, "stdout", shown)

    def run(_group: Group, gate: Gate) -> bool:
        print(f"DEBT {gate['name']} keeps its recorded findings")
        return False

    def leave(_group: Group, _gate: Gate) -> bool:
        sys.stdout.write("left with no newline")
        return False

    assert run_checks([(group, gate) for gate in group["checks"]], run, []) is False
    assert run_checks([(group, group["checks"][0])], leave, []) is False
    assert sys.stdout is shown
    assert sorted(shown.getvalue().splitlines()) == sorted(
        [f"DEBT {name} keeps its recorded findings" for name in NAMES]
        + ["left with no newline"]
    )
