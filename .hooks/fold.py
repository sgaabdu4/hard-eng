"""`fold`: join a branch's commits under the commit limit, with the same tree and the same history rule results at the end."""

import os
import subprocess
import tempfile
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path, PurePosixPath


@dataclass
class Change:
    author: tuple[str, str, str]
    message: str
    entries: list[str]
    files: set[str]


@dataclass
class Group:
    changes: list[Change]
    files: set[str]


@dataclass
class Rules:
    plan: Callable[[str], bool]
    fixed: set[str]


def _git(root: Path, *words: str, env: dict[str, str] | None = None) -> str:
    return subprocess.run(
        ["git", *words], cwd=root, capture_output=True, text=True, check=True, env=env
    ).stdout


def _changes(root: Path, point: str) -> list[Change]:
    if _git(root, "rev-list", "--min-parents=2", f"{point}..HEAD").strip():
        raise ValueError("fold refuses a branch with a merge commit; rebase it first.")
    text = _git(
        root,
        "-c",
        "core.quotePath=false",
        "log",
        "--reverse",
        "--raw",
        "--no-renames",
        "--no-abbrev",
        "--format=%x1e%an%x1f%ae%x1f%aI%x1f%B%x1f",
        f"{point}..HEAD",
    )
    found = []
    for record in text.split("\x1e")[1:]:
        name, email, date, message, raw = record.split("\x1f")
        entries: list[str] = []
        files: set[str] = set()
        for line in raw.splitlines():
            if line.startswith(":"):
                fields, path = line[1:].split("\t", 1)
                words = fields.split()
                entries.append(f"{words[1]} {words[3]}\t{path}")
                files.add(path)
        found.append(Change((name, email, date), message.strip(), entries, files))
    return found


def _rules(root: Path) -> Rules:
    """What a plan file is, and each file that a Regression row of any plan names, its test file too."""
    from plan_order import _judged
    from plans import is_plan_capture, is_plan_path, plan_files, plan_folders
    from project_files import keeping

    with keeping("listings"):
        folders = plan_folders(root)
        plans = {path.relative_to(root).as_posix() for path in plan_files(root)}
        _, fixes, _ = _judged(root, plans)
    fixed = {
        name
        for rows in fixes.values()
        for (path, _), files in rows
        for name in (path, *files)
    }
    return Rules(
        lambda name: is_plan_path(Path(name)) or is_plan_capture(name, folders), fixed
    )


def _place(groups: list[Group], change: Change, rules: Rules) -> bool:
    """Join `change` into an earlier group; False when it must start its own. A commit of a Regression-row file never joins and is never passed; a commit moves back only over commits that share no file with it and change no plan or test file."""
    from plans import _is_test

    if change.files & rules.fixed:
        return False
    if any(rules.plan(name) for name in change.files):
        last = groups[-1] if groups else None
        if last and all(rules.plan(name) for name in last.files | change.files):
            last.changes.append(change)
            last.files |= change.files
            return True
        return False
    for group in reversed(groups):
        if group.files & rules.fixed or any(rules.plan(name) for name in group.files):
            return False
        if change.files <= group.files:
            group.changes.append(change)
            return True
        if change.files & group.files or any(
            _is_test(PurePosixPath(name)) for name in group.files
        ):
            return False
    return False


def _join(changes: list[Change], limit: int, rules: Rules) -> list[Group]:
    groups: list[Group] = []
    for index, change in enumerate(changes):
        if len(groups) + len(changes) - index <= limit or not _place(
            groups, change, rules
        ):
            groups.append(Group([change], set(change.files)))
    return groups


def _build(root: Path, point: str, groups: list[Group]) -> str:
    parent = point
    with tempfile.TemporaryDirectory() as folder:
        env = {**os.environ, "GIT_INDEX_FILE": str(Path(folder) / "index")}
        _git(root, "read-tree", point, env=env)
        for group in groups:
            entries = [entry for change in group.changes for entry in change.entries]
            subprocess.run(
                ["git", "update-index", "--index-info"],
                cwd=root,
                input="".join(entry + "\n" for entry in entries),
                text=True,
                check=True,
                env=env,
            )
            tree = _git(root, "write-tree", env=env).strip()
            name, email, date = group.changes[0].author
            parent = _git(
                root,
                "commit-tree",
                tree,
                "-p",
                parent,
                "-m",
                "\n\n".join(change.message for change in group.changes),
                env={
                    **env,
                    "GIT_AUTHOR_NAME": name,
                    "GIT_AUTHOR_EMAIL": email,
                    "GIT_AUTHOR_DATE": date,
                },
            ).strip()
    return parent


def _broken(root: Path, point: str) -> dict[int, str]:
    """The history rules of the full check that fail now, by their place in the list."""
    import change_size

    failed = {}
    for index, rule in enumerate(change_size._history(root, point)):
        try:
            rule()
        except ValueError as error:
            failed[index] = str(error)
    return failed


def fold_command(root: Path, words: list[str]) -> int:
    from argparse import ArgumentParser

    parser = ArgumentParser(
        prog="hard-eng.py fold",
        description="Join the branch's commits under the commit limit; the tree and the history checks stay the same.",
    )
    parser.add_argument("--base", help="Base ref; defaults to the branch point")
    parser.add_argument("--max", type=int, help="Most commits to keep; defaults to 79")
    args = parser.parse_args(words)
    return fold(root, args.base, args.max)


def fold(root: Path, base: str | None, limit: int | None) -> int:
    """Join the branch's commits over its merge base with `base` until at most `limit` remain; 1, with the branch unmoved, when the join rule cannot reach it."""
    from change_size import WARN_PR_COMMITS
    from plans import default_branch_point

    limit = WARN_PR_COMMITS - 1 if limit is None else limit
    if (base := base or default_branch_point(root)) is None:
        raise ValueError("fold found no base branch; name one with --base.")
    try:
        branch = _git(root, "symbolic-ref", "-q", "HEAD").strip()
    except subprocess.CalledProcessError as error:
        raise ValueError(
            "fold needs a checked-out branch, not a detached HEAD."
        ) from error
    point = _git(root, "merge-base", base, "HEAD").strip()
    old = _git(root, "rev-parse", "HEAD").strip()
    changes = _changes(root, point)
    if len(changes) <= limit:
        print(f"Hard Eng: the branch has {len(changes)} commits; nothing to fold.")
        return 0
    groups = _join(changes, limit, _rules(root))
    if len(groups) > limit:
        print(
            f"Hard Eng: fold can bring the {len(changes)} commits only to {len(groups)}, "
            f"more than --max {limit}: the others change plan or test files, or share "
            "files in an order a join would break. Move the oldest finished commits to a "
            "PR of their own. The branch did not move."
        )
        return 1
    before = _broken(root, point)
    new = _build(root, point, groups)
    if _git(root, "rev-parse", f"{new}^{{tree}}") != _git(
        root, "rev-parse", f"{old}^{{tree}}"
    ):
        raise ValueError(
            f"fold built a different tree from {old}; the branch did not move."
        )
    _git(
        root,
        "update-ref",
        "-m",
        f"fold: {len(changes)} commits into {len(groups)}",
        branch,
        new,
        old,
    )
    if broken := [
        text for index, text in _broken(root, point).items() if index not in before
    ]:
        _git(
            root,
            "update-ref",
            "-m",
            "fold: undone, a history rule broke",
            branch,
            old,
            new,
        )
        raise ValueError(
            f"fold broke a history rule that passed, so the branch is back at {old}: "
            + "; ".join(broken)
        )
    print(
        f"Hard Eng: folded {len(changes)} commits into {len(groups)}; the tree is the same. "
        f"Old head {old}, new head {new}. Push with `--force-with-lease`."
    )
    return 0
