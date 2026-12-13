"""The refusal of an update over an edited installed file names the commit and the step that restores it."""

from __future__ import annotations

import json
from pathlib import Path
from types import ModuleType
from unittest.mock import Mock

import pytest
import update
from conftest import add_origin, commit, default_policy, git
from test_setup import repository as setup_repository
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
    gates["shipping"] = {**default_policy(), "base": "integration"}
    config.write_text(json.dumps(gates))
    commit(target, "an integration base")
    add_origin(target)
    git(target, "fetch", "-q", "origin")
    git(target, "remote", "set-head", "origin", "main")
    gates["shipping"]["base"] = "unpushed"
    config.write_text(json.dumps(gates))
    commit(target, "a base edit that the remote does not hold")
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
    installed = git(target, "log", "-1", "--format=%h", f"{edited}^", "--", WORKFLOW)
    assert f"git checkout {installed} -- {WORKFLOW}" in text
    assert "git revert" not in text
    assert "report the fault to Hard Eng" in text
    assert git(target, "status", "--porcelain") == ""


def test_an_install_that_passes_builds_no_refusal(
    installer: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import local_edits

    setup_repository(tmp_path)
    monkeypatch.setattr(
        local_edits, "differs", Mock(side_effect=AssertionError("refusal built"))
    )
    installer.install(tmp_path)
    assert (tmp_path / WORKFLOW).is_file()


@pytest.mark.parametrize("history", ["added", "install", "twice"])
def test_the_restore_step_fits_the_last_commit(tmp_path: Path, history: str) -> None:
    import local_edits

    git(tmp_path, "init", "-q")
    git(tmp_path, "config", "user.email", "test@example.invalid")
    git(tmp_path, "config", "user.name", "Refusal Test")
    (tmp_path / "keep.md").write_text("base\n")
    commit(tmp_path, "base")
    notes = tmp_path / "notes.md"
    notes.write_text("Hard Eng notes\n")
    (tmp_path / "other.md").write_text("other\n")
    installed = commit(
        tmp_path, "add notes" if history == "added" else "Install Hard Eng"
    )
    edited = installed
    if history == "twice":
        for line in ("first edit\n", "second edit\n"):
            notes.write_text(notes.read_text() + line)
            edited = commit(tmp_path, f"project {line.strip()}")
    text = str(local_edits.differs(tmp_path, "notes.md"))
    if history == "install":
        assert "changed it last" not in text
    else:
        assert f"commit {edited[:7]} changed it last" in text
        step = (
            "git rm notes.md"
            if history == "added"
            else f"git checkout {installed[:7]} -- notes.md"
        )
        assert f"`{step}`" in text


def test_already_differs_names_no_update_commit(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, _ = release
    (target / WORKFLOW).write_text("local custom instructions\n")
    select_release(source, monkeypatch)
    with pytest.raises(ValueError) as refused:
        update.update(target)
    assert f"{WORKFLOW} already differs" in str(refused.value)
    assert "changed it last" not in str(refused.value)
    assert "report the fault to Hard Eng" in str(refused.value)
