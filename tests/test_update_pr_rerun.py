"""A rerun of update-pr opens no second, empty update PR (#922)."""

from collections.abc import Callable
from pathlib import Path

import pytest
import update_runner
from conftest import git
from test_update_pr import (
    BRANCH,
    apply_first_update,
    land,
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


def test_an_update_branch_that_changes_nothing_on_the_base_opens_no_pr(
    feature: tuple[Path, Path, Path],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    gh = use_fake_gh(monkeypatch)
    _, target, remote = feature
    plan_a_backend(target, monkeypatch)
    update_runner.locked_update(target, repair=True)
    fixing = target.parent / "fixing"
    git(target, "worktree", "add", "-q", str(fixing), BRANCH)
    git(fixing, "revert", "--no-edit", "HEAD")
    git(target, "worktree", "remove", "--force", str(fixing))
    assert git(target, "diff", "--stat", "origin/main", BRANCH) == ""
    assert publish(target, monkeypatch) == 0
    assert "Nothing to publish" in capsys.readouterr().out
    assert gh.verbs().count("pr create") == 0
    assert BRANCH not in git(remote, "branch", "--list", BRANCH)
