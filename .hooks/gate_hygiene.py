"""Deterministic anti-waste hygiene checks for hard-eng.gates.json."""

from __future__ import annotations

import shlex
from collections.abc import Sequence
from pathlib import Path
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from gate_config import Gate, GateConfig, Group, JsonObject

JS_MANAGERS = frozenset({"npm", "pnpm", "yarn", "bun"})
TYPECHECK_PROJECT_FLAGS = frozenset({"-p", "--project", "-b", "--build"})
WORKSPACE_SERVICE_ROLES = frozenset({"lockfiles", "vulnerabilities", "freshness"})


def _cached_scripts(
    directory: Path, cache: dict[Path, dict[str, object]]
) -> dict[str, object]:
    resolved = directory.resolve()
    if resolved not in cache:
        from project_setup import project_scripts

        cache[resolved] = project_scripts(resolved)
    return cache[resolved]


def _unwrap_js_exec(command: Sequence[str]) -> list[str]:
    args = list(command)
    if (
        len(args) >= 2
        and Path(args[0]).name in {"bunx", "npx"}
        and not args[1].startswith("-")
    ):
        return args[1:]
    if (
        len(args) >= 3
        and Path(args[0]).name == "bun"
        and args[1] == "x"
        and not args[2].startswith("-")
    ):
        return args[2:]
    return args


def is_default_strict_typecheck(command: Sequence[str]) -> bool:
    """True when command runs strict tsc/tsgo against the package's default tsconfig."""
    args = _unwrap_js_exec(command)
    if not args or Path(args[0]).name.split("@", 1)[0] not in {"tsc", "tsgo"}:
        return False
    if any(arg.split("=", 1)[0] in TYPECHECK_PROJECT_FLAGS for arg in args[1:]):
        return False
    return any(
        (
            arg == "--strict"
            and (index + 1 >= len(args) or args[index + 1].lower() != "false")
        )
        or arg.lower() == "--strict=true"
        for index, arg in enumerate(args[1:], 1)
    )


def is_plain_tsc_no_emit(command: Sequence[str]) -> bool:
    """True when command is plain `tsc --noEmit` with no project flags or extras."""
    args = _unwrap_js_exec(command)
    return (
        len(args) == 2
        and Path(args[0]).name.split("@", 1)[0] == "tsc"
        and args[1] == "--noEmit"
    )


def native_typecheck_subsumed(scripts: JsonObject, checks: list[Gate]) -> bool:
    """A plain `tsc --noEmit` script repeats the native strict check on the same tsconfig."""
    raw = scripts.get("typecheck")
    if not isinstance(raw, str):
        return False
    try:
        words = shlex.split(raw)
    except ValueError:
        return False
    return (
        is_plain_tsc_no_emit(words)
        and not {"pretypecheck", "posttypecheck"} & scripts.keys()
        and any(
            gate.get("role") == "types" and is_default_strict_typecheck(gate["command"])
            for gate in checks
        )
    )


def _resolve_script_call(
    args: list[str], scripts: dict[str, object]
) -> tuple[list[str], str, list[str]] | None:
    from command_words import PACKAGE_COMMANDS

    head = Path(args[0]).name
    if len(args) > 2 and args[1] in {"run", "run-script"}:
        if args[2].startswith("-"):
            return None
        canonical = [args[0], "run", *args[2:]]
        return canonical, canonical[2], canonical[3:]
    if (
        head in {"pnpm", "yarn", "bun"}
        and len(args) > 1
        and not args[1].startswith("-")
        and args[1] not in PACKAGE_COMMANDS
        and args[1] in scripts
    ):
        canonical = [args[0], "run", *args[1:]]
        return canonical, canonical[2], canonical[3:]
    return None


def _expand_script_step(
    args: list[str],
    cwd: Path,
    scripts_cache: dict[Path, dict[str, object]],
    seen_scripts: set[tuple[Path, str]],
) -> tuple[list[str], Path, bool]:
    from project_setup import package_directory

    try:
        args, cwd = package_directory(args, cwd)
    except ValueError:
        return args, cwd, False
    scripts = _cached_scripts(cwd, scripts_cache)
    resolved = _resolve_script_call(args, scripts)
    if resolved is None:
        return args, cwd, False
    args, script_name, tail = resolved
    body = scripts.get(script_name)
    if not isinstance(body, str) or (
        {f"pre{script_name}", f"post{script_name}"} & scripts.keys()
    ):
        return args, cwd, False
    identity = (cwd, script_name)
    if identity in seen_scripts:
        return args, cwd, False
    seen_scripts.add(identity)
    try:
        expanded = shlex.split(body)
    except ValueError:
        return args, cwd, False
    return ([*expanded, *tail], cwd, True) if expanded else (args, cwd, False)


def normalize_gate_command(
    command: Sequence[str],
    directory: Path,
    scripts_cache: dict[Path, dict[str, object]],
) -> tuple[Path, tuple[str, ...]]:
    """Resolve `(resolved_cwd, normalized_command)` expanding `uvx <tool>@latest` and hook-free JS scripts."""
    args = list(command)
    cwd = directory.resolve()
    seen_scripts: set[tuple[Path, str]] = set()
    while args:
        head = Path(args[0]).name
        if (
            head == "uvx"
            and len(args) >= 2
            and not args[1].startswith("-")
            and args[1].endswith("@latest")
            and (tool := args[1].removesuffix("@latest"))
        ):
            args = [tool, *args[2:]]
            continue
        if head not in JS_MANAGERS:
            break
        args, cwd, expanded = _expand_script_step(
            args, cwd, scripts_cache, seen_scripts
        )
        if not expanded:
            break
    return cwd, tuple(args)


def _check_duplicate_names(groups: list[tuple[str, Path, list[Gate]]]) -> None:
    for label, _, checks in groups:
        seen: set[str] = set()
        for gate in checks:
            name = gate.get("name") if isinstance(gate, dict) else None
            if not isinstance(name, str):
                continue
            normalized = name.strip()
            if normalized in seen:
                raise ValueError(
                    f"{label}: duplicate gate name `{normalized}`; give each gate in a group a unique name or remove the duplicate"
                )
            seen.add(normalized)


def _check_duplicate_commands(
    groups: list[tuple[str, Path, list[Gate]]],
    scripts_cache: dict[Path, dict[str, object]],
) -> dict[tuple[int, int], tuple[Path, tuple[str, ...]]]:
    normalized_by_gate: dict[tuple[int, int], tuple[Path, tuple[str, ...]]] = {}
    seen: dict[tuple[Path, tuple[str, ...]], tuple[str, str]] = {}
    for group_idx, (label, base_dir, checks) in enumerate(groups):
        for gate_idx, gate in enumerate(checks):
            command = gate.get("command") if isinstance(gate, dict) else None
            if not isinstance(command, list) or not command:
                continue
            key = normalize_gate_command(command, base_dir, scripts_cache)
            normalized_by_gate[(group_idx, gate_idx)] = key
            name = gate.get("name", "")
            if key in seen:
                first_group, first_name = seen[key]
                rendered = " ".join(key[1])
                raise ValueError(
                    f"{label}: gate `{name}` duplicates `{first_group}/{first_name}` (`{rendered}`); remove one redundant gate"
                )
            seen[key] = (label, name)
    return normalized_by_gate


def _check_group_subsumed_typecheck(
    group_idx: int,
    group: Group,
    normalized_by_gate: dict[tuple[int, int], tuple[Path, tuple[str, ...]]],
) -> None:
    strict_types: dict[Path, str] = {}
    for gate_idx, gate in enumerate(group["checks"]):
        if gate.get("role") != "types":
            continue
        resolved = normalized_by_gate.get((group_idx, gate_idx))
        if resolved and is_default_strict_typecheck(resolved[1]):
            strict_types.setdefault(resolved[0], gate.get("name", "types"))
    if not strict_types:
        return
    for gate_idx, gate in enumerate(group["checks"]):
        if gate.get("role") != "project-typecheck":
            continue
        resolved = normalized_by_gate.get((group_idx, gate_idx))
        if (
            resolved
            and resolved[0] in strict_types
            and is_plain_tsc_no_emit(resolved[1])
        ):
            types_name = strict_types[resolved[0]]
            raise ValueError(
                f"{group['path']}: gate `{gate['name']}` runs plain `tsc --noEmit`, which is already subsumed by strict `{types_name}`; remove `{gate['name']}`"
            )


def _check_subsumed_typecheck(
    config: GateConfig,
    normalized_by_gate: dict[tuple[int, int], tuple[Path, tuple[str, ...]]],
) -> None:
    for group_idx, group in enumerate(config["packages"]):
        if group.get("language") == "javascript":
            _check_group_subsumed_typecheck(group_idx, group, normalized_by_gate)


def _standard_lockfile_tool(
    language: str, head: str, sub: str, sub2: tuple[str, ...]
) -> bool:
    if language == "javascript":
        return head in JS_MANAGERS and sub in {"install", "i", "ci"}
    if language == "python":
        return (head == "uv" and sub == "sync") or (
            head == "poetry" and sub in {"sync", "install"}
        )
    if language == "dart":
        return head in {"dart", "flutter"} and sub2 == ("pub", "get")
    return language == "deno" and head == "deno" and sub == "install"


def _standard_freshness_tool(
    language: str, head: str, sub: str, sub2: tuple[str, ...]
) -> bool:
    if language == "javascript":
        return head == "bun" and sub == "outdated"
    if language == "python":
        return (head == "uv" and sub == "tree") or (head == "poetry" and sub == "show")
    if language == "dart":
        return head in {"dart", "flutter"} and sub2 == ("pub", "outdated")
    return language == "deno" and head == "deno" and sub == "outdated"


def _standard_service_tool(language: str, role: str, command: Sequence[str]) -> bool:
    if not command:
        return False
    head = Path(command[0]).name.split("@", 1)[0]
    sub = command[1] if len(command) > 1 else ""
    sub2 = tuple(command[1:3])
    if role == "lockfiles":
        return _standard_lockfile_tool(language, head, sub, sub2)
    if role == "vulnerabilities":
        return head == "osv-scanner" or (
            language == "deno" and head == "deno" and sub == "audit"
        )
    if role == "freshness":
        return _standard_freshness_tool(language, head, sub, sub2)
    return False


def _shared_covers_role(
    shared: Sequence[Gate], language: str, role: str, lockfiles: tuple[str, ...]
) -> bool:
    for gate in shared:
        if gate.get("role") != role:
            continue
        command = gate.get("command")
        if not isinstance(command, list) or not _standard_service_tool(
            language, role, command
        ):
            continue
        if (
            role == "freshness"
            and language in {"javascript", "deno"}
            and "-r" not in command
            and "--recursive" not in command
        ):
            continue
        if role == "vulnerabilities" and Path(command[0]).name == "osv-scanner":
            lock_args = [arg for arg in command if arg.startswith("--lockfile")]
            if lock_args and not any(
                lock in arg for arg in lock_args for lock in lockfiles
            ):
                continue
        return True
    return False


def _parent_covers_role(
    parent: Group,
    shared: Sequence[Gate],
    is_root: bool,
    language: str,
    role: str,
    lockfiles: tuple[str, ...],
) -> bool:
    parent_gates = [gate for gate in parent["checks"] if gate.get("role") == role]
    if role == "freshness" and language in {"javascript", "deno"}:
        if any(
            "-r" in gate["command"] or "--recursive" in gate["command"]
            for gate in parent_gates
        ):
            return True
    elif parent_gates:
        return True
    return is_root and _shared_covers_role(shared, language, role, lockfiles)


def _workspace_index(
    root: Path, config: GateConfig, manifests: set[tuple[str, str]]
) -> dict[tuple[Path, str], Group]:
    by_directory: dict[tuple[Path, str], Group] = {}
    for group in config["packages"]:
        directory = (root / group["path"]).resolve()
        if language := group.get("language"):
            by_directory[(directory, language)] = group
    for group in config["packages"]:
        if group.get("language"):
            continue
        directory = (root / group["path"]).resolve()
        rel = str(Path(group["path"]))
        for manifest_path, manifest_lang in manifests:
            if manifest_path == rel:
                by_directory.setdefault((directory, manifest_lang), group)
    return by_directory


def _matching_workspace_ancestors(
    root: Path,
    directory: Path,
    language: str,
    by_directory: dict[tuple[Path, str], Group],
    members_cache: dict[tuple[Path, str], list[str]],
) -> list[tuple[Path, Group]]:
    from project_setup import workspace_matches, workspace_members

    if language == "deno":
        from deno_setup import deno_workspace_matches

        matcher = deno_workspace_matches
    else:
        matcher = workspace_matches
    root_resolved = root.resolve()
    ancestors: list[tuple[Path, Group]] = []
    for owner in directory.parents:
        if not owner.is_relative_to(root_resolved):
            break
        parent = by_directory.get((owner, language))
        if parent is None:
            continue
        cache_key = (owner, language)
        if cache_key not in members_cache:
            members_cache[cache_key] = workspace_members(owner, language)
        members = members_cache[cache_key]
        if not members:
            continue
        relative = (
            directory.relative_to(owner).as_posix()
            if language == "deno"
            else str(directory.relative_to(owner))
        )
        if matcher(relative, members):
            ancestors.append((owner, parent))
    return ancestors


def _check_group_workspace_services(
    root: Path,
    group_idx: int,
    group: Group,
    language: str,
    lockfiles: tuple[str, ...],
    ancestors: list[tuple[Path, Group]],
    shared: Sequence[Gate],
    normalized_by_gate: dict[tuple[int, int], tuple[Path, tuple[str, ...]]],
) -> None:
    label = group["path"]
    root_resolved = root.resolve()
    for gate_idx, gate in enumerate(group["checks"]):
        role = gate.get("role", "")
        if role not in WORKSPACE_SERVICE_ROLES:
            continue
        resolved = normalized_by_gate.get((group_idx, gate_idx))
        command = resolved[1] if resolved else tuple(gate["command"])
        if not _standard_service_tool(language, role, command):
            continue
        for owner, parent in ancestors:
            if _parent_covers_role(
                parent, shared, owner == root_resolved, language, role, lockfiles
            ):
                raise ValueError(
                    f"{label}: redundant {role} gate `{gate['name']}`; workspace root `{parent['path']}` already runs {role} for this member without its own lockfile — remove `{gate['name']}` from `{label}`"
                )


def _check_redundant_workspace_services(
    root: Path,
    config: GateConfig,
    manifests: set[tuple[str, str]],
    normalized_by_gate: dict[tuple[int, int], tuple[Path, tuple[str, ...]]],
) -> None:
    from gate_config import LOCKFILES

    by_directory = _workspace_index(root, config, manifests)
    manifest_langs = dict(manifests)
    members_cache: dict[tuple[Path, str], list[str]] = {}
    for group_idx, group in enumerate(config["packages"]):
        label = group["path"]
        language = group.get("language") or manifest_langs.get(str(Path(label)), "")
        if language not in LOCKFILES:
            continue
        lockfiles = LOCKFILES[language]
        directory = (root / label).resolve()
        if any((directory / name).exists() for name in lockfiles):
            continue
        ancestors = _matching_workspace_ancestors(
            root, directory, language, by_directory, members_cache
        )
        if ancestors:
            _check_group_workspace_services(
                root,
                group_idx,
                group,
                language,
                lockfiles,
                ancestors,
                config["shared"],
                normalized_by_gate,
            )


def validate_gate_hygiene(
    root: Path, config: GateConfig, manifests: set[tuple[str, str]]
) -> None:
    """Enforce deterministic anti-waste gate hygiene rules across hard-eng.gates.json."""
    groups: list[tuple[str, Path, list[Gate]]] = [
        *(
            (group["path"], root / group["path"], group["checks"])
            for group in config["packages"]
        ),
        ("shared", root, config["shared"]),
    ]
    scripts_cache: dict[Path, dict[str, object]] = {}
    _check_duplicate_names(groups)
    normalized_by_gate = _check_duplicate_commands(groups, scripts_cache)
    _check_subsumed_typecheck(config, normalized_by_gate)
    _check_redundant_workspace_services(root, config, manifests, normalized_by_gate)
