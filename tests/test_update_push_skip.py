"""An update whose remote branch already holds its head skips the push; a failed fetch never does."""

import subprocess
from pathlib import Path
from unittest import mock
from unittest.mock import Mock

import pytest
import update_pr
from conftest import commit, git
from test_update_pr import (
    BRANCH,
    PULL,
    FakeGh,
    apply_first_update,
    other_checkout,
    publish,
)


@pytest.fixture
def gh(monkeypatch: pytest.MonkeyPatch) -> FakeGh:
    fake = FakeGh()
    monkeypatch.setattr(update_pr, "gh", fake)
    monkeypatch.setattr("shipping.gh", fake)
    return fake


def spy_on_pushes(monkeypatch: pytest.MonkeyPatch) -> Mock:
    spy = Mock(wraps=update_pr.push_lines)
    monkeypatch.setattr(update_pr, "push_lines", spy)
    return spy


def test_an_update_whose_remote_branch_already_holds_the_head_skips_the_push(
    feature: tuple[Path, Path, Path],
    gh: FakeGh,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    opened = apply_first_update(feature, monkeypatch)
    assert publish(opened, monkeypatch) == 0
    head = git(opened, "rev-parse", BRANCH)
    gh.pulls[0]["statusCheckRollup"] = [
        {"name": "a", "status": "COMPLETED", "conclusion": "SUCCESS"}
    ]
    pushes = spy_on_pushes(monkeypatch)
    commands: list[list[str]] = []

    def record(command: list[str], *_: object, **__: object) -> object:
        commands.append(command)
        return mock.DEFAULT

    monkeypatch.setattr(
        subprocess, "Popen", Mock(wraps=subprocess.Popen, side_effect=record)
    )
    capsys.readouterr()
    assert publish(opened, monkeypatch) == 0
    pushes.assert_not_called()
    started = [command[1] for command in commands if command[0] == "git"]
    assert "push" not in started
    assert len(started) <= 25, started
    assert ("pr", "merge", PULL, "--auto", "--rebase", "--match-head-commit", head) in (
        gh.calls
    )


def published_clone(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> tuple[Path, Path, Path]:
    opened = apply_first_update(feature, monkeypatch)
    assert publish(opened, monkeypatch) == 0
    remote = opened.parent / "origin.git"
    return opened, remote, other_checkout(opened, remote)


def test_a_stale_fetch_never_skips_the_update_push(
    feature: tuple[Path, Path, Path],
    gh: FakeGh,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    opened, remote, other = published_clone(feature, monkeypatch)
    git(other, "switch", "-q", BRANCH)
    (other / "fix.txt").write_text("fix\n")
    fix = commit(other, "A fix pushed by someone else")
    git(other, "push", "-q", "--no-verify", "origin", BRANCH)

    def failing_branch_fetch(command: list[str], *_: object, **__: object) -> object:
        if command[:2] == ["git", "fetch"] and command[-1].startswith("+refs/heads/"):
            return subprocess.CompletedProcess(command, 1)
        return mock.DEFAULT

    monkeypatch.setattr(
        subprocess,
        "run",
        Mock(wraps=subprocess.run, side_effect=failing_branch_fetch),
    )
    pushes = spy_on_pushes(monkeypatch)
    assert publish(opened, monkeypatch) == 1
    pushes.assert_called_once()
    assert git(remote, "rev-parse", BRANCH) == fix


def point_origin_elsewhere(opened: Path, elsewhere: Path, mode: str) -> None:
    fetch_url = git(opened, "remote", "get-url", "origin")
    if mode == "pushurl":
        git(opened, "config", "--add", "remote.origin.pushurl", str(elsewhere))
    elif mode == "two push urls":
        git(opened, "config", "--add", "remote.origin.pushurl", fetch_url)
        git(opened, "config", "--add", "remote.origin.pushurl", str(elsewhere))
    else:
        git(opened, "remote", "set-url", "--add", "origin", str(elsewhere))


@pytest.mark.parametrize("mode", ["pushurl", "two push urls", "second url"])
def test_an_update_never_skips_the_push_when_origin_pushes_to_another_remote(
    feature: tuple[Path, Path, Path],
    gh: FakeGh,
    monkeypatch: pytest.MonkeyPatch,
    mode: str,
) -> None:
    opened = apply_first_update(feature, monkeypatch)
    assert publish(opened, monkeypatch) == 0
    elsewhere = opened.parent / "push-destination.git"
    git(opened, "init", "--bare", "-q", str(elsewhere))
    point_origin_elsewhere(opened, elsewhere, mode)
    pushes = spy_on_pushes(monkeypatch)
    publish(opened, monkeypatch)
    pushes.assert_called_once()


def test_publish_skips_listing_stale_update_commits_when_the_base_moved(
    feature: tuple[Path, Path, Path],
    gh: FakeGh,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    opened, _, other = published_clone(feature, monkeypatch)
    (other / "task.txt").write_text("merged task\n")
    commit(other, "Merged task PR")
    git(other, "push", "-q", "--no-verify", "origin", "main")
    before_rebuild: list[tuple[object, ...]] = []
    rebuilt = False
    real_commits = update_pr.branch_commits
    real_update = update_pr.locked_update

    def spy_commits(
        root: Path, tip: str, branch: str, *marks: str
    ) -> list[tuple[str, str, list[str]]]:
        if not rebuilt:
            before_rebuild.append((tip, branch, *marks))
        return real_commits(root, tip, branch, *marks)

    def spy_update(root: Path, repair: bool = False) -> str:
        nonlocal rebuilt
        rebuilt = True
        return real_update(root, repair)

    monkeypatch.setattr(update_pr, "branch_commits", spy_commits)
    monkeypatch.setattr(update_pr, "locked_update", spy_update)
    assert publish(opened, monkeypatch) == 0
    assert rebuilt
    assert before_rebuild == []
