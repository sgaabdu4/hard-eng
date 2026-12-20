"""A Ready check prints the limit lines from what its judge already has: no added tool start or settings probe, and no blank line."""

import json
import os
import sys
from pathlib import Path
from types import ModuleType

import pytest
from conftest import configure
from test_resolved_settings import (
    DECIMATE_LINE,
    DECIMATE_SCAN,
    FALLOW_LINE,
    HEALTH,
    LINT,
    committed_ready_change,
    nothing,
)


def test_the_ready_check_starts_no_tool_for_the_fallow_and_decimate_lines(
    runner: ModuleType,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    completed_plan: str,
) -> None:
    import resolved_settings

    tools = tmp_path.parent / f"{tmp_path.name}-tools"
    tools.mkdir()
    log = tools / "starts.log"
    monkeypatch.setenv("PATH", f"{tools}{os.pathsep}{os.environ['PATH']}")
    monkeypatch.setattr(runner, "provision_tools", nothing)
    probes: list[str] = []

    def defaults(*_arguments: object) -> dict[str, object]:
        probes.append("defaults probe")
        return {}

    def fallow_probe(*_arguments: object) -> list[str]:
        probes.append("fallow probe")
        return []

    def decimate_probe(*_arguments: object) -> list[str]:
        probes.append("decimate probe")
        return []

    monkeypatch.setattr(resolved_settings, "_cached_defaults", defaults)
    monkeypatch.setattr(resolved_settings, "fallow_hits", fallow_probe)
    monkeypatch.setattr(resolved_settings, "decimate_hits", decimate_probe)
    (tmp_path / "main.py").write_text("x = 1\n")
    for folder in ("lib/domain", "lib/ui"):
        (tmp_path / folder).mkdir(parents=True)
        (tmp_path / folder / "a.dart").write_text("void main() {}\n")
    rules = {
        "boundaries": [{"from": "lib/domain", "disallow": "lib/ui"}],
        "health": {"max_crap": 30},
    }
    (tmp_path / ".dart-decimaterc.json").write_text(json.dumps(rules))
    printed = json.dumps({"config": rules})
    for name in ("fallow", "dart-decimate"):
        program = tools / name
        program.write_text(
            f'#!/bin/sh\necho {name} >> "{log}"\n'
            f"[ \"$1\" = config ] && echo '{printed}'\nexit 0\n"
        )
        program.chmod(0o755)
    health: dict[str, object] = {
        "name": "health",
        "role": "dead-code-duplicates",
        "command": HEALTH,
    }
    scan: dict[str, object] = {
        "name": "scan",
        "role": "dead-code-duplicates",
        "command": DECIMATE_SCAN,
    }
    configure(tmp_path, [health, scan])
    committed_ready_change(tmp_path, completed_plan)
    runs: list[tuple[list[str], list[str]]] = []
    asked: tuple[list[str], list[str]] = (["--plan-stage", "Ready"], [])
    for options in asked:
        log.write_text("")
        probes.clear()
        monkeypatch.setattr(
            sys, "argv", ["hard-eng.py", "check", "--base", "HEAD", *options]
        )
        assert runner.main() == 0
        out = capsys.readouterr().out.splitlines()
        lines = [line for line in out if line.startswith("Hard Eng limits")]
        runs.append((sorted([*log.read_text().split(), *probes]), lines))
    assert runs[0][1] == [FALLOW_LINE, DECIMATE_LINE]
    assert runs[1][1] == []
    assert runs[0][0] == runs[1][0]
    assert set(runs[0][0]) == {
        "dart-decimate",
        "decimate probe",
        "defaults probe",
        "fallow",
        "fallow probe",
    }


def test_a_passing_ready_run_with_no_applying_limit_prints_no_limit_line_and_no_blank_line(
    runner: ModuleType,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    completed_plan: str,
) -> None:
    (tmp_path / "main.py").write_text("x = 1\n")
    plain: dict[str, object] = {"name": "lint", "role": "lint", "command": LINT[:4]}
    configure(tmp_path, [plain])
    committed_ready_change(tmp_path, completed_plan)
    monkeypatch.setattr(
        sys, "argv", ["hard-eng.py", "check", "--base", "HEAD", "--plan-stage", "Ready"]
    )
    assert runner.main() == 0
    out = capsys.readouterr().out
    assert "Hard Eng limits" not in out
    assert out.splitlines()[-1].startswith("Hard Eng: planning checks passed")
    assert not out.endswith("\n\n")
