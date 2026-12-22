"""The plans that a branch took unchanged from another branch. A Stop loads this module only after a check refused the turn and no gate failed."""

import subprocess
from pathlib import Path
from typing import NamedTuple

from project_files import git_folder

MADE_FROM = "branch: Created from "
NO_POLICY = ("origin/main", "main", "origin/HEAD", "master")


def moves(log: Path) -> list[tuple[str, int, str]]:
    """The commit, the time and the reason of each move that a reference log holds, the oldest first."""
    if not log.is_file():
        return []
    rows = [line.partition("\t") for line in log.read_text().splitlines()]
    return [
        (row.split()[1], int(row.split()[-2]), reason) for row, _, reason in rows if row
    ]


def branch_start(root: Path) -> tuple[str, str] | None:
    """The branch and the commit that it was made from; None when the logs do not tell it, and for a branch that was made again from its own pushed copy. It starts no process."""
    own = git_folder(root)
    shared = own / "commondir"
    logs = (own / shared.read_text().strip() if shared.is_file() else own) / "logs/refs"
    kind, _, branch = (own / "HEAD").read_text().strip().partition("ref: refs/heads/")
    made = [
        move for move in moves(logs / "heads" / branch) if move[2].startswith(MADE_FROM)
    ]
    if kind or not branch or not made:
        return None
    start, created, reason = made[-1]
    source = reason.removeprefix(MADE_FROM).partition("~")[0].partition("^")[0]
    source = source.partition("@{")[0]
    for prefix in ("refs/heads/", "refs/remotes/", "remotes/"):
        source = source.removeprefix(prefix)
    remotes = logs / "remotes"
    names = [each.name for each in remotes.iterdir()] if remotes.is_dir() else []
    pushed = [moves(remotes / name / branch)[:1] for name in names]
    again = any(first and first[0][1] <= created for first in pushed)
    if again or source in {branch, *(f"{name}/{branch}" for name in names)}:
        return None
    return branch, start


def held_texts(
    root: Path, commits: list[str], names: list[str]
) -> list[list[str | None] | None]:
    """For each commit the text of each named file, or None for a commit that does not exist; one Git process reads them all."""
    asked = [
        each
        for commit in commits
        for each in (f"{commit}^{{commit}}", *(f"{commit}:{name}" for name in names))
    ]
    shown = subprocess.run(
        ["git", "cat-file", "--batch"],
        cwd=root,
        input="\n".join([*asked, ""]).encode(),
        capture_output=True,
        check=True,
    ).stdout
    found: list[str | None] = []
    at = 0
    for _ in asked:
        end = shown.index(b"\n", at)
        size = shown[at:end].rpartition(b" ")[2]
        at = end + 1
        if not size.isdigit():
            found.append(None)
            continue
        text = shown[at : at + int(size)].decode(errors="replace")
        found.append(text.replace("\r\n", "\n").replace("\r", "\n"))
        at += int(size) + 1
    step = len(names) + 1
    held = [found[row : row + step] for row in range(0, len(found), step)]
    return [None if commit is None else texts for commit, *texts in held]


def base_names(root: Path) -> tuple[str, ...]:
    from shipping import load_policy

    policy = load_policy(root, required=False, nightly=False)
    return (f"origin/{policy['base']}", policy["base"]) if policy else NO_POLICY


def holders(
    root: Path, start: str, branch: str, bases: tuple[str, ...]
) -> tuple[bool, bool]:
    """Whether a branch other than this one and its own copies holds the start commit, and whether the base branch holds it."""
    form = ["--format=%(refname)", "--contains", start, "refs/heads", "refs/remotes"]
    listed = subprocess.run(
        ["git", "for-each-ref", *form],
        cwd=root,
        capture_output=True,
        text=True,
        check=True,
    ).stdout.splitlines()
    heads = {name for name in listed if name.startswith("refs/heads/")}
    copies = {name for name in listed if name not in heads}
    others = heads - {f"refs/heads/{branch}"}
    others |= {name for name in copies if name.split("/", 3)[3] != branch}
    known = {f"refs/{kind}/{base}" for kind in ("heads", "remotes") for base in bases}
    return bool(others), bool(known.intersection(listed))


class Unchanged(NamedTuple):
    taken: set[str]
    """The Ready plans that this branch took, and the Complete ones that the tip of the base branch does not hold in the same words."""
    same: set[str]
    """Every Ready or Complete plan with the words of the commit where this branch started."""


def unchanged_plans(root: Path, texts: dict[str, str]) -> Unchanged:
    from plans import plan_status

    status = {name: plan_status(text) for name, text in texts.items()}
    names = [name for name in texts if status[name] in ("Ready", "Complete")]
    names = [name for name in names if "\n" not in name]
    nothing = Unchanged(set(), set())
    if not names or (made := branch_start(root)) is None:
        return nothing
    branch, start = made
    bases = base_names(root)
    then, *found = held_texts(root, [start, *bases], names)
    tips = [tip for tip in found if tip is not None]
    if then is None or not tips:
        return nothing
    same = {name for name, text in zip(names, then, strict=True) if text == texts[name]}
    at_tip = {
        name
        for tip in tips
        for name, text in zip(names, tip, strict=True)
        if text == texts[name]
    }
    ready = {name for name in same if status[name] == "Ready"}
    done = same - ready - at_tip
    if not ready | done:
        return nothing
    others, from_base = holders(root, start, branch, bases)
    if not others:
        return nothing
    return Unchanged(ready if from_base else ready | done, same)


def taken_plans(root: Path) -> set[str]:
    """The names of the plans that this branch took unchanged from another branch, without each one that an own step or a Draft step names as its parent; none when Git, a log or a plan cannot be read."""
    from plan_parent import parent_name, plan_text
    from plans import plan_files

    try:
        texts = {
            path.relative_to(root).as_posix(): plan_text(path)
            for path in plan_files(root)
        }
        taken, same = unchanged_plans(root, texts)
        own = [parent_name(root / name) for name in texts if taken and name not in same]
    except (OSError, ValueError, subprocess.SubprocessError):
        return set()
    parents = {Path(name).as_posix().lower() for name in own if name}
    return {name for name in taken if name.lower() not in parents}
