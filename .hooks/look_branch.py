"""Which commits a look run counts as held by its branch: the commits that `head` holds and the heads that the branch pointed at before a rebase. Git answers once for each run while `look` keeps the `run` scope open, however many records and passes ask."""

import subprocess
from collections.abc import Iterable
from pathlib import Path

from challenge import branch_reflog, git_text
from project_files import keep

HEX = frozenset("0123456789abcdef")
CHUNK = 2000


def on_branch(root: Path, ancestor: str, head: str) -> bool:
    done = subprocess.run(
        ["git", "merge-base", "--is-ancestor", ancestor, head],
        cwd=root,
        capture_output=True,
        check=False,
    )
    return done.returncode == 0


def branch_heads(root: Path, head: str, ref: str = "") -> frozenset[str]:
    """The commits that the branch `ref` (default: the checked-out branch) has pointed at since it was made, from its reflog, when `head` is one of them; so a head from before a rebase stays a head of the branch."""

    def read() -> frozenset[str]:
        heads = frozenset(commit for commit, _ in branch_reflog(root, ref))
        return heads if head in heads else frozenset()

    return keep("run", ("heads", str(root), head, ref), read)


def _asked(root: Path, owners: list[str], head: str) -> dict[str, bool]:
    """Whether `head` holds each owner: one rev-list and one cat-file for all full ids, one merge-base for a lone or short id."""
    full = [owner for owner in owners if len(owner) in (40, 64) and set(owner) <= HEX]
    answers = {
        owner: on_branch(root, owner, head) for owner in owners if owner not in full
    }
    if len(full) < 2:
        return {**answers, **{owner: on_branch(root, owner, head) for owner in full}}
    try:
        beyond = {
            commit
            for start in range(0, len(full), CHUNK)
            for commit in git_text(
                root,
                "rev-list",
                "--ignore-missing",
                *full[start : start + CHUNK],
                f"^{head}",
            ).split()
        }
        inside = [owner for owner in full if owner not in beyond]
        checked = (
            subprocess.run(
                ["git", "cat-file", "--batch-check"],
                cwd=root,
                input="\n".join(inside) + "\n",
                capture_output=True,
                text=True,
                check=True,
            ).stdout
            if inside
            else ""
        )
    except subprocess.CalledProcessError:
        return {**answers, **{owner: on_branch(root, owner, head) for owner in full}}
    commits = {line.split()[0] for line in checked.splitlines() if " commit " in line}
    return {**answers, **{owner: owner in commits for owner in full}}


def held_by(root: Path, owners: Iterable[str], head: str) -> set[str]:
    """The owners that `head` holds. Each owner is asked of git one time for each run while the `run` scope is open."""
    wanted = set(owners)
    known: dict[str, bool] = keep("run", ("held", str(root), head), dict)
    if asking := sorted(wanted - known.keys()):
        known.update(_asked(root, asking, head))
    return {owner for owner in wanted if known[owner]}


def branch_commits(root: Path, commits: Iterable[str], head: str) -> set[str]:
    """The commits among these that the branch of `head` holds: those that `head` holds, and those that the branch pointed at before a rebase (see `branch_heads`)."""
    wanted = set(commits)
    heads = branch_heads(root, head)
    return (wanted & heads) | held_by(root, wanted - heads, head)
