"""Deno package discovery, manifest configuration, audit and freshness checks."""

import json
import re
import urllib.parse
from collections.abc import Callable
from datetime import datetime
from pathlib import Path, PurePosixPath

from deno_guards import (
    DENO_SUFFIXES,
    JSCPD_ALLOWED_FLAGS,
    JSCPD_VALUE_FLAGS,
    ROOT_FMT_EXCLUDES,
    ROOT_SCAFFOLD_EXCLUDES,
    deno_relative_specifier,
    deno_settings_switch_offs,
    has_deno_js_sources,
    has_untrusted_types_entry,
    is_deno_test_file,
    prepare_deno_command,
    reject_deno_test_targets,
    validate_deno_command,
    validate_deno_config,
)
from gate_config import Group, json_file, nonproduction_source
from project_files import missing_lock_error
from scope_check import tracked
from source_scan import code_without_comments
from untrusted_input import DECLARATIONS, jsonc_config

DENO_MANIFESTS = ("deno.json", "deno.jsonc")
EXTERNAL_PREFIXES = ("npm:", "jsr:", "http://", "https://")
DENO_OUTDATED_ROW = re.compile(
    r"^│\s*(?P<pkg>(?:jsr|npm):[^│\s]+)\s*│\s*(?P<current>[^│\s]+)\s*│\s*(?P<update>[^│\s]+)\s*│\s*(?P<latest>[^│\s]+)\s*│$"
)
INLINE_EXTERNAL_SPECIFIER = re.compile(
    r"(?:(?:from|import)\s+['\"](?:npm|jsr|https?):[^'\"]+['\"]"
    r"|\bimport\s*\(\s*(?:['\"](?:npm|jsr|https?):[^'\"]+['\"]|`(?:npm|jsr|https?):[^`$]+`)\s*(?:,|\))"
    r"|\brequire\s*\(\s*['\"](?:npm|jsr):[^'\"]+['\"]\s*\))"
)
INLINE_REGISTRY_SPEC = re.compile(
    r"(?:(?:from|import)\s+['\"]((?:npm|jsr):[^'\"]+)['\"]"
    r"|\bimport\s*\(\s*(?:['\"]((?:npm|jsr):[^'\"]+)['\"]|`((?:npm|jsr):[^`$]+)`)\s*(?:,|\))"
    r"|\brequire\s*\(\s*['\"]((?:npm|jsr):[^'\"]+)['\"]\s*\))"
)
DENO_TEST_OPT_OFF = re.compile(
    r"""(?:\b(?:skip|ignore)|['"](?:skip|ignore)['"])\s*:\s*(?:true\b|['"`])|(?:\bonly|['"]only['"])\s*:\s*true\b"""
)
SPEC_PACKAGE = re.compile(r"^(?P<scheme>npm|jsr):(?P<pkg>(?:@[^/@]+/)?[^/@]+)")
SPEC_VERSION = re.compile(
    r"^(?P<scheme>npm|jsr):(?P<pkg>(?:@[^/@]+/)?[^/@]+)(?:@(?P<ver>[^/]+))?"
)
Fetch = Callable[[str], object]

__all__ = [
    "DENO_MANIFESTS",
    "DENO_SUFFIXES",
    "configure_deno",
    "deno_dependency",
    "deno_eligible",
    "deno_inline_specs",
    "deno_manifest",
    "deno_rows",
    "deno_settings_switch_offs",
    "deno_stale",
    "deno_update_filters",
    "deno_workspace_matches",
    "deno_workspace_members",
    "deno_workspace_root",
    "filter_deno_manifests",
    "has_deno_dependencies",
    "inline_external_files",
    "is_deno_test_file",
    "nested_deno_children",
    "prepare_deno_command",
    "read_deno_config",
    "reject_deno_test_targets",
    "validate_deno_audit",
    "validate_deno_command",
    "validate_deno_config",
    "validate_deno_jscpd",
    "without_child_packages",
]


def deno_manifest(directory: Path) -> Path | None:
    return next(
        (path for name in DENO_MANIFESTS if (path := directory / name).is_file()),
        None,
    )


def read_deno_config(path: Path) -> dict[str, object]:
    return jsonc_config(path.name, path.read_text())


def _normalize_member(value: str) -> str:
    return value.removeprefix("./").rstrip("/")


def _segment_glob_regex(pattern: str) -> re.Pattern[str]:
    """Glob with Deno/POSIX path-segment semantics: `*` stays within one segment; `**` crosses `/`."""
    clean = pattern.removeprefix("./")
    out, index = "", 0
    while index < len(clean):
        if clean.startswith("**/", index):
            out += "(?:.*/)?"
            index += 3
        elif clean.startswith("**", index):
            out += ".*"
            index += 2
        elif clean[index] == "*":
            out += "[^/]*"
            index += 1
        elif clean[index] == "?":
            out += "[^/]"
            index += 1
        elif clean[index] == "[" and (close := clean.find("]", index + 1)) > index:
            body = clean[index + 1 : close]
            out += f"[{'^' + body[1:] if body.startswith('!') else body}]"
            index = close + 1
        else:
            out += re.escape(clean[index])
            index += 1
    return re.compile(out)


def deno_workspace_matches(relative: str, members: list[str]) -> bool:
    """Match workspace patterns sequentially in Deno's declaration order (last match wins)."""
    clean = relative.removeprefix("./").rstrip("/")
    matched = False
    for raw in members:
        neg = raw.startswith("!")
        pattern = _normalize_member(raw[1:] if neg else raw)
        if pattern and _segment_glob_regex(pattern).fullmatch(clean):
            matched = not neg
    return matched


def deno_workspace_members(directory: Path) -> list[str]:
    manifest = deno_manifest(directory)
    if manifest is None:
        return []
    raw = read_deno_config(manifest).get("workspace")
    entries = raw.get("members") if isinstance(raw, dict) else raw
    if not isinstance(entries, list):
        return []
    return [
        normalized
        for item in entries
        if isinstance(item, str) and (normalized := _normalize_member(item))
    ]


def _workspace_member_manifests(directory: Path) -> list[Path]:
    members = deno_workspace_members(directory)
    if not members:
        return []
    found: list[Path] = []
    seen: set[Path] = set()
    for pattern in members:
        if pattern.startswith("!"):
            continue
        for candidate in sorted(directory.glob(pattern)):
            if not candidate.is_dir():
                continue
            relative = candidate.relative_to(directory).as_posix()
            if not deno_workspace_matches(relative, members):
                continue
            manifest = deno_manifest(candidate)
            if manifest is not None and manifest.resolve() not in seen:
                seen.add(manifest.resolve())
                found.append(manifest)
    return found


def filter_deno_manifests(
    manifests: list[Path], root: Path | None = None
) -> list[Path]:
    """Keep owning Deno roots; skip folders with package.json or owned by a parent Deno workspace."""
    js_dirs = {path.parent for path in manifests if path.name == "package.json"}
    deno_by_dir: dict[Path, Path] = {}
    for path in manifests:
        if (
            path.name in DENO_MANIFESTS
            and path.parent not in js_dirs
            and (path.parent not in deno_by_dir or path.name == "deno.json")
        ):
            deno_by_dir[path.parent] = path
    owned: set[Path] = set()
    for owner_dir, owner_manifest in deno_by_dir.items():
        if (
            root is not None
            and nonproduction_source(owner_manifest.relative_to(root))
            and not (owner_dir / "deno.lock").exists()
        ):
            continue
        members = deno_workspace_members(owner_dir)
        if not members:
            continue
        for candidate_dir in deno_by_dir:
            if candidate_dir != owner_dir and candidate_dir.is_relative_to(owner_dir):
                relative = candidate_dir.relative_to(owner_dir).as_posix()
                if deno_workspace_matches(relative, members):
                    owned.add(candidate_dir)
    kept_deno = {path for folder, path in deno_by_dir.items() if folder not in owned}
    return [
        path
        for path in manifests
        if path.name not in DENO_MANIFESTS or path in kept_deno
    ]


def _is_external_specifier(value: object) -> bool:
    return isinstance(value, str) and value.startswith(EXTERNAL_PREFIXES)


def _manifest_declares_deps(config: dict[str, object]) -> bool:
    imports = config.get("imports")
    if isinstance(imports, dict) and any(
        _is_external_specifier(val) for val in imports.values()
    ):
        return True
    scopes = config.get("scopes")
    if isinstance(scopes, dict):
        for scope in scopes.values():
            if isinstance(scope, dict) and any(
                _is_external_specifier(val) for val in scope.values()
            ):
                return True
    return False


def inline_external_files(directory: Path) -> list[str]:
    found: list[str] = []
    for rel in sorted(tracked(directory, DENO_SUFFIXES)):
        path = directory / rel
        cleaned = code_without_comments(path.read_text(errors="replace"), path.suffix)
        if INLINE_EXTERNAL_SPECIFIER.search(cleaned):
            found.append(rel)
    return found


def has_deno_dependencies(directory: Path) -> bool:
    manifest = deno_manifest(directory)
    if manifest is None:
        return False
    if _manifest_declares_deps(read_deno_config(manifest)):
        return True
    for child in _workspace_member_manifests(directory):
        if _manifest_declares_deps(read_deno_config(child)):
            return True
    return bool(inline_external_files(directory))


def deno_workspace_root(directory: Path, root: Path | None = None) -> Path:
    """Return the owning ancestor Deno workspace root if directory is a declared member, else directory."""
    resolved = directory.resolve()
    bound = root.resolve() if root is not None else None
    for ancestor in resolved.parents:
        if bound is not None and not ancestor.is_relative_to(bound):
            break
        if deno_manifest(ancestor) is not None and (
            members := deno_workspace_members(ancestor)
        ):
            relative = resolved.relative_to(ancestor).as_posix()
            if deno_workspace_matches(relative, members):
                return ancestor
        if bound is None and (ancestor / ".git").exists():
            break
    return directory


def deno_dependency(directory: Path) -> tuple[str, list[str], str]:
    lockfile = "deno.lock"
    lock_dir = deno_workspace_root(directory)
    if has_deno_dependencies(directory) and not (lock_dir / lockfile).exists():
        inline = inline_external_files(directory)
        entry_hint = " --entrypoint " + " ".join(inline[:3]) if inline else ""
        raise missing_lock_error(
            lock_dir,
            lockfile,
            f"{directory}: deno.lock is required; run `deno install --lockfile-only{entry_hint}` and commit deno.lock",
        )
    return "deno", ["deno", "install", "--frozen"], lockfile


def nested_deno_children(
    root: Path, directory: Path, package: Group, packages: list[Group]
) -> list[str]:
    return sorted(
        (root / other["path"]).resolve().relative_to(directory.resolve()).as_posix()
        for other in packages
        if other.get("language") == "deno"
        and other["path"] != package["path"]
        and (root / other["path"]).resolve().is_relative_to(directory.resolve())
    )


def deno_adapt_workspace(
    root: Path, directory: Path, package: Group, lock_name: str
) -> Path:
    """Resolve the effective deno.lock path and ensure workspace members run `deno outdated -r`."""
    ws_root = deno_workspace_root(directory, root)
    if deno_workspace_members(directory) or ws_root != directory.resolve():
        for gate in package["checks"]:
            command = gate["command"]
            if (
                gate.get("role") == "freshness"
                and command
                and command[0] == "deno"
                and "-r" not in command
                and "--recursive" not in command
            ):
                command.append("-r")
    return ws_root / lock_name


def without_child_packages(
    root: Path,
    directory: Path,
    group: Group,
    groups: list[Group],
    files: set[Path],
    *,
    include_tests: bool = False,
) -> set[Path]:
    result = files
    if group.get("language") == "deno" and not include_tests:
        base = directory.resolve()
        result = {
            path for path in result if not is_deno_test_file(path.relative_to(base))
        }
    if not groups:
        return result
    from dependency_graph import SOURCE_SUFFIXES

    base = directory.resolve()
    children = [
        (
            (root / other["path"]).resolve(),
            SOURCE_SUFFIXES.get(other.get("language", ""), frozenset()),
        )
        for other in groups
        if other["path"] != group["path"]
        and (root / other["path"]).resolve().is_relative_to(base)
    ]
    if not children:
        return result
    return {
        path
        for path in result
        if not any(
            path.is_relative_to(child_dir) and path.suffix in child_suffixes
            for child_dir, child_suffixes in children
        )
    }


def configure_deno(
    root: Path,
    directory: Path,
    package: Group,
    packages: list[Group],
    changes: dict[str, str],
) -> None:
    """Wire untrusted-input.d.ts, checkJs, root scaffold/fmt excludes and parent Fallow ignores for Deno."""
    from untrusted_input import fallow_ignores_pattern

    manifest = deno_manifest(directory)
    if manifest is not None:
        _configure_deno_manifest(root, directory, manifest, changes)
        for member_manifest in _workspace_member_manifests(directory):
            _configure_deno_manifest(
                root, member_manifest.parent, member_manifest, changes
            )
    relative = PurePosixPath(package["path"]).as_posix()
    if relative == ".":
        return
    for parent in packages:
        parent_dir = (root / parent["path"]).resolve()
        if parent.get(
            "language"
        ) == "javascript" and directory.resolve().is_relative_to(parent_dir):
            subpath = directory.resolve().relative_to(parent_dir).as_posix()
            fallow_ignores_pattern(root, parent_dir, f"{subpath}/**", changes)


def _missing_root_fmt_excludes(
    config: dict[str, object], at_root: bool
) -> tuple[dict[str, object], list[str], list[str]]:
    fmt = config.get("fmt")
    fmt_dict = dict(fmt) if isinstance(fmt, dict) else {}
    raw_fmt_exc = fmt_dict.get("exclude")
    fmt_excludes = list(raw_fmt_exc) if isinstance(raw_fmt_exc, list) else []
    missing = (
        [item for item in ROOT_FMT_EXCLUDES if item not in fmt_excludes]
        if at_root
        else []
    )
    return fmt_dict, fmt_excludes, missing


def _deno_manifest_edits(
    root: Path, directory: Path, config: dict[str, object]
) -> tuple[
    dict[str, object],
    list[object],
    bool,
    bool,
    list[str],
    dict[str, object],
    list[str],
    list[str],
]:
    options = config.get("compilerOptions")
    options_dict: dict[str, object] = (
        {str(key): value for key, value in options.items()}
        if isinstance(options, dict)
        else {}
    )
    raw_types = options_dict.get("types")
    types: list[object] = list(raw_types) if isinstance(raw_types, list) else []
    target = (root / DECLARATIONS).resolve()
    needs_types = not has_untrusted_types_entry(types, target, directory)
    needs_check_js = (
        has_deno_js_sources(directory) and options_dict.get("checkJs") is not True
    )
    at_root = directory.resolve() == root.resolve()
    raw_excludes = config.get("exclude")
    excludes: list[object] = (
        list(raw_excludes) if isinstance(raw_excludes, list) else []
    )
    missing_excludes = (
        [folder for folder in ROOT_SCAFFOLD_EXCLUDES if folder not in excludes]
        if at_root
        else []
    )
    fmt_dict, fmt_excludes, missing_fmt = _missing_root_fmt_excludes(config, at_root)
    return (
        options_dict,
        types,
        needs_types,
        needs_check_js,
        missing_excludes,
        fmt_dict,
        fmt_excludes,
        missing_fmt,
    )


def _jsonc_manifest_error(
    name: str,
    declarations: str,
    needs_types: bool,
    needs_check_js: bool,
    missing_excludes: list[str],
    missing_fmt: list[str],
) -> str:
    steps = [
        step
        for needed, step in (
            (needs_types, f'add "{declarations}" to compilerOptions.types'),
            (needs_check_js, "set compilerOptions.checkJs to true"),
            (bool(missing_excludes), f"add {missing_excludes!r} to exclude"),
            (bool(missing_fmt), f"add {missing_fmt!r} to fmt.exclude"),
        )
        if needed
    ]
    return f"{name}: {'; '.join(steps)}, then rerun setup"


def _configure_deno_manifest(
    root: Path, directory: Path, manifest: Path, changes: dict[str, str]
) -> None:
    name = manifest.relative_to(root).as_posix()
    text = changes.get(name) or manifest.read_text()
    config = jsonc_config(name, text)
    target = (root / DECLARATIONS).resolve()
    declarations = deno_relative_specifier(target, directory)
    (
        options_dict,
        types,
        needs_types,
        needs_check_js,
        missing_excludes,
        fmt_dict,
        fmt_excludes,
        missing_fmt,
    ) = _deno_manifest_edits(root, directory, config)
    if not (needs_types or needs_check_js or missing_excludes or missing_fmt):
        return
    try:
        plain = json.loads(text)
    except json.JSONDecodeError as error:
        raise ValueError(
            _jsonc_manifest_error(
                name,
                declarations,
                needs_types,
                needs_check_js,
                missing_excludes,
                missing_fmt,
            )
        ) from error
    if needs_types:
        cleaned = [
            item
            for item in types
            if not (isinstance(item, str) and (directory / item).resolve() == target)
        ]
        options_dict["types"] = [*cleaned, declarations]
    if needs_check_js:
        options_dict["checkJs"] = True
    if needs_types or needs_check_js:
        plain["compilerOptions"] = options_dict
    if missing_excludes:
        raw_excludes = config.get("exclude")
        excludes = list(raw_excludes) if isinstance(raw_excludes, list) else []
        plain["exclude"] = [*excludes, *missing_excludes]
    if missing_fmt:
        fmt_dict["exclude"] = [*fmt_excludes, *missing_fmt]
        plain["fmt"] = fmt_dict
    changes[name] = json_file(root, plain)


def _collect_import_aliases(manifest: Path, aliases: dict[str, list[str]]) -> None:
    try:
        imports = read_deno_config(manifest).get("imports")
    except (OSError, ValueError):
        return
    if not isinstance(imports, dict):
        return
    for key, value in imports.items():
        if (
            isinstance(key, str)
            and isinstance(value, str)
            and (match := SPEC_PACKAGE.match(value))
        ):
            canonical = f"{match['scheme']}:{match['pkg']}"
            aliases.setdefault(canonical, []).append(key.rstrip("/"))


def deno_update_filters(directory: Path, specs: list[str]) -> list[str]:
    """Map registry specifiers to declared import-map alias keys; return [] if any cannot be mapped."""
    manifest = deno_manifest(directory)
    if manifest is None:
        return []
    aliases: dict[str, list[str]] = {}
    for current in [manifest, *_workspace_member_manifests(directory)]:
        _collect_import_aliases(current, aliases)
    chosen: list[str] = []
    for spec in specs:
        keys = aliases.get(spec)
        if not keys:
            return []
        chosen.extend(alias for alias in keys if alias not in chosen)
    return chosen


def validate_deno_audit(path: Path) -> None:
    text = path.read_text()
    if (
        "No known vulnerabilities found" not in text
        or "Found " in text
        or "Severity:" in text
    ):
        raise ValueError(
            "Deno audit reported vulnerabilities or an incomplete scan; inspect the audit output"
        )


def deno_rows(text: str) -> list[tuple[str, str, str]]:
    stripped = text.strip()
    if not stripped:
        return []
    rows = [
        (match["pkg"], match["current"], match["latest"])
        for line in stripped.splitlines()
        if (match := DENO_OUTDATED_ROW.match(line.strip()))
    ]
    if not rows and "Package" not in stripped:
        raise ValueError("deno outdated printed no recognizable report")
    return rows


def _lock_specifiers(directory: Path) -> dict[str, str]:
    lock_path = deno_workspace_root(directory) / "deno.lock"
    if not lock_path.is_file():
        return {}
    try:
        parsed = json.loads(lock_path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}
    specs = parsed.get("specifiers") if isinstance(parsed, dict) else None
    if not isinstance(specs, dict):
        return {}
    return {
        key: val
        for key, val in specs.items()
        if isinstance(key, str) and isinstance(val, str)
    }


def _resolve_inline_version(
    raw_spec: str, canonical: str, declared: str | None, locked: dict[str, str]
) -> str | None:
    base_spec = f"{canonical}@{declared}" if declared else canonical
    raw_locked = locked.get(raw_spec) or locked.get(base_spec)
    if raw_locked:
        return raw_locked.split("_", 1)[0].strip()
    if declared:
        return declared.lstrip("^~>=<").strip() or None
    return None


def deno_inline_specs(directory: Path) -> list[tuple[str, str]]:
    """Return all distinct (canonical npm/jsr package, current version) pairs for inline source imports."""
    locked = _lock_specifiers(directory)
    seen: list[tuple[str, str]] = []
    seen_set: set[tuple[str, str]] = set()
    for rel in inline_external_files(directory):
        path = directory / rel
        cleaned = code_without_comments(path.read_text(errors="replace"), path.suffix)
        for match in INLINE_REGISTRY_SPEC.finditer(cleaned):
            raw_spec = next((group for group in match.groups() if group), "")
            parsed = SPEC_VERSION.match(raw_spec)
            if not parsed:
                continue
            canonical = f"{parsed['scheme']}:{parsed['pkg']}"
            version = _resolve_inline_version(
                raw_spec, canonical, parsed.group("ver"), locked
            )
            if version and (canonical, version) not in seen_set:
                seen_set.add((canonical, version))
                seen.append((canonical, version))
    return seen


def deno_eligible(
    spec: str, fetch: Fetch, cutoff: datetime, ceiling: str | None
) -> str | None:
    from freshness import newer, newest, released_before

    if spec.startswith("jsr:"):
        name = spec.removeprefix("jsr:")
        package = fetch(f"https://jsr.io/{name}/meta.json")
        if not isinstance(package, dict) or not isinstance(
            package.get("versions"), dict
        ):
            raise TypeError(f"JSR returned an unreadable record for {name}")
        return newest(
            [
                version
                for version, meta in package["versions"].items()
                if isinstance(meta, dict)
                and not meta.get("yanked")
                and released_before(meta.get("createdAt"), cutoff)
                and (ceiling is None or not newer(version, ceiling))
            ]
        )
    if spec.startswith("npm:"):
        name = spec.removeprefix("npm:")
        package = fetch(
            f"https://registry.npmjs.org/{urllib.parse.quote(name, safe='@')}"
        )
        if not isinstance(package, dict) or not isinstance(package.get("time"), dict):
            raise TypeError(f"npm returned an unreadable record for {name}")
        versions = package.get("versions")
        known = set(versions) if isinstance(versions, dict) else set(package["time"])
        return newest(
            [
                version
                for version, stamp in package["time"].items()
                if version in known
                and released_before(stamp, cutoff)
                and (ceiling is None or not newer(version, ceiling))
            ]
        )
    return None


def deno_stale(
    text: str,
    fetch: Fetch,
    cutoff: datetime,
    directory: Path | None = None,
) -> list[tuple[str, str, str]]:
    from freshness import behind

    rows = deno_rows(text)
    ceilings: dict[str, str | None] = {spec: latest for spec, _, latest in rows}
    pairs = [(spec, current) for spec, current, _ in rows]
    seen_pairs = set(pairs)
    if directory is not None:
        for spec, current in deno_inline_specs(directory):
            if (spec, current) not in seen_pairs:
                seen_pairs.add((spec, current))
                ceilings.setdefault(spec, None)
                pairs.append((spec, current))
    cache: dict[str, str | None] = {}

    def lookup(spec: str) -> str | None:
        if spec not in cache:
            cache[spec] = deno_eligible(spec, fetch, cutoff, ceilings[spec])
        return cache[spec]

    return behind(pairs, lookup)


def _in_deno_tree(path: Path, root: Path) -> bool:
    bound = root.resolve()
    current = path.parent.resolve()
    while current.is_relative_to(bound):
        if deno_manifest(current) is not None:
            return True
        if current == bound:
            break
        current = current.parent
    return False


def _mask_non_key_literals(text: str, suffix: str) -> str:
    from source_scan import scanned_spans

    out = list(text)
    length = len(text)
    for is_comment, start, end, _ in scanned_spans(text, suffix):
        if not is_comment:
            cursor = end
            while cursor < length and text[cursor] in " \t\r\n":
                cursor += 1
            if cursor < length and text[cursor] == ":":
                continue
        for pos in range(start, end):
            if out[pos] != "\n":
                out[pos] = " "
    return "".join(out)


def deno_test_switch_offs(
    root: Path, name: str, added: list[tuple[int, str]], verb: str
) -> list[str]:
    """Catch skip/ignore/only options in Deno test files (including bare test.ts, quoted keys, and multiline skips)."""
    from plans import _is_test as is_test_path

    suffix = Path(name).suffix
    if suffix not in DENO_SUFFIXES:
        return []
    rel = PurePosixPath(name)
    if not (is_deno_test_file(rel) or is_test_path(rel)):
        return []
    target = root / name
    if not target.is_file():
        return []
    raw = target.read_text(errors="replace")
    if not (_in_deno_tree(target, root) or "Deno.test" in raw):
        return []
    masked = _mask_non_key_literals(raw, suffix)
    added_lines = {number for number, _ in added}
    return [
        f"{name}:{start_line} {verb} {' '.join(match.group(0).split())!r}"
        for match in DENO_TEST_OPT_OFF.finditer(masked)
        for start_line in (masked.count("\n", 0, match.start()) + 1,)
        if any(
            line in added_lines
            for line in range(start_line, start_line + match.group(0).count("\n") + 1)
        )
    ]


JSCPD_SIZE_UNITS: dict[str, int] = {
    "": 1,
    "b": 1,
    "kb": 1024,
    "mb": 1024**2,
    "gb": 1024**3,
    "tb": 1024**4,
}
JSCPD_FORMAT_BY_SUFFIX: dict[str, str] = {
    ".ts": "typescript",
    ".mts": "typescript",
    ".cts": "typescript",
    ".tsx": "tsx",
    ".js": "javascript",
    ".mjs": "javascript",
    ".cjs": "javascript",
    ".jsx": "jsx",
}


def _reject_jscpd_project_config(directory: Path, root: Path | None = None) -> None:
    resolved = directory.resolve()
    bound = root.resolve() if root is not None else None
    for folder in (resolved, *resolved.parents):
        if bound is not None and not folder.is_relative_to(bound):
            break
        if (folder / ".jscpd.json").exists():
            raise ValueError(
                f"HE-NO-SWITCH-OFF: {folder / '.jscpd.json'} overrides Deno jscpd scope; "
                "remove .jscpd.json so hard-eng.gates.json controls duplicates scanning"
            )
        pkg = folder / "package.json"
        if pkg.is_file():
            try:
                parsed = json.loads(pkg.read_text(encoding="utf-8"))
            except (OSError, ValueError):
                parsed = None
            if isinstance(parsed, dict) and parsed.get("jscpd"):
                raise ValueError(
                    f"HE-NO-SWITCH-OFF: {pkg} configures jscpd; remove its 'jscpd' key "
                    "so hard-eng.gates.json controls duplicates scanning"
                )
        if bound is None and (folder / ".git").exists():
            break


def _split_jscpd_flag(command: list[str], index: int) -> tuple[str, str, int]:
    arg = command[index]
    if arg.startswith(("-i=", "-o=")):
        return arg[:2], arg[3:], index + 1
    if arg.startswith(("-i", "-o")) and len(arg) > 2:
        return arg[:2], arg[2:], index + 1
    flag, has_eq, value = arg.partition("=")
    if has_eq:
        return flag, value, index + 1
    if flag in JSCPD_VALUE_FLAGS:
        if index + 1 >= len(command):
            raise ValueError(f"HE-NO-SWITCH-OFF: jscpd {flag} requires a value")
        return flag, command[index + 1], index + 2
    return flag, "", index + 1


def _parse_jscpd_bytes(raw: str) -> int | None:
    match = re.fullmatch(r"\s*(\d+(?:\.\d+)?)\s*([a-zA-Z]*)\s*", raw)
    if not match:
        return None
    factor = JSCPD_SIZE_UNITS.get(match[2].lower())
    return None if factor is None else int(float(match[1]) * factor)


def _expand_braces(pattern: str) -> list[str]:
    start = pattern.find("{")
    if start < 0:
        return [pattern]
    end = pattern.find("}", start)
    if end < 0:
        return [pattern]
    prefix, suffix = pattern[:start], pattern[end + 1 :]
    out: list[str] = []
    for option in pattern[start + 1 : end].split(","):
        out.extend(_expand_braces(f"{prefix}{option}{suffix}"))
    return out


def _jscpd_ignore_matches(pattern: str, rel: str) -> bool:
    for expanded in _expand_braces(pattern):
        target = expanded + "**" if expanded.endswith("/") else expanded
        if "/" not in target:
            target = f"**/{target}"
        if _segment_glob_regex(target).fullmatch(rel) is not None:
            return True
    return False


def _split_ignore_patterns(raw: str) -> list[str]:
    parts: list[str] = []
    start, depth = 0, 0
    for idx, ch in enumerate(raw):
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth = max(0, depth - 1)
        elif ch == "," and depth == 0:
            if piece := raw[start:idx].strip():
                parts.append(piece)
            start = idx + 1
    if tail := raw[start:].strip():
        parts.append(tail)
    return parts


def _validate_jscpd_flag_value(
    flag: str, value: str, ignores: list[str], formats: set[str]
) -> None:
    if flag in {"--ignore", "-i"}:
        ignores.extend(_split_ignore_patterns(value))
    elif flag == "--threshold" and value != "0":
        raise ValueError(
            f"HE-NO-SWITCH-OFF: Deno jscpd --threshold must be 0, not {value!r}"
        )
    elif flag == "--max-size":
        size = _parse_jscpd_bytes(value)
        if size is None or size < 100 * 1024 * 1024:
            raise ValueError(
                f"HE-NO-SWITCH-OFF: Deno jscpd --max-size must be at least 100mb (b/kb/mb/gb/tb), not {value!r}"
            )
    elif flag == "--max-lines":
        if not value.isdigit() or int(value) < 1_000_000:
            raise ValueError(
                f"HE-NO-SWITCH-OFF: Deno jscpd --max-lines must be at least 1000000, not {value!r}"
            )
    elif flag == "--format":
        formats.update(p.strip().lower() for p in value.split(",") if p.strip())


def _parse_deno_jscpd(command: list[str]) -> tuple[list[str], list[str], set[str]]:
    roots: list[str] = []
    ignores: list[str] = []
    formats: set[str] = set()
    index = 1
    while index < len(command):
        arg = command[index]
        if arg == "--":
            raise ValueError("HE-NO-SWITCH-OFF: Deno jscpd gate cannot pass `--`")
        if not arg.startswith("-"):
            roots.append(arg)
            index += 1
            continue
        flag, value, index = _split_jscpd_flag(command, index)
        if flag not in JSCPD_ALLOWED_FLAGS:
            raise ValueError(f"HE-NO-SWITCH-OFF: Deno jscpd gate cannot pass {flag}")
        _validate_jscpd_flag_value(flag, value, ignores, formats)
    return roots, ignores, formats


def validate_deno_jscpd(
    directory: Path, group: Group, command: list[str], prod_files: set[Path]
) -> None:
    """Ensure a Deno jscpd gate has no .jscpd.json override, uses only allowed flags, and checks every prod file."""
    if not command or Path(command[0]).name != "jscpd":
        return
    _reject_jscpd_project_config(directory)
    roots, ignores, formats = _parse_deno_jscpd(command)
    base = directory.resolve()
    resolved_roots = [(base / item).resolve() for item in roots]
    for prod in sorted(prod_files):
        rel = prod.relative_to(base).as_posix()
        if (
            formats
            and (need := JSCPD_FORMAT_BY_SUFFIX.get(prod.suffix))
            and need not in formats
        ):
            raise ValueError(
                f"HE-NO-SWITCH-OFF: jscpd --format omits {need} required for {rel}"
            )
        if not any(
            prod == root or prod.is_relative_to(root) for root in resolved_roots
        ):
            raise ValueError(
                f"HE-NO-SWITCH-OFF: jscpd gate omits production source {rel}; include its source root"
            )
        for pattern in ignores:
            if _jscpd_ignore_matches(pattern, rel):
                raise ValueError(
                    f"HE-NO-SWITCH-OFF: jscpd --ignore {pattern!r} excludes production source {rel}; remove it so jscpd checks every production file"
                )
