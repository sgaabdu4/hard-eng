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
from source_scan import (
    SLASH,
    blank_spans,
    code_without_comments,
    comment_end,
    scanned_spans,
    without_literals,
)

NATIVE_LANGUAGES = frozenset(("dart", "swift"))
ASSETS = frozenset(
    (".png", ".jpg", ".jpeg", ".gif", ".webp", ".avif", ".ico", ".svg")
    + (".woff", ".woff2", ".ttf", ".otf")
)
NATIVE_NON_SWIFT = (
    ".dart",
    ".arb",
    ".storyboard",
    ".xib",
    ".xcstrings",
    ".strings",
    ".stringsdict",
)
NATIVE = (".swift", *NATIVE_NON_SWIFT)
NATIVE_ASSET_EXTRAS = frozenset((".icns", ".pdf", ".plist"))
NATIVE_BUNDLE_DIR_SUFFIXES = (".xcassets", ".lproj")
GUIDELINES = (
    "textContrastGuideline",
    "labeledTapTargetGuideline",
    "iOSTapTargetGuideline",
    "androidTapTargetGuideline",
)
WEB_LANGUAGES = frozenset(("javascript", "deno"))
WEB_MANIFESTS = frozenset(("package.json", "deno.json", "deno.jsonc"))
SWIFT_WEB_APP_SUFFIXES = frozenset(
    (
        ".tsx",
        ".jsx",
        ".vue",
        ".svelte",
        ".astro",
        ".leaf",
        ".erb",
        ".ejs",
        ".hbs",
        ".pug",
        ".jinja",
        ".jinja2",
    )
)
WEB_STYLE_SUFFIXES = frozenset((".css", ".scss", ".sass", ".less"))
WEB_DOC_SUFFIXES = frozenset((".html", ".htm"))
WEB_SCRIPT_SUFFIXES = frozenset((".js", ".ts", ".mjs", ".cjs"))
WEB_DOC_OR_SCRIPT_SUFFIXES = WEB_DOC_SUFFIXES | WEB_SCRIPT_SUFFIXES
WEB_BLOCKED_SUFFIXES = (
    SWIFT_WEB_APP_SUFFIXES | WEB_STYLE_SUFFIXES | WEB_DOC_OR_SCRIPT_SUFFIXES
)
SWIFT_WEB_PACKAGE = re.compile(
    r"""(?i)["'](?:vapor|leaf|hummingbird)["']|github\.com/(?:vapor/(?:vapor|leaf)|hummingbird-project/hummingbird)\b"""
)
HORIZONTAL_WS = re.compile(r"[ \t\r]+")
ROOT_PKG = PurePosixPath(".")
NATIVE_UI_SUFFIXES = frozenset(NATIVE_NON_SWIFT)
SWIFT_UI_IMPORT = re.compile(r"\bimport\s+(?:SwiftUI|UIKit|AppKit|Cocoa)\b")
SWIFT_UI_CONFORMANCE = re.compile(
    r"\b(?:struct|class|enum|extension)\s+[A-Za-z_]\w*(?:<[^<>{}]*>)?\s*:[^{]*\b"
    r"(?:View|App|Scene|ViewModifier|Shape|InsettableShape|PreviewProvider|Commands"
    r"|UIViewRepresentable|UIViewControllerRepresentable"
    r"|NSViewRepresentable|NSViewControllerRepresentable"
    r"|(?:Primitive)?ButtonStyle|ToggleStyle|LabelStyle|TextFieldStyle|PickerStyle"
    r"|MenuStyle|ProgressViewStyle|GroupBoxStyle|GaugeStyle|DisclosureGroupStyle"
    r"|TableStyle|ListStyle)\b"
)
SWIFTUI_BODY = re.compile(r"@ViewBuilder\b|\bsome\s+(?:View|Scene)\b|\bAnyView\b")
APPLE_UI_SYMBOL = re.compile(
    r"\b(?:"
    r"NS(?:"
    r"View|ViewController|Window|WindowController|Panel|Control|Button|StackView|Box"
    r"|TableView|OutlineView|CollectionView|CollectionViewItem|TableCellView|TableRowView"
    r"|TextField|SecureTextField|SearchField|TextView|ScrollView|ClipView"
    r"|SplitView|SplitViewController|TabView|TabViewController|PageController"
    r"|Popover|Alert|Menu|MenuItem|StatusItem|StatusBar|StatusBarButton"
    r"|Toolbar|ToolbarItem|VisualEffectView|ImageView|GridView"
    r"|OpenPanel|SavePanel|ColorPanel|FontPanel|ColorWell|ComboBox|DatePicker"
    r"|LevelIndicator|PathControl|PopUpButton|ProgressIndicator"
    r"|SegmentedControl|Slider|Stepper|Switch"
    r"|HostingView|HostingController|LayoutConstraint|LayoutGuide"
    r"|ApplicationDelegate|WindowDelegate|MenuDelegate|PopoverDelegate"
    r"|TableViewDelegate|TableViewDataSource|OutlineViewDelegate|OutlineViewDataSource"
    r")"
    r"|UI(?:"
    r"View|ViewController|Window|Control|Button|Label"
    r"|TableView|TableViewController|TableViewCell|TableViewHeaderFooterView"
    r"|CollectionView|CollectionViewController|CollectionViewCell|CollectionReusableView"
    r"|NavigationController|TabBarController|SplitViewController|PageViewController"
    r"|AlertController|AlertAction|SearchController|ScrollView|StackView"
    r"|TextField|TextView|ImageView|Switch|Slider|SegmentedControl"
    r"|PickerView|DatePicker|SearchBar|Toolbar|NavigationBar|TabBar|BarButtonItem"
    r"|Menu|Action|PresentationController|SheetPresentationController"
    r"|PopoverPresentationController|HostingController|VisualEffectView"
    r"|ActivityIndicatorView|ProgressView|RefreshControl|Stepper|PageControl|LayoutGuide"
    r"|ApplicationDelegate|WindowSceneDelegate"
    r")"
    r")\b"
)
DART_UI = re.compile(
    r"Widget"
    r"|\b(?:extends|implements|with|on)\s+(?:[A-Za-z_]\w*\.)*"
    r"(?:(?:Consumer)?State\s*<"
    r"|(?:CustomPainter|CustomClipper|BoxPainter"
    r"|RenderObject|RenderBox|RenderSliver|RenderProxyBox|RenderShiftedBox"
    r"|ThemeExtension|Decoration|ShapeBorder|OutlinedBorder|InputBorder"
    r"|PageRoute|ModalRoute|PopupRoute|FlowDelegate"
    r"|CustomSingleChildLayoutDelegate|CustomMultiChildLayoutDelegate"
    r"|SliverGridDelegate)\b)"
    r"|\bBuildContext\b"
)
SWIFT_TOKEN = re.compile(r'//|/\*|#*"""|#*"|[()]')
SWIFT_STRING_STOP = re.compile(r'["\\\n]')
HUNK_HEADER = re.compile(r"^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@")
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


def _scan_swift_string(
    text: str,
    pos: int,
    close_quote: str,
    escape_prefix: str,
    triple: bool,
) -> tuple[int, int, bool]:
    while pos < len(text):
        hit = SWIFT_STRING_STOP.search(text, pos)
        if hit is None:
            return len(text), len(text), False
        at = hit.start()
        char = text[at]
        if char == "\n" and not triple:
            return at, at, False
        if char == "\\" and text.startswith(escape_prefix, at):
            after = at + len(escape_prefix)
            if text.startswith("(", after):
                return at, after + 1, True
            pos = after + 1
            continue
        if char == '"' and text.startswith(close_quote, at):
            end = at + len(close_quote)
            return end, end, False
        pos = at + 1
    return len(text), len(text), False


def _consume_swift_string(
    text: str,
    span_start: int,
    body_start: int,
    spec: tuple[str, str, bool],
    spans: list[tuple[bool, int, int]],
    interp: list[tuple[int, tuple[str, str, bool]]],
) -> int:
    close_q, esc, triple = spec
    blank_end, pos, entered = _scan_swift_string(text, body_start, close_q, esc, triple)
    spans.append((False, span_start, blank_end))
    if entered:
        interp.append((0, spec))
    return pos


def _swift_spans(text: str) -> list[tuple[bool, int, int]]:
    spans: list[tuple[bool, int, int]] = []
    interp: list[tuple[int, tuple[str, str, bool]]] = []
    pos = 0
    while hit := SWIFT_TOKEN.search(text, pos):
        start, end, token = hit.start(), hit.end(), hit.group(0)
        if token == "//":
            stop = text.find("\n", end)
            pos = len(text) if stop < 0 else stop
            spans.append((True, start, pos))
        elif token == "/*":
            pos = comment_end(text, start, ".swift")
            spans.append((True, start, pos))
        elif token in {"(", ")"}:
            pos = _step_swift_paren(text, token, end, spans, interp)
        else:
            triple = token.endswith('"""')
            hashes = "#" * (len(token) - (3 if triple else 1))
            spec = (('"""' if triple else '"') + hashes, "\\" + hashes, triple)
            pos = _consume_swift_string(text, start, end, spec, spans, interp)
    return spans


def _step_swift_paren(
    text: str,
    token: str,
    end: int,
    spans: list[tuple[bool, int, int]],
    interp: list[tuple[int, tuple[str, str, bool]]],
) -> int:
    if not interp:
        return end
    depth, spec = interp[-1]
    if token == "(":
        interp[-1] = (depth + 1, spec)
        return end
    if depth > 0:
        interp[-1] = (depth - 1, spec)
        return end
    interp.pop()
    return _consume_swift_string(text, end, end, spec, spans, interp)


def _swift_code_only(text: str) -> str:
    return blank_spans(text, ((start, end) for _, start, end in _swift_spans(text)))


def _swift_code_is_visible(code: str) -> bool:
    return bool(
        SWIFT_UI_CONFORMANCE.search(code)
        or SWIFTUI_BODY.search(code)
        or APPLE_UI_SYMBOL.search(code)
    )


def is_swift_visible(text: str) -> bool:
    return _swift_code_is_visible(_swift_code_only(text))


def swift_change_is_visible(patch: str, text: str) -> bool:
    if is_swift_visible(text):
        return True
    old_lines = _reconstruct_old_lines(patch, text.splitlines())
    if old_lines is not None:
        return is_swift_visible("\n".join(old_lines))
    deleted = "\n".join(
        line[1:]
        for line in patch.splitlines()
        if line.startswith("-") and not line.startswith("---")
    )
    return bool(deleted) and is_swift_visible(deleted)


def is_dart_visible(text: str) -> bool:
    code = without_literals("a.dart", code_without_comments(text, ".dart"))
    return bool(DART_UI.search(code))


def _reconstruct_old_lines(patch: str, new_lines: list[str]) -> list[str] | None:
    old_lines: list[str] = []
    cursor = 0
    saw_hunk = False
    in_hunk = False
    for raw in patch.splitlines():
        if match := HUNK_HEADER.match(raw):
            saw_hunk, in_hunk = True, True
            new_start = int(match[3])
            new_count = 1 if match[4] is None else int(match[4])
            target = new_start if new_count == 0 else new_start - 1
            if target < cursor or target > len(new_lines):
                return None
            old_lines.extend(new_lines[cursor:target])
            cursor = target
            continue
        if not in_hunk or raw.startswith("\\"):
            continue
        prefix, content = raw[:1], raw[1:]
        if prefix == "-":
            old_lines.append(content)
        elif prefix in {" ", "+"}:
            if cursor >= len(new_lines) or new_lines[cursor] != content:
                return None
            if prefix == " ":
                old_lines.append(content)
            cursor += 1
        else:
            return None
    if not saw_hunk:
        return None
    old_lines.extend(new_lines[cursor:])
    return old_lines


def _merge_code_pieces(current: list[tuple[bool, str]]) -> list[tuple[bool, str]]:
    merged: list[tuple[bool, str]] = []
    for is_str, piece in current:
        if is_str:
            merged.append((True, piece))
        elif merged and not merged[-1][0]:
            merged[-1] = (False, merged[-1][1] + piece)
        else:
            merged.append((False, piece))
    return merged


def _normalize_code_piece(
    piece: str, *, first: bool, last: bool, collapse_ws: bool
) -> str:
    norm = HORIZONTAL_WS.sub(" ", piece) if collapse_ws else piece
    if first and collapse_ws:
        norm = norm.lstrip(" \t\r")
    return norm.rstrip(" \t\r") if last else norm


def _flush_canonical_line(
    current: list[tuple[bool, str]],
    lines: list[list[tuple[bool, str]]],
    *,
    collapse_ws: bool,
) -> None:
    merged = _merge_code_pieces(current)
    current.clear()
    end = len(merged) - 1
    out = [
        (True, piece)
        if is_str
        else (
            False,
            _normalize_code_piece(
                piece, first=index == 0, last=index == end, collapse_ws=collapse_ws
            ),
        )
        for index, (is_str, piece) in enumerate(merged)
    ]
    kept = [item for item in out if item[0] or item[1]]
    if kept:
        lines.append(kept)


def _canonical_stream(
    text: str, spans: Sequence[tuple[bool, int, int]], *, collapse_ws: bool
) -> list[list[tuple[bool, str]]]:
    lines: list[list[tuple[bool, str]]] = []
    current: list[tuple[bool, str]] = []
    last = 0

    def add_code(chunk: str) -> None:
        parts = chunk.split("\n")
        current.append((False, parts[0]))
        for part in parts[1:]:
            _flush_canonical_line(current, lines, collapse_ws=collapse_ws)
            current.append((False, part))

    for is_comment, start, end in spans:
        if start < last:
            continue
        if start > last:
            add_code(text[last:start])
        if is_comment:
            add_code("\n" if "\n" in text[start:end] else " ")
        else:
            current.append((True, text[start:end]))
        last = end
    if last < len(text):
        add_code(text[last:])
    _flush_canonical_line(current, lines, collapse_ws=collapse_ws)
    return lines


def _canonical_code(text: str, suffix: str) -> list[list[tuple[bool, str]]]:
    spans = (
        _swift_spans(text)
        if suffix == ".swift"
        else [
            (is_comment, start, close)
            for is_comment, start, close, _ in scanned_spans(text, suffix)
        ]
    )
    return _canonical_stream(text, spans, collapse_ws=suffix not in {".jsx", ".tsx"})


def is_comment_only_patch(suffix: str, patch: str, text: str | None) -> bool | None:
    """Whether a unified patch over `text` changes only comments or non-string whitespace; None when reconstruction does not apply."""
    if text is None or suffix not in SLASH:
        return None
    new_lines = text.splitlines()
    old_lines = _reconstruct_old_lines(patch, new_lines)
    if old_lines is None:
        return None
    return _canonical_code("\n".join(old_lines), suffix) == _canonical_code(
        "\n".join(new_lines), suffix
    )


def _deepest_owners(
    name: str,
    packages: list[tuple[PurePosixPath, str]],
) -> list[tuple[PurePosixPath, str]]:
    target = PurePosixPath(name)
    owners = [
        (len(pkg.parts) if pkg != PurePosixPath(".") else 0, pkg, language)
        for pkg, language in packages
        if pkg == PurePosixPath(".") or target.is_relative_to(pkg)
    ]
    if not owners:
        return []
    max_depth = max(depth for depth, _, _ in owners)
    return [(pkg, language) for depth, pkg, language in owners if depth == max_depth]


def _in_flutter_web(
    name: str,
    packages: list[tuple[PurePosixPath, str]],
) -> bool:
    target = PurePosixPath(name)
    return any(
        language == "dart" and _is_flutter_web_asset(target, pkg)
        for pkg, language in _deepest_owners(name, packages)
    )


def _asset_is_native(
    name: str,
    packages: list[tuple[PurePosixPath, str]],
) -> bool | None:
    deepest = _deepest_owners(name, packages)
    if not deepest:
        return None
    target = PurePosixPath(name)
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
    if not text:
        return False
    code = _swift_code_only(text)
    return bool(SWIFT_UI_IMPORT.search(code) or _swift_code_is_visible(code))


def _is_resources_views(path: PurePosixPath) -> bool:
    parts = [part.lower() for part in path.parts[:-1]]
    return any(
        part == "resources" and index + 1 < len(parts) and parts[index + 1] == "views"
        for index, part in enumerate(parts)
    )


def _is_swift_bundled_resource(path: PurePosixPath) -> bool:
    parts = [part.lower() for part in path.parts[:-1]]
    return "resources" in parts and not _is_resources_views(path)


def _is_web_doc_or_script(
    path: PurePosixPath,
    ui_paths: list[str],
    pkg: PurePosixPath,
) -> bool:
    suffix = path.suffix.lower()
    if suffix not in WEB_DOC_OR_SCRIPT_SUFFIXES:
        return False
    rel = path if pkg == PurePosixPath(".") else path.relative_to(pkg)
    if [part.lower() for part in rel.parts[:-1][:1]] == [
        "public"
    ] or _is_resources_views(path):
        return True
    if not ui_paths:
        return suffix in WEB_DOC_SUFFIXES
    name = path.as_posix()
    return any(fnmatch.fnmatchcase(name, pattern) for pattern in ui_paths)


def _is_web_marker(
    root: Path,
    path: PurePosixPath,
    ui_paths: list[str],
    commit: str | None = None,
    *,
    swift_resources_exempt: bool = False,
    pkg: PurePosixPath = ROOT_PKG,
) -> bool:
    suffix = path.suffix.lower()
    if path.name.lower() in WEB_MANIFESTS or suffix in SWIFT_WEB_APP_SUFFIXES:
        return True
    if path.name == "Package.swift":
        text = _read_at(root, path.as_posix(), commit)
        return bool(
            text and SWIFT_WEB_PACKAGE.search(code_without_comments(text, ".swift"))
        )
    if swift_resources_exempt and _is_swift_bundled_resource(path):
        return False
    return suffix in WEB_STYLE_SUFFIXES or _is_web_doc_or_script(path, ui_paths, pkg)


def _swift_pkg_has_web_marker(
    root: Path,
    swift_pkgs: set[PurePosixPath],
    packages: list[tuple[PurePosixPath, str]],
    ui_paths: list[str],
    commit: str | None,
) -> bool:
    if any(
        language in WEB_LANGUAGES
        and any(
            pkg == PurePosixPath(".") or web_pkg.is_relative_to(pkg)
            for pkg in swift_pkgs
        )
        for web_pkg, language in packages
    ):
        return True
    for path in _repo_paths(root, commit):
        if path.parts and path.parts[0] in SKIP_DIRS:
            continue
        if nonproduction_source(Path(path.as_posix())):
            continue
        for pkg in swift_pkgs:
            if (
                pkg == PurePosixPath(".") or path.is_relative_to(pkg)
            ) and _is_web_marker(
                root, path, ui_paths, commit, swift_resources_exempt=True, pkg=pkg
            ):
                return True
    return False


def _repo_is_native_only(
    root: Path,
    packages: list[tuple[PurePosixPath, str]],
    ui_paths: list[str],
    commit: str | None = None,
) -> bool:
    if any(language in WEB_LANGUAGES for _, language in packages):
        return False
    repo_paths = _repo_paths(root, commit)
    has_swift = any(language == "swift" for _, language in packages) or any(
        path.suffix.lower() == ".swift" for path in repo_paths
    )
    has_native = any(language in NATIVE_LANGUAGES for _, language in packages)
    for path in repo_paths:
        if path.parts and path.parts[0] in SKIP_DIRS:
            continue
        if nonproduction_source(Path(path.as_posix())):
            continue
        deepest = _deepest_owners(path.as_posix(), packages)
        pkg = deepest[0][0] if len(deepest) == 1 else PurePosixPath(".")
        if _is_web_marker(
            root, path, ui_paths, commit, swift_resources_exempt=has_swift, pkg=pkg
        ):
            return False
        if not has_native and _is_native_marker(root, path, commit):
            has_native = True
    return has_native


def _resolve_heads(
    root: Path,
    head: str | Sequence[str] | None,
) -> list[str | None] | None:
    in_git = (root / ".git").exists()
    if head is None or isinstance(head, str):
        commit = _commit_if_present(root, head)
        return None if head is not None and in_git and commit is None else [commit]
    unique = list(dict.fromkeys(head))
    if not unique:
        return None
    if not in_git:
        return [None]
    commits = [_commit_if_present(root, item) for item in unique]
    if commits[0] is None:
        return None
    return [commit for commit in commits if commit is not None]


def _commit_is_native(
    visible: list[str],
    others: list[str],
    root: Path,
    commit: str | None,
) -> bool:
    packages, ui_paths = _gate_ui_context(root, commit)
    if any(_in_flutter_web(name, packages) for name in visible):
        return False
    swift_pkgs = {
        pkg
        for name in visible
        for pkg, lang in _deepest_owners(name, packages)
        if lang == "swift"
    }
    if swift_pkgs and _swift_pkg_has_web_marker(
        root, swift_pkgs, packages, ui_paths, commit
    ):
        return False
    if not others:
        return True
    flags = [_asset_is_native(name, packages) for name in others]
    if any(flag is False for flag in flags):
        return False
    if all(flag is True for flag in flags):
        return True
    return _repo_is_native_only(root, packages, ui_paths, commit)


def _is_native_asset_path(name: str, asset_suffixes: frozenset[str]) -> bool:
    path = PurePosixPath(name)
    suffix = path.suffix.lower()
    if suffix in WEB_BLOCKED_SUFFIXES:
        return False
    if suffix in asset_suffixes:
        return True
    return any(
        part.lower().endswith(NATIVE_BUNDLE_DIR_SUFFIXES) for part in path.parts[:-1]
    )


def native_visible_set(
    visible: list[str],
    root: Path | None,
    native_suffixes: tuple[str, ...],
    asset_suffixes: frozenset[str],
    head: str | Sequence[str] | None = None,
    *,
    verify_native: bool = False,
) -> bool:
    """True when visible changes are native Dart/Swift files or assets owned by native packages."""
    if not visible:
        return False
    if not all(
        name.endswith(native_suffixes) or _is_native_asset_path(name, asset_suffixes)
        for name in visible
    ):
        return False
    others = (
        list(visible)
        if verify_native
        else [name for name in visible if not name.endswith(native_suffixes)]
    )
    if root is None:
        if verify_native:
            return False
        return (not others) or any(name.endswith(native_suffixes) for name in visible)
    commits = _resolve_heads(root, head)
    if commits is None:
        return False
    return all(_commit_is_native(visible, others, root, commit) for commit in commits)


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
    *,
    verify_native: bool = False,
) -> bool:
    return native_visible_set(
        visible,
        root,
        NATIVE,
        ASSETS | NATIVE_ASSET_EXTRAS,
        head,
        verify_native=verify_native,
    )


def _record_origins(
    root: Path, record: dict[str, object], digests: set[str]
) -> list[str]:
    from look_records import legacy_carried_heads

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
        if isinstance(heads := item.get("carried_heads"), list):
            found.extend(v for v in heads if isinstance(v, str) and v)
        elif isinstance(value := item.get("carried_from"), str) and value:
            found.append(value)
            legacy.append((value, str(item["sha256"]), item.get("read_at")))
    if legacy:
        found.extend(legacy_carried_heads(root, legacy))
    return list(dict.fromkeys(found))


def _origin_is_native(
    visible: list[str],
    root: Path,
    origin: str,
    *,
    verify_native: bool = False,
) -> bool:
    if not is_native(visible, root, origin, verify_native=verify_native):
        return False
    commit = _commit_if_present(root, origin)
    if (root / ".git").exists() and commit is None:
        return False
    packages, ui_paths = _gate_ui_context(root, commit)
    return _repo_is_native_only(root, packages, ui_paths, commit)


def backing_record_is_web(
    root: Path,
    head: str,
    visible: list[str],
    digests: set[str],
    matches: Callable[[dict[str, object]], bool],
    *,
    verify_native: bool = False,
) -> bool:
    from look_records import records_for

    for record in records_for(root, head):
        if not matches(record):
            continue
        return any(
            origin != head
            and not _origin_is_native(
                visible, root, origin, verify_native=verify_native
            )
            for origin in _record_origins(root, record, digests)
        )
    return False
