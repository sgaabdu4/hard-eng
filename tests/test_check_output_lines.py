import io
import sys
import time
from pathlib import Path
from types import ModuleType

import pytest
from conftest import configure
from gate_config import Gate, Group

NAMES = [f"quick-{number}" for number in range(6)]
NO_NEWLINE = "import sys; sys.stdout.write('done')"


class SlowOutput(io.StringIO):
    """A terminal that takes a moment for each write, as a busy runner's log does."""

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
