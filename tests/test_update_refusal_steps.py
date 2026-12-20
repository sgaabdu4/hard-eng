"""An update refusal over a local file names the step that ends it."""

from __future__ import annotations

import json
import subprocess
from collections.abc import Callable
from pathlib import Path
from types import ModuleType
from unittest.mock import Mock

import pytest
import update
import update_runner
from conftest import add_origin, commit, default_policy, git
from test_scaffold_replay import release_now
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
    assert "move or rename them, then rerun setup to retry: curl " in result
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
    assert not git(target, "branch", "--list", update_runner.UPDATE_BRANCH)
    assert (target / skill).is_symlink() == (kind == "link")
    assert update_runner.apply_update(target) == 0
    assert "not retried" in (target / update_runner.RESULT_FILE).read_text()


WRITTEN = (".agents/mcp_config.json", ".codex/config.toml")
Plan = tuple[dict[str, str | None], dict[str, str | None], tuple[str, str], list[str]]


def setup_rerun(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> Path:
    target = private_mcp_release(release, monkeypatch, True)
    monkeypatch.setattr(update, "latest_verified", Mock(return_value=None))
    update_runner.record_result(target, update_runner.failed_update("old refusal"))
    return target


def test_a_setup_rerun_takes_the_files_that_it_writes(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    target = setup_rerun(release, monkeypatch)
    outcome = update_runner.locked_update(target, repair=True)
    assert "ready on" in outcome
    assert f"setup wrote {', '.join(WRITTEN)}; review and commit them" in outcome
    recorded = (target / update_runner.RESULT_FILE).read_text()
    assert "ready on" in recorded and "old refusal" not in recorded
    assert (target / ".mcp.json").read_text() == PRIVATE_MCP
    for name in WRITTEN:
        assert "private" not in (target / name).read_text()
        landed = subprocess.run(
            ["git", "show", f"{update_runner.UPDATE_BRANCH}:{name}"],
            cwd=target,
            capture_output=True,
            check=True,
        ).stdout
        assert (target / name).read_bytes() == landed
    git(target, "branch", "-D", update_runner.UPDATE_BRANCH)
    again = update_runner.locked_update(target, repair=True)
    assert "ready on" in again and "setup wrote" not in again


def test_a_setup_rerun_takes_its_own_files_when_the_update_plans_other_bytes(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    target = setup_rerun(release, monkeypatch)
    planned: Callable[..., Plan] = update.update_plan

    def older_codex_plan(root: Path, *args: object, **kwargs: object) -> Plan:
        changes, links, hook, retired = planned(root, *args, **kwargs)
        codex = changes.get(WRITTEN[1])
        if root == target and codex:
            changes[WRITTEN[1]] = f"# an older release\n{codex}"
        return changes, links, hook, retired

    monkeypatch.setattr(update, "update_plan", older_codex_plan)
    outcome = update_runner.locked_update(target, repair=True)
    assert "ready on" in outcome
    landed = git(target, "show", f"{update_runner.UPDATE_BRANCH}:{WRITTEN[1]}")
    assert (target / WRITTEN[1]).read_text().startswith("# an older release\n")
    assert "# an older release" not in landed


@pytest.mark.parametrize("folder", ["café", "my app", '"quoted app'])
def test_a_setup_rerun_takes_its_own_file_in_a_package_folder_of_any_name(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch, folder: str
) -> None:
    target = setup_rerun(release, monkeypatch)
    planned: Callable[..., Plan] = update.update_plan
    name = f"{folder}/.semgrepignore"

    def package_plan(root: Path, *args: object, **kwargs: object) -> Plan:
        changes, links, hook, retired = planned(root, *args, **kwargs)
        changes[name] = "coverage/\n"
        return changes, links, hook, retired

    monkeypatch.setattr(update, "update_plan", package_plan)
    outcome = update_runner.locked_update(target, repair=True)
    assert "ready on" in outcome
    assert git(target, "show", f"{update_runner.UPDATE_BRANCH}:{name}") == "coverage/"
    assert (target / name).read_text() == "coverage/\n"


def test_the_printed_step_ends_a_setup_refusal_over_other_bytes(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    source = release[0]
    target = private_mcp_release(release, monkeypatch, False)
    module = source / ".hooks/update.py"
    module.write_text(
        module.read_text()
        + '\nlatest_verified = lambda previous: subprocess.check_output(["git", "-C", str(Path(__file__).resolve().parents[1]), "rev-parse", "HEAD"], text=True).strip()\n'
    )
    commit(source, "a verified release for the shell")
    monkeypatch.setenv("UV_OFFLINE", "1")
    setup = ["sh", str(source / "setup.sh"), str(source)]
    refused = subprocess.run(
        setup, cwd=target, capture_output=True, text=True, check=False
    )
    assert refused.returncode != 0, refused.stdout
    named, _, step = refused.stderr.partition("does not track: ")[2].partition("; ")
    assert step.startswith("move or rename them, then rerun setup"), refused.stderr
    assert ".mcp.json" in named.split(", "), named
    assert (target / ".mcp.json").read_text() == PRIVATE_MCP
    assert not git(target, "branch", "--list", update_runner.UPDATE_BRANCH)
    assert ".mcp.json" in (target / update_runner.RESULT_FILE).read_text()
    for name in named.split(", "):
        (target / name).rename(target / f"{name}.mine")
    rerun = subprocess.run(
        setup, cwd=target, capture_output=True, text=True, check=False
    )
    assert rerun.returncode == 0, rerun.stderr
    assert f"ready on {update_runner.UPDATE_BRANCH}" in rerun.stdout
    assert (target / ".mcp.json.mine").read_text() == PRIVATE_MCP


def test_a_setup_rerun_names_an_untracked_file_where_the_update_puts_a_link(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    target = setup_rerun(release, monkeypatch)
    notes = target / ".claude/skills/appwrite-backend/My Notes.md"
    notes.parent.mkdir(parents=True)
    notes.write_text("mine\n")
    named = r"does not track: .*appwrite-backend/My Notes\.md.*; move or rename them, then rerun setup to retry"
    with pytest.raises(ValueError, match=named):
        update_runner.locked_update(target, repair=True)
    assert notes.read_text() == "mine\n"


def test_an_ordinary_update_still_refuses_an_untracked_file_with_the_same_bytes(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    target = setup_rerun(release, monkeypatch)
    assert "ready on" in update_runner.locked_update(target, repair=True)
    git(target, "branch", "-D", update_runner.UPDATE_BRANCH)
    release_now(release[0], monkeypatch, "a newer release")
    assert update_runner.apply_update(target) == 0
    result = (target / update_runner.RESULT_FILE).read_text()
    assert f"does not track: {', '.join(WRITTEN)}; move or rename them" in result
    assert not git(target, "branch", "--list", update_runner.UPDATE_BRANCH)


def test_the_local_state_of_a_staged_rename_is_two_entries_of_one_stored_path(
    tmp_path: Path,
) -> None:
    git(tmp_path, "init", "-q")
    git(tmp_path, "config", "user.email", "test@example.invalid")
    git(tmp_path, "config", "user.name", "Refusal Test")
    (tmp_path / "old.md").write_text("base\n")
    commit(tmp_path, "base")
    git(tmp_path, "mv", "old.md", "café.md")
    assert update.local_state(tmp_path, ["old.md", "café.md"]) == [
        "A  café.md",
        "D  old.md",
    ]
