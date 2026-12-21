"""The trial join of ready branches onto the remote base tip, in landing order, with no checkout: each member joins or is named with what it conflicts with (#1401)."""

import os
import re
import subprocess
import sys
from collections.abc import Sequence
from pathlib import Path

from ship_record import _merge_tree, tree_of

LIMIT = "Not checked: this joins text only; no check or test ran on the joined tree."
OBJECT_ID = re.compile(r"[0-9a-f]{40}|[0-9a-f]{64}")
STAMP = {
    "GIT_AUTHOR_NAME": "Hard Eng candidate",
    "GIT_AUTHOR_EMAIL": "candidate@example.invalid",
    "GIT_AUTHOR_DATE": "@0 +0000",
    "GIT_COMMITTER_NAME": "Hard Eng candidate",
    "GIT_COMMITTER_EMAIL": "candidate@example.invalid",
    "GIT_COMMITTER_DATE": "@0 +0000",
}


def listed(names: Sequence[str]) -> str:
    return " and ".join(filter(None, (", ".join(names[:-1]), names[-1])))


def _resolved(root: Path, names: Sequence[str]) -> list[str]:
    asked = [name for name in names if "\n" not in name]
    rows = subprocess.run(
        ["git", "cat-file", "--batch-check=%(objectname)"],
        cwd=root,
        input="".join(f"{name}^{{commit}}\n" for name in asked),
        capture_output=True,
        text=True,
        check=False,
    ).stdout.splitlines()
    found = dict(zip(asked, rows, strict=False))
    return [
        row if OBJECT_ID.fullmatch(row := found.get(name, "")) else "" for name in names
    ]


def _commit(root: Path, tree: str, head: str, member: str) -> str:
    return subprocess.run(
        ["git", "commit-tree", tree, "-p", head, "-p", member, "-m", "candidate"],
        cwd=root,
        env=os.environ | STAMP,
        capture_output=True,
        text=True,
        check=True,
    ).stdout.strip()


def _touching(root: Path, tip: str, member: str, paths: Sequence[str]) -> bool:
    span = tip + "..." + member
    literal = [":(literal)" + path for path in paths]
    return bool(
        subprocess.run(
            ["git", "diff", "--name-only", "--no-renames", "-z", span, "--", *literal],
            cwd=root,
            capture_output=True,
            text=True,
            check=True,
        ).stdout
    )


def _cause(
    root: Path,
    branch: str,
    tip: str,
    member: tuple[str, str],
    joined: list[tuple[str, str]],
    paths: Sequence[str],
) -> str:
    name, sha = member
    alone = _merge_tree(root, (tip, sha)) if joined else None
    if not joined or (alone and alone[1]):
        files = ", ".join(dict.fromkeys(alone[2] if alone else paths))
        return f"{name}: does not join the base {branch} at {tip[:12]}; rebase it onto the base. Files: {files}."
    for earlier, earlier_sha in joined:
        pair = _merge_tree(root, (earlier_sha, sha))
        if pair and pair[1]:
            return f"{name}: does not join; it conflicts with {earlier} in {', '.join(dict.fromkeys(pair[2]))}."
    files = list(dict.fromkeys(paths))
    named = [
        earlier
        for earlier, earlier_sha in joined
        if _touching(root, tip, earlier_sha, files)
    ]
    together = named if len(named) > 1 else [earlier for earlier, _ in joined]
    return f"{name}: does not join; it conflicts with {listed(together)} together in {', '.join(files)}."


def candidate_command(root: Path, base: str, members: Sequence[str]) -> int:
    shas = _resolved(root, members)
    if unknown := [name for name, sha in zip(members, shas, strict=True) if not sha]:
        for name in unknown:
            print(
                f"Hard Eng: Git cannot resolve {name}; nothing was joined.",
                file=sys.stderr,
            )
        return 2
    from ship_actions import remote_base

    branch = base.removeprefix("origin/")
    try:
        tip = remote_base(root, branch) or ""
        reason = "the remote has no branches"
    except ValueError as error:
        tip, reason = "", str(error)
    if not tip:
        print(
            f"Hard Eng: cannot reach the base {branch} on origin: {reason}.",
            file=sys.stderr,
        )
        return 2
    head, tree, code = tip, "", 0
    joined: list[tuple[str, str]] = []
    for index, member in enumerate(zip(members, shas, strict=True)):
        merged = _merge_tree(root, (head, member[1]))
        if merged is None:
            code = 1
            print(
                f"{member[0]}: does not join; Git finds no history here that it shares with the base {branch}."
            )
        elif merged[1]:
            code = 1
            print(_cause(root, branch, tip, member, joined, merged[2]))
        else:
            print(f"{member[0]}: joins.")
            tree = merged[0]
            joined.append(member)
            if index < len(members) - 1:
                head = _commit(root, tree, head, member[1])
    names = ", ".join(name for name, _ in joined) or "none"
    print(f"Candidate: base {tip}, tree {tree or tree_of(root, tip)}, members {names}.")
    print(LIMIT)
    return code
