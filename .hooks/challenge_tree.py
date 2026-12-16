"""The tree of a commit, and the clean review of an earlier commit that has the same tree: a history rewrite that keeps the tree keeps the review."""

import json
import subprocess
from collections.abc import Iterable
from pathlib import Path
from typing import NamedTuple

from challenge import store
from ship_record import tree_of

EQUAL_TREE = "equal-tree"
JOIN_COVER = "join:"
JOIN_CONFLICT = JOIN_COVER + "conflict:"
CHUNK = 2000


class MergeTree(NamedTuple):
    tree: str
    conflicted: bool = False
    paths: tuple[str, ...] = ()


class MergePatch(NamedTuple):
    merge: str
    path: str
    text: str

    @property
    def conflicted(self) -> bool:
        return any(
            line.startswith("remerge CONFLICT") for line in self.text.splitlines()
        )


class JoinComparison(NamedTuple):
    tree: str
    tip: str
    conflicts: tuple[str, ...] = ()
    ignored: tuple[str, ...] = ()


def trees_of(root: Path, commits: Iterable[str]) -> dict[str, str]:
    """The tree id of each of these full commit ids that git knows, from one `rev-list`; the ids go as arguments, so no pipe opens for input."""
    wanted = sorted(set(commits))
    if not wanted:
        return {}
    words: list[str] = []
    for start in range(0, len(wanted), CHUNK):
        words += subprocess.run(
            [
                "git",
                "rev-list",
                "--no-walk=unsorted",
                "--ignore-missing",
                "--format=%T",
                "--end-of-options",
                *wanted[start : start + CHUNK],
            ],
            cwd=root,
            capture_output=True,
            text=True,
            check=False,
        ).stdout.split()
    known = dict(zip(words[1::3], words[2::3], strict=False))
    return {commit: known[commit] for commit in wanted if commit in known}


def tree_field(root: Path, commit: str) -> dict[str, str]:
    """The `tree` entry of a review record of this commit; empty when git does not know the commit."""
    return {"tree": tree} if (tree := tree_of(root, commit)) else {}


def review_cover(root: Path, revision: str, point: str | None) -> str | None:
    from ship_record import join_review_scope

    scope = join_review_scope(root, revision, point)
    if scope is None:
        return point
    prefix = JOIN_CONFLICT if scope.conflicts else JOIN_COVER
    key = f"{prefix}{scope.tree}:{point}:{scope.tip}"
    if scope.conflicts or scope.ignored:
        return f"{key}:{json.dumps((scope.conflicts, scope.ignored))}"
    return key


def review_tree(cover: str | None) -> str:
    if cover and cover.startswith(JOIN_COVER):
        parts = cover.removeprefix(JOIN_CONFLICT).removeprefix(JOIN_COVER)
        return parts.partition(":")[0]
    return ""


def inherited_tips(cover: str | None) -> tuple[str, ...]:
    if cover and cover.startswith(JOIN_COVER):
        parts = cover.removeprefix(JOIN_CONFLICT).removeprefix(JOIN_COVER)
        return tuple(parts.split(":", 3)[1:3])
    return ()


def conflict_paths(cover: str | None) -> tuple[str, ...]:
    return _join_paths(cover)[0]


def ignored_paths(cover: str | None) -> tuple[str, ...]:
    return _join_paths(cover)[1]


def _join_paths(cover: str | None) -> tuple[tuple[str, ...], tuple[str, ...]]:
    if cover and cover.startswith(JOIN_COVER):
        parts = cover.removeprefix(JOIN_CONFLICT).removeprefix(JOIN_COVER).split(":", 3)
        if len(parts) == 4:
            conflicts, ignored = json.loads(parts[3])
            return tuple(conflicts), tuple(ignored)
    return (), ()


def join_diff(
    root: Path, tree: str, revision: str, cover: str | None
) -> tuple[list[str], list[str]]:
    from change_size import _committed_change

    status, counts = _committed_change(root, tree, revision)
    ignored = set(ignored_paths(cover))
    if not ignored:
        return status, counts
    kept = [
        part
        for kind, path in zip(status[::2], status[1::2], strict=True)
        if path not in ignored
        for part in (kind, path)
    ]
    return kept, [count for count in counts if count.split("\t", 2)[-1] not in ignored]


def conflicted_join(cover: str | None) -> bool:
    return bool(cover and cover.startswith(JOIN_CONFLICT))


def join_verdict(
    root: Path,
    revision: str,
    cover: str | None,
    diff: tuple[list[str], list[str]] | None = None,
) -> tuple[bool, str] | None:
    if conflicted_join(cover):
        return False, "the join needs a review of its merge resolutions"
    if tree := review_tree(cover):
        from change_size import size_verdict

        return size_verdict(
            root,
            revision=revision,
            tree=tree,
            diff=diff if diff is not None else join_diff(root, tree, revision, cover),
        )
    return None


def related_join_review(
    root: Path, head: str, current: str, reviewed: str, previous: str
) -> bool:
    from ship_record import _is_ancestor

    if previous == current:
        return True
    old, new = inherited_tips(previous), inherited_tips(current)
    return (
        len(old) == len(new) == 2
        and _is_ancestor(root, reviewed, head)
        and all(
            before == after or _is_ancestor(root, before, after)
            for before, after in zip(old, new, strict=True)
        )
    )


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
            clean = record.get("outcome") == "clean" and (
                not record.get("once") or conflicted_join(point)
            )
            return (commit, record) if clean else ("", {})
    return "", {}
