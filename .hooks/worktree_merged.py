"""Whether a long-lived branch holds all of a worktree's changes, and what the HEAD log of a worktree names that nothing holds."""

from __future__ import annotations

import shutil
from collections.abc import Callable
from pathlib import Path
from typing import NamedTuple

from tidy_guards import logged_ids, make_scratch, tidy_run, tree_holds

UNFINISHED = (
    "rebase-merge",
    "rebase-apply",
    "MERGE_HEAD",
    "CHERRY_PICK_HEAD",
    "REVERT_HEAD",
    "BISECT_LOG",
    "BISECT_START",
    "sequencer",
)

PullMerged = Callable[[str, str | None], bool]


class Ran(NamedTuple):
    code: int
    out: str


Runner = Callable[[list[str], Path], Ran]


class LongLived(NamedTuple):
    tips: list[str]
    names: set[str]


class Scratch:
    """The scratch repository of the merge test, made on first use and removed at the end."""

    def __init__(self, root: Path) -> None:
        self.root = root
        self.path: Path | None = None

    def __call__(self) -> Path:
        if self.path is None:
            self.path = make_scratch(self.root)
        return self.path

    def close(self) -> None:
        if self.path is not None:
            shutil.rmtree(self.path, ignore_errors=True)
            self.path = None


def long_lived(root: Path, base: str, run: Runner) -> LongLived:
    """The commits of the base that ship passes, the base of the shipping policy and the default branch; a repository with a remote reads only the remote's copy, which others share."""
    from shipping import ShippingError, load_policy, reading_newer_policy_keys

    names: list[str] = []
    try:
        with reading_newer_policy_keys():
            policy = load_policy(root, required=False)
    except ShippingError:
        policy = None
    if policy:
        names.append(policy["base"])
    default = run(["git", "symbolic-ref", "--short", "refs/remotes/origin/HEAD"], root)
    if default.code == 0:
        names.append(default.out.strip().removeprefix("origin/"))
    shared = bool(run(["git", "remote"], root).out.split())
    refs = [base, *(_branch_ref(name, shared) for name in dict.fromkeys(names))]
    tips = [_tip(root, ref, run) for ref in dict.fromkeys(refs)]
    return LongLived(list(dict.fromkeys(tip for tip in tips if tip)), set(names))


def _branch_ref(name: str, shared: bool) -> str:
    return f"refs/remotes/origin/{name}" if shared else f"refs/heads/{name}"


def _tip(root: Path, ref: str, run: Runner) -> str:
    found = run(["git", "rev-parse", "--verify", "--quiet", f"{ref}^{{commit}}"], root)
    return found.out.strip() if found.code == 0 else ""


def merged_by(
    root: Path,
    longs: LongLived,
    head: str,
    run: Runner,
    scratch: Scratch,
) -> bool:
    """Some long-lived branch holds every change of the head: its patches all reached it, or merging the head into it changes nothing; `git cherry` skips merge commits, so a head with one needs the content proof."""
    for tip in longs.tips:
        cherry = run(["git", "cherry", tip, head], root)
        if cherry.code == 0 and not any(
            line.startswith("+") for line in cherry.out.splitlines()
        ):
            merges = run(["git", "rev-list", "--merges", "-n1", head, "^" + tip], root)
            if merges.code == 0 and not merges.out.strip():
                return True
    return any(tree_holds(root, scratch(), tip, head) for tip in longs.tips)


def unfinished(git_dir: Path) -> str:
    """The name of a rebase, merge, pick, revert or bisect that the worktree has not finished, or an empty string."""
    return next((name for name in UNFINISHED if (git_dir / name).exists()), "")


def log_work(
    root: Path,
    git_dir: Path,
    longs: LongLived,
    run: Runner,
    scratch: Scratch,
) -> list[str]:
    """Commits that the HEAD log of the worktree names, that no branch, remote branch or tag holds, and that no long-lived branch holds either; removing the worktree would lose them."""
    named = {i for i in logged_ids(git_dir / "logs/HEAD") if i.strip("0")}
    if not named:
        return []
    listed = tidy_run(
        root,
        120,
        "git",
        "rev-list",
        "--stdin",
        "--not",
        "--branches",
        "--remotes",
        "--tags",
        lines="\n".join(sorted(named)) + "\n",
    )
    if listed.returncode:
        raise ValueError(f"`git rev-list` exited {listed.returncode}")
    loose = [commit for commit in listed.stdout.split() if commit in named]
    return [
        commit for commit in loose if not merged_by(root, longs, commit, run, scratch)
    ]
