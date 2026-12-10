"""What work a checkout holds: changed, untracked and ignored paths that Hard Eng did not place, and submodule work that no remote has."""

import re
from pathlib import Path

from shipping import git

COMPILED_HOOKS = "!! .hooks/__pycache__/"
PROOF_FOLDER = "!! .hard-eng/"


def placed_by_hard_eng(root: Path, checkout: Path) -> set[str]:
    """Status lines for what link_local_files put in this worktree."""
    from ship_actions import local_files

    return {
        f"!! {name}"
        for name, copied in local_files(root)
        if copied or (checkout / name).resolve() == (root / name).resolve()
    }


def changed_copies(root: Path, checkout: Path, folder: str) -> list[str]:
    """Paths in a copied folder that the main checkout does not hold with the same content."""
    changed = []
    for path in sorted((checkout / folder).rglob("*")):
        name = path.relative_to(checkout)
        source = root / name
        if path.is_symlink() or source.is_symlink():
            same = (
                path.is_symlink()
                and source.is_symlink()
                and path.readlink() == source.readlink()
            )
        else:
            same = path.is_dir() or (
                source.is_file() and path.read_bytes() == source.read_bytes()
            )
        if not same:
            changed.append(str(name))
    return changed


def kept_groups(kept: list[str]) -> list[str]:
    """Each kept top-level path once; Git lists an ignored folder as one entry, so a file count would mislead."""
    return list(dict.fromkeys("".join(name.partition("/")[:2]) for name in kept))


def other_proof_files(target: Path) -> list[str]:
    """What `.hard-eng/` holds besides the proof, session and update files that Hard Eng writes; Git lists the ignored folder as one entry."""
    from update_runner import FAILURE_FILE, LOG_FILE, RESULT_FILE

    own = {
        "browser",
        "sessions",
        "failures.json",
        *(Path(name).name for name in (FAILURE_FILE, LOG_FILE, RESULT_FILE)),
    }
    return [
        f".hard-eng/{path.name}"
        for path in sorted((target / ".hard-eng").iterdir())
        if path.name not in own
    ]


def checkout_work(target: Path) -> list[str]:
    """Each changed, untracked or ignored path that is not a file Hard Eng or the local stack placed."""
    from ship_actions import worktrees
    from worktree_cleanup import STACK_STATE

    main = Path(worktrees(target)[0]["worktree"])
    own = placed_by_hard_eng(main, target)
    status = git(
        target,
        "status",
        "--porcelain",
        "--untracked-files=all",
        "--ignored=matching",
        "--ignore-submodules=none",
    )
    folders = tuple(line for line in own if line.endswith("/"))
    kept = [
        line[3:]
        for line in status.splitlines()
        if line not in own | STACK_STATE | {COMPILED_HOOKS, PROOF_FOLDER}
        and not line.startswith(folders)
    ]
    if PROOF_FOLDER in status.splitlines():
        kept += other_proof_files(target)
    for folder in folders:
        kept += changed_copies(main, target, folder[3:])
    return kept


SUBMODULE_STATUS = re.compile(r"^(.)[0-9a-f]+ (.+?)(?: \(.*\))?$")


def submodule_work(target: Path) -> list[str]:
    """Each initialized submodule that holds work no remote has: a moved commit, a local branch commit, a stash, or untracked or ignored files. A shallow clone has no remote ref for the recorded commit, so that commit is not tested against the remotes."""
    kept = []
    for line in git(target, "submodule", "status", "--recursive").splitlines():
        found = SUBMODULE_STATUS.match(line)
        if found is None or found[1] == "-":
            continue
        inner = target / found[2]
        if (
            found[1] != " "
            or git(inner, "rev-list", "--branches", "--not", "--remotes").strip()
            or git(inner, "stash", "list").strip()
            or git(
                inner,
                "status",
                "--porcelain",
                "--untracked-files=all",
                "--ignored=matching",
            ).strip()
        ):
            kept.append(found[2])
    return kept
