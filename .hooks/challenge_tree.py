"""The tree of a commit, and the clean review of an earlier commit that has the same tree: a history rewrite that keeps the tree keeps the review."""

import json
import subprocess
from pathlib import Path

from challenge import store

EQUAL_TREE = "equal-tree"
TREE = "^{tree}"


def tree_of(root: Path, commit: str) -> str:
    """The tree id of a commit; empty when git does not know the commit."""
    done = subprocess.run(
        ["git", "rev-parse", "--verify", "-q", commit + TREE],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    return done.stdout.strip() if done.returncode == 0 else ""


def tree_field(root: Path, commit: str) -> dict[str, str]:
    """The `tree` entry of a review record of this commit; empty when git does not know the commit."""
    return {"tree": tree} if (tree := tree_of(root, commit)) else {}


def equal_tree_review(
    root: Path, revision: str, point: str
) -> tuple[str, dict[str, str]]:
    """The newest clean review of an earlier commit that covers the branch from `point` and has the tree of `revision`, with its commit; empty when none exists. A review keeps the tree of its commit, so one whose commit git has lost can still carry; an older record takes the tree from git. Git is asked only when a clean review of this branch point exists."""
    paths = sorted(
        (
            path
            for path in store(root, "").glob("*.json")
            if ".ask" not in path.suffixes
        ),
        key=lambda path: path.stat().st_mtime_ns,
        reverse=True,
    )
    wanted = ""
    for path in paths:
        try:
            record = json.loads(path.read_text())
        except (OSError, ValueError):
            continue
        if (
            path.stem == revision
            or not isinstance(record, dict)
            or record.get("outcome") != "clean"
            or record.get("covers") != point
            or record.get("once")
        ):
            continue
        wanted = wanted or tree_of(root, revision)
        if wanted and (record.get("tree") or tree_of(root, path.stem)) == wanted:
            return path.stem, record
    return "", {}
