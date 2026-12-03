"""HE-LIVING-DOCS: a core doc links only files that exist."""

import posixpath
import subprocess
from bisect import bisect_left
from pathlib import Path
from urllib.parse import unquote

from project_files import GIT_LISTING
from rule_files import ELSEWHERE, is_rule_file, link_targets, prose_lines

DOC_HEADER = (
    "HE-LIVING-DOCS: A core doc links only files that exist, names no file that this branch "
    "removed and keeps no starter README text: fix the doc at the cause, so repair the link, "
    "name or text, or delete the line; never suppress it."
)
CORE_NAMES = frozenset(
    {
        "readme.md",
        "agents.md",
        "claude.md",
        "product.md",
        "design.md",
        "ui-library.md",
        "contributing.md",
        "architecture.md",
    }
)
COPILOT_RULES = ".github/copilot-instructions.md"
PLAN_FOLDERS = ("/features/", "/docs/plans/", "/docs/planning/")


def is_core(name: str) -> bool:
    """A core doc: a named doc outside plan folders and dot-folders, and the Copilot rule file."""
    if name == COPILOT_RULES:
        return True
    if name.rsplit("/", 1)[-1].lower() not in CORE_NAMES:
        return False
    folders = f"/{name}"
    return not (any(folder in folders for folder in PLAN_FOLDERS) or "/." in folders)


def local_paths(doc: str, target: str) -> list[str]:
    """The project paths a link of the doc may mean, empty for a link to a page, a mail address or the same file."""
    if ELSEWHERE.match(target) or target.lower().startswith("file:"):
        return []
    folder = posixpath.dirname(doc)
    paths = []
    for raw in dict.fromkeys((target, unquote(target))):
        cleaned = raw.partition("#")[0].partition("?")[0]
        if cleaned and not cleaned.startswith(("/", "{")):
            paths.append(posixpath.normpath(posixpath.join(folder, cleaned)))
    return paths


def listed_below(names: list[str], path: str) -> bool:
    """Whether a listed file lies below the folder `path`, at any depth; `names` is sorted."""
    if path == ".":
        return True
    start = bisect_left(names, f"{path}/")
    return start < len(names) and names[start].startswith(f"{path}/")


def behind_a_link(root: Path, known: set[str], path: str) -> bool:
    """Whether a folder on the path is a submodule or a symbolic link, which hold files that this listing does not."""
    parts = path.split("/")
    for end in range(1, len(parts) + 1):
        folder = "/".join(parts[:end])
        if folder in known and (
            (root / folder).is_symlink() or not (root / folder).is_file()
        ):
            return True
    return False


def ignored_paths(root: Path, paths: list[str]) -> set[str]:
    """The paths that Git ignores, from one call; an ignored folder is absent from a fresh checkout."""
    listing = "".join(f"{path}\0" for path in paths)
    found = subprocess.run(
        [*GIT_LISTING, "check-ignore", "--no-index", "-z", "--stdin"],
        cwd=root,
        input=listing,
        capture_output=True,
        text=True,
        check=False,
    )
    return {path for path in found.stdout.split("\0") if path}


def dead_link_hits(
    root: Path, names: list[str], texts: dict[str, str], docs: list[str]
) -> list[str]:
    """The links of core docs that lead to no listed file, folder of listed files, submodule, symbolic link or ignored path; rule files have their own link check."""
    known = set(names)
    missing: list[tuple[str, int, list[str]]] = []
    for doc in docs:
        if is_rule_file(doc):
            continue
        for number, line in prose_lines(texts[doc]):
            for target in link_targets(line):
                paths = local_paths(doc, target)
                if paths and not any(
                    path in known
                    or listed_below(names, path)
                    or behind_a_link(root, known, path)
                    for path in paths
                ):
                    missing.append((doc, number, paths))
    if not missing:
        return []
    ignored = ignored_paths(root, [path for _, _, paths in missing for path in paths])
    return [
        f"{doc}:{number} links {paths[0]}, which is no file of the project"
        for doc, number, paths in missing
        if not ignored.intersection(paths)
    ]


def doc_hits(root: Path, names: list[str], texts: dict[str, str]) -> list[str]:
    docs = sorted(name for name in texts if is_core(name))
    return dead_link_hits(root, names, texts, docs)
