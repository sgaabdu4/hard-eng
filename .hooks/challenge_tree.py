"""The tree of a commit, and the clean review of an earlier commit that has the same tree: a history rewrite that keeps the tree keeps the review."""

import json
import subprocess
from collections.abc import Iterable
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


def trees_of(root: Path, commits: Iterable[str]) -> dict[str, str]:
    """The tree id of each of these commits that git knows, from one `cat-file`."""
    wanted = sorted(set(commits))
    if not wanted:
        return {}
    done = subprocess.run(
        ["git", "cat-file", "--batch-check"],
        cwd=root,
        input="".join(commit + TREE + "\n" for commit in wanted),
        capture_output=True,
        text=True,
        check=False,
    )
    rows = [line.split() for line in done.stdout.splitlines()]
    return {
        commit: row[0]
        for commit, row in zip(wanted, rows, strict=False)
        if len(row) == 3 and row[1] == "tree"
    }


def tree_field(root: Path, commit: str) -> dict[str, str]:
    """The `tree` entry of a review record of this commit; empty when git does not know the commit."""
    return {"tree": tree} if (tree := tree_of(root, commit)) else {}


def equal_tree_review(
    root: Path, revision: str, point: str
) -> tuple[str, dict[str, str]]:
    """The newest completed review of an earlier commit that covers the branch from `point` and has the tree of `revision`, with its commit, when it is clean; empty when none exists or the newest one has findings, as in the history rule. A review keeps the tree of its commit, so one whose commit git has lost can still carry; git answers for an older record, once for all of them."""
    found: list[tuple[str, dict[str, str]]] = []
    for path in sorted(
        (
            path
            for path in store(root, "").glob("*.json")
            if ".ask" not in path.suffixes
        ),
        key=lambda path: path.stat().st_mtime_ns,
        reverse=True,
    ):
        try:
            record = json.loads(path.read_text())
        except (OSError, ValueError):
            continue
        if (
            path.stem != revision
            and isinstance(record, dict)
            and not str(record.get("outcome")).startswith("not done")
            and record.get("covers") == point
        ):
            found.append((path.stem, record))
    if not found or not (wanted := tree_of(root, revision)):
        return "", {}
    asked = trees_of(root, [commit for commit, record in found if "tree" not in record])
    for commit, record in found:
        if (record.get("tree") or asked.get(commit)) == wanted:
            clean = record.get("outcome") == "clean" and not record.get("once")
            return (commit, record) if clean else ("", {})
    return "", {}
