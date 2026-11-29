"""Native Dart and Swift UI asset classification at a judged commit or working tree."""

import fnmatch
import json
import os
import re
import subprocess
from pathlib import Path, PurePosixPath

from gate_config import listed_names, nonproduction_source

NATIVE_LANGUAGES = frozenset(("dart", "swift"))
WEB_LANGUAGES = frozenset(("javascript", "deno"))
WEB_MANIFESTS = frozenset(("package.json", "deno.json", "deno.jsonc"))
WEB_UI_SUFFIXES = frozenset(
    (
        ".tsx",
        ".jsx",
        ".vue",
        ".svelte",
        ".astro",
        ".css",
        ".scss",
        ".less",
        ".leaf",
        ".erb",
        ".ejs",
        ".hbs",
        ".pug",
        ".jinja",
        ".jinja2",
    )
)
NATIVE_UI_SUFFIXES = frozenset((".dart", ".arb", ".storyboard", ".xib"))
SWIFT_UI_MARKER = re.compile(
    r"\bimport\s+(?:SwiftUI|UIKit|AppKit|Cocoa)\b|:\s*(?:[A-Za-z_]\w*\.)*(?:View|NSViewController|UIViewController|NSView|UIView)\b"
)
SKIP_DIRS = frozenset(
    (
        ".agents",
        ".hooks",
        ".claude",
        ".git",
        "node_modules",
        ".build",
        ".dart_tool",
        ".venv",
        "vendor",
    )
)


def _commit_if_present(root: Path, head: str | None) -> str | None:
    if not head or not (root / ".git").exists():
        return None
    probe = subprocess.run(
        ["git", "cat-file", "-e", f"{head}^{{commit}}"],
        cwd=root,
        capture_output=True,
        check=False,
    )
    return head if probe.returncode == 0 else None


def _read_at(root: Path, rel_path: str, commit: str | None) -> str | None:
    if commit is not None:
        result = subprocess.run(
            ["git", "show", f"{commit}:{rel_path}"],
            cwd=root,
            capture_output=True,
            check=False,
        )
        if result.returncode != 0:
            return None
        return result.stdout.decode("utf-8", errors="ignore")
    path = root / rel_path
    if not path.is_file():
        return None
    try:
        return path.read_text(encoding="utf-8", errors="ignore")
    except OSError:
        return None


def _file_exists_at(root: Path, rel_path: str, commit: str | None) -> bool:
    if commit is not None:
        probe = subprocess.run(
            ["git", "cat-file", "-e", f"{commit}:{rel_path}"],
            cwd=root,
            capture_output=True,
            check=False,
        )
        return probe.returncode == 0
    return (root / rel_path).is_file()


def _gate_ui_context(
    root: Path,
    commit: str | None = None,
) -> tuple[list[tuple[PurePosixPath, str]], list[str]]:
    text = _read_at(root, "hard-eng.gates.json", commit)
    if text is None:
        return [], []
    try:
        raw = json.loads(text)
    except ValueError:
        return [], []
    if not isinstance(raw, dict):
        return [], []
    raw_packages = raw.get("packages")
    packages = (
        [
            (PurePosixPath(item["path"]), item["language"])
            for item in raw_packages
            if isinstance(item, dict)
            and isinstance(item.get("path"), str)
            and isinstance(item.get("language"), str)
        ]
        if isinstance(raw_packages, list)
        else []
    )
    shipping = raw.get("shipping")
    raw_ui = shipping.get("ui_paths") if isinstance(shipping, dict) else None
    ui_paths = (
        [item for item in raw_ui if isinstance(item, str)]
        if isinstance(raw_ui, list)
        else []
    )
    return packages, ui_paths


def _is_flutter_web_asset(
    root: Path,
    target: PurePosixPath,
    pkg: PurePosixPath,
    commit: str | None = None,
) -> bool:
    web_root = PurePosixPath("web") if pkg == PurePosixPath(".") else pkg / "web"
    return target.is_relative_to(web_root) and _file_exists_at(
        root, (web_root / "index.html").as_posix(), commit
    )


def _asset_is_native(
    root: Path,
    name: str,
    packages: list[tuple[PurePosixPath, str]],
    commit: str | None = None,
) -> bool | None:
    target = PurePosixPath(name)
    owners = [
        (len(pkg.parts) if pkg != PurePosixPath(".") else 0, pkg, language)
        for pkg, language in packages
        if pkg == PurePosixPath(".") or target.is_relative_to(pkg)
    ]
    if not owners:
        return None
    max_depth = max(depth for depth, _, _ in owners)
    deepest = [(pkg, language) for depth, pkg, language in owners if depth == max_depth]
    if any(
        language == "dart" and _is_flutter_web_asset(root, target, pkg, commit)
        for pkg, language in deepest
    ):
        return False
    return all(language in NATIVE_LANGUAGES for _, language in deepest)


def _repo_paths(root: Path, commit: str | None = None) -> list[PurePosixPath]:
    if commit is not None:
        result = subprocess.run(
            ["git", "ls-tree", "-r", "--name-only", "-z", commit],
            cwd=root,
            capture_output=True,
            check=False,
        )
        if result.returncode == 0:
            return [
                PurePosixPath(name)
                for name in result.stdout.decode("utf-8", errors="ignore").split("\0")
                if name
            ]
    if (root / ".git").exists():
        try:
            return [PurePosixPath(name) for name in listed_names(root)]
        except (subprocess.CalledProcessError, OSError):
            pass
    found: list[PurePosixPath] = []
    for current, dirs, files in os.walk(root):
        dirs[:] = [name for name in dirs if name not in SKIP_DIRS]
        rel_dir = Path(current).relative_to(root)
        for filename in files:
            rel = PurePosixPath(*(rel_dir / filename).parts)
            if rel.parts and rel.parts[0] not in SKIP_DIRS:
                found.append(rel)
    return found


def _is_native_marker(
    root: Path, path: PurePosixPath, commit: str | None = None
) -> bool:
    suffix = path.suffix.lower()
    if path.name == "pubspec.yaml" or suffix in NATIVE_UI_SUFFIXES:
        return True
    if suffix != ".swift":
        return False
    text = _read_at(root, path.as_posix(), commit)
    return bool(text and SWIFT_UI_MARKER.search(text))


def _is_web_marker(
    root: Path,
    path: PurePosixPath,
    packages: list[tuple[PurePosixPath, str]],
    ui_paths: list[str],
    commit: str | None = None,
) -> bool:
    name = path.as_posix()
    suffix = path.suffix.lower()
    is_manifest = path.name.lower() in WEB_MANIFESTS
    in_ui = not ui_paths or any(
        fnmatch.fnmatchcase(name, pattern) for pattern in ui_paths
    )
    is_web_ui = suffix in WEB_UI_SUFFIXES or (suffix == ".html" and in_ui)
    if not (is_manifest or is_web_ui):
        return False
    return _asset_is_native(root, name, packages, commit) is not True


def _repo_is_native_only(
    root: Path,
    packages: list[tuple[PurePosixPath, str]],
    ui_paths: list[str],
    commit: str | None = None,
) -> bool:
    if any(language in WEB_LANGUAGES for _, language in packages):
        return False
    has_native = any(language in NATIVE_LANGUAGES for _, language in packages)
    for path in _repo_paths(root, commit):
        if path.parts and path.parts[0] in SKIP_DIRS:
            continue
        if nonproduction_source(Path(path.as_posix())):
            continue
        if _is_web_marker(root, path, packages, ui_paths, commit):
            return False
        if not has_native and _is_native_marker(root, path, commit):
            has_native = True
    return has_native


def native_visible_set(
    visible: list[str],
    root: Path | None,
    native_suffixes: tuple[str, ...],
    asset_suffixes: frozenset[str],
    head: str | None = None,
) -> bool:
    """True when visible changes are native Dart/Swift files or assets owned by native packages."""
    if not visible:
        return False
    if all(name.endswith(native_suffixes) for name in visible):
        return True
    others = [name for name in visible if not name.endswith(native_suffixes)]
    if not all(PurePosixPath(name).suffix.lower() in asset_suffixes for name in others):
        return False
    if root is None:
        return any(name.endswith(native_suffixes) for name in visible)
    commit = _commit_if_present(root, head)
    packages, ui_paths = _gate_ui_context(root, commit)
    flags = [_asset_is_native(root, name, packages, commit) for name in others]
    if any(flag is False for flag in flags):
        return False
    if all(flag is True for flag in flags):
        return True
    return _repo_is_native_only(root, packages, ui_paths, commit)
