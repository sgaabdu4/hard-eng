"""Deno package discovery, strict config enforcement, audit and freshness checks."""

import json
import os
import posixpath
import re
import urllib.parse
from collections.abc import Callable
from datetime import datetime
from pathlib import Path, PurePosixPath

from gate_config import Group, json_file, nonproduction_source
from plans import _is_test as is_test_path
from project_files import missing_lock_error
from scope_check import left_out, tracked
from source_scan import code_without_comments
from untrusted_input import DECLARATIONS, STRICT, jsonc_config

DENO_MANIFESTS = ("deno.json", "deno.jsonc")
DENO_SUFFIXES = (".ts", ".tsx", ".js", ".jsx", ".mts", ".cts", ".mjs", ".cjs")
EXTERNAL_PREFIXES = ("npm:", "jsr:", "http://", "https://")
ROOT_SCAFFOLD_EXCLUDES = (".hooks", ".agents", ".claude")
ROOT_FMT_EXCLUDES = (
    "AGENTS.md",
    "CLAUDE.md",
    "GEMINI.md",
    "AGENTS.override.md",
    "hard-eng.gates.json",
)
ALLOWED_EXCLUDES = frozenset(
    {
        "coverage",
        "coverage/",
        "coverage/**",
        ".hard-eng",
        ".hard-eng/",
        ".hard-eng/**",
        "node_modules",
        "node_modules/",
        "node_modules/**",
    }
)
DENO_GLOBAL_FORBIDDEN_FLAGS = frozenset(
    {
        "-c",
        "--config",
        "--no-config",
        "--lock",
        "--lock-write",
        "--no-lock",
        "--import-map",
        "-h",
        "--help",
        "-V",
        "--version",
    }
)
DENO_FORBIDDEN_FLAGS: dict[str, frozenset[str]] = {
    "lint": frozenset({"--rules-exclude", "--ignore", "--permit-no-files", "--rules"}),
    "fmt": frozenset({"--ignore", "--permit-no-files"}),
    "check": frozenset({"--no-check", "--doc-only"}),
    "audit": frozenset({"--ignore", "--ignore-registry-errors", "--level"}),
    "install": frozenset(),
    "test": frozenset({"--doc-only", "--no-run", "--watch"}),
    "outdated": frozenset(),
}
DENO_SUBCOMMAND_VALUE_FLAGS: dict[str, frozenset[str]] = {
    "lint": frozenset({"--rules-tags", "--rules-include", "--ext", "--log-level"}),
    "fmt": frozenset(
        {"--ext", "--line-width", "--indent-width", "--prose-wrap", "--log-level"}
    ),
    "check": frozenset(
        {"--ext", "--cert", "--log-level", "--conditions", "--node-modules-linker"}
    ),
    "test": frozenset(
        {
            "--junit-path",
            "--reporter",
            "--coverage-threshold",
            "--repeats",
            "--ext",
            "--cert",
            "--log-level",
            "--seed",
            "--preload",
            "--require",
            "--conditions",
            "--node-modules-linker",
            "--location",
        }
    ),
    "install": frozenset(
        {
            "--entrypoint",
            "--cert",
            "--log-level",
            "--conditions",
            "--node-modules-linker",
        }
    ),
    "audit": frozenset({"--log-level"}),
    "outdated": frozenset({"--log-level"}),
}
DENO_OUTDATED_ROW = re.compile(
    r"^│\s*(?P<pkg>(?:jsr|npm):[^│\s]+)\s*│\s*(?P<current>[^│\s]+)\s*│\s*(?P<update>[^│\s]+)\s*│\s*(?P<latest>[^│\s]+)\s*│$"
)
INLINE_EXTERNAL_SPECIFIER = re.compile(
    r"(?:(?:from|import)\s+['\"](?:npm|jsr|https?):[^'\"]+['\"]"
    r"|\bimport\s*\(\s*(?:['\"](?:npm|jsr|https?):[^'\"]+['\"]|`(?:npm|jsr|https?):[^`$]+`)\s*\)"
    r"|\brequire\s*\(\s*['\"](?:npm|jsr):[^'\"]+['\"]\s*\))"
)
SPEC_PACKAGE = re.compile(r"^(?P<scheme>npm|jsr):(?P<pkg>(?:@[^/@]+/)?[^/@]+)")
Fetch = Callable[[str], object]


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
        else:
            out += re.escape(clean[index])
            index += 1
    return re.compile(out)


def deno_workspace_matches(relative: str, members: list[str]) -> bool:
    clean = relative.removeprefix("./").rstrip("/")
    positive = [m for m in members if not m.startswith("!")]
    negative = [m[1:] for m in members if m.startswith("!")]
    return any(_segment_glob_regex(p).fullmatch(clean) for p in positive) and not any(
        _segment_glob_regex(p).fullmatch(clean) for p in negative
    )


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


def deno_dependency(directory: Path) -> tuple[str, list[str], str]:
    lockfile = "deno.lock"
    if has_deno_dependencies(directory) and not (directory / lockfile).exists():
        inline = inline_external_files(directory)
        entry_hint = " --entrypoint " + " ".join(inline[:3]) if inline else ""
        raise missing_lock_error(
            directory,
            lockfile,
            f"{directory}: deno.lock is required; run `deno install --lockfile-only{entry_hint}` and commit deno.lock",
        )
    return "deno", ["deno", "install", "--frozen"], lockfile


def prepare_deno_command(
    directory: Path, command: list[str], role: str | None
) -> list[str]:
    """Bind Deno install/check/test gates to inline entrypoints and frozen lockfile."""
    if not command or Path(command[0]).name != "deno" or len(command) < 2:
        return command
    subcommand = command[1]
    if role == "lockfiles" and subcommand == "install":
        inline = inline_external_files(directory)
        if inline and "--entrypoint" not in command:
            return [*command, *(arg for rel in inline for arg in ("--entrypoint", rel))]
    if (
        subcommand in {"check", "test"}
        and (directory / "deno.lock").is_file()
        and not any(
            arg.split("=", 1)[0] in {"--frozen", "--frozen-lockfile"}
            for arg in command[2:]
        )
    ):
        return [command[0], subcommand, "--frozen", *command[2:]]
    return command


def _normalized_patterns(values: object) -> list[str]:
    if not isinstance(values, list):
        return []
    return [item for item in values if isinstance(item, str) and item.strip()]


def _is_allowed_exclude(pattern: str, field: str, at_root: bool) -> bool:
    clean = pattern.removeprefix("./")
    if clean in ALLOWED_EXCLUDES:
        return True
    if not at_root:
        return False
    scaffold = {
        form
        for folder in ROOT_SCAFFOLD_EXCLUDES
        for form in (folder, f"{folder}/", f"{folder}/**")
    }
    if clean in scaffold:
        return True
    return field == "fmt.exclude" and clean in ROOT_FMT_EXCLUDES


def _normalize_pattern(pattern: str) -> str:
    trailing = pattern.endswith("/")
    norm = posixpath.normpath(pattern)
    if norm == ".":
        return ""
    return f"{norm}/" if trailing else norm


def _pattern_matches(pattern: str, candidate: str) -> bool:
    clean = _normalize_pattern(pattern)
    if not clean:
        return True
    if clean.endswith("/"):
        regex = _segment_glob_regex(f"{clean}**")
        return regex.fullmatch(candidate) is not None
    regex = _segment_glob_regex(clean)
    if regex.fullmatch(candidate) is not None:
        return True
    ancestors = [
        parent.as_posix()
        for parent in PurePosixPath(candidate).parents
        if parent.as_posix() != "."
    ]
    return any(regex.fullmatch(ancestor) is not None for ancestor in ancestors)


def _owned_deno_files(
    directory: Path, children: frozenset[str], *, tests_only: bool = False
) -> list[str]:
    names = tracked(directory, DENO_SUFFIXES)
    if not names:
        return []
    owned = left_out(directory, DENO_SUFFIXES, set(), children)
    if tests_only:
        return [item for item in owned if is_test_path(PurePosixPath(item))]
    return owned


def _exclude_hits(
    root: Path,
    directory: Path,
    name: str,
    field: str,
    patterns: list[str],
    children: frozenset[str],
    *,
    tests_only: bool = False,
) -> list[str]:
    at_root = directory.resolve() == root.resolve()
    custom = [p for p in patterns if not _is_allowed_exclude(p, field, at_root)]
    if not custom:
        return []
    owned = _owned_deno_files(directory, children, tests_only=tests_only)
    if not owned:
        return []
    dropped: set[str] = set()
    for raw in custom:
        if raw.startswith("!"):
            target = raw[1:]
            dropped -= {item for item in dropped if _pattern_matches(target, item)}
        else:
            dropped |= {item for item in owned if _pattern_matches(raw, item)}
    if not dropped:
        return []
    first = min(dropped)
    return [
        f"{name}:1 {field} excludes tracked source {first}; remove it so Deno checks every source file"
    ]


def _include_hits(
    directory: Path,
    name: str,
    field: str,
    patterns: list[str],
    children: frozenset[str],
    *,
    tests_only: bool = False,
) -> list[str]:
    if not patterns:
        return []
    owned = _owned_deno_files(directory, children, tests_only=tests_only)
    if not owned:
        return []
    included: set[str] = set()
    for raw in patterns:
        if raw.startswith("!"):
            target = raw[1:]
            included -= {item for item in included if _pattern_matches(target, item)}
        else:
            included |= {item for item in owned if _pattern_matches(raw, item)}
    omitted = sorted(set(owned) - included)
    if not omitted:
        return []
    return [
        f"{name}:1 {field} omits tracked source {omitted[0]}; remove or widen {field} so Deno checks every source file"
    ]


def _compiler_hits(name: str, config: dict[str, object]) -> list[str]:
    options = config.get("compilerOptions")
    if not isinstance(options, dict):
        return []
    found: list[str] = []
    for key in ("strict", *STRICT):
        if options.get(key) is False:
            found.append(f"{name}:1 sets compilerOptions.{key} to false")
    if options.get("noCheck") is True:
        found.append(f"{name}:1 sets compilerOptions.noCheck to true")
    return found


def _lock_hits(name: str, config: dict[str, object]) -> list[str]:
    lock = config.get("lock")
    if lock is False:
        return [f"{name}:1 disables the lockfile with lock: false"]
    if isinstance(lock, str) and lock.removeprefix("./") != "deno.lock":
        return [f"{name}:1 redirects lock to {lock!r}; use the default deno.lock"]
    if isinstance(lock, dict):
        found: list[str] = []
        if lock.get("frozen") is False:
            found.append(f"{name}:1 sets lock.frozen to false")
        path = lock.get("path")
        if isinstance(path, str) and path.removeprefix("./") != "deno.lock":
            found.append(
                f"{name}:1 redirects lock.path to {path!r}; use the default deno.lock"
            )
        return found
    return []


def _section_scope_hits(
    root: Path,
    directory: Path,
    name: str,
    section: str,
    table: dict[str, object],
    children: frozenset[str],
) -> list[str]:
    tests_only = section == "test"
    found = _exclude_hits(
        root,
        directory,
        name,
        f"{section}.exclude",
        _normalized_patterns(table.get("exclude")),
        children,
        tests_only=tests_only,
    )
    if "include" in table:
        patterns = _normalized_patterns(table.get("include"))
        if patterns:
            found += _include_hits(
                directory,
                name,
                f"{section}.include",
                patterns,
                children,
                tests_only=tests_only,
            )
        elif isinstance(table.get("include"), list):
            owned = _owned_deno_files(directory, children, tests_only=tests_only)
            if owned:
                found.append(
                    f"{name}:1 sets {section}.include to an empty list, omitting {owned[0]}"
                )
    return found


def _lint_hits(
    root: Path,
    directory: Path,
    name: str,
    config: dict[str, object],
    children: frozenset[str],
) -> list[str]:
    lint = config.get("lint")
    if not isinstance(lint, dict):
        return []
    found: list[str] = []
    rules = lint.get("rules")
    if isinstance(rules, dict):
        excluded_rules = rules.get("exclude")
        if isinstance(excluded_rules, list) and excluded_rules:
            found.append(
                f"{name}:1 excludes Deno lint rules {excluded_rules!r}; fix findings instead of turning rules off"
            )
        tags = rules.get("tags")
        if isinstance(tags, list) and "recommended" not in tags:
            found.append(
                f"{name}:1 sets lint.rules.tags without 'recommended', which drops default lint rules"
            )
    found += _section_scope_hits(root, directory, name, "lint", lint, children)
    return found


def deno_settings_switch_offs(
    root: Path, name: str, text: str, children: frozenset[str] = frozenset()
) -> list[str]:
    """HE-NO-SWITCH-OFF checks on deno.json and deno.jsonc."""
    try:
        config = jsonc_config(name, text)
    except (ValueError, TypeError):
        return []
    directory = (root / name).parent
    found = (
        _compiler_hits(name, config)
        + _lint_hits(root, directory, name, config, children)
        + _lock_hits(name, config)
    )
    found += _exclude_hits(
        root,
        directory,
        name,
        "exclude",
        _normalized_patterns(config.get("exclude")),
        children,
    )
    if isinstance(config.get("include"), list):
        found += _include_hits(
            directory,
            name,
            "include",
            _normalized_patterns(config.get("include")),
            children,
        )
    for section in ("fmt", "test"):
        table = config.get(section)
        if isinstance(table, dict):
            found += _section_scope_hits(
                root, directory, name, section, table, children
            )
    return found


def _require_untrusted_types(manifest: Path, root: Path) -> None:
    directory = manifest.parent
    name = manifest.relative_to(root).as_posix()
    config = jsonc_config(name, manifest.read_text())
    options = config.get("compilerOptions")
    listed = options.get("types") if isinstance(options, dict) else None
    types = (
        [item for item in listed if isinstance(item, str)]
        if isinstance(listed, list)
        else []
    )
    target = (root / DECLARATIONS).resolve()
    if not any((directory / item).resolve() == target for item in types):
        entry = Path(os.path.relpath(target, directory)).as_posix()
        raise ValueError(
            f"HE-UNTRUSTED-JSON: {name} omits {DECLARATIONS}; "
            f'add "{entry}" to compilerOptions.types'
        )


def validate_deno_config(
    directory: Path, root: Path, children: frozenset[str] = frozenset()
) -> None:
    """Enforce strict compiler options, untrusted-input declarations and no Deno switch-offs across root and workspace members."""
    manifest = deno_manifest(directory)
    if manifest is None:
        raise ValueError(f"{directory}: Deno package requires deno.json or deno.jsonc")
    manifests = [manifest, *_workspace_member_manifests(directory)]
    for current in manifests:
        name = current.relative_to(root).as_posix()
        member_children = children if current == manifest else frozenset()
        if hits := deno_settings_switch_offs(
            root, name, current.read_text(), member_children
        ):
            raise ValueError("HE-NO-SWITCH-OFF: " + "; ".join(hits))
        _require_untrusted_types(current, root)


def deno_positional_targets(subcommand: str, flags: list[str]) -> list[str]:
    value_flags = DENO_SUBCOMMAND_VALUE_FLAGS.get(subcommand, frozenset())
    targets: list[str] = []
    skip_next = False
    for argument in flags:
        if skip_next:
            skip_next = False
            continue
        if argument == "--":
            break
        if argument.startswith("-"):
            if "=" not in argument and argument in value_flags:
                skip_next = True
            continue
        targets.append(argument)
    return targets


def _is_forbidden_flag(argument: str, forbidden: frozenset[str]) -> bool:
    flag = argument.split("=", 1)[0]
    if flag in forbidden:
        return True
    if argument.startswith("-") and not argument.startswith("--") and len(argument) > 2:
        return argument[:2] in forbidden
    return False


def reject_deno_test_targets(command: list[str], arguments: list[str]) -> None:
    from gate_config import performance_suites

    tail = arguments[2:] if arguments[:2] == ["deno", "test"] else arguments
    for arg in tail:
        if arg.startswith("-c") and not arg.startswith("--"):
            raise ValueError(
                f"Focused test selection is not allowed in the full-suite gate: {arg}"
            )
    if performance_suites(command):
        return
    if targets := deno_positional_targets("test", tail):
        raise ValueError(
            f"Focused test selection is not allowed in the full-suite gate: {targets[0]}"
        )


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


def without_child_packages(
    root: Path, directory: Path, group: Group, groups: list[Group], files: set[Path]
) -> set[Path]:
    if not groups:
        return files
    base = directory.resolve()
    children = [
        (root / other["path"]).resolve()
        for other in groups
        if other["path"] != group["path"]
        and (root / other["path"]).resolve().is_relative_to(base)
    ]
    if not children:
        return files
    return {path for path in files if not any(path.is_relative_to(c) for c in children)}


def validate_deno_command(command: list[str], role: str | None) -> None:
    """Refuse Deno CLI flags or positional targets that narrow scope, swap configs, or bypass frozen installs."""
    if not command or Path(command[0]).name != "deno" or len(command) < 2:
        return
    subcommand = command[1]
    flags = command[2:]
    forbidden = DENO_GLOBAL_FORBIDDEN_FLAGS | DENO_FORBIDDEN_FLAGS.get(
        subcommand, frozenset()
    )
    for argument in flags:
        if _is_forbidden_flag(argument, forbidden):
            raise ValueError(
                f"HE-NO-SWITCH-OFF: `deno {subcommand}` cannot pass {argument.split('=', 1)[0]}"
            )
    if (
        subcommand in {"lint", "fmt", "check"}
        or (subcommand == "test" and role != "performance")
    ) and (targets := deno_positional_targets(subcommand, flags)):
        raise ValueError(
            f"HE-NO-SWITCH-OFF: `deno {subcommand}` cannot restrict targets to {targets[0]!r}; check the whole package"
        )
    if role == "format" and subcommand == "fmt" and "--check" not in flags:
        raise ValueError("deno format gate must pass --check")
    if role == "lockfiles" and subcommand == "install":
        frozen = {
            arg
            for arg in flags
            if arg.split("=", 1)[0] in {"--frozen", "--frozen-lockfile"}
        }
        if not frozen or any(arg.endswith("=false") for arg in frozen):
            raise ValueError("deno lockfiles gate must pass --frozen")


def configure_deno(
    root: Path,
    directory: Path,
    package: Group,
    packages: list[Group],
    changes: dict[str, str],
) -> None:
    """Wire untrusted-input.d.ts, root scaffold/fmt excludes and parent Fallow ignores for Deno."""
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


def _configure_deno_manifest(
    root: Path, directory: Path, manifest: Path, changes: dict[str, str]
) -> None:
    name = manifest.relative_to(root).as_posix()
    text = changes.get(name) or manifest.read_text()
    config = jsonc_config(name, text)
    declarations = Path(os.path.relpath(root / DECLARATIONS, directory)).as_posix()
    options = config.get("compilerOptions")
    options_dict = dict(options) if isinstance(options, dict) else {}
    raw_types = options_dict.get("types")
    types = list(raw_types) if isinstance(raw_types, list) else []
    target = (root / DECLARATIONS).resolve()
    needs_types = not any(
        isinstance(item, str) and (directory / item).resolve() == target
        for item in types
    )
    at_root = directory.resolve() == root.resolve()
    raw_excludes = config.get("exclude")
    excludes = list(raw_excludes) if isinstance(raw_excludes, list) else []
    missing_excludes = (
        [folder for folder in ROOT_SCAFFOLD_EXCLUDES if folder not in excludes]
        if at_root
        else []
    )
    fmt_dict, fmt_excludes, missing_fmt = _missing_root_fmt_excludes(config, at_root)
    if not needs_types and not missing_excludes and not missing_fmt:
        return
    try:
        plain = json.loads(text)
    except json.JSONDecodeError as error:
        steps: list[str] = []
        if needs_types:
            steps.append(f'add "{declarations}" to compilerOptions.types')
        if missing_excludes:
            steps.append(f"add {missing_excludes!r} to exclude")
        if missing_fmt:
            steps.append(f"add {missing_fmt!r} to fmt.exclude")
        raise ValueError(f"{name}: {'; '.join(steps)}, then rerun setup") from error
    if needs_types:
        options_dict["types"] = [*types, declarations]
        plain["compilerOptions"] = options_dict
    if missing_excludes:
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


def deno_eligible(
    spec: str, fetch: Fetch, cutoff: datetime, ceiling: str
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
                and not newer(version, ceiling)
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
                and not newer(version, ceiling)
            ]
        )
    return None


def deno_stale(text: str, fetch: Fetch, cutoff: datetime) -> list[tuple[str, str, str]]:
    from freshness import behind

    rows = deno_rows(text)
    ceilings = {spec: latest for spec, _, latest in rows}
    return behind(
        [(spec, current) for spec, current, _ in rows],
        lambda spec: deno_eligible(spec, fetch, cutoff, ceilings[spec]),
    )
