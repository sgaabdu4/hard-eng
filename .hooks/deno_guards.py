"""Deno switch-off, untrusted-input, flag allowlist, gitignore and jscpd scope guards."""

import os
import posixpath
import subprocess
from pathlib import Path, PurePosixPath

from gate_config import Group
from scope_check import glob_regex, left_out, tracked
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


def _pattern_matches(pattern: str, candidate: str) -> bool:
    from deno_setup import _segment_glob_regex

    clean = _normalize_pattern(pattern)
    if not clean:
        return True
    if clean.endswith("/"):
        return _segment_glob_regex(f"{clean}**").fullmatch(candidate) is not None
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
    if not tracked(directory, DENO_SUFFIXES):
        return []
    owned = left_out(directory, DENO_SUFFIXES, set(), children)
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


def _gitignored_tracked_sources(directory: Path, owned: list[str]) -> list[str]:
    if not owned:
        return []
    done = subprocess.run(
        ["git", "check-ignore", "--no-index", "--stdin", "-z"],
        cwd=directory,
        input="\0".join(owned) + "\0",
        capture_output=True,
        text=True,
        check=False,
    )
    if done.returncode != 0:
        return []
    return [name for name in done.stdout.split("\0") if name]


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
    from deno_setup import _workspace_member_manifests, deno_manifest

    manifest = deno_manifest(directory)
    if manifest is None:
        raise ValueError(f"{directory}: Deno package requires deno.json or deno.jsonc")
    owned = _owned_deno_files(directory, children)
    if ignored := _gitignored_tracked_sources(directory, owned):
        raise ValueError(
            f"HE-NO-SWITCH-OFF: tracked Deno source {ignored[0]} is matched by .gitignore, "
            "so deno fmt and deno lint skip it; remove the ignore rule or untrack the file"
        )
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


def _validate_deno_role_requirements(
    subcommand: str, flags: list[str], role: str | None, directory: Path | None
) -> None:
    from deno_setup import deno_workspace_members

    if role == "format" and subcommand == "fmt" and "--check" not in flags:
        raise ValueError("deno format gate must pass --check")
    if role == "lockfiles" and subcommand == "install":
        frozen = {
            arg.split("=", 1)[0]
            for arg in flags
            if arg.split("=", 1)[0] in {"--frozen", "--frozen-lockfile"}
        }
        if not frozen:
            raise ValueError("deno lockfiles gate must pass --frozen")
    if role == "freshness" and subcommand == "outdated":
        if "--latest" not in flags:
            raise ValueError("deno freshness gate must pass --latest")
        if (
            directory is not None
            and deno_workspace_members(directory)
            and not any(flag in {"-r", "--recursive"} for flag in flags)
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


def _jscpd_roots_and_ignores(command: list[str]) -> tuple[list[str], list[str]]:
    roots: list[str] = []
    ignores: list[str] = []
    in_flags = False
    index = 1
    while index < len(command):
        arg = command[index]
        if arg in {"--ignore", "-i"} and index + 1 < len(command):
            ignores.extend(
                p.strip() for p in command[index + 1].split(",") if p.strip()
            )
            in_flags = True
            index += 2
        elif arg.startswith("--ignore="):
            ignores.extend(
                p.strip() for p in arg.removeprefix("--ignore=").split(",") if p.strip()
            )
            in_flags = True
            index += 1
        elif arg.startswith("-"):
            in_flags = True
            index += 1
        else:
            if not in_flags:
                roots.append(arg)
            index += 1
    return roots, ignores


def validate_deno_jscpd(
    directory: Path, group: Group, command: list[str], prod_files: set[Path]
) -> None:
    """Ensure a Deno jscpd gate scans every owned production file and excludes none via --ignore."""
    if not command or Path(command[0]).name != "jscpd":
        return
    roots, ignores = _jscpd_roots_and_ignores(command)
    base = directory.resolve()
    resolved_roots = [(base / item).resolve() for item in roots]
    for prod in sorted(prod_files):
        rel = prod.relative_to(base).as_posix()
        if not any(
            prod == root or prod.is_relative_to(root) for root in resolved_roots
        ):
            raise ValueError(
                f"HE-NO-SWITCH-OFF: jscpd gate omits production source {rel}; include its source root"
            )
        for pattern in ignores:
            if glob_regex(pattern).fullmatch(rel):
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
    from deno_setup import inline_external_files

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
