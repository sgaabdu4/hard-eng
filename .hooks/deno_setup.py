"""Deno package discovery, strict config enforcement, audit and freshness checks."""

import json
import os
import re
import urllib.parse
from collections.abc import Callable
from datetime import datetime
from pathlib import Path, PurePosixPath

from gate_config import Group, json_file
from project_files import missing_lock_error, workspace_matches
from scope_check import glob_regex, left_out, tracked
from untrusted_input import DECLARATIONS, STRICT, jsonc_config

DENO_MANIFESTS = ("deno.json", "deno.jsonc")
DENO_SUFFIXES = (".ts", ".tsx", ".js", ".jsx", ".mts", ".cts", ".mjs", ".cjs")
ROOT_SCAFFOLD_EXCLUDES = (".hooks", ".agents", ".claude")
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
DENO_FORBIDDEN_FLAGS: dict[str, frozenset[str]] = {
    "lint": frozenset(
        {"--rules-exclude", "--ignore", "--no-config", "--permit-no-files"}
    ),
    "fmt": frozenset({"--ignore", "--no-config", "--permit-no-files"}),
    "check": frozenset({"--no-check", "--no-config", "--no-lock"}),
    "audit": frozenset(
        {"--ignore", "--ignore-registry-errors", "--no-lock", "--level"}
    ),
    "install": frozenset({"--no-lock"}),
}
DENO_OUTDATED_ROW = re.compile(
    r"^│\s*(?P<pkg>(?:jsr|npm):[^│\s]+)\s*│\s*(?P<current>[^│\s]+)\s*│\s*(?P<update>[^│\s]+)\s*│\s*(?P<latest>[^│\s]+)\s*│$"
)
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


def filter_deno_manifests(manifests: list[Path]) -> list[Path]:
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
    for owner_dir in deno_by_dir:
        members = deno_workspace_members(owner_dir)
        if not members:
            continue
        for candidate_dir in deno_by_dir:
            if candidate_dir != owner_dir and candidate_dir.is_relative_to(owner_dir):
                relative = candidate_dir.relative_to(owner_dir).as_posix()
                if workspace_matches(relative, members):
                    owned.add(candidate_dir)
    kept_deno = {path for folder, path in deno_by_dir.items() if folder not in owned}
    return [
        path
        for path in manifests
        if path.name not in DENO_MANIFESTS or path in kept_deno
    ]


def has_deno_dependencies(directory: Path) -> bool:
    manifest = deno_manifest(directory)
    if manifest is None:
        return False
    config = read_deno_config(manifest)
    imports = config.get("imports")
    if isinstance(imports, dict) and imports:
        return True
    for member in deno_workspace_members(directory):
        for candidate in directory.glob(member):
            child = deno_manifest(candidate) if candidate.is_dir() else None
            if child is not None:
                child_imports = read_deno_config(child).get("imports")
                if isinstance(child_imports, dict) and child_imports:
                    return True
    return False


def deno_dependency(directory: Path) -> tuple[str, list[str], str]:
    lockfile = "deno.lock"
    if has_deno_dependencies(directory) and not (directory / lockfile).exists():
        raise missing_lock_error(
            directory,
            lockfile,
            f"{directory}: deno.lock is required; run `deno install --lockfile-only` and commit deno.lock",
        )
    return "deno", ["deno", "install", "--frozen"], lockfile


def _normalized_excludes(values: object) -> list[str]:
    if not isinstance(values, list):
        return []
    return [item for item in values if isinstance(item, str) and item.strip()]


def _is_allowed_exclude(pattern: str, at_root: bool) -> bool:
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
    return clean in scaffold


def _exclude_hits(
    root: Path,
    directory: Path,
    name: str,
    field: str,
    patterns: list[str],
    children: frozenset[str],
) -> list[str]:
    at_root = directory.resolve() == root.resolve()
    custom = [p for p in patterns if not _is_allowed_exclude(p, at_root)]
    if not custom:
        return []
    names = tracked(directory, DENO_SUFFIXES)
    if not names:
        return []
    regexes = [
        glob_regex(
            p.removeprefix("./")
            + ("/**" if not any(c in p for c in "*?") and not p.endswith("/") else "")
        )
        for p in custom
    ]
    matched = {item for item in names if any(r.fullmatch(item) for r in regexes)}
    left = left_out(directory, DENO_SUFFIXES, set(names) - matched, children)
    if not left:
        return []
    return [
        f"{name}:1 {field} excludes tracked source {left[0]}; remove it so Deno checks every source file"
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
    found += _exclude_hits(
        root,
        directory,
        name,
        "lint.exclude",
        _normalized_excludes(lint.get("exclude")),
        children,
    )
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
    found = _compiler_hits(name, config) + _lint_hits(
        root, directory, name, config, children
    )
    found += _exclude_hits(
        root,
        directory,
        name,
        "exclude",
        _normalized_excludes(config.get("exclude")),
        children,
    )
    for section in ("fmt", "test"):
        table = config.get(section)
        if isinstance(table, dict):
            found += _exclude_hits(
                root,
                directory,
                name,
                f"{section}.exclude",
                _normalized_excludes(table.get("exclude")),
                children,
            )
    if config.get("lock") is False and has_deno_dependencies(directory):
        found.append(f"{name}:1 disables the lockfile with lock: false")
    return found


def validate_deno_config(
    directory: Path, root: Path, children: frozenset[str] = frozenset()
) -> None:
    """Enforce strict compiler options, untrusted-input declarations and no Deno switch-offs."""
    manifest = deno_manifest(directory)
    if manifest is None:
        raise ValueError(f"{directory}: Deno package requires deno.json or deno.jsonc")
    name = manifest.relative_to(root).as_posix()
    text = manifest.read_text()
    if hits := deno_settings_switch_offs(root, name, text, children):
        raise ValueError("HE-NO-SWITCH-OFF: " + "; ".join(hits))
    config = jsonc_config(name, text)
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


def validate_deno_command(command: list[str], role: str | None) -> None:
    """Refuse Deno CLI flags that narrow scope, disable rules or bypass frozen installs."""
    if not command or Path(command[0]).name != "deno" or len(command) < 2:
        return
    subcommand = command[1]
    flags = command[2:]
    forbidden = DENO_FORBIDDEN_FLAGS.get(subcommand, frozenset())
    for argument in flags:
        flag = argument.split("=", 1)[0]
        if flag in forbidden:
            raise ValueError(
                f"HE-NO-SWITCH-OFF: `deno {subcommand}` cannot pass {flag}"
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
    """Wire untrusted-input.d.ts, root scaffold excludes and parent Fallow ignores for Deno."""
    from untrusted_input import fallow_ignores_pattern

    manifest = deno_manifest(directory)
    if manifest is not None:
        _configure_deno_manifest(root, directory, manifest, changes)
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
    if not needs_types and not missing_excludes:
        return
    try:
        plain = json.loads(text)
    except json.JSONDecodeError as error:
        steps: list[str] = []
        if needs_types:
            steps.append(f'add "{declarations}" to compilerOptions.types')
        if missing_excludes:
            steps.append(f"add {missing_excludes!r} to exclude")
        raise ValueError(f"{name}: {'; '.join(steps)}, then rerun setup") from error
    if needs_types:
        options_dict["types"] = [*types, declarations]
        plain["compilerOptions"] = options_dict
    if missing_excludes:
        plain["exclude"] = [*excludes, *missing_excludes]
    changes[name] = json_file(root, plain)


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
