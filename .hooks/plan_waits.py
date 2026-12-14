"""The plans that the branch took unchanged from the commit it was made from; Stop reads this only after a Complete check refused a plan's stage."""

from pathlib import Path
from subprocess import CalledProcessError

CREATED = "branch: Created from "


def inherited(root: Path, paths: list[Path]) -> set[Path]:
    """The plans whose text the commit that made this branch already held; none when git keeps no record of it, or when the branch was made from a copy of itself."""
    from challenge import git_text

    try:
        start = made_from(root)
        if start is None:
            return set()
        names = [str(path.relative_to(root)) for path in paths]
        held = git_text(root, "ls-tree", "-z", start, "--", *names).split("\0")
        now = git_text(root, "hash-object", "--", *names).split()
    except CalledProcessError:
        return set()
    blobs = {
        name: meta.split()[2]
        for meta, _, name in (entry.partition("\t") for entry in held if entry)
    }
    return {
        path
        for path, name, blob in zip(paths, names, now, strict=True)
        if blobs.get(name) == blob
    }


def made_from(root: Path) -> str | None:
    from challenge import git_text

    branch = git_text(root, "symbolic-ref", "--short", "-q", "HEAD")
    log = git_text(root, "reflog", "--format=%H%x00%gs", "refs/heads/" + branch)
    made = next(
        (
            entry.split("\0")
            for entry in log.splitlines()
            if entry.partition("\0")[2].startswith(CREATED)
        ),
        None,
    )
    if made is None:
        return None
    start = made[1].removeprefix(CREATED).removeprefix("refs/heads/")
    copies = {
        branch,
        *(f"{name}/{branch}" for name in git_text(root, "remote").split()),
    }
    return None if start.removeprefix("refs/remotes/") in copies else made[0]
