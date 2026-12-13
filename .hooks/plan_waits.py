"""Stop waits: plans the branch took unchanged from the commit it was made from, and whether an active check lock started after the last edit; Stop loads this only on those fallback paths."""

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


def check_after_edits(root: Path, lock: str, names: list[str]) -> bool:
    """The check that holds the lock started after the last change of each changed file, its mode too; a deleted file's last change is its folder's."""
    from process_group import lock_time

    started = lock_time(lock)
    edits = []
    for name in names:
        path = root / name
        while not path.exists(follow_symlinks=False) and path != root:
            path = path.parent
        edits.append(path.lstat().st_ctime_ns)
    return started is not None and bool(edits) and all(edit < started for edit in edits)
