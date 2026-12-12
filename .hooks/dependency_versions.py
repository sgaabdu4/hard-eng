"""Whether a change only moves dependency versions or pins: each changed file is a lock file, a known manifest whose only changes are version values, a skill submodule pointer, or an MCP file whose only change is the pinned Marionette version."""

import json
import re
import subprocess
import tomllib
from collections.abc import Callable
from pathlib import Path, PurePosixPath

from change_size import _is_dependency_file, _pin_file
from project_files import MCP_FILES, SKILL_SUBMODULES

LOCKS = frozenset(
    {
        "package-lock.json",
        "pnpm-lock.yaml",
        "yarn.lock",
        "bun.lock",
        "bun.lockb",
        "uv.lock",
        "poetry.lock",
        "Pipfile.lock",
        "pubspec.lock",
        "deno.lock",
        "Cargo.lock",
        "go.sum",
        "Package.resolved",
        "Podfile.lock",
        "Gemfile.lock",
        "composer.lock",
    }
)
REQUIREMENT = re.compile(
    r"\s*([A-Za-z0-9][A-Za-z0-9._-]*)\s*(\[[^\]]*\])?([^;@]*)(.*)", re.DOTALL
)
MASK = "<version>"
VERSION = re.compile(r"\*|any|[\s^~<>=|,v]*\d[\w.+\-\s^~<>=|,*]*")
TABLE, REQUIREMENTS = "table", "requirements"
CARGO = ("dependencies", "dev-dependencies", "build-dependencies")
Steps = tuple[str, ...]
PATHS: dict[str, list[tuple[Steps, str]]] = {
    "package.json": [
        ((section,), TABLE)
        for section in (
            "dependencies",
            "devDependencies",
            "peerDependencies",
            "optionalDependencies",
        )
    ],
    "pubspec.yaml": [
        ((section,), TABLE)
        for section in ("dependencies", "dev_dependencies", "dependency_overrides")
    ],
    "pyproject.toml": [
        (("project", "dependencies"), REQUIREMENTS),
        (("project", "optional-dependencies", "*"), REQUIREMENTS),
        (("dependency-groups", "*"), REQUIREMENTS),
        (("tool", "uv", "dev-dependencies"), REQUIREMENTS),
        (("tool", "uv", "constraint-dependencies"), REQUIREMENTS),
        (("tool", "uv", "override-dependencies"), REQUIREMENTS),
        (("build-system", "requires"), REQUIREMENTS),
        (("tool", "poetry", "dependencies"), TABLE),
        (("tool", "poetry", "group", "*", "dependencies"), TABLE),
    ],
    "Cargo.toml": [
        *(((section,), TABLE) for section in CARGO),
        (("workspace", "dependencies"), TABLE),
        *((("target", "*", section), TABLE) for section in CARGO),
    ],
}


def load_yaml(text: str) -> object:
    import yaml

    try:
        return yaml.safe_load(text)
    except yaml.YAMLError as error:
        raise ValueError(str(error)) from error


READERS: dict[str, Callable[[str], object]] = {
    "package.json": json.loads,
    "pubspec.yaml": load_yaml,
    "pyproject.toml": tomllib.loads,
    "Cargo.toml": tomllib.loads,
}


def plan_need(path: PurePosixPath) -> str:
    """Why a protected file needs a plan: a lock file or a manifest this module reads needs none when only versions change."""
    if _is_dependency_file(path) and (path.name in LOCKS or path.name in READERS):
        return "needs a plan unless only dependency versions change"
    return "always needs a plan"


def version(value: object) -> object:
    """A version range is masked; an alias, path, URL or git source stays, so swapping one is not a bump."""
    if isinstance(value, int | float):
        return MASK
    if isinstance(value, str) and VERSION.fullmatch(value.strip()):
        return MASK
    return value


def entry(value: object) -> object:
    """A dependency's version, whether given alone or as the `version` key of its table."""
    if isinstance(value, dict) and "version" in value:
        return {**value, "version": version(value["version"])}
    return version(value)


def requirement(value: object) -> object:
    """A requirement line keeps its name, extras and markers; its version range is masked."""
    found = REQUIREMENT.fullmatch(value) if isinstance(value, str) else None
    if found is None:
        return value
    return f"{found[1].lower()}{found[2] or ''} {MASK} {found[4].strip()}"


def masked(node: object, steps: Steps, kind: str) -> object:
    if not steps:
        if kind == TABLE and isinstance(node, dict):
            return {name: entry(value) for name, value in node.items()}
        if kind == REQUIREMENTS and isinstance(node, list):
            return [requirement(item) for item in node]
        return node
    if not isinstance(node, dict):
        return node
    keys = list(node) if steps[0] == "*" else [steps[0]] if steps[0] in node else []
    return {**node, **{key: masked(node[key], steps[1:], kind) for key in keys}}


def shape(name: str, text: str) -> object:
    """The manifest with every dependency version masked."""
    document = READERS[name](text)
    for steps, kind in PATHS[name]:
        document = masked(document, steps, kind)
    return document


def base_blob(root: Path, base: str, name: str) -> bytes | None:
    blob = f"{base}:{name}"
    shown = subprocess.run(
        ["git", "cat-file", "blob", blob],
        cwd=root,
        capture_output=True,
        check=False,
    )
    return shown.stdout if shown.returncode == 0 else None


def git_mode(root: Path, *arguments: str) -> str:
    listed = subprocess.run(
        ["git", *arguments], cwd=root, capture_output=True, text=True, check=False
    )
    return listed.stdout.partition(" ")[0]


def pointer_moved(root: Path, base: str, name: str) -> bool:
    """A skill submodule that was a pointer before and still is one; only the commit it points at moved."""
    from source_pins import GITLINK

    before = git_mode(root, "ls-tree", base, "--", name)
    return before == GITLINK == git_mode(root, "ls-files", "-s", "--", name)


def changed_only_versions(root: Path, base: str, name: str) -> bool:
    """The file was there before and still is; it changed nothing but versions or the Marionette pin."""
    path, file = root / name, PurePosixPath(name).name
    pinned = name in MCP_FILES
    if not pinned and not _is_dependency_file(PurePosixPath(name)):
        return False
    old = base_blob(root, base, name)
    if old is None or not path.is_file():
        return False
    if not pinned and file in LOCKS:
        return True
    try:
        before, after = old.decode(), path.read_text()
        if pinned:
            from dependency_bump import MARIONETTE

            return MARIONETTE.sub(MASK, before) == MARIONETTE.sub(MASK, after)
        return file in READERS and shape(file, before) == shape(file, after)
    except ValueError:
        return False


def pins_only(root: Path, base: str, name: str) -> bool:
    """In Hard Eng's own repository, the pin table or a workflow changed only the tool pins that the bump job moves."""
    from gate_config import SOURCE_FILE
    from tool_pins import masked_pins

    old, path = base_blob(root, base, name), root / name
    if (root / SOURCE_FILE).exists() or old is None or not path.is_file():
        return False
    return masked_pins(old.decode()) == masked_pins(path.read_text())


def versions_only(root: Path, base: str, changed: set[str]) -> bool:
    """Each changed file is a skill submodule pointer that moved, a pin file that moved only tool pins, or a file that changed only versions; a lock file may change freely."""
    return all(
        pointer_moved(root, base, name)
        if name.startswith(SKILL_SUBMODULES)
        else pins_only(root, base, name)
        if _pin_file(name)
        else changed_only_versions(root, base, name)
        for name in sorted(changed)
    )
