"""A clean linked worktree reuses its update branch for the next release."""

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


def parked_update_branch(
    feature: tuple[Path, Path, Path],
) -> tuple[Path, Path, Path]:
    source, target, _ = feature
    parked = target.parent / "parked"
    git(target, "worktree", "add", "-q", "-b", BRANCH, str(parked), "main")
    return source, target, parked


def test_a_clean_linked_checkout_with_a_preserved_fix_gets_the_update(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, parked = parked_update_branch(feature)
    (parked / "fix.txt").write_text("fix\n")
    fixed = commit(parked, "fix the update")
    git(target, "branch", "keep", BRANCH)
    first = newer_release(source, monkeypatch, "first update")
    assert update_runner.apply_update(target) == 0
    assert git(parked, "branch", "--show-current") == BRANCH
    assert git(target, "rev-parse", "keep") == fixed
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


def test_update_after_a_merged_fix_reuses_the_clean_worktree(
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
    assert git(target.parent / "fixing", "branch", "--show-current") == BRANCH
    assert "checked out in" not in (target / update_runner.RESULT_FILE).read_text()
    assert second in git(target, "show", f"{BRANCH}:{update.SOURCE_FILE}")


def test_a_current_update_with_edits_in_its_checkout_keeps_the_ready_notice(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, parked = parked_update_branch(feature)
    newer_release(source, monkeypatch, "first update")
    assert update_runner.apply_update(target) == 0
    tip = git(parked, "rev-parse", "HEAD")
    marker = parked / update.SOURCE_FILE
    previous = marker.read_text()
    marker.write_text(previous + "\n")
    edit = parked / "notes.txt"
    edit.write_text("Work in progress.\n")

    assert update_runner.apply_update(target) == 0

    result = (target / update_runner.RESULT_FILE).read_text()
    assert f"ready on {BRANCH}" in result
    assert "failed" not in result and "stash" not in result
    assert git(parked, "rev-parse", "HEAD") == tip
    assert marker.read_text() == previous + "\n"
    assert edit.read_text() == "Work in progress.\n"


def test_an_unfinished_update_checkout_with_edits_still_asks_to_save_them(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, parked = parked_update_branch(feature)
    (parked / "fix.txt").write_text("fix\n")
    commit(parked, "fix the update")
    newer_release(source, monkeypatch, "first update")
    edit = parked / "notes.txt"
    edit.write_text("Work in progress.\n")

    assert update_runner.apply_update(target) == 0

    result = (target / update_runner.RESULT_FILE).read_text()
    assert "stash push --include-untracked" in result
    assert "ready on" not in result
    assert edit.read_text() == "Work in progress.\n"
