"""The types gate of this repository reads every folder that it names, those with a leading dot included."""

import json
import subprocess
from pathlib import Path

from conftest import SOURCE
from tool_setup import TOOL_VERSIONS


def test_the_types_gate_finds_a_fault_in_each_folder_that_it_names(
    tmp_path: Path,
) -> None:
    """Pyrefly leaves out dot folders by default, so a type fault in `.hooks` passed the full check."""
    config = json.loads((SOURCE / "hard-eng.gates.json").read_text())
    gates = [gate for group in config["packages"] for gate in group["checks"]]
    [command] = [gate["command"] for gate in gates if gate["name"] == "types"]
    paths = [word for word in command[3:] if (SOURCE / word).exists()]
    faults = [path if path.endswith(".py") else f"{path}/fault.py" for path in paths]
    for name in faults:
        (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / name).write_text('count: int = "one"\n')
    (tmp_path / "pyproject.toml").write_text((SOURCE / "pyproject.toml").read_text())
    pinned = ["uvx", f"pyrefly@{TOOL_VERSIONS['pyrefly']}", *command[2:]]
    done = subprocess.run(
        pinned, cwd=tmp_path, capture_output=True, text=True, check=False
    )
    assert done.returncode == 1, done.stderr[-2000:]
    assert [name for name in faults if f"{name}:1" not in done.stdout] == []
    assert ".hooks/fault.py" in faults
