"""The refusal of an update over an edited installed file names the commit and the step that restores it."""

from __future__ import annotations

import json
from pathlib import Path

import pytest
import update
from conftest import commit, git
from test_updates import select_release

WORKFLOW = ".agents/skills/he/references/workflow.md"


@pytest.mark.parametrize("project_file", [False, True])
def test_already_differs_names_the_commit_and_the_restore_step(
    release: tuple[Path, Path, str],
    monkeypatch: pytest.MonkeyPatch,
    project_file: bool,
) -> None:
    source, target, _ = release
    config = target / "hard-eng.gates.json"
    gates = json.loads(config.read_text())
    gates["shipping"] = {**gates.get("shipping", {}), "base": "integration"}
    config.write_text(json.dumps(gates))
    commit(target, "an integration base")
    (target / WORKFLOW).write_text("local custom instructions\n")
    if project_file:
        (target / "notes.txt").write_text("project notes\n")
    edited = commit(target, "edit an installed rule file")[:7]
    select_release(source, monkeypatch)
    with pytest.raises(ValueError) as refused:
        update.update(target)
    text = str(refused.value)
    assert f"{WORKFLOW} already differs" in text
    assert "built from integration" in text
    assert f"commit {edited} changed it last" in text
    if project_file:
        assert f"git checkout {edited}^ -- {WORKFLOW}" in text
        assert "git revert" not in text
    else:
        assert f"git revert {edited}" in text
    assert "report the fault to Hard Eng" in text
    assert git(target, "status", "--porcelain") == ""
