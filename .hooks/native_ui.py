"""Native Dart and Swift UI asset classification at a judged commit or working tree."""

import fnmatch
import json
import os
import re
import subprocess
from collections.abc import Callable, Generator, Sequence
from contextlib import contextmanager
from contextvars import ContextVar
from pathlib import Path, PurePosixPath

from gate_config import listed_names, nonproduction_source

NATIVE_LANGUAGES = frozenset(("dart", "swift"))
ASSETS = frozenset(
    (".png", ".jpg", ".jpeg", ".gif", ".webp", ".avif", ".ico", ".svg")
    + (".woff", ".woff2", ".ttf", ".otf")
)
NATIVE = (".dart", ".swift", ".arb")
GUIDELINES = (
    "textContrastGuideline",
    "labeledTapTargetGuideline",
    "iOSTapTargetGuideline",
    "androidTapTargetGuideline",
)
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
    spec = f"{head}^{{commit}}"
    probe = subprocess.run(
        ["git", "cat-file", "-e", spec],
        cwd=root,
        capture_output=True,
        check=False,
    )
    return head if probe.returncode == 0 else None


def _is_sparse_omitted(root: Path, rel_path: str) -> bool:
    if not (root / ".git").exists():
        return False
    probe = subprocess.run(
        ["git", "ls-files", "-v", "--", rel_path],
        cwd=root,
        capture_output=True,
        check=False,
    )
    return probe.returncode == 0 and probe.stdout.startswith(b"S ")


def _git_show(root: Path, commit: str, rel_path: str) -> str | None:
    spec = f"{commit}:{rel_path}"
    result = subprocess.run(
        ["git", "show", spec],
        cwd=root,
        capture_output=True,
        check=False,
    )
    if result.returncode != 0:
        return None
    return result.stdout.decode("utf-8", errors="ignore")


def _read_at(root: Path, rel_path: str, commit: str | None) -> str | None:
    if commit is not None:
        return _git_show(root, commit, rel_path)
    path = root / rel_path
    if path.is_file():
        try:
            return path.read_text(encoding="utf-8", errors="ignore")
        except OSError:
            return None
    if _is_sparse_omitted(root, rel_path):
        return _git_show(root, "HEAD", rel_path)
    return None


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


def _is_flutter_web_asset(target: PurePosixPath, pkg: PurePosixPath) -> bool:
    web_root = PurePosixPath("web") if pkg == PurePosixPath(".") else pkg / "web"
    return target.is_relative_to(web_root)


def _asset_is_native(
    name: str,
    packages: list[tuple[PurePosixPath, str]],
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
        language == "dart" and _is_flutter_web_asset(target, pkg)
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
    path: PurePosixPath,
    packages: list[tuple[PurePosixPath, str]],
    ui_paths: list[str],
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
    return _asset_is_native(name, packages) is not True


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
        if _is_web_marker(path, packages, ui_paths):
            return False
        if not has_native and _is_native_marker(root, path, commit):
            has_native = True
    return has_native


def _native_at_commit(
    others: list[str],
    root: Path,
    head: str | None,
) -> bool:
    commit = _commit_if_present(root, head)
    if head is not None and (root / ".git").exists() and commit is None:
        return False
    packages, ui_paths = _gate_ui_context(root, commit)
    flags = [_asset_is_native(name, packages) for name in others]
    if any(flag is False for flag in flags):
        return False
    if all(flag is True for flag in flags):
        return True
    return _repo_is_native_only(root, packages, ui_paths, commit)


def _native_at_heads(
    others: list[str],
    root: Path,
    heads: Sequence[str],
) -> bool:
    unique = list(dict.fromkeys(heads))
    if not unique:
        return False
    in_git = (root / ".git").exists()
    if in_git and _commit_if_present(root, unique[0]) is None:
        return False
    checked = [
        item
        for index, item in enumerate(unique)
        if index == 0 or not in_git or _commit_if_present(root, item) is not None
    ]
    return all(_native_at_commit(others, root, item) for item in checked)


def native_visible_set(
    visible: list[str],
    root: Path | None,
    native_suffixes: tuple[str, ...],
    asset_suffixes: frozenset[str],
    head: str | Sequence[str] | None = None,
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
    if head is not None and not isinstance(head, str):
        return _native_at_heads(others, root, head)
    return _native_at_commit(others, root, head)


def guideline_problem(root: Path, visible: list[str]) -> str | None:
    """Each changed Flutter screen file has a widget test that imports it and checks the four accessibility guidelines."""
    from flutter_screens import flutter_packages, screen_files

    screens = [name for name in screen_files(root, visible) if name.endswith(".dart")]
    packages = flutter_packages(root)
    for screen in screens:
        base = next(item for item in packages if screen.startswith(f"{item}lib/"))
        inside = screen.removeprefix(f"{base}lib/")
        tests = [
            path.read_text(errors="replace")
            for path in sorted((root / base / "test").rglob("*_test.dart"))
        ]
        covering = [
            text for text in tests if inside in text and "meetsGuideline" in text
        ]
        if not covering:
            return f"the Flutter screen {screen} changed, but no widget test imports it and calls meetsGuideline; add one"
        for guideline in GUIDELINES:
            if not any(guideline in text for text in covering):
                return f"the widget test for {screen} does not check {guideline}; add it with meetsGuideline"
    return None


_RETRY_NATIVE_HEADS: ContextVar[tuple[str, ...]] = ContextVar(
    "_RETRY_NATIVE_HEADS", default=()
)


def native_heads(head: str) -> str | tuple[str, ...]:
    extra = _RETRY_NATIVE_HEADS.get()
    return (head, *extra) if extra else head


@contextmanager
def retry_native_heads(
    commit: str, pull_head: str, merged: str | None
) -> Generator[None]:
    extra = (
        () if commit == pull_head else tuple(ref for ref in (merged, pull_head) if ref)
    )
    token = _RETRY_NATIVE_HEADS.set(extra)
    try:
        yield
    finally:
        _RETRY_NATIVE_HEADS.reset(token)


def is_native(
    visible: list[str],
    root: Path | None = None,
    head: str | Sequence[str] | None = None,
) -> bool:
    return native_visible_set(visible, root, NATIVE, ASSETS | {".icns"}, head)


def _legacy_origins(root: Path, pending: list[tuple[str, str, object]]) -> list[str]:
    from look_records import owned_records

    found: list[str] = []
    seen: set[tuple[str, str, object]] = set()
    while pending:
        hop = pending.pop()
        if hop in seen:
            continue
        seen.add(hop)
        origin, digest, read_at = hop
        for earlier in owned_records(root, origin):
            images = earlier.get("images")
            for item in images if isinstance(images, list) else ():
                if (
                    not isinstance(item, dict)
                    or item.get("sha256") != digest
                    or item.get("read_at") != read_at
                ):
                    continue
                if isinstance(heads := item.get("carried_heads"), list):
                    found.extend(v for v in heads if isinstance(v, str) and v)
                elif isinstance(parent := item.get("carried_from"), str) and parent:
                    found.append(parent)
                    pending.append((parent, digest, read_at))
    return found


def _record_origins(
    root: Path, record: dict[str, object], digests: set[str]
) -> list[str]:
    images = record.get("images")
    matched = [
        item
        for item in (images if isinstance(images, list) else ())
        if isinstance(item, dict) and item.get("sha256") in digests
    ]
    found = [
        value
        for value in (record.get("carried_from"), record.get("head"))
        if isinstance(value, str) and value
    ]
    legacy: list[tuple[str, str, object]] = []
    for item in matched:
        if isinstance(value := item.get("carried_from"), str) and value:
            found.append(value)
            if not isinstance(item.get("carried_heads"), list):
                legacy.append((value, str(item["sha256"]), item.get("read_at")))
        if isinstance(heads := item.get("carried_heads"), list):
            found.extend(v for v in heads if isinstance(v, str) and v)
    if legacy:
        found.extend(_legacy_origins(root, legacy))
    return list(dict.fromkeys(found))


def backing_record_is_web(
    root: Path,
    head: str,
    visible: list[str],
    digests: set[str],
    matches: Callable[[dict[str, object]], bool],
) -> bool:
    from look_records import records_for

    for record in records_for(root, head):
        if not matches(record):
            continue
        return any(
            origin != head and not is_native(visible, root, origin)
            for origin in _record_origins(root, record, digests)
        )
    return False
