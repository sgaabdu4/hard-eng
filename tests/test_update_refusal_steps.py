"""An update refusal over a local file names the step that ends it."""

from __future__ import annotations

import json
from pathlib import Path
from types import ModuleType
from unittest.mock import Mock

import pytest
import update
import update_runner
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


PRIVATE_MCP = '{"mcpServers":{"private":{"command":"private-integration"}}}\n'


def private_mcp_release(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch, ignored: bool
) -> Path:
    source, target, _ = release
    monkeypatch.setenv("APPWRITE_ENDPOINT", "https://cloud.appwrite.io/v1")
    (target / "src").mkdir()
    (target / "src/app.js").write_text('import { Client } from "appwrite";\n')
    if ignored:
        (target / ".gitignore").write_text(".mcp.json\n")
    commit(target, "use Appwrite")
    add_origin(target)
    (target / ".mcp.json").write_text(PRIVATE_MCP)
    select_release(source, monkeypatch)
    monkeypatch.setattr(update_runner.signal, "signal", Mock())
    return target


def test_an_update_leaves_a_git_ignored_mcp_file_alone(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    target = private_mcp_release(release, monkeypatch, True)
    assert update_runner.apply_update(target) == 0
    assert "ready on" in (target / update_runner.RESULT_FILE).read_text()
    branch = update_runner.UPDATE_BRANCH
    files = git(target, "ls-tree", "-r", "--name-only", branch).splitlines()
    assert ".mcp.json" not in files
    for name in (".agents/mcp_config.json", ".codex/config.toml"):
        assert "private" not in git(target, "show", f"{branch}:{name}")
    assert (target / ".mcp.json").read_text() == PRIVATE_MCP


def test_an_update_refuses_to_replace_a_local_file_git_does_not_track(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    target = private_mcp_release(release, monkeypatch, False)
    assert update_runner.apply_update(target) == 0
    result = (target / update_runner.RESULT_FILE).read_text()
    assert ".mcp.json" in result and "ready on" not in result
    assert "move or rename the rest, then rerun setup to retry: curl " in result
    assert not git(target, "branch", "--list", update_runner.UPDATE_BRANCH)
    assert (target / ".mcp.json").read_text() == PRIVATE_MCP
    assert update_runner.apply_update(target) == 0
    assert "not retried" in (target / update_runner.RESULT_FILE).read_text()


@pytest.mark.parametrize("kind", ["untracked", "ignored", "link"])
def test_an_update_refuses_a_local_file_where_it_needs_a_folder(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch, kind: str
) -> None:
    target = private_mcp_release(release, monkeypatch, False)
    (target / ".mcp.json").unlink()
    skill = Path(".agents/skills/appwrite-backend")
    if kind == "link":
        (target / skill).symlink_to(target / ".agents")
    else:
        (target / skill).write_text("mine\n")
    if kind == "ignored":
        with (target / ".git/info/exclude").open("a") as exclude:
            exclude.write(f"{skill}\n")
    assert update_runner.apply_update(target) == 0
    result = (target / update_runner.RESULT_FILE).read_text()
    assert str(skill) in result and "ready on" not in result
    assert f"; move or rename {skill}, then rerun setup" in result
    assert not git(target, "branch", "--list", update_runner.UPDATE_BRANCH)
    assert (target / skill).is_symlink() == (kind == "link")
    assert update_runner.apply_update(target) == 0
    assert "not retried" in (target / update_runner.RESULT_FILE).read_text()


def test_a_folder_blocker_and_a_local_file_each_get_their_own_step(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    target = private_mcp_release(release, monkeypatch, False)
    skill = ".agents/skills/appwrite-backend"
    (target / skill).write_text("mine\n")
    assert update_runner.apply_update(target) == 0
    result = (target / update_runner.RESULT_FILE).read_text()
    assert (
        f"; move or rename {skill}; commit the other ones to share, "
        "move or rename the rest, then rerun setup"
    ) in result


def test_a_setup_rerun_refuses_to_replace_a_local_file_git_does_not_track(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    target = private_mcp_release(release, monkeypatch, True)
    monkeypatch.setattr(update, "latest_verified", Mock(return_value=None))
    update_runner.record_result(target, update_runner.failed_update("old refusal"))
    written = (".agents/mcp_config.json", ".codex/config.toml")
    with pytest.raises(
        ValueError, match="does not track: " + ", ".join(written)
    ) as refusal:
        update_runner.locked_update(target, repair=True)
    assert "commit the ones to share, move or rename the rest" in str(refusal.value)
    recorded = (target / update_runner.RESULT_FILE).read_text()
    assert written[0] in recorded and "old refusal" not in recorded
    assert not git(target, "branch", "--list", update_runner.UPDATE_BRANCH)
    assert (target / ".mcp.json").read_text() == PRIVATE_MCP
    for name in written:
        assert "private" not in (target / name).read_text()
    git(target, "add", *written)
    git(target, "commit", "-qm", "review the setup files")
    update_runner.locked_update(target, repair=True)
    assert "ready on" in (target / update_runner.RESULT_FILE).read_text()
