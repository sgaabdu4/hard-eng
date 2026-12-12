"""A run under a time limit prints its elapsed time against that limit."""

import re
import subprocess
import threading
from pathlib import Path
from types import ModuleType

import challenge
import dart_changed
import pytest
from conftest import commit, fake_cli, gate
from failed_gates import FAILED_COMMAND_LINE
from gate_config import Gate


def result(limit: str) -> str:
    return r"elapsed \d+\.\d{3}s; limit " + re.escape(limit) + r"s per command\)? @ \."


def test_a_gate_result_line_names_its_limit(
    runner: ModuleType, capsys: pytest.CaptureFixture[str]
) -> None:
    lock = threading.Lock()
    assert (
        runner.run_gate({"path": "."}, gate("passes", "print('ok')"), 5, lock) is False
    )
    assert runner.run_gate({"path": "."}, gate("fails", "raise SystemExit(2)"), 5, lock)
    slow = gate("slow", "import time;time.sleep(5)")
    assert runner.run_gate({"path": "."}, slow, 0.25, lock)
    out = capsys.readouterr().out
    assert re.search(r"PASS passes \(exit 0; " + result("5"), out), out
    assert re.search(r"FAIL fails \(exit 2; " + result("5"), out), out
    assert re.search(r"FAIL slow: .*; " + result("0.25"), out), out
    assert [name for name, _ in FAILED_COMMAND_LINE.findall(out)] == ["fails", "slow"]


def test_a_challenge_reviewer_run_names_its_limit(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    (branch / "extra.py").write_text("value = 2\n")
    commit(branch, "change")
    fake_cli(tmp_path / "bin", "codex", "VERDICT: clean")
    monkeypatch.setattr(challenge, "TIMEOUT_SECONDS", 1800)
    assert challenge.challenge(branch, None, "claude") == 0
    out = capsys.readouterr().out
    head = challenge.git_text(branch, "rev-parse", "HEAD")
    assert f"Independent review by codex at {head}: clean\n" in out
    assert re.search(r"(?m)^Review run by codex: elapsed \d+s of 1800s$", out), out


def test_a_timed_out_reviewer_run_names_its_limit(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    (branch / "extra.py").write_text("value = 2\n")
    commit(branch, "change")

    def time_out(*_args: object, **_kwargs: object) -> object:
        raise subprocess.TimeoutExpired(["codex"], 1800)

    monkeypatch.setattr(challenge, "run_in_group", time_out)
    challenge.challenge(branch, None, "claude")
    out = capsys.readouterr().out
    assert re.search(r"(?m)^Review run by codex: elapsed \d+s of 1800s$", out), out


def test_the_changed_dart_pass_names_its_limit(
    capsys: pytest.CaptureFixture[str],
) -> None:
    analysis: Gate = {"name": "dart", "command": list(dart_changed.DART_ANALYSIS[0])}
    assert dart_changed.changed_pass(analysis, ["lib/a.dart"], ".", lambda _: True, 7)
    out = capsys.readouterr().out
    assert re.search(r"elapsed \d+\.\d{3}s; limit 7s per command\) @ \.", out), out
