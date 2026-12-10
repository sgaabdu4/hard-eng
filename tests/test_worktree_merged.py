"""A worktree counts as merged when a long-lived branch holds all of its changes, whatever the merge shape; any work that no long-lived branch holds keeps it."""

from __future__ import annotations

from pathlib import Path

from conftest import git
from worktree_cleanup import apply_plan
from worktree_repos import (
    idle,
    land_by_rebase,
    land_by_squash,
    plan_for,
    project,
    removed,
    runner,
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
