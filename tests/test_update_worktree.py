"""A merged update branch that a linked worktree still holds is freed for the next release."""

from pathlib import Path

import pytest
import update
import update_runner
from conftest import commit, git
from test_update_pr import (
    BRANCH,
    fix_update_branch,
    land,
    newer_release,
    rebase_merge,
)


def test_an_unmerged_clean_update_worktree_is_still_refused(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, _ = feature
    parked = target.parent / "parked"
    git(target, "worktree", "add", "-q", "-b", BRANCH, str(parked), "main")
    (parked / "fix.txt").write_text("fix\n")
    commit(parked, "fix the update")
    git(target, "branch", "keep", BRANCH)
    first = newer_release(source, monkeypatch, "first update")
    assert update_runner.apply_update(target) == 0
    result = (target / update_runner.RESULT_FILE).read_text()
    assert "holds unfinished work" not in result
    assert f"checked out in {parked}" in result
    assert f"git -C {parked} switch --detach" in result
    assert git(parked, "branch", "--show-current") == BRANCH
    git(parked, "switch", "-q", "--detach")
    assert update_runner.apply_update(target) == 0
    assert first in git(target, "show", f"{BRANCH}:{update.SOURCE_FILE}")


def test_a_merged_update_branch_in_the_main_checkout_is_still_refused(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, _ = feature
    git(target, "switch", "-q", "-c", BRANCH, "main")
    newer_release(source, monkeypatch, "first update")
    assert update_runner.apply_update(target) == 0
    assert (
        f"checked out in {target}" in (target / update_runner.RESULT_FILE).read_text()
    )
    assert git(target, "branch", "--show-current") == BRANCH


def test_update_after_a_merged_fix_detaches_the_clean_fix_worktree_and_builds_the_next_release(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, _ = feature
    newer_release(source, monkeypatch, "first update")
    assert update_runner.apply_update(target) == 0
    fix_update_branch(target)
    git(target, "-c", "core.hooksPath=/dev/null", "push", "-q", "origin", BRANCH)
    land(target, rebase_merge)
    second = newer_release(source, monkeypatch, "second update")
    assert update_runner.apply_update(target) == 0
    assert git(target.parent / "fixing", "branch", "--show-current") == ""
    assert "checked out in" not in (target / update_runner.RESULT_FILE).read_text()
    assert second in git(target, "show", f"{BRANCH}:{update.SOURCE_FILE}")
