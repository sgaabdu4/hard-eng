"""A passing run of the branch history checks, kept per state, so a repeat full check at the same state reads no history."""

import hashlib
import json
import subprocess
from pathlib import Path

from plans import is_plan_path
from project_files import KEPT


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
    name = f"{lines[0]}-{lines[1]}-{digest.hexdigest()[:32]}"
    return Path(lines[2]) / "hard-eng" / "branch-checks" / name, name


def passed(key: tuple[Path, str] | None) -> bool:
    return key is not None and key[0].is_file()


def remember(key: tuple[Path, str] | None) -> None:
    """Keep only passing runs: a failure can turn into a pass with no new commit, such as a `look` record made later."""
    if key is None:
        return
    key[0].parent.mkdir(parents=True, exist_ok=True)
    key[0].write_text(key[1] + "\n")


def load_full(key: tuple[Path, str] | None, root: Path, point: str | None) -> bool:
    """True when `key` holds a full-check pass (not a push-only pass); restores cached Regression candidates into KEPT."""
    if key is None or point is None:
        return False
    try:
        data = json.loads(key[0].read_text())
    except (OSError, ValueError):
        return False
    if not (
        isinstance(data, dict)
        and data.get("full") is True
        and isinstance(raw := data.get("candidates"), list)
    ):
        return False
    if "references" in KEPT:
        from plan_order import RegressionCandidate

        KEPT["references"][("regression_targets", str(root), point)] = [
            RegressionCandidate(
                str(p), str(leaf), str(node), frozenset(str(f) for f in files), str(sha)
            )
            for p, leaf, node, files, sha in raw
        ]
    return True


def save_full(key: tuple[Path, str] | None, root: Path, point: str | None) -> None:
    """Upgrade a newly written full-check marker with its full flag and cached Regression candidates."""
    if key is None or point is None or not key[0].is_file():
        return
    from plan_order import RegressionCandidate

    held = KEPT.get("references", {}).get(("regression_targets", str(root), point))
    rows = (
        [
            [c.path, c.leaf, c.node, sorted(c.files), c.fix_sha]
            for c in held
            if isinstance(c, RegressionCandidate)
        ]
        if isinstance(held, list)
        else []
    )
    key[0].write_text(json.dumps({"full": True, "candidates": rows}) + "\n")
