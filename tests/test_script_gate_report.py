"""A gate behind a package script records from Fallow's report, and the debt record is no source (#1826)."""

import json
import subprocess
from collections import Counter
from pathlib import Path
from types import ModuleType

import debt
import pytest
import update
from conftest import commit, git
from debt import Record
from gate_config import DEBT_FILE, SOURCE_FILE, Gate
from test_basic_mode import no_provisioning
from test_debt_schedule import made_up_release
from test_debt_update import answers
from test_native_reports import FIXTURES, fake_tool
from test_setup import repository
from update_runner import UPDATE_BRANCH

SCRIPT = "fallow --only dead-code,health --max-file-size 0 --fail-on-issues"
REPORT = "coverage/fallow-lint-boundaries.json"
GATE: Gate = {
    "name": "lint:boundaries",
    "role": "boundaries",
    "command": ["bun", "run", "lint:boundaries"],
}
FLAGS = ["--format", "json", "--output-file", REPORT]
KEY = "./lint:boundaries"
FOUND = "src/lib.ts:N unused_types Unused"
TEXT_RECORD = {
    "● Unused type exports (N)": 1,
    "✗ N type (N.Ns)": 1,
    "Failed: dead-code (N issue)": 1,
}


def installed_gate(installer: ModuleType, root: Path) -> Gate:
    """The gate as setup and update leave it in a project whose script runs Fallow."""
    repository(root)
    manifest = {"private": True, "scripts": {"lint:boundaries": SCRIPT}}
    (root / "package.json").write_text(json.dumps(manifest))
    (root / "app.ts").write_text("export const value = 1;\n")
    config = installer.gate_config(root)
    config["packages"][0]["checks"].append(dict(GATE))
    (root / "hard-eng.gates.json").write_text(json.dumps(config))
    installer.install(root)
    checks = json.loads((root / "hard-eng.gates.json").read_text())["packages"][0]
    (gate,) = [g for g in checks["checks"] if g["name"] == "lint:boundaries"]
    return gate


def test_an_update_moves_a_script_gate_text_record_to_the_report_lines(
    installer: ModuleType,
    runner: ModuleType,
    tmp_path: Path,
    tmp_path_factory: pytest.TempPathFactory,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """The update gives the gate behind a package script its report, its recorded text lines become one line for the unused type, and the update PR check passes."""
    updated = installed_gate(installer, tmp_path_factory.mktemp("installed"))
    assert updated == {
        **GATE,
        "command": [*GATE["command"], *FLAGS],
        "report": {"type": "fallow", "path": REPORT},
    }
    tools = tmp_path_factory.mktemp("tools")
    fake_tool(tools, monkeypatch, "fallow", FIXTURES / "fallow/combined-unused-type", 1)
    gates = tmp_path / "hard-eng.gates.json"
    gates.write_text(json.dumps({"packages": [], "shared": [GATE]}))
    (tmp_path / "package.json").write_text(
        json.dumps({"scripts": {"lint:boundaries": SCRIPT}})
    )
    git(tmp_path, "config", "user.name", "Fixture")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    (tmp_path / ".hooks").mkdir()
    (tmp_path / SOURCE_FILE).write_text(json.dumps({"revision": "a" * 40}))
    (tmp_path / ".hooks/tool_setup.py").write_text(
        "TOOL_VERSIONS: dict[str, str] = {}\n"
    )
    before = Record({KEY: Counter(TEXT_RECORD)}, {})
    (tmp_path / DEBT_FILE).write_text(before.text())
    base = commit(tmp_path, "an older release recorded the scan text")
    git(tmp_path, "branch", "-f", "main", "HEAD")
    git(tmp_path, "switch", "-qc", UPDATE_BRANCH)
    (tmp_path / SOURCE_FILE).write_text(json.dumps({"revision": "b" * 40}))
    gates.write_text(json.dumps({"packages": [], "shared": [updated]}))
    (tmp_path / DEBT_FILE).write_text(Record(before.gates, {}, None, "main").text())
    commit(tmp_path, "Update Hard Eng")
    made_up_release(monkeypatch, frozenset({"hard-eng.gates.json"}))
    monkeypatch.setattr(update, "verified_revision", answers(True))
    monkeypatch.setattr(runner, "provision_tools", no_provisioning)
    assert runner.adopt(update=True) == 0
    record = debt.load_record(tmp_path)
    assert record is not None
    assert record.gates == {KEY: Counter({FOUND: 1})}
    git(tmp_path, "add", "--", DEBT_FILE)
    git(tmp_path, "commit", "-q", "--amend", "--no-edit", "--only", "--", DEBT_FILE)
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    assert runner.adopt(judged=base) == 0
