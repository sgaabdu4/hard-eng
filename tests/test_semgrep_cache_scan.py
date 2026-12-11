"""A scan that the gate store cuts finds what a whole scan finds, with real Semgrep: ignored files stay ignored, a changed file is scanned and a rules change scans every file."""

import json
import os
import threading
from types import ModuleType

import gate_config
import pytest
from conftest import CACHED_ROLES
from gate_config import Gate, Group
from tool_setup import TOOL_VERSIONS

RULES = """rules:
  - id: no-eval
    languages: [python]
    severity: ERROR
    message: No eval
    pattern: eval(...)
"""
EXEC_RULE = """  - id: no-exec
    languages: [python]
    severity: ERROR
    message: No exec
    pattern: exec(...)
"""
SECURITY: Gate = {
    "name": "security",
    "role": "security",
    "command": [
        "uvx",
        f"semgrep@{TOOL_VERSIONS['semgrep']}",
        "scan",
        "--config",
        "rules.yml",
        "--metrics=off",
        "--error",
        "--time",
        "--json",
        "--output",
        "coverage/semgrep.json",
        ".",
    ],
    "report": {"type": "semgrep", "path": "coverage/semgrep.json"},
}
GROUP: Group = {"path": ".", "checks": [SECURITY]}


def scan(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch, cached: bool
) -> tuple[bool, set[tuple[str, str]]]:
    monkeypatch.setattr(
        gate_config, "CACHED_ROLES", CACHED_ROLES if cached else frozenset()
    )
    failed = runner.run_gate(GROUP, SECURITY, 600, threading.Lock(), [GROUP], None)
    report = json.loads((runner.ROOT / "coverage/semgrep.json").read_text())
    found = {
        (result["path"], result["check_id"].rsplit(".", 1)[-1])
        for result in report["results"]
    }
    return failed, found


def test_a_cut_scan_finds_what_a_whole_scan_finds(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    import gate_cache

    root = runner.ROOT
    for name in list(os.environ):
        if name.startswith("SEMGREP_"):
            monkeypatch.delenv(name)
    (root / "rules.yml").write_text(RULES)
    (root / ".gitignore").write_text("built.py\ncoverage/\n")
    (root / ".semgrepignore").write_text("skipped/\n")
    (root / "built.py").write_text("eval(input())\n")
    (root / "skipped").mkdir()
    (root / "skipped/held.py").write_text("eval(input())\n")
    (root / "changed.py").write_text("A = 1\n")
    (root / "unchanged.py").write_text("exec(input())\n")
    for number in range(60):
        (root / f"clean_module_{number:02}.py").write_text(f"C = {number}\n")
    monkeypatch.setattr(gate_cache, "MAX_EXCLUDE_BYTES", 1000)

    assert scan(runner, monkeypatch, True) == (False, set())
    (root / "changed.py").write_text("eval(input())\n")
    cut = scan(runner, monkeypatch, True)
    assert "this scan names only the other" in capsys.readouterr().out
    assert (
        cut == scan(runner, monkeypatch, False) == (True, {("changed.py", "no-eval")})
    )

    (root / "changed.py").write_text("A = 2\n")
    (root / "rules.yml").write_text(RULES + EXEC_RULE)
    after = scan(runner, monkeypatch, True)
    assert after == scan(runner, monkeypatch, False)
    assert after == (True, {("unchanged.py", "no-exec")})
