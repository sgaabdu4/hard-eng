"""The search for the plans that a branch took unchanged: the names it finds, and its Git starts."""

import subprocess
from collections.abc import Callable
from pathlib import Path

import pytest
from conftest import commit, git, init
from project_files import keeping
from test_plan_parent import with_parent
from test_swift import write
from test_taken_plans import (
    EPIC,
    NOTES,
    OTHER,
    OWN,
    STEP,
    TAKEN,
    Files,
    made,
    moves_so_far,
    plan,
)

from taken_plans import taken_plans

OLD = "features/old/PLAN.md"
READY = plan("Ready")
DONE = plan("Complete")
BOTH = {TAKEN: READY, OTHER: f"{DONE}\nThe work of the parent.\n"}
FOUND = {TAKEN, OTHER}
EDITED = f"{READY}\nA note of the helper.\n"


def found(root: Path, monkeypatch: pytest.MonkeyPatch) -> tuple[set[str], int]:
    """The names, and the count of Git starts; the first one lists the plans, which a Stop has done already."""
    real: Callable[..., None] = subprocess.Popen.__init__
    starts: list[list[str]] = []
    since = moves_so_far(root)

    def start(process: object, command: list[str], **named: object) -> None:
        starts.append(command)
        real(process, command, **named)

    with keeping("listings"), monkeypatch.context() as patched:
        patched.setattr(subprocess.Popen, "__init__", start)
        names = taken_plans(root, since)
    assert "ls-files" in starts[0]
    return names, len(starts) - 1


def base(folder: Path) -> Path:
    """A project whose origin holds an old Complete plan."""
    root = folder / "project"
    init(root)
    write(root, {OLD: DONE, "a.py": "value = 1\n"})
    commit(root, "the base")
    git(root, "branch", "-M", "main")
    git(root, "clone", "-q", "--bare", str(root), str(folder / "origin.git"))
    git(root, "remote", "add", "origin", str(folder / "origin.git"))
    git(root, "fetch", "-q", "origin")
    return root


SHAPES: dict[str, tuple[set[str], int]] = {
    **{how: (FOUND, 2) for how in ("name", "head", "commit", "worktree")},
    "pushed-later": (FOUND, 2),
    "own": (set(), 1),
    "source-deleted": (set(), 2),
    "no-record": (set(), 0),
    "again-from-name": (set(), 0),
    "again-from-id": (set(), 0),
}


@pytest.mark.parametrize("how", SHAPES)
def test_the_search_names_the_taken_plans_with_two_git_starts_at_most(
    tmp_path: Path, how: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = base(tmp_path)
    git(root, "switch", "-qc", "parent")
    write(root, NOTES | BOTH)
    commit(root, "the parent work")
    root = made(root, how, monkeypatch)
    assert found(root, monkeypatch) == SHAPES[how]


def on_helper(root: Path, plans: dict[str, str]) -> None:
    git(root, "switch", "-qc", "parent")
    write(root, NOTES | plans)
    commit(root, "the parent work")
    git(root, "switch", "-qc", "helper")


WORK: dict[str, tuple[Files, Files, set[str], int]] = {
    "edited": (BOTH, {TAKEN: EDITED}, {OTHER}, 2),
    "all edited": ({TAKEN: READY}, {TAKEN: EDITED}, set(), 1),
    "an own plan": (BOTH, {OWN: READY}, FOUND, 2),
    "a taken Draft": ({TAKEN: plan("Draft")}, {}, set(), 1),
    "the parent of an own step": (
        BOTH | {EPIC: READY},
        {STEP: with_parent(DONE, "features/Epic/PLAN.md")},
        FOUND,
        2,
    ),
    "the parent of a taken Draft step": (
        BOTH | {EPIC: READY, STEP: with_parent(plan("Draft"), EPIC)},
        {},
        FOUND,
        2,
    ),
    "the parent of a taken step": (
        {EPIC: READY, STEP: with_parent(READY, EPIC)},
        {},
        {EPIC, STEP},
        2,
    ),
}


@pytest.mark.parametrize("row", WORK)
def test_the_search_leaves_own_plans_and_the_parents_of_own_steps(
    tmp_path: Path, row: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    taken, work, names, starts = WORK[row]
    root = base(tmp_path)
    on_helper(root, taken)
    write(root, work)
    assert found(root, monkeypatch) == (names, starts)


TIPS: dict[str, tuple[Files, Files, set[str], int]] = {
    "the parent is merged": ({TAKEN: READY, OTHER: DONE}, {OTHER: DONE}, {TAKEN}, 2),
    "the base repaired an old plan": ({}, {OLD: f"{DONE}\nRepaired.\n"}, {OLD}, 2),
    "the base stays": ({}, {}, set(), 1),
}


@pytest.mark.parametrize("row", TIPS)
def test_the_search_compares_with_the_tip_of_the_base(
    tmp_path: Path, row: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    taken, moved, names, starts = TIPS[row]
    root = base(tmp_path)
    on_helper(root, taken)
    if moved:
        git(root, "switch", "-q", "main")
        write(root, moved)
        commit(root, "the base moves")
        git(root, "switch", "-q", "helper")
        git(root, "push", "-q", "origin", "main")
    assert found(root, monkeypatch) == (names, starts)


def test_an_old_plan_is_not_taken_from_the_base_branch(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """The branch starts on the base branch, which later changes its Complete plan; a Ready plan of the base is taken."""
    root = base(tmp_path)
    write(root, {TAKEN: READY})
    commit(root, "a Ready plan on the base")
    git(root, "switch", "-qc", "helper")
    git(root, "switch", "-q", "main")
    write(root, {OLD: f"{DONE}\nRepaired.\n"})
    commit(root, "the base moves")
    git(root, "push", "-q", "origin", "main")
    git(root, "switch", "-q", "helper")
    assert found(root, monkeypatch) == ({TAKEN}, 2)


def test_a_branch_is_not_confused_with_one_whose_name_ends_the_same(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = base(tmp_path)
    git(root, "switch", "-qc", "feature/helper")
    write(root, NOTES | BOTH)
    commit(root, "the parent work")
    git(root, "switch", "-qc", "helper", "feature/helper")
    assert found(root, monkeypatch) == (FOUND, 2)


@pytest.mark.parametrize("state", ["detached", "no known base", "a broken plan"])
def test_the_search_finds_nothing_when_it_cannot_tell(
    tmp_path: Path, state: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = base(tmp_path)
    on_helper(root, BOTH)
    if state == "detached":
        git(root, "switch", "-q", "--detach")
    if state == "no known base":
        git(root, "remote", "remove", "origin")
        git(root, "branch", "-m", "main", "trunk")
    if state == "a broken plan":
        (root / OWN).parent.mkdir(parents=True)
        (root / OWN).write_bytes(b"Status: Ready\n\xff\n")
    names, starts = found(root, monkeypatch)
    assert names == set()
    assert starts <= 1
