"""A branch change, a merge or a rebase that moves a submodule pointer syncs a clean submodule checkout, and leaves any other checkout alone."""

import shutil
import subprocess
from pathlib import Path

import hook_chain
import pytest
from conftest import SOURCE, commit, git, init

HOOKS = ("post-checkout", "post-merge", "post-rewrite")
MARK = "ran-sync"


def allow_file_protocol(monkeypatch: pytest.MonkeyPatch) -> None:
    for name, value in (
        ("GIT_CONFIG_COUNT", "1"),
        ("GIT_CONFIG_KEY_0", "protocol.file.allow"),
        ("GIT_CONFIG_VALUE_0", "always"),
    ):
        monkeypatch.setenv(name, value)


def install_hooks(project: Path) -> None:
    (project / ".hooks").mkdir()
    with (project / ".git/info/exclude").open("a") as exclude:
        exclude.write(".hooks/\n")
    shutil.copy(SOURCE / ".hooks/submodules.py", project / ".hooks/submodules.py")
    for name in HOOKS:
        hook = project / ".git/hooks" / name
        hook.write_text(hook_chain.WORKTREE_LAUNCHER)
        hook.chmod(0o755)


def two_pointers(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> tuple[Path, str, str]:
    """A project whose branch `main` pins the first commit of its submodule and whose branch `moved` pins the second."""
    allow_file_protocol(monkeypatch)
    library = tmp_path / "library"
    init(library)
    (library / "a.txt").write_text("one")
    first = commit(library, "one")
    (library / "a.txt").write_text("two")
    second = commit(library, "two")
    git(library, "checkout", "-q", first)
    project = tmp_path / "project"
    init(project)
    git(project, "branch", "-M", "main")
    git(project, "submodule", "add", "-q", str(library), "component")
    git(project, "-C", "component", "checkout", "-q", first)
    commit(project, "pin the first commit")
    git(project, "checkout", "-qb", "moved")
    git(project, "-C", "component", "checkout", "-q", second)
    commit(project, "pin the second commit")
    git(project, "checkout", "-q", "main")
    git(project, "submodule", "update", "-q")
    install_hooks(project)
    return project, first, second


def sub_head(project: Path) -> str:
    return git(project / "component", "rev-parse", "HEAD")


def run(project: Path, *arguments: str) -> str:
    done = subprocess.run(
        ["git", *arguments],
        cwd=project,
        capture_output=True,
        text=True,
        check=True,
    )
    return done.stdout + done.stderr


def move(project: Path, how: str) -> str:
    if how == "switch":
        return run(project, "switch", "-q", "moved")
    if how == "merge":
        return run(project, "merge", "--ff-only", "-q", "moved")
    if how == "rebase with nothing to replay":
        return run(project, "rebase", "-q", "moved")
    git(project, "checkout", "-qb", "topic")
    (project / "topic.txt").write_text("topic")
    commit(project, "topic")
    return run(project, "rebase", "-q", "moved")


MOVES = ["switch", "merge", "rebase", "rebase with nothing to replay"]


@pytest.mark.parametrize("how", MOVES)
def test_a_moved_pointer_syncs_a_clean_submodule(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, how: str
) -> None:
    project, first, second = two_pointers(tmp_path, monkeypatch)
    assert sub_head(project) == first
    shown = move(project, how)
    assert sub_head(project) == second
    assert not git(project, "status", "--porcelain")
    assert "component" not in shown


@pytest.mark.parametrize("place", ["checkout", "linked worktree"])
def test_a_rebase_of_a_branch_that_moved_the_pointer_keeps_its_recorded_commit(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, place: str
) -> None:
    project, _, second = two_pointers(tmp_path, monkeypatch)
    (project / "note.txt").write_text("main moves on")
    commit(project, "main moves on")
    if place == "checkout":
        tree = project
        run(tree, "switch", "-q", "moved")
    else:
        tree = tmp_path / "linked"
        git(project, "worktree", "add", "-q", str(tree), "moved")
        (tree / ".hooks").mkdir()
        shutil.copy(project / ".hooks/submodules.py", tree / ".hooks/submodules.py")
        git(tree, "submodule", "update", "-q", "--init")
    assert sub_head(tree) == second
    shown = run(tree, "rebase", "-q", "main")
    assert sub_head(tree) == second
    assert not git(tree, "status", "--porcelain")
    assert "component" not in shown


@pytest.mark.parametrize("how", MOVES)
def test_a_submodule_with_a_local_edit_is_left_alone_with_one_line(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, how: str
) -> None:
    project, first, _ = two_pointers(tmp_path, monkeypatch)
    (project / "component/a.txt").write_text("my edit")
    shown = move(project, how)
    assert sub_head(project) == first
    assert (project / "component/a.txt").read_text() == "my edit"
    notices = [line for line in shown.splitlines() if "component" in line]
    assert len(notices) == 1
    assert "Hard Eng" in notices[0]


def test_a_submodule_with_a_commit_the_old_pointer_lacked_is_left_alone(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project, _, _ = two_pointers(tmp_path, monkeypatch)
    (project / "component/b.txt").write_text("mine")
    git(project / "component", "add", "b.txt")
    git(
        project / "component",
        "-c",
        "user.name=Fixture",
        "-c",
        "user.email=fixture@example.invalid",
        "commit",
        "-qm",
        "my own commit",
    )
    mine = sub_head(project)
    shown = run(project, "switch", "-q", "moved")
    assert sub_head(project) == mine
    assert len([line for line in shown.splitlines() if "component" in line]) == 1


def test_no_pointer_change_starts_no_submodule_work(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project, _, _ = two_pointers(tmp_path, monkeypatch)
    (project / ".hooks/submodules.py").write_text(
        f"from pathlib import Path\nPath({str(project / MARK)!r}).write_text('x')\n"
    )
    git(project, "checkout", "-qb", "same")
    (project / "note.txt").write_text("a note")
    commit(project, "no pointer change")
    run(project, "switch", "-q", "main")
    run(project, "switch", "-q", "same")
    assert not (project / MARK).exists()
    run(project, "switch", "-q", "moved")
    assert (project / MARK).exists()
