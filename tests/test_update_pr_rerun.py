"""A rerun of update-pr opens no second, empty update PR (#922)."""

from collections.abc import Callable
from pathlib import Path

import pytest
import update_runner
from conftest import commit, git
from gate_config import SOURCE_FILE
from test_update_pr import (
    BRANCH,
    apply_first_update,
    land,
    newer_release,
    plan_a_backend,
    publish,
    rebase_merge_update,
    squash_merge,
    use_fake_gh,
)


def merge_commit(landing: Path) -> None:
    git(landing, "merge", "-q", "--no-ff", "-m", "Merge the update (#1)", BRANCH)


@pytest.mark.parametrize("merge", [rebase_merge_update, squash_merge, merge_commit])
def test_a_rerun_after_the_update_merged_opens_no_second_pr(
    feature: tuple[Path, Path, Path],
    monkeypatch: pytest.MonkeyPatch,
    merge: Callable[[Path], None],
) -> None:
    gh = use_fake_gh(monkeypatch)
    target = apply_first_update(feature, monkeypatch)
    assert publish(target, monkeypatch) == 0
    land(target, merge)
    gh.pulls = []
    assert publish(target, monkeypatch) == 0
    assert gh.verbs().count("pr create") == 1


def cancel_the_repair(target: Path) -> None:
    fixing = target.parent / "fixing"
    git(target, "worktree", "add", "-q", str(fixing), BRANCH)
    git(fixing, "revert", "--no-edit", "HEAD")
    git(target, "worktree", "remove", "--force", str(fixing))


def move_the_base(target: Path) -> None:
    (target / "project.txt").write_text("base moved\n")
    commit(target, "base moved")
    git(target, "push", "-q", "--no-verify", "origin", "HEAD:main")


def test_a_cancelled_repair_gives_way_to_a_newer_release(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    gh = use_fake_gh(monkeypatch)
    source, target, remote = feature
    plan_a_backend(target, monkeypatch)
    update_runner.locked_update(target, repair=True)
    cancel_the_repair(target)
    released = newer_release(source, monkeypatch, "release after the repair")
    assert publish(target, monkeypatch) == 0
    assert gh.verbs().count("pr create") == 1
    assert released[:12] in git(remote, "show", f"{BRANCH}:{SOURCE_FILE}")


def test_a_cancelled_open_repair_on_a_moved_base_is_not_pushed(
    feature: tuple[Path, Path, Path],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    use_fake_gh(monkeypatch)
    _, target, remote = feature
    plan_a_backend(target, monkeypatch)
    update_runner.locked_update(target, repair=True)
    assert publish(target, monkeypatch) == 0
    published = git(remote, "rev-parse", BRANCH)
    capsys.readouterr()
    cancel_the_repair(target)
    move_the_base(target)
    assert publish(target, monkeypatch) == 0
    assert "Nothing to publish" in capsys.readouterr().out
    assert git(remote, "rev-parse", BRANCH) == published


def test_an_update_branch_that_changes_nothing_on_the_base_opens_no_pr(
    feature: tuple[Path, Path, Path],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    gh = use_fake_gh(monkeypatch)
    _, target, remote = feature
    plan_a_backend(target, monkeypatch)
    update_runner.locked_update(target, repair=True)
    cancel_the_repair(target)
    assert git(target, "diff", "--stat", "origin/main", BRANCH) == ""
    assert publish(target, monkeypatch) == 0
    assert "Nothing to publish" in capsys.readouterr().out
    assert gh.verbs().count("pr create") == 0
    assert BRANCH not in git(remote, "branch", "--list", BRANCH)
