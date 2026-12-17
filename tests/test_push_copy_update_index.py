"""Cleaning an ended push copy leaves the staged and unstaged work of a moved update checkout alone."""

import os
from pathlib import Path

import tidy_guards
from conftest import git
from test_storage_hygiene import push_copy, push_project


def test_push_copy_cleanup_preserves_a_moved_update_index(
    tmp_path: Path, own_temporary: Path
) -> None:
    root, revision, scratch = push_project(tmp_path, own_temporary)
    folder = tidy_guards.push_copies(scratch)
    copy = push_copy(root, folder, "hard-eng-push-ended001", revision)
    (copy / "owner.lock").touch()
    update = tmp_path / "update"
    git(root, "worktree", "add", "-qb", "hard-eng/update", str(update), revision)
    (update / "notes.txt").write_text("Staged version\n")
    git(update, "add", "notes.txt")
    (update / "notes.txt").write_text("Unstaged version\n")
    moved = update.with_name("moved update")
    update.rename(moved)

    tidy_guards.copies_folder(root, os.environ.copy())

    assert not copy.exists()
    listed = git(root, "worktree", "list", "--porcelain")
    assert "hard-eng-push-ended001" not in listed
    assert "branch refs/heads/hard-eng/update" in listed
    git(root, "worktree", "repair", str(moved))
    assert git(moved, "show", ":notes.txt") == "Staged version"
    assert (moved / "notes.txt").read_text() == "Unstaged version\n"
