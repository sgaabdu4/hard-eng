"""A passing run of the branch history checks, kept per state, so a repeat full check at the same state reads no history."""

import hashlib
import os
import subprocess
from pathlib import Path

from plans import is_plan_path


def state_key(root: Path, point: str, plans: list[Path]) -> tuple[Path, str] | None:
    """The cache file for HEAD, the base tip and the plan contents; None when a file other than a plan has uncommitted changes or is untracked, since the checks also read those."""
    done = subprocess.run(
        ["git", "status", "--porcelain", "--untracked-files=all", "--no-renames"],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    if done.returncode or any(
        not is_plan_path(Path(line[3:])) for line in done.stdout.splitlines()
    ):
        return None
    found = subprocess.run(
        [
            "git",
            "rev-parse",
            "HEAD",
            point,
            "--path-format=absolute",
            "--git-common-dir",
        ],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    lines = found.stdout.splitlines()
    if found.returncode or len(lines) != 3:
        return None
    digest = hashlib.sha256()
    for path in plans:
        digest.update(path.relative_to(root).as_posix().encode() + b"\0")
        digest.update(path.read_bytes() + b"\0")
    suffix = "-push" if os.getenv("HARD_ENG_PUSH_REF") else ""
    name = f"{lines[0]}-{lines[1]}-{digest.hexdigest()[:32]}{suffix}"
    return Path(lines[2]) / "hard-eng" / "branch-checks" / name, name


def passed(key: tuple[Path, str] | None) -> bool:
    if key is None:
        return False
    if key[0].is_file():
        return True
    if key[1].endswith("-push"):
        return key[0].with_name(key[1].removesuffix("-push")).is_file()
    return False


def remember(key: tuple[Path, str] | None) -> None:
    """Keep only passing runs: a failure can turn into a pass with no new commit, such as a `look` record made later."""
    if key is None:
        return
    key[0].parent.mkdir(parents=True, exist_ok=True)
    key[0].write_text(key[1] + "\n")
