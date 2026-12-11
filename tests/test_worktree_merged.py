"""A worktree counts as merged when a long-lived branch holds all of its changes, whatever the merge shape; any work that no long-lived branch holds keeps it."""

from __future__ import annotations

import os
import subprocess
from pathlib import Path

import pytest
from conftest import commit, git
from worktree_cleanup import apply_plan
from worktree_repos import (
    OLD,
    add_origin,
    idle,
    land_by_rebase,
    land_by_squash,
    plan_for,
    project,
    removed,
    runner,
    why_kept,
    worktree,
)


def test_a_worktree_with_no_own_commits_is_removed(tmp_path: Path) -> None:
    main = project(tmp_path)
    fresh = worktree(main, "fresh", change=None)
    idle(fresh)
    plan = plan_for(main, git(main, "rev-parse", "HEAD"))
    assert removed(plan) == [f"merged worktree {fresh}"]
    assert (
        apply_plan(plan, main, runner())[0]
        == f"Cleanup removed merged worktree {fresh}"
    )
    assert not fresh.exists()


def test_a_detached_merged_worktree_is_removed(tmp_path: Path) -> None:
    main = project(tmp_path)
    task = worktree(main, "task")
    base = land_by_rebase(main, "task")
    git(task, "switch", "-q", "--detach", "HEAD")
    idle(task)
    plan = plan_for(main, base)
    assert removed(plan) == [f"merged worktree {task}"]


def test_a_squash_merged_branch_is_removed(tmp_path: Path) -> None:
    main = project(tmp_path)
    task = worktree(main, "task")
    (task / "more.txt").write_text("more\n")
    git(task, "add", ".")
    git(task, "commit", "-qm", "a second commit")
    base = land_by_squash(main, "task")
    idle(task)
    plan = plan_for(main, base)
    assert removed(plan) == [f"merged worktree {task}"]


def test_a_branch_merged_into_the_integration_branch_is_removed(
    tmp_path: Path,
) -> None:
    main = project(tmp_path, base="develop")
    task = worktree(main, "task", start="develop")
    land_by_rebase(main, "task", into="develop")
    idle(task)
    plan = plan_for(main, git(main, "rev-parse", "main"))
    assert removed(plan) == [f"merged worktree {task}"]


def test_a_branch_with_unmerged_work_stays(tmp_path: Path) -> None:
    main = project(tmp_path)
    task = worktree(main, "task")
    idle(task)
    plan = plan_for(main, git(main, "rev-parse", "HEAD"))
    assert removed(plan) == []
    assert why_kept(plan, task) == "its branch is not merged"


def test_a_worktree_on_a_long_lived_branch_stays(tmp_path: Path) -> None:
    main = project(tmp_path, base="develop")
    path = main.parent / "develop-copy"
    git(main, "worktree", "add", "-q", str(path), "develop")
    idle(path)
    plan = plan_for(main, git(main, "rev-parse", "main"))
    assert removed(plan) == []
    assert why_kept(plan, path) == "it is on the long-lived branch develop"


def test_a_worktree_in_a_paused_rebase_stays(tmp_path: Path) -> None:
    main = project(tmp_path)
    task = worktree(main, "task", change=None)
    (task / "app.txt").write_text("task\n")
    git(task, "commit", "-qam", "task edits app")
    (main / "app.txt").write_text("main\n")
    git(main, "commit", "-qam", "main edits app")
    subprocess.run(
        ["git", "rebase", "main"], check=False, cwd=task, capture_output=True
    )
    idle(task)
    plan = plan_for(main, git(main, "rev-parse", "HEAD"))
    assert removed(plan) == []
    assert "is not finished (rebase-merge)" in why_kept(plan, task)


def test_commits_that_only_the_head_log_names_keep_the_worktree(
    tmp_path: Path,
) -> None:
    main = project(tmp_path)
    task = worktree(main, "task", change=None, detach=True)
    (task / "lost.txt").write_text("kept only by the log\n")
    commit(task, "work on a detached head")
    git(task, "switch", "-q", "--detach", "main")
    idle(task)
    plan = plan_for(main, git(main, "rev-parse", "HEAD"))
    assert removed(plan) == []
    assert "its HEAD log names commits that no branch holds" in why_kept(plan, task)


def test_log_commits_that_a_long_lived_branch_holds_do_not_keep_the_worktree(
    tmp_path: Path,
) -> None:
    main = project(tmp_path)
    task = worktree(main, "task")
    base = land_by_squash(main, "task")
    git(task, "switch", "-q", "--detach", "main")
    git(main, "branch", "-D", "task")
    idle(task)
    plan = plan_for(main, base)
    assert removed(plan) == [f"merged worktree {task}"]


def test_a_rebase_merged_branch_is_removed(tmp_path: Path) -> None:
    main = project(tmp_path)
    task = worktree(main, "task")
    base = land_by_rebase(main, "task")
    idle(task)
    plan = plan_for(main, base)
    assert removed(plan) == [f"merged worktree {task}"]


def test_a_branch_merged_into_the_default_branch_is_removed(tmp_path: Path) -> None:
    main = project(tmp_path, base="develop")
    add_origin(main)
    task = worktree(main, "task")
    land_by_rebase(main, "task", into="main")
    git(main, "push", "-q", "origin", "main")
    idle(task)
    plan = plan_for(main, git(main, "rev-parse", "origin/develop"))
    assert removed(plan) == [f"merged worktree {task}"]


def test_a_branch_merged_only_into_an_unpushed_local_branch_stays(
    tmp_path: Path,
) -> None:
    main = project(tmp_path, base="develop")
    add_origin(main)
    task = worktree(main, "task")
    land_by_rebase(main, "task", into="main")
    idle(task)
    plan = plan_for(main, git(main, "rev-parse", "origin/develop"))
    assert removed(plan) == []
    assert why_kept(plan, task) == "its branch is not merged"


def test_an_edit_made_in_a_merge_commit_keeps_the_worktree(tmp_path: Path) -> None:
    main = project(tmp_path)
    git(main, "switch", "-q", "-c", "side")
    (main / "side.txt").write_text("side\n")
    commit(main, "side work")
    git(main, "switch", "-q", "main")
    task = worktree(main, "task", change=None)
    git(task, "merge", "-q", "--no-commit", "--no-ff", "side")
    (task / "extra.txt").write_text("only in the merge commit\n")
    git(task, "add", ".")
    git(task, "commit", "-qm", "merge the side work with an edit")
    git(main, "cherry-pick", "side")
    idle(task)
    plan = plan_for(main, git(main, "rev-parse", "HEAD"))
    assert removed(plan) == []
    assert why_kept(plan, task) == "its branch is not merged"


def test_a_removed_worktree_leaves_a_rescue_ref_for_its_commit(tmp_path: Path) -> None:
    main = project(tmp_path)
    task = worktree(main, "task")
    base = land_by_squash(main, "task")
    git(task, "switch", "-q", "--detach", "HEAD")
    git(main, "branch", "-D", "task")
    head = git(task, "rev-parse", "HEAD")
    idle(task)
    plan = plan_for(main, base)
    assert removed(plan) == [f"merged worktree {task}"]
    apply_plan(plan, main, runner())
    assert not task.exists()
    refs = git(main, "for-each-ref", "--format=%(refname)", "refs/hard-eng/tidy")
    assert refs.strip().endswith(f"/{head}")


def test_a_repository_with_reftable_storage_keeps_every_worktree(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("GIT_DEFAULT_REF_FORMAT", "reftable")
    main = project(tmp_path)
    task = worktree(main, "task")
    base = land_by_rebase(main, "task")
    index = Path(git(task, "rev-parse", "--absolute-git-dir")) / "index"
    os.utime(index, (OLD, OLD))
    plan = plan_for(main, base)
    assert removed(plan) == []
    assert why_kept(plan, task) == "its reflog is not a plain file (reftable storage)"
