"""O(depth) Dart `pubspec.yaml` indexing with YAML 1.2 BaseLoader and pure-Python fallback."""

import os
import re
from dataclasses import dataclass
from pathlib import Path, PurePosixPath

from python_package_layout import ancestor_dirs

BLOCK_SCALARS = frozenset({">", "|", ">-", "|-", ">+", "|+"})
YAML_KV_RE = re.compile(r"""^(['"][^'"]+['"]|[^:\s][^:]*?)\s*:(?:\s+(.*)|$)""")


@dataclass(frozen=True)
class _PubspecInfo:
    name: str | None
    path_deps: dict[str, str | None]


@dataclass(frozen=True)
class DartIndex:
    packages: dict[str, list[str]]
    by_dir: dict[str, _PubspecInfo]


def _norm_dart_dir(parent_dir: str, rel_path: str) -> str | None:
    base = PurePosixPath(parent_dir) if parent_dir else PurePosixPath(".")
    joined = os.path.normpath((base / rel_path).as_posix())
    if joined == ".." or joined.startswith("../"):
        return None
    return "" if joined == "." else joined.rstrip("/")


def _local_dep_dir(spec: object, parent_dir: str) -> str | None:
    if (
        isinstance(spec, dict)
        and "git" not in spec
        and isinstance(raw_path := spec.get("path"), str)
    ):
        return _norm_dart_dir(parent_dir, raw_path)
    return None


def _collect_dep_section(
    section: object, parent_dir: str, raw_deps: dict[str, str | None]
) -> None:
    if not isinstance(section, dict):
        return
    for dep_name, spec in section.items():
        if not isinstance(dep_name, str) or not isinstance(spec, dict):
            continue
        if "git" in spec:
            raw_deps[dep_name] = None
        elif (norm := _local_dep_dir(spec, parent_dir)) is not None:
            raw_deps[dep_name] = norm


def _extract_pubspec_deps(
    data: dict[object, object], parent_dir: str
) -> dict[str, str | None]:
    raw_deps: dict[str, str | None] = {}
    _collect_dep_section(data.get("dependencies"), parent_dir, raw_deps)
    _collect_dep_section(data.get("dev_dependencies"), parent_dir, raw_deps)
    overrides = data.get("dependency_overrides")
    if isinstance(overrides, dict):
        for dep_name, spec in overrides.items():
            if isinstance(dep_name, str):
                raw_deps[dep_name] = _local_dep_dir(spec, parent_dir)
    return raw_deps


def _strip_yaml_comment(line: str) -> str:
    quote = ""
    for idx, ch in enumerate(line):
        if quote:
            if ch == quote and (quote == "'" or line[idx - 1 : idx] != "\\"):
                quote = ""
        elif ch in {"'", '"'}:
            quote = ch
        elif ch == "#" and (idx == 0 or line[idx - 1].isspace()):
            return line[:idx]
    return line


def _unquote_yaml(raw: str) -> str:
    val = raw.strip()
    if len(val) >= 2 and val[0] == val[-1] and val[0] in {"'", '"'}:
        return val[1:-1]
    return val


def _split_flow_items(inner: str) -> list[str]:
    items: list[str] = []
    depth = 0
    quote = ""
    start = 0
    for idx, ch in enumerate(inner):
        if quote:
            if ch == quote:
                quote = ""
        elif ch in {"'", '"'}:
            quote = ch
        elif ch in "{[":
            depth += 1
        elif ch in "}]":
            depth = max(0, depth - 1)
        elif ch == "," and depth == 0:
            items.append(inner[start:idx])
            start = idx + 1
    items.append(inner[start:])
    return items


def _parse_flow_value(raw: str) -> object:
    val = raw.strip()
    if val.startswith("{") and val.endswith("}"):
        out: dict[object, object] = {}
        for item in _split_flow_items(val[1:-1]):
            if kv := YAML_KV_RE.match(item.strip()):
                out[_unquote_yaml(kv[1])] = _parse_flow_value(kv[2] or "")
        return out
    return _unquote_yaml(val)


def _assign_yaml_entry(
    stack: list[tuple[int, dict[object, object]]], indent: int, stripped: str
) -> None:
    if not (kv := YAML_KV_RE.match(stripped)):
        return
    key, val = _unquote_yaml(kv[1]), (kv[2] or "").strip()
    if val in BLOCK_SCALARS:
        stack.append((indent, {}))
    elif val:
        stack[-1][1][key] = _parse_flow_value(val)
    else:
        child: dict[object, object] = {}
        stack[-1][1][key] = child
        stack.append((indent, child))


def _flow_brace_delta(text: str) -> int:
    delta = 0
    quote = ""
    for idx, ch in enumerate(text):
        if quote:
            if ch == quote and (quote == "'" or text[idx - 1 : idx] != "\\"):
                quote = ""
        elif ch in {"'", '"'}:
            quote = ch
        elif ch == "{":
            delta += 1
        elif ch == "}":
            delta -= 1
    return delta


def _open_flow_depth(stripped: str) -> int:
    if (kv := YAML_KV_RE.match(stripped)) and (val := (kv[2] or "").strip()).startswith(
        "{"
    ):
        return _flow_brace_delta(val)
    return 0


def _logical_yaml_lines(text: str) -> list[str]:
    out: list[str] = []
    pending: list[str] = []
    depth = 0
    for raw in text.splitlines():
        clean = _strip_yaml_comment(raw).rstrip()
        if pending:
            pending.append(clean.strip())
            depth += _flow_brace_delta(clean)
            if depth <= 0:
                out.append(" ".join(pending))
                pending.clear()
                depth = 0
            continue
        stripped = clean.lstrip(" ")
        if not stripped or stripped.startswith("-"):
            continue
        if (depth := _open_flow_depth(stripped)) > 0:
            pending.append(clean)
            continue
        out.append(clean)
    if pending:
        out.append(" ".join(pending))
    return out


def _parse_pubspec_fallback(text: str) -> dict[object, object]:
    root_map: dict[object, object] = {}
    stack: list[tuple[int, dict[object, object]]] = [(-1, root_map)]
    for clean in _logical_yaml_lines(text):
        stripped = clean.lstrip(" ")
        indent = len(clean) - len(stripped)
        while len(stack) > 1 and indent <= stack[-1][0]:
            stack.pop()
        if indent == 0 or len(stack) > 1:
            _assign_yaml_entry(stack, indent, stripped)
    return root_map


def _load_pubspec_fallback(
    root: Path, ordered: list[str]
) -> list[tuple[str, dict[object, object]]]:
    loaded: list[tuple[str, dict[object, object]]] = []
    for rel in ordered:
        try:
            text = (root / rel).read_text(errors="replace")
        except OSError:
            continue
        loaded.append((rel, _parse_pubspec_fallback(text)))
    return loaded


def _load_pubspec_dicts(
    root: Path, ordered: list[str], *, bootstrap_yaml: bool = False
) -> list[tuple[str, dict[object, object]]]:
    try:
        import yaml
    except ModuleNotFoundError:
        if not bootstrap_yaml:
            return _load_pubspec_fallback(root, ordered)
        from tool_setup import ensure_python_runtime

        ensure_python_runtime()
        import yaml
    loaded: list[tuple[str, dict[object, object]]] = []
    for rel in ordered:
        try:
            data = yaml.load(
                (root / rel).read_text(errors="replace"), Loader=yaml.BaseLoader
            )
        except (OSError, yaml.YAMLError):
            continue
        if isinstance(data, dict):
            loaded.append((rel, data))
    return loaded


def load_dart_index(
    root: Path, pubspecs: list[str], *, bootstrap_yaml: bool = False
) -> DartIndex:
    """Index tracked Dart packages and local `path:` deps for O(depth) lookup."""
    if not pubspecs:
        return DartIndex(packages={}, by_dir={})
    packages: dict[str, list[str]] = {}
    dir_to_name: dict[str, str] = {}
    raw_by_dir: dict[str, dict[str, str | None]] = {}
    ordered = sorted(pubspecs, key=lambda rel: (len(PurePosixPath(rel).parts), rel))
    for rel, loaded in _load_pubspec_dicts(
        root, ordered, bootstrap_yaml=bootstrap_yaml
    ):
        parent = PurePosixPath(rel).parent.as_posix()
        parent_dir = "" if parent == "." else parent
        prefix = "" if not parent_dir else f"{parent_dir}/"
        pkg_name = loaded.get("name")
        if isinstance(pkg_name, str) and pkg_name:
            dir_to_name[parent_dir] = pkg_name
            bucket = packages.setdefault(pkg_name, [])
            if prefix not in bucket:
                bucket.append(prefix)
        raw_by_dir[parent_dir] = _extract_pubspec_deps(loaded, parent_dir)
    by_dir: dict[str, _PubspecInfo] = {}
    for parent_dir, deps in raw_by_dir.items():
        verified: dict[str, str | None] = {
            dep: ("" if not target else f"{target}/")
            if target is not None and dir_to_name.get(target) == dep
            else None
            for dep, target in deps.items()
        }
        by_dir[parent_dir] = _PubspecInfo(
            name=dir_to_name.get(parent_dir), path_deps=verified
        )
    return DartIndex(packages=packages, by_dir=by_dir)


def resolve_dart_package(rel: str, pkg: str, dart: DartIndex) -> str | None:
    checked_deps = False
    for anc in ancestor_dirs(rel):
        if info := dart.by_dir.get(anc):
            if not checked_deps:
                checked_deps = True
                if pkg in info.path_deps:
                    return info.path_deps[pkg]
            if info.name == pkg:
                return "" if not anc else f"{anc}/"
    prefixes = dart.packages.get(pkg)
    return prefixes[0] if prefixes else None
