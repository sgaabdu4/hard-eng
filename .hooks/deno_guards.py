"""Deno switch-off, untrusted-input, flag allowlist, gitignore and jscpd scope guards."""

import os
import posixpath
import subprocess
from pathlib import Path, PurePosixPath

from gate_config import Group
from scope_check import left_out, tracked
from untrusted_input import DECLARATIONS, STRICT, jsonc_config

DENO_SUFFIXES = (".ts", ".tsx", ".js", ".jsx", ".mts", ".cts", ".mjs", ".cjs")
DENO_JS_SUFFIXES = (".js", ".jsx", ".mjs", ".cjs")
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
MANDATORY_DENO_ROLES = frozenset(
    {
        "lockfiles",
        "format",
        "lint",
        "types",
        "tests",
        "performance",
        "vulnerabilities",
        "freshness",
    }
)
DENO_ROLE_SUBCOMMANDS: dict[str, str] = {
    "lockfiles": "install",
    "format": "fmt",
    "lint": "lint",
    "types": "check",
    "tests": "test",
    "performance": "test",
    "vulnerabilities": "audit",
    "freshness": "outdated",
}
DENO_ALLOWED_FLAGS: dict[str, frozenset[str]] = {
    "install": frozenset(
        {
            "--frozen",
            "--frozen-lockfile",
            "--entrypoint",
            "--allow-scripts",
            "--quiet",
            "-q",
            "--cached-only",
            "--node-modules-dir",
        }
    ),
    "fmt": frozenset(
        {
            "--check",
            "--quiet",
            "-q",
            "--ext",
            "--line-width",
            "--indent-width",
            "--prose-wrap",
            "--use-tabs",
            "--single-quote",
            "--no-semicolons",
        }
    ),
    "lint": frozenset(
        {"--quiet", "-q", "--compact", "--json", "--rules-include", "--rules-tags"}
    ),
    "check": frozenset(
        {
            "--frozen",
            "--frozen-lockfile",
            "--all",
            "--quiet",
            "-q",
            "--doc",
            "--allow-import",
            "--cached-only",
            "--node-modules-dir",
        }
    ),
    "test": frozenset(
        {
            "--frozen",
            "--frozen-lockfile",
            "--clean",
            "--junit-path",
            "--coverage",
            "--coverage-threshold",
            "--reporter",
            "--parallel",
            "--quiet",
            "-q",
            "--doc",
            "--sanitize-ops",
            "--sanitize-resources",
            "--no-prompt",
            "--allow-all",
            "-A",
            "--allow-read",
            "-R",
            "--allow-write",
            "-W",
            "--allow-net",
            "-N",
            "--allow-env",
            "-E",
            "--allow-run",
            "--allow-sys",
            "-S",
            "--allow-ffi",
            "--allow-import",
            "-I",
            "--deny-read",
            "--deny-write",
            "--deny-net",
            "--deny-env",
            "--deny-run",
            "--deny-sys",
            "--deny-ffi",
            "--deny-import",
            "--seed",
            "--shuffle",
            "--trace-leaks",
            "--hide-stacktraces",
            "--cached-only",
            "--node-modules-dir",
            "--env-file",
        }
    ),
    "audit": frozenset({"--ignore-unfixable", "--quiet", "-q", "--socket"}),
    "outdated": frozenset({"--latest", "-r", "--recursive", "--quiet", "-q"}),
}
DENO_SUBCOMMAND_VALUE_FLAGS: dict[str, frozenset[str]] = {
    "lint": frozenset({"--rules-tags", "--rules-include"}),
    "fmt": frozenset({"--ext", "--line-width", "--indent-width", "--prose-wrap"}),
    "check": frozenset(),
    "test": frozenset({"--junit-path", "--reporter", "--coverage-threshold", "--seed"}),
    "install": frozenset({"--entrypoint"}),
    "audit": frozenset(),
    "outdated": frozenset(),
}


def is_deno_test_file(relative: Path | PurePosixPath) -> bool:
    """Deno native test entrypoint discovery: test.<ext>, *_test.<ext>, *.test.<ext>."""
    return relative.suffix in DENO_SUFFIXES and (
        relative.stem == "test" or relative.stem.endswith(("_test", ".test"))
    )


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


def _pattern_matches(
    pattern: str, candidate: str, *, match_ancestors: bool = True
) -> bool:
    from deno_setup import _segment_glob_regex

    clean = _normalize_pattern(pattern)
    if not clean:
        return True
    has_glob = any(ch in clean for ch in "*?[{")
    if clean.endswith("/"):
        if not match_ancestors and has_glob:
            return False
        if not has_glob:
            return candidate.startswith(clean)
        return _segment_glob_regex(f"{clean}**").fullmatch(candidate) is not None
    regex = _segment_glob_regex(clean)
    if regex.fullmatch(candidate) is not None:
        return True
    if not match_ancestors and has_glob:
        return False
    ancestors = [
        parent.as_posix()
        for parent in PurePosixPath(candidate).parents
        if parent.as_posix() != "."
    ]
    return any(regex.fullmatch(ancestor) is not None for ancestor in ancestors)


def _owned_deno_files(
    directory: Path, children: frozenset[str], *, tests_only: bool = False
) -> list[str]:
    if not tracked(directory, DENO_SUFFIXES):
        return []
    owned = [
        item
        for item in left_out(directory, DENO_SUFFIXES, set(), children)
        if PurePosixPath(item).parts[0] not in ROOT_SCAFFOLD_EXCLUDES
    ]
    if tests_only:
        return [item for item in owned if is_deno_test_file(PurePosixPath(item))]
    return owned


def has_deno_js_sources(
    directory: Path, children: frozenset[str] = frozenset()
) -> bool:
    return any(
        name.endswith(DENO_JS_SUFFIXES)
        for name in _owned_deno_files(directory, children)
    )


def _gitignored_tracked_sources(
    directory: Path, root: Path, owned: list[str]
) -> list[str]:
    if not owned:
        return []
    done = subprocess.run(
        ["git", "check-ignore", "--no-index", "-v", "--stdin", "-z"],
        cwd=directory,
        input="\0".join(owned) + "\0",
        capture_output=True,
        text=True,
        check=False,
    )
    if done.returncode != 0:
        return []
    fields = done.stdout.split("\0")
    root_resolved = root.resolve()
    ignored: list[str] = []
    for idx in range(0, len(fields) - 3, 4):
        source, _, pattern, pathname = fields[idx : idx + 4]
        if not pathname or not source or pattern.startswith("!"):
            continue
        src_path = Path(source)
        resolved = (
            src_path if src_path.is_absolute() else directory / src_path
        ).resolve()
        if resolved.name == ".gitignore" and resolved.is_relative_to(root_resolved):
            ignored.append(pathname)
    return ignored


def _effective_owned(
    directory: Path,
    children: frozenset[str],
    scoped_owned: list[str] | None,
    *,
    tests_only: bool,
) -> list[str]:
    if scoped_owned is None:
        return _owned_deno_files(directory, children, tests_only=tests_only)
    if tests_only:
        return [item for item in scoped_owned if is_deno_test_file(PurePosixPath(item))]
    return scoped_owned


def _is_dir_or_catchall_exclude(pattern: str, item: str) -> bool:
    clean = _normalize_pattern(pattern)
    if clean == "*" or clean.endswith(("/*", "/**")):
        return True
    return any(
        _pattern_matches(pattern, parent.as_posix(), match_ancestors=False)
        for parent in PurePosixPath(item).parents
        if parent.as_posix() != "."
    )


def _apply_exclude_patterns(custom: list[str], owned: list[str]) -> set[str]:
    dir_dropped: set[str] = set()
    file_dropped: set[str] = set()
    for raw in custom:
        if raw.startswith("!"):
            target = raw[1:]
            clean = _normalize_pattern(target)
            if not any(ch in clean for ch in "*?[{"):
                dir_dropped.discard(clean)
                file_dropped.discard(clean)
            else:
                file_dropped -= {
                    item for item in file_dropped if _pattern_matches(target, item)
                }
        else:
            for item in owned:
                if _pattern_matches(raw, item):
                    (
                        dir_dropped
                        if _is_dir_or_catchall_exclude(raw, item)
                        else file_dropped
                    ).add(item)
    return dir_dropped | file_dropped


def _exclude_hits(
    root: Path,
    directory: Path,
    name: str,
    field: str,
    patterns: list[str],
    children: frozenset[str],
    *,
    tests_only: bool = False,
    scoped_owned: list[str] | None = None,
) -> list[str]:
    at_root = directory.resolve() == root.resolve()
    custom = [p for p in patterns if not _is_allowed_exclude(p, field, at_root)]
    if not custom:
        return []
    owned = _effective_owned(directory, children, scoped_owned, tests_only=tests_only)
    if not owned:
        return []
    dropped = _apply_exclude_patterns(custom, owned)
    if not dropped:
        return []
    return [
        f"{name}:1 {field} excludes tracked source {min(dropped)}; remove it so Deno checks every source file"
    ]


def _include_covered(
    owned: list[str], patterns: list[str], *, tests_only: bool
) -> set[str]:
    if not tests_only:
        positive = [raw for raw in patterns if not raw.startswith("!")]
        negated = [raw[1:] for raw in patterns if raw.startswith("!")]
        return {
            item
            for item in owned
            if any(
                _pattern_matches(raw, item, match_ancestors=False) for raw in positive
            )
            and not any(
                _pattern_matches(raw, item, match_ancestors=True) for raw in negated
            )
        }
    owned_set = set(owned)
    included: set[str] = set()
    blocked: set[str] = set()
    for raw in patterns:
        if raw.startswith("!"):
            dropped = {
                item
                for item in owned
                if _pattern_matches(raw[1:], item, match_ancestors=True)
            }
            blocked |= dropped
            included -= dropped
        elif (clean := _normalize_pattern(raw)) in owned_set:
            included.add(clean)
        else:
            included |= {
                item
                for item in owned
                if item not in blocked
                and _pattern_matches(raw, item, match_ancestors=False)
            }
    return included


def _include_hits(
    name: str,
    field: str,
    patterns: list[str],
    owned: list[str],
    *,
    tests_only: bool = False,
) -> list[str]:
    if not patterns or not owned:
        return []
    included = _include_covered(owned, patterns, tests_only=tests_only)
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
    for key in ("strict", "checkJs", *STRICT):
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


def _test_owned_files(
    directory: Path,
    children: frozenset[str],
    scoped_owned: list[str] | None,
    table: dict[str, object],
) -> list[str]:
    from deno_setup import has_deno_test_call

    all_owned = _effective_owned(directory, children, scoped_owned, tests_only=False)
    selected = {item for item in all_owned if is_deno_test_file(PurePosixPath(item))}
    positive = [
        raw
        for raw in _normalized_patterns(table.get("include"))
        if not raw.startswith("!")
    ]
    if not positive:
        return sorted(selected)
    exact = {
        _normalize_pattern(raw)
        for raw in positive
        if not any(ch in raw for ch in "*?[{")
    }
    for item in all_owned:
        if item in selected:
            continue
        if item in exact or (
            any(_pattern_matches(raw, item, match_ancestors=True) for raw in positive)
            and has_deno_test_call(directory / item)
        ):
            selected.add(item)
    return sorted(selected)


def _section_scope_hits(
    root: Path,
    directory: Path,
    name: str,
    section: str,
    table: dict[str, object],
    children: frozenset[str],
    scoped_owned: list[str] | None = None,
    *,
    check_includes: bool = True,
) -> list[str]:
    tests_only = section == "test"
    effective_owned = (
        _test_owned_files(directory, children, scoped_owned, table)
        if tests_only
        else scoped_owned
    )
    found = _exclude_hits(
        root,
        directory,
        name,
        f"{section}.exclude",
        _normalized_patterns(table.get("exclude")),
        children,
        tests_only=False,
        scoped_owned=effective_owned,
    )
    if check_includes and "include" in table:
        owned = (
            effective_owned
            if effective_owned is not None
            else _effective_owned(directory, children, scoped_owned, tests_only=False)
        )
        patterns = _normalized_patterns(table.get("include"))
        if patterns:
            found += _include_hits(
                name, f"{section}.include", patterns, owned, tests_only=tests_only
            )
        elif isinstance(table.get("include"), list) and owned:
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
    scoped_owned: list[str] | None = None,
    *,
    check_includes: bool = True,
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
    found += _section_scope_hits(
        root,
        directory,
        name,
        "lint",
        lint,
        children,
        scoped_owned,
        check_includes=check_includes,
    )
    return found


def deno_settings_switch_offs(
    root: Path,
    name: str,
    text: str,
    children: frozenset[str] = frozenset(),
    scoped_owned: list[str] | None = None,
    *,
    check_includes: bool = True,
) -> list[str]:
    """HE-NO-SWITCH-OFF checks on deno.json and deno.jsonc."""
    try:
        config = jsonc_config(name, text)
    except (ValueError, TypeError):
        return []
    from deno_setup import import_map_remaps_target

    directory = (root / name).parent
    found = (
        _compiler_hits(name, config)
        + _lint_hits(
            root,
            directory,
            name,
            config,
            children,
            scoped_owned,
            check_includes=check_includes,
        )
        + _lock_hits(name, config)
    )
    if remapped := import_map_remaps_target(
        directory, config, root, (root / DECLARATIONS).resolve()
    ):
        found.append(
            f"{name}:1 remaps {DECLARATIONS} via import map key {remapped!r}; remove that mapping so Deno loads the real declarations"
        )
    found += _exclude_hits(
        root,
        directory,
        name,
        "exclude",
        _normalized_patterns(config.get("exclude")),
        children,
        scoped_owned=scoped_owned,
    )
    if check_includes and isinstance(config.get("include"), list):
        owned = _effective_owned(directory, children, scoped_owned, tests_only=False)
        found += _include_hits(
            name, "include", _normalized_patterns(config.get("include")), owned
        )
    for section in ("fmt", "test"):
        table = config.get(section)
        if isinstance(table, dict):
            found += _section_scope_hits(
                root,
                directory,
                name,
                section,
                table,
                children,
                scoped_owned,
                check_includes=check_includes,
            )
    return found


def deno_relative_specifier(target: Path, directory: Path) -> str:
    """Return a ./ or ../ relative path so Deno resolves it as a file specifier, not a bare specifier."""
    rel = Path(os.path.relpath(target, directory)).as_posix()
    return rel if rel.startswith(("./", "../")) else f"./{rel}"


def has_untrusted_types_entry(
    types: list[object], target: Path, directory: Path
) -> bool:
    return any(
        isinstance(item, str)
        and item.startswith(("./", "../"))
        and (directory / item).resolve() == target
        for item in types
    )


def _require_untrusted_types(
    manifest: Path, root: Path, children: frozenset[str] = frozenset()
) -> None:
    from deno_setup import import_map_remaps_target

    directory = manifest.parent
    name = manifest.relative_to(root).as_posix()
    config = jsonc_config(name, manifest.read_text())
    options = config.get("compilerOptions")
    options_dict = options if isinstance(options, dict) else {}
    listed = options_dict.get("types")
    types: list[object] = list(listed) if isinstance(listed, list) else []
    target = (root / DECLARATIONS).resolve()
    if not has_untrusted_types_entry(types, target, directory):
        entry = deno_relative_specifier(target, directory)
        raise ValueError(
            f"HE-UNTRUSTED-JSON: {name} omits {DECLARATIONS}; "
            f'add "{entry}" to compilerOptions.types'
        )
    if remapped := import_map_remaps_target(directory, config, root, target):
        raise ValueError(
            f"HE-UNTRUSTED-JSON: {name} remaps {DECLARATIONS} via import map key {remapped!r}; "
            "remove that mapping so Deno loads the real declarations"
        )
    if (
        has_deno_js_sources(directory, children)
        and options_dict.get("checkJs") is not True
    ):
        raise ValueError(
            f'HE-UNTRUSTED-JSON: {name} owns JavaScript files without compilerOptions.checkJs; set "checkJs": true'
        )


def validate_deno_config(
    directory: Path, root: Path, children: frozenset[str] = frozenset()
) -> None:
    """Enforce strict compiler options, untrusted-input declarations, gitignore coverage, and no Deno switch-offs."""
    from deno_jscpd import reject_jscpd_project_config
    from deno_setup import (
        _workspace_member_manifests,
        deno_manifest,
        deno_workspace_root,
    )

    manifest = deno_manifest(directory)
    if manifest is None:
        raise ValueError(f"{directory}: Deno package requires deno.json or deno.jsonc")
    reject_jscpd_project_config(directory)
    owned = _owned_deno_files(directory, children)
    if ignored := _gitignored_tracked_sources(directory, root, owned):
        raise ValueError(
            f"HE-NO-SWITCH-OFF: tracked Deno source {ignored[0]} is matched by .gitignore, "
            "so deno fmt and deno lint skip it; remove the ignore rule or untrack the file"
        )
    ws_root = deno_workspace_root(directory, root)
    if ws_root != directory and (ws_manifest := deno_manifest(ws_root)) is not None:
        ws_name = ws_manifest.relative_to(root).as_posix()
        rel_member = directory.resolve().relative_to(ws_root.resolve()).as_posix()
        member_owned = [f"{rel_member}/{item}" for item in owned]
        if ws_hits := deno_settings_switch_offs(
            root,
            ws_name,
            ws_manifest.read_text(),
            scoped_owned=member_owned,
            check_includes=False,
        ):
            raise ValueError("HE-NO-SWITCH-OFF: " + "; ".join(ws_hits))
    manifests = [manifest, *_workspace_member_manifests(directory)]
    for current in manifests:
        name = current.relative_to(root).as_posix()
        member_children = children if current == manifest else frozenset()
        if hits := deno_settings_switch_offs(
            root, name, current.read_text(), member_children
        ):
            raise ValueError("HE-NO-SWITCH-OFF: " + "; ".join(hits))
        _require_untrusted_types(current, root, member_children)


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


def _validate_flag_list(subcommand: str, flags: list[str]) -> None:
    allowed = DENO_ALLOWED_FLAGS.get(subcommand)
    if allowed is None:
        return
    value_flags = DENO_SUBCOMMAND_VALUE_FLAGS.get(subcommand, frozenset())
    index = 0
    while index < len(flags):
        argument = flags[index]
        if argument == "--":
            if subcommand != "test":
                raise ValueError(
                    f"HE-NO-SWITCH-OFF: `deno {subcommand}` cannot pass `--`"
                )
            break
        if not argument.startswith("-"):
            index += 1
            continue
        flag, has_eq, value = argument.partition("=")
        if flag not in allowed:
            raise ValueError(
                f"HE-NO-SWITCH-OFF: `deno {subcommand}` cannot pass {flag}"
            )
        if (
            flag in {"--frozen", "--frozen-lockfile"}
            and has_eq
            and value.lower() == "false"
        ):
            raise ValueError(
                f"HE-NO-SWITCH-OFF: `deno {subcommand}` cannot disable frozen lockfile with {argument}"
            )
        if flag == "--rules-tags":
            tag_value = (
                value
                if has_eq
                else (flags[index + 1] if index + 1 < len(flags) else "")
            )
            tags = {tag.strip() for tag in tag_value.split(",") if tag.strip()}
            if "recommended" not in tags:
                raise ValueError(
                    "HE-NO-SWITCH-OFF: `deno lint --rules-tags` must include 'recommended'"
                )
        index += 2 if not has_eq and flag in value_flags else 1


def _deno_entrypoints(flags: list[str]) -> list[str]:
    entries: list[str] = []
    index = 0
    while index < len(flags):
        arg = flags[index]
        if arg == "--":
            break
        if arg == "--entrypoint" and index + 1 < len(flags):
            entries.append(flags[index + 1])
            index += 2
        elif arg.startswith("--entrypoint="):
            entries.append(arg.removeprefix("--entrypoint="))
            index += 1
        else:
            index += 1
    return entries


def _active_deno_flags(flags: list[str]) -> list[str]:
    return flags[: flags.index("--")] if "--" in flags else flags


def reject_deno_test_targets(command: list[str], arguments: list[str]) -> None:
    from gate_config import performance_suites

    tail = arguments[2:] if arguments[:2] == ["deno", "test"] else arguments
    try:
        _validate_flag_list("test", tail)
    except ValueError as error:
        raise ValueError(
            f"Focused test selection is not allowed in the full-suite gate: {error}"
        ) from error
    if performance_suites(command):
        return
    if targets := deno_positional_targets("test", tail):
        raise ValueError(
            f"Focused test selection is not allowed in the full-suite gate: {targets[0]}"
        )


def _validate_deno_install_role(flags: list[str], directory: Path | None) -> None:
    from deno_setup import inline_external_files

    frozen = {
        arg.split("=", 1)[0]
        for arg in flags
        if arg.split("=", 1)[0] in {"--frozen", "--frozen-lockfile"}
    }
    if not frozen:
        raise ValueError("deno lockfiles gate must pass --frozen")
    if directory is None:
        return
    explicit = _deno_entrypoints(flags)
    if not explicit:
        return
    covered = {(directory / item).resolve() for item in explicit}
    missing = [
        rel
        for rel in inline_external_files(directory)
        if (directory / rel).resolve() not in covered
    ]
    if missing:
        raise ValueError(
            f"HE-NO-SWITCH-OFF: `deno install --entrypoint` omits inline dependency file {missing[0]!r}; "
            "omit --entrypoint or include every inline entrypoint"
        )


def _validate_deno_role_requirements(
    subcommand: str, flags: list[str], role: str | None, directory: Path | None
) -> None:
    from deno_setup import deno_workspace_members, deno_workspace_root

    active = _active_deno_flags(flags)
    if role == "format" and subcommand == "fmt" and "--check" not in active:
        raise ValueError("deno format gate must pass --check")
    if role == "lockfiles" and subcommand == "install":
        _validate_deno_install_role(active, directory)
    if role == "freshness" and subcommand == "outdated":
        if "--latest" not in active:
            raise ValueError("deno freshness gate must pass --latest")
        if (
            directory is not None
            and (
                deno_workspace_members(directory)
                or deno_workspace_root(directory) != directory.resolve()
            )
            and not any(flag in {"-r", "--recursive"} for flag in active)
        ):
            raise ValueError(
                "HE-NO-SWITCH-OFF: Deno workspace freshness gate must pass -r or --recursive"
            )


def validate_deno_command(
    command: list[str],
    role: str | None,
    directory: Path | None = None,
    language: str | None = None,
) -> None:
    """Require direct Deno invocation and enforce per-subcommand flag allowlists and whole-package scope."""
    if not command:
        return
    executable = Path(command[0]).name
    if language == "deno" and role == "duplicates" and executable == "jscpd":
        from deno_jscpd import parse_deno_jscpd, reject_jscpd_project_config

        if directory is not None:
            reject_jscpd_project_config(directory)
        parse_deno_jscpd(command)
        return
    if executable != "deno":
        if language == "deno" and role in MANDATORY_DENO_ROLES:
            raise ValueError(
                f"HE-NO-SWITCH-OFF: Deno {role} gate must invoke `deno` directly instead of {command[0]!r}"
            )
        from command_words import direct

        unwrapped = direct(command, directory or Path())
        if unwrapped and Path(unwrapped[0]).name == "deno":
            raise ValueError(
                f"HE-NO-SWITCH-OFF: invoke `deno` directly instead of wrapping it with {command[0]!r}"
            )
        return
    expected_sub = DENO_ROLE_SUBCOMMANDS.get(role or "")
    if expected_sub is not None and (len(command) < 2 or command[1] != expected_sub):
        actual = command[1] if len(command) >= 2 else ""
        raise ValueError(
            f"HE-NO-SWITCH-OFF: Deno {role} gate must run `deno {expected_sub}` directly instead of `deno {actual}`"
        )
    if len(command) < 2:
        return
    subcommand, flags = command[1], command[2:]
    _validate_flag_list(subcommand, flags)
    if (
        subcommand in {"lint", "fmt", "check", "outdated", "audit", "install"}
        or (subcommand == "test" and role != "performance")
    ) and (targets := deno_positional_targets(subcommand, flags)):
        raise ValueError(
            f"HE-NO-SWITCH-OFF: `deno {subcommand}` cannot restrict targets to {targets[0]!r}; check the whole package"
        )
    _validate_deno_role_requirements(subcommand, flags, role, directory)


def prepare_deno_command(
    directory: Path,
    command: list[str],
    role: str | None,
    group: Group | None = None,
    groups: list[Group] | None = None,
) -> list[str]:
    """Bind Deno install/check/test gates to inline entrypoints and frozen lockfile, and validate Deno jscpd scope."""
    from deno_jscpd import validate_deno_jscpd
    from deno_setup import deno_workspace_root, inline_external_files

    if not command:
        return command
    executable = Path(command[0]).name
    if (
        executable == "jscpd"
        and group is not None
        and group.get("language") == "deno"
        and role == "duplicates"
    ):
        from gate_runner import production_files

        validate_deno_jscpd(
            directory, group, command, production_files(directory, group, groups=groups)
        )
        return command
    if executable != "deno" or len(command) < 2:
        return command
    subcommand = command[1]
    if role == "lockfiles" and subcommand == "install":
        explicit = {
            (directory / item).resolve() for item in _deno_entrypoints(command[2:])
        }
        missing = [
            rel
            for rel in inline_external_files(directory)
            if (directory / rel).resolve() not in explicit
        ]
        if missing:
            return [
                *command,
                *(arg for rel in missing for arg in ("--entrypoint", rel)),
            ]
    if (
        subcommand in {"check", "test"}
        and (deno_workspace_root(directory) / "deno.lock").is_file()
        and not any(
            arg.split("=", 1)[0] in {"--frozen", "--frozen-lockfile"}
            for arg in _active_deno_flags(command[2:])
        )
    ):
        return [command[0], subcommand, "--frozen", *command[2:]]
    return command
