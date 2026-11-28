"""Deno switch-off, untrusted-input, flag allowlist, gitignore and jscpd scope guards."""

import os
import posixpath
import re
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
JSCPD_ALLOWED_FLAGS = frozenset(
    {
        "--format",
        "--threshold",
        "--max-size",
        "--max-lines",
        "--ignore",
        "-i",
        "--reporters",
        "--output",
        "-o",
        "--silent",
        "-s",
    }
)
JSCPD_VALUE_FLAGS = frozenset(
    {
        "--format",
        "--threshold",
        "--max-size",
        "--max-lines",
        "--ignore",
        "-i",
        "--reporters",
        "--output",
        "-o",
    }
)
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
    if clean.endswith("/"):
        return _segment_glob_regex(f"{clean}**").fullmatch(candidate) is not None
    regex = _segment_glob_regex(clean)
    if regex.fullmatch(candidate) is not None:
        return True
    has_glob = any(ch in clean for ch in "*?[{")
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
    return [
        f"{name}:1 {field} excludes tracked source {min(dropped)}; remove it so Deno checks every source file"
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
    positive = [raw for raw in patterns if not raw.startswith("!")]
    negated = [raw[1:] for raw in patterns if raw.startswith("!")]
    included = {
        item
        for item in owned
        if any(_pattern_matches(raw, item, match_ancestors=False) for raw in positive)
        and not any(
            _pattern_matches(raw, item, match_ancestors=True) for raw in negated
        )
    }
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
    from deno_setup import (
        _workspace_member_manifests,
        deno_manifest,
        deno_workspace_root,
    )

    manifest = deno_manifest(directory)
    if manifest is None:
        raise ValueError(f"{directory}: Deno package requires deno.json or deno.jsonc")
    owned = _owned_deno_files(directory, children)
    if ignored := _gitignored_tracked_sources(directory, root, owned):
        raise ValueError(
            f"HE-NO-SWITCH-OFF: tracked Deno source {ignored[0]} is matched by .gitignore, "
            "so deno fmt and deno lint skip it; remove the ignore rule or untrack the file"
        )
    ws_root = deno_workspace_root(directory, root)
    if ws_root != directory and (ws_manifest := deno_manifest(ws_root)) is not None:
        ws_name = ws_manifest.relative_to(root).as_posix()
        ws_cfg = jsonc_config(ws_name, ws_manifest.read_text())
        if lock_hits := _lock_hits(ws_name, ws_cfg):
            raise ValueError("HE-NO-SWITCH-OFF: " + "; ".join(lock_hits))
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
    from deno_setup import deno_workspace_members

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
            and deno_workspace_members(directory)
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
        _parse_deno_jscpd(command)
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


JSCPD_SIZE_UNITS: dict[str, int] = {
    "": 1,
    "b": 1,
    "k": 1000,
    "kb": 1000,
    "kib": 1024,
    "m": 1_000_000,
    "mb": 1_000_000,
    "mib": 1_048_576,
    "g": 1_000_000_000,
    "gb": 1_000_000_000,
    "gib": 1_073_741_824,
}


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
    from deno_setup import _segment_glob_regex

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
        if size is None or size < 100_000_000:
            raise ValueError(
                f"HE-NO-SWITCH-OFF: Deno jscpd --max-size must be at least 100mb, not {value!r}"
            )
    elif flag == "--max-lines":
        if not value.isdigit() or int(value) < 1_000_000:
            raise ValueError(
                f"HE-NO-SWITCH-OFF: Deno jscpd --max-lines must be at least 1000000, not {value!r}"
            )
    elif flag == "--format":
        formats.update(p.strip().lower() for p in value.split(",") if p.strip())


def _parse_deno_jscpd(
    command: list[str],
) -> tuple[list[str], list[str], set[str]]:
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
    """Ensure a Deno jscpd gate uses only allowed flags, scans every owned production file, and excludes none."""
    if not command or Path(command[0]).name != "jscpd":
        return
    roots, ignores, formats = _parse_deno_jscpd(command)
    base = directory.resolve()
    resolved_roots = [(base / item).resolve() for item in roots]
    for prod in sorted(prod_files):
        rel = prod.relative_to(base).as_posix()
        if formats:
            need = "javascript" if prod.suffix in DENO_JS_SUFFIXES else "typescript"
            if need not in formats:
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


def prepare_deno_command(
    directory: Path,
    command: list[str],
    role: str | None,
    group: Group | None = None,
    groups: list[Group] | None = None,
) -> list[str]:
    """Bind Deno install/check/test gates to inline entrypoints and frozen lockfile, and validate Deno jscpd scope."""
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
