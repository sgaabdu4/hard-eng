"""#973: a Complete plan counts as edited when a commit after the last Hard Eng update touches it."""

import os
import subprocess
from pathlib import Path

import pytest
from conftest import git, init
from plans import touched_since_update

PLAN = "features/old/PLAN.md"
UPDATE = ".hooks/hard-eng-source.json"


def dated(root: Path, name: str, text: str, author: int, committed: int) -> None:
    (root / name).parent.mkdir(parents=True, exist_ok=True)
    (root / name).write_text(text)
    git(root, "add", "-A")
    subprocess.run(
        ["git", "commit", "-qm", name],
        cwd=root,
        check=True,
        env={
            **os.environ,
            "GIT_AUTHOR_DATE": f"2026-11-{author:02d}T12:00:00+00:00",
            "GIT_COMMITTER_DATE": f"2026-11-{committed:02d}T12:00:00+00:00",
        },
    )


def history(root: Path, case: str) -> Path:
    init(root)
    dated(root, PLAN, "v1\n", 1, 1)
    if case == "topic merged after the update":
        git(root, "switch", "-qc", "topic")
        dated(root, PLAN, "v2\n", 2, 2)
        git(root, "switch", "-q", "-")
        dated(root, UPDATE, "{}\n", 3, 3)
        git(root, "merge", "-q", "--no-edit", "topic")
        return root / PLAN
    if case == "merged beside the update":
        git(root, "switch", "-qc", "side")
        dated(root, PLAN, "v2\n", 2, 2)
        git(root, "switch", "-q", "-")
        dated(root, UPDATE, "{}\n", 3, 3)
        git(root, "switch", "-q", "side")
        git(root, "merge", "-q", "--no-edit", "-")
        return root / PLAN
    dated(root, UPDATE, "{}\n", 4, 10 if case == "rebased update" else 2)
    if case == "untouched":
        dated(root, "README.md", "x\n", 3, 3)
    elif case.startswith("shallow clone"):
        dated(root, "README.md", "x\n", 5, 5)
        dated(root, PLAN, "v2\n", 3, 6)
        clone = root.parent / "clone"
        depth = "1" if case.endswith("one commit") else "2"
        git(root.parent, "clone", "-q", "--depth", depth, f"file://{root}", str(clone))
        return clone / PLAN
    else:
        dated(root, PLAN, "v2\n", 1 if case == "older author date" else 5, 10)
    return root / PLAN


@pytest.mark.parametrize(
    ("case", "edited"),
    [
        ("older author date", True),
        ("rebased update", True),
        ("shallow clone", True),
        ("shallow clone of one commit", True),
        ("untouched", False),
        ("merged beside the update", False),
        ("topic merged after the update", False),
    ],
)
def test_a_plan_counts_as_edited_only_when_a_commit_after_the_update_touches_it(
    tmp_path: Path, case: str, edited: bool
) -> None:
    assert touched_since_update(history(tmp_path / "project", case)) is edited
