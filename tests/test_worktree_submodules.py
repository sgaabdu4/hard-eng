"""A worktree whose submodules sit at their recorded commits with no local work is removed, with force used only for Git's refusal and only after a fresh check."""

from __future__ import annotations

from pathlib import Path

import pytest
from conftest import commit, git, init
from worktree_cleanup import apply_plan
from worktree_repos import (
    ALLOW,
    add_part,
    idle,
    land_by_rebase,
    plan_for,
    project,
    removed,
    runner,
    start_part,
    why_kept,
    worktree,
)


def merged_with_part(tmp_path: Path, name: str = "part") -> tuple[Path, Path, str]:
    main = project(tmp_path)
    add_part(tmp_path, main, name)
    task = worktree(main, "task")
    start_part(task)
    base = land_by_rebase(main, "task")
    idle(task)
    return main, task, base


def signed_part(task: Path) -> Path:
    """The submodule of the task, with a committer so that a test can commit in it."""
    part = task / "part"
    git(part, "config", "user.name", "Fixture")
    git(part, "config", "user.email", "fixture@example.invalid")
    return part


def test_a_clean_submodule_worktree_is_removed(tmp_path: Path) -> None:
    main, task, base = merged_with_part(tmp_path)
    plan = plan_for(main, base)
    assert removed(plan) == [f"merged worktree {task}"]
    assert plan.actions[0].commands[-1] == [
        "git",
        "worktree",
        "remove",
        "--force",
        str(task),
    ]
    assert (
        apply_plan(plan, main, runner())[0] == f"Cleanup removed merged worktree {task}"
    )
    assert not task.exists()


def test_a_worktree_with_no_submodule_is_removed_without_force(tmp_path: Path) -> None:
    main = project(tmp_path)
    task = worktree(main, "task")
    base = land_by_rebase(main, "task")
    idle(task)
    plan = plan_for(main, base)
    assert plan.actions[0].commands[-1] == ["git", "worktree", "remove", str(task)]


def test_a_submodule_with_work_keeps_the_worktree(tmp_path: Path) -> None:
    main, task, base = merged_with_part(tmp_path)
    (task / "part/part.txt").write_text("edited in the part\n")
    plan = plan_for(main, base)
    assert removed(plan) == []
    assert "part" in why_kept(plan, task)


def test_a_submodule_with_a_local_commit_keeps_the_worktree(tmp_path: Path) -> None:
    main, task, base = merged_with_part(tmp_path)
    part = signed_part(task)
    (part / "new.txt").write_text("new\n")
    git(part, "switch", "-qc", "local")
    commit(part, "a commit that no remote has")
    git(part, "switch", "-q", "--detach", "HEAD~1")
    plan = plan_for(main, base)
    assert removed(plan) == []
    assert why_kept(plan, task) == "a submodule holds work"


def test_work_that_appears_after_the_plan_keeps_the_worktree(tmp_path: Path) -> None:
    main, task, base = merged_with_part(tmp_path)
    plan = plan_for(main, base)
    (task / "part/part.txt").write_text("written after the plan\n")
    report = apply_plan(plan, main, runner())
    assert task.is_dir()
    assert (task / "part/part.txt").read_text() == "written after the plan\n"
    assert any(
        line.startswith(f"Cleanup kept merged worktree {task}: ") and "part" in line
        for line in report
    )


def test_work_that_appears_after_the_plan_in_a_plain_worktree_keeps_it(
    tmp_path: Path,
) -> None:
    main = project(tmp_path)
    task = worktree(main, "task")
    base = land_by_rebase(main, "task")
    idle(task)
    plan = plan_for(main, base)
    (task / "notes.txt").write_text("written after the plan\n")
    report = apply_plan(plan, main, runner())
    assert (task / "notes.txt").is_file()
    assert any(f"Cleanup kept merged worktree {task}: " in line for line in report)


def test_a_submodule_commit_that_only_its_log_names_keeps_the_worktree(
    tmp_path: Path,
) -> None:
    main, task, base = merged_with_part(tmp_path)
    part = signed_part(task)
    (part / "new.txt").write_text("new\n")
    commit(part, "a detached commit that nothing names")
    git(task, *ALLOW, "submodule", "update", "-q")
    assert not (part / "new.txt").exists()
    plan = plan_for(main, base)
    assert removed(plan) == []
    assert why_kept(plan, task) == "a submodule holds work"


@pytest.mark.parametrize("name", ["part", "kept-under-another-name"])
def test_a_deinitialized_submodule_that_keeps_a_stash_keeps_the_worktree(
    tmp_path: Path, name: str
) -> None:
    main, task, base = merged_with_part(tmp_path, name)
    part = signed_part(task)
    (part / "part.txt").write_text("stashed work\n")
    git(part, "stash", "push", "-q")
    git(task, "submodule", "deinit", "-q", "part")
    plan = plan_for(main, base)
    assert removed(plan) == []
    assert why_kept(plan, task) == "a submodule holds work"


def test_a_deinitialized_nested_submodule_that_keeps_a_stash_keeps_the_worktree(
    tmp_path: Path,
) -> None:
    inner = tmp_path / "inner"
    init(inner)
    (inner / "inner.txt").write_text("inner\n")
    commit(inner, "inner")
    main = project(tmp_path)
    add_part(tmp_path, main)
    git(tmp_path / "module", *ALLOW, "submodule", "add", "-q", str(inner), "deep")
    commit(tmp_path / "module", "add the deep module")
    git(main / "part", "pull", "-q", "origin", "HEAD")
    git(main, "add", "part")
    commit(main, "move the part")
    task = worktree(main, "task")
    git(task, *ALLOW, "submodule", "update", "--init", "--recursive", "-q")
    base = land_by_rebase(main, "task")
    idle(task)
    deep = task / "part/deep"
    git(deep, "config", "user.name", "Fixture")
    git(deep, "config", "user.email", "fixture@example.invalid")
    (deep / "inner.txt").write_text("stashed work\n")
    git(deep, "stash", "push", "-q")
    git(task / "part", "submodule", "deinit", "-q", "deep")
    plan = plan_for(main, base)
    assert removed(plan) == []
    assert why_kept(plan, task) == "a submodule holds work"
