"""What work a checkout holds: changed, untracked and ignored paths that Hard Eng did not place, and submodule work that no remote has."""

import json
import re
from pathlib import Path, PurePosixPath

from shipping import ShippingError, git

PROOF_FOLDER = "!! .hard-eng/"
IGNORED = "!! "
TAGS = ("CACHEDIR.TAG", "pyvenv.cfg")
OUTPUT_FOLDERS = {
    "node_modules": ("package.json",),
    ".dart_tool": ("pubspec.yaml",),
    "build": ("pubspec.yaml", "build.gradle", "build.gradle.kts"),
    ".gradle": ("build.gradle", "build.gradle.kts"),
    "target": ("Cargo.toml",),
    "Pods": ("Podfile",),
    "vendor": ("composer.json",),
    ".next": ("package.json",),
}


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
        if not same_copy(path, root / name):
            changed.append(str(name))
    return changed


def same_copy(path: Path, source: Path) -> bool:
    """The path is a copy of the source: the same link target, or the same bytes; a folder matches by being a folder."""
    if path.is_symlink() or source.is_symlink():
        return (
            path.is_symlink()
            and source.is_symlink()
            and path.readlink() == source.readlink()
        )
    return path.is_dir() or (
        source.is_file() and path.read_bytes() == source.read_bytes()
    )


def report_folders(root: Path) -> list[PurePosixPath]:
    """The folders that the checks of the project's gate file write their reports to, from `hard-eng.gates.json`."""
    try:
        payload = json.loads((root / "hard-eng.gates.json").read_text())
    except (OSError, ValueError):
        return []
    if not isinstance(payload, dict):
        return []
    groups = payload.get("packages", []) + [
        {"path": ".", "checks": payload.get("shared", [])}
    ]
    found = []
    for group in groups:
        for check in group.get("checks", []):
            report = check.get("report", {})
            for key in ("path", "tests", "coverage"):
                if isinstance(report.get(key), str):
                    folder = PurePosixPath(group.get("path", ".")) / report[key]
                    if folder.parent != PurePosixPath("."):
                        found.append(folder.parent)
    return found


def regenerable(target: Path, name: str, reports: list[PurePosixPath]) -> bool:
    """An ignored folder that a tool writes again: it holds a cache tag or a virtual environment file, it is bytecode, it is the output folder of a manifest that sits beside it, or a check of the project writes its report there."""
    entry = PurePosixPath(name.rstrip("/"))
    folder = target / entry
    if not folder.is_dir():
        return False
    return (
        entry.name == "__pycache__"
        or any((folder / tag).is_file() for tag in TAGS)
        or any(
            (target / entry.parent / manifest).is_file()
            for manifest in OUTPUT_FOLDERS.get(entry.name, ())
        )
        or any(entry.is_relative_to(parent) for parent in reports)
    )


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


def loose_ignored(
    main: Path, target: Path, name: str, reports: list[PurePosixPath]
) -> bool:
    """An ignored path that is no work: a regenerable folder, or a copy of the main checkout's path."""
    if regenerable(target, name, reports):
        return True
    path = target / name.rstrip("/")
    if path.is_dir() and not path.is_symlink():
        return not changed_copies(main, target, name.rstrip("/"))
    return same_copy(path, main / name.rstrip("/"))


def checkout_work(target: Path) -> list[str]:
    """Each changed, untracked or ignored path that is not a file Hard Eng or the local stack placed."""
    from ship_actions import worktrees
    from worktree_cleanup import STACK_STATE

    main = Path(worktrees(target)[0]["worktree"])
    own = placed_by_hard_eng(main, target)
    status = status_lines(
        git(
            target,
            "--no-optional-locks",
            "status",
            "--porcelain",
            "-z",
            "--untracked-files=all",
            "--ignored=matching",
            "--ignore-submodules=none",
        )
    )
    folders = tuple(line for line in own if line.endswith("/"))
    reports = report_folders(main)
    kept = [
        line[3:]
        for line in status
        if line not in own | STACK_STATE | {PROOF_FOLDER}
        and not line.startswith(folders)
        and not (
            line.startswith(IGNORED) and loose_ignored(main, target, line[3:], reports)
        )
    ]
    if PROOF_FOLDER in status:
        kept += other_proof_files(target)
    for folder in folders:
        kept += changed_copies(main, target, folder[3:])
    return kept


def status_lines(status: str) -> list[str]:
    """The entries of `git status --porcelain -z`, with the old name that follows a rename or copy dropped; the paths come unquoted."""
    entries = iter(status.split("\0"))
    lines = []
    for entry in entries:
        if entry[:1] in "RC" or entry[1:2] in "RC":
            next(entries, "")
        if entry:
            lines.append(entry)
    return lines


SUBMODULE_STATUS = re.compile(r"^(.)([0-9a-f]+) (.+?)(?: \(.*\))?$")


def module_work(cwd: Path, scope: tuple[str, ...], recorded: str) -> bool:
    """A module repository holds a commit that a branch or its log names and no remote branch and not the recorded commit holds, or a stash."""
    try:
        git(cwd, *scope, "rev-parse", "--verify", "--quiet", f"{recorded}^{{commit}}")
        held = [recorded]
    except ShippingError:
        held = list[str]()
    return bool(
        git(
            cwd,
            *scope,
            "rev-list",
            "--branches",
            "--reflog",
            "--not",
            "--remotes",
            *held,
        ).strip()
        or git(cwd, *scope, "stash", "list").strip()
    )


def module_name(target: Path, path: str) -> str:
    """The name that Git keeps the submodule at `path` under, which `.gitmodules` lists and which can differ from the path."""
    listed = git(
        target, "config", "-f", ".gitmodules", "--get-regexp", r"^submodule\..*\.path$"
    )
    for line in listed.splitlines():
        key, _, value = line.partition(" ")
        if value == path:
            return key.removeprefix("submodule.").removesuffix(".path")
    return path


def submodule_work(target: Path) -> list[str]:
    """Each submodule that holds work no remote has: a moved commit, a local or logged commit, a stash, or untracked or ignored files, whether it is initialized or only kept in the module folder. A shallow clone has no remote ref for the recorded commit, so that commit is not tested against the remotes."""
    kept = []
    entries = [
        found.groups()
        for line in git(target, "submodule", "status", "--recursive").splitlines()
        if (found := SUBMODULE_STATUS.match(line))
    ]
    started = [path for state, _, path in entries if state != "-"]
    for state, recorded, path in entries:
        if state == "-":
            parent = max(
                (up for up in started if path.startswith(f"{up}/")),
                key=len,
                default="",
            )
            owner = target / parent if parent else target
            below = path.removeprefix(f"{parent}/") if parent else path
            kept_folder = Path(
                git(
                    owner,
                    "rev-parse",
                    "--git-path",
                    f"modules/{module_name(owner, below)}",
                ).strip()
            )
            folder = kept_folder if kept_folder.is_absolute() else owner / kept_folder
            if (folder / "HEAD").is_file() and module_work(
                owner, ("--git-dir", str(folder)), recorded
            ):
                kept.append(path)
            continue
        inner = target / path
        if (
            state != " "
            or module_work(inner, (), recorded)
            or git(
                inner,
                "--no-optional-locks",
                "status",
                "--porcelain",
                "--untracked-files=all",
                "--ignored=matching",
            ).strip()
        ):
            kept.append(path)
    return kept
