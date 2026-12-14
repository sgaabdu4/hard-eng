"""A scan that the gate store cuts finds what a whole scan finds, with real Semgrep: ignored files stay ignored, a changed file is scanned and a rules change scans every file."""

import json
import os
import shutil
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


def scan(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch, path: str, cached: bool
) -> tuple[bool, set[tuple[str, str]]]:
    monkeypatch.setattr(
        gate_config, "CACHED_ROLES", CACHED_ROLES if cached else frozenset()
    )
    group: Group = {"path": path, "checks": [SECURITY]}
    failed = runner.run_gate(group, SECURITY, 600, threading.Lock(), [group], None)
    report = json.loads((runner.ROOT / path / "coverage/semgrep.json").read_text())
    found = {
        (result["path"], result["check_id"].rsplit(".", 1)[-1])
        for result in report["results"]
    }
    return failed, found


@pytest.mark.parametrize("path", [".", "pkg"])
def test_a_cut_scan_finds_what_a_whole_scan_finds(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    path: str,
) -> None:
    import gate_cache

    for name in list(os.environ):
        if name.startswith("SEMGREP_"):
            monkeypatch.delenv(name)
    folder = runner.ROOT / path
    (folder / "skipped").mkdir(parents=True)
    (runner.ROOT / ".gitignore").write_text("built.py\ncoverage/\n")
    (runner.ROOT / ".semgrepignore").write_text(f"{path}/skipped/\n")
    sources = {
        "rules.yml": RULES,
        "built.py": "eval(input())\n",
        "skipped/held.py": "eval(input())\n",
        "changed.py": "A = 1\n",
        "unchanged.py": "exec(input())\n",
        **{f"clean_module_{number:02}.py": f"C = {number}\n" for number in range(60)},
    }
    for name, text in sources.items():
        (folder / name).write_text(text)
    monkeypatch.setattr(gate_cache, "MAX_EXCLUDE_BYTES", 1000)

    def same(found: set[tuple[str, str]]) -> None:
        cut = scan(runner, monkeypatch, path, True)
        assert cut == scan(runner, monkeypatch, path, False) == (bool(found), found)

    same(set())
    (folder / "changed.py").write_text("eval(input())\n")
    same({("changed.py", "no-eval")})
    assert "this scan names only the other" in capsys.readouterr().out

    (folder / "changed.py").write_text("A = 2\n")
    (folder / "new.py").write_text("eval(input())\n")
    (runner.ROOT / ".semgrepignore").write_text("")
    same({("skipped/held.py", "no-eval"), ("new.py", "no-eval")})

    (folder / "rules.yml").write_text(RULES + EXEC_RULE)
    same(
        {
            ("skipped/held.py", "no-eval"),
            ("new.py", "no-eval"),
            ("unchanged.py", "no-exec"),
        }
    )


def findings(
    runner: ModuleType,
) -> tuple[list[tuple[str, str, object, object]], list[str]]:
    report = json.loads((runner.ROOT / "coverage/semgrep.json").read_text())
    return sorted(
        (
            result["path"],
            result["check_id"].rsplit(".", 1)[-1],
            result["start"],
            result["end"],
        )
        for result in report["results"]
    ), sorted(report["paths"]["scanned"])


def test_a_warm_scan_reports_the_finding_in_a_changed_file(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    for name in list(os.environ):
        if name.startswith("SEMGREP_"):
            monkeypatch.delenv(name)
    (runner.ROOT / ".gitignore").write_text("coverage/\n")
    sources = {
        "rules.yml": RULES,
        "changed.py": "A = 1\n",
        **{f"clean_module_{number:02}.py": f"C = {number}\n" for number in range(10)},
    }
    for name, text in sources.items():
        (runner.ROOT / name).write_text(text)
    store = runner.ROOT / ".git/hard-eng/gate-cache"
    assert scan(runner, monkeypatch, ".", True) == (False, set())
    seed = runner.ROOT.parent / f"{runner.ROOT.name}-seed"
    shutil.copytree(store, seed)
    (runner.ROOT / "changed.py").write_text("A = 1\nB = eval(input())\n")

    shutil.rmtree(store)
    cold = scan(runner, monkeypatch, ".", True), findings(runner)
    shutil.rmtree(store, ignore_errors=True)
    shutil.copytree(seed, store)
    capsys.readouterr()
    warm = scan(runner, monkeypatch, ".", True), findings(runner)

    assert cold[0] == warm[0] == (True, {("changed.py", "no-eval")})
    assert cold[1][0] == warm[1][0]
    assert "changed.py" in warm[1][1]
    assert len(warm[1][1]) < len(cold[1][1])
    assert "listed files passed before with the same rules" in capsys.readouterr().out
