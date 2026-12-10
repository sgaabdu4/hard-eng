"""A read made on the base branch never holds a picture back on a feature branch; a read made on the branch does."""

import json
from pathlib import Path

import pytest
from conftest import commit, git
from test_look import good_answer, install_agent, look_project, make_images, run_look
from test_look_full_read import head_of, unsent_log, write_policy

project = pytest.fixture(look_project)


def read_on_base(
    tmp_path: Path, project: Path, later_base_commit: bool
) -> tuple[list[Path], str]:
    """Two images read on `main`; with `later_base_commit`, a base commit comes after the read. Then `work` starts at the end of `main`. Returns the images and the branch point."""
    write_policy(project)
    (project / ".gitignore").write_text(".hard-eng/\n")
    commit(project, "inputs")
    images = make_images(project, 2)
    install_agent(tmp_path, "claude", 2, good_answer(2))
    run_look(project, "claude", images)
    if later_base_commit:
        (project / "base-notes.txt").write_text("a later base commit\n")
        commit(project, "a later base commit")
    point = head_of(project)
    git(project, "update-ref", "refs/remotes/origin/main", point)
    git(project, "checkout", "-q", "-b", "work")
    return images, point


@pytest.mark.parametrize("later_base_commit", [False, True])
def test_a_read_on_the_base_branch_holds_nothing_back_but_a_read_on_the_branch_does(
    tmp_path: Path, project: Path, later_base_commit: bool
) -> None:
    images, _ = read_on_base(tmp_path, project, later_base_commit)
    (project / "notes.txt").write_text("the first branch commit\n")
    commit(project, "the first branch commit")
    log = unsent_log(tmp_path, 2, good_answer(2))
    run_look(project, "claude", images)
    assert json.loads(log.read_text())["files"] == ["image-1.png", "image-2.png"]
    log.unlink()
    (project / "notes.txt").write_text("the second branch commit\n")
    commit(project, "the second branch commit")
    run_look(project, "claude", images)
    assert not log.exists()
