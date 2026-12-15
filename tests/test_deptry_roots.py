"""The declarations gate finds hook modules from the hook folder, so no pyproject list names them."""

import json
import os
import subprocess
import tomllib
from pathlib import Path

from conftest import SOURCE


def _gate_command() -> list[str]:
    config = json.loads((SOURCE / "hard-eng.gates.json").read_text())
    gate = next(
        check
        for check in config["packages"][0]["checks"]
        if check["name"] == "declarations"
    )
    command = list(gate["command"])
    stale = command.index("--refresh-package")
    del command[stale : stale + 2]
    report = command.index("--json-output")
    del command[report : report + 2]
    return command


def _project(root: Path) -> None:
    table = tomllib.loads((SOURCE / "pyproject.toml").read_text())["tool"]["deptry"]
    lines = ['[project]\nname = "probe"\nversion = "0"\ndependencies = []\n']
    lines.append("[tool.deptry]")
    lines += [f"{key} = {json.dumps(value)}" for key, value in table.items()]
    (root / "pyproject.toml").write_text("\n".join(lines) + "\n")
    (root / ".agents/starters/python").mkdir(parents=True)
    (root / ".agents/starters/python/main.py").write_text("VALUE = 1\n")
    (root / ".hooks").mkdir()
    (root / "tests").mkdir()


def _run(root: Path) -> subprocess.CompletedProcess[str]:
    env = {k: v for k, v in os.environ.items() if k != "VIRTUAL_ENV"}
    return subprocess.run(
        _gate_command(),
        cwd=root,
        env=env,
        capture_output=True,
        text=True,
        check=False,
        timeout=600,
    )


def test_a_new_hooks_module_needs_no_pyproject_edit(tmp_path: Path) -> None:
    _project(tmp_path)
    (tmp_path / ".hooks/fresh_hook.py").write_text("VALUE = 1\n")
    (tmp_path / ".hooks/fresh_user.py").write_text(
        "import fresh_hook\n\nVALUE = fresh_hook.VALUE\n"
    )
    (tmp_path / "tests/test_fresh.py").write_text(
        "import fresh_hook\nimport main\n\n\ndef test_value() -> None:\n    assert fresh_hook.VALUE == main.VALUE\n"
    )
    result = _run(tmp_path)
    assert result.returncode == 0, result.stdout + result.stderr


def test_an_undeclared_import_inside_hooks_fails_the_gate(tmp_path: Path) -> None:
    _project(tmp_path)
    (tmp_path / ".hooks/fresh_hook.py").write_text("import requests\n")
    result = _run(tmp_path)
    assert result.returncode != 0, result.stdout + result.stderr
    assert "requests" in result.stdout + result.stderr
