"""Review and traverse explicit package-impact dependencies."""

from __future__ import annotations

from collections import deque
from pathlib import Path, PurePosixPath, PureWindowsPath
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from gate_config import Gate, GateConfig, Group

SOURCE_SUFFIXES = {
    "python": {".py"},
    "javascript": {".js", ".jsx", ".ts", ".tsx", ".mjs", ".cjs", ".mts", ".cts"},
    "dart": {".dart"},
    "swift": {".swift"},
    "deno": {".js", ".jsx", ".ts", ".tsx", ".mjs", ".cjs", ".mts", ".cts"},
}


def owner_language(by_path: dict[str, Group], name: str) -> str | None:
    matches = [path for path in by_path if Path(name).is_relative_to(path)]
    return by_path[max(matches, key=len)].get("language") if matches else None


def child_groups(group: Group, role: str | None, groups: list[Group]) -> list[Group]:
    """Groups below this one in its language that have a gate of the same role."""
    return [
        child
        for child in groups
        if child["path"] != group["path"]
        and (group["path"] == "." or Path(child["path"]).is_relative_to(group["path"]))
        and child.get("language") == group.get("language")
        and any(check.get("role") == role for check in child["checks"])
    ]


def impact_inputs(group: Group) -> list[PurePosixPath]:
    inputs = group.get("impact_inputs", [])
    if not isinstance(inputs, list) or any(
        not isinstance(value, str)
        or not value.strip()
        or value.strip("./") == ""
        or PurePosixPath(value).is_absolute()
        or PureWindowsPath(value).drive
        or ".." in PurePosixPath(value).parts
        or any(mark in value for mark in "*?[]\\")
        for value in inputs
    ):
        raise ValueError(
            "impact_inputs must list explicit repository-relative files or directory "
            "prefixes without globs or parent traversal"
        )
    return [PurePosixPath(value) for value in inputs]


NON_JS_LANGUAGES = frozenset({"python", "dart", "swift", "deno", "rust"})


def _duplicate_items(items: list[str]) -> list[str]:
    seen: set[str] = set()
    duplicates: list[str] = []
    for item in items:
        if item in seen and item not in duplicates:
            duplicates.append(item)
        seen.add(item)
    return duplicates


def _validate_group_depends_on(group: Group, known_paths: set[str]) -> str | None:
    path = group["path"]
    deps = group["depends_on"]
    if not isinstance(deps, list) or not all(isinstance(dep, str) for dep in deps):
        return f"{path}: `depends_on` must be a list of package paths"
    if path in deps:
        return (
            f"{path}: `depends_on` cannot list itself (`{path}`); "
            f"remove `{path}` from `depends_on`"
        )
    if duplicates := _duplicate_items(deps):
        listed = ", ".join(f"`{dep}`" for dep in duplicates)
        return (
            f"{path}: duplicate entries in `depends_on`: {listed}; "
            "list each dependency once"
        )
    if unknown := [dep for dep in deps if dep not in known_paths]:
        listed = ", ".join(f"`{dep}`" for dep in unknown)
        return (
            f"{path}: unknown `depends_on` target: {listed}; "
            "list only declared package paths in hard-eng.gates.json"
        )
    return None


def _validate_declared_depends_on(packages: list[Group]) -> str | None:
    known_paths = {
        group["path"]
        for group in packages
        if isinstance(group, dict) and isinstance(group.get("path"), str)
    }
    for group in packages:
        if (
            isinstance(group, dict)
            and "depends_on" in group
            and (problem := _validate_group_depends_on(group, known_paths))
        ):
            return problem
    return None


def _non_js_cycle_guidance(packages: list[Group]) -> str | None:
    languages_by_path: dict[str, set[str | None]] = {}
    edges: dict[str, set[str]] = {}
    for group in packages:
        path = group["path"]
        languages_by_path.setdefault(path, set()).add(group.get("language"))
        edges.setdefault(path, set()).update(group["depends_on"])
    non_js = {
        path
        for path, languages in languages_by_path.items()
        if languages and languages <= NON_JS_LANGUAGES
    }
    if len(non_js) < 2:
        return None
    non_js_edges = {
        path: {dep for dep in edges.get(path, ()) if dep in non_js} for path in non_js
    }
    reach = _reachable_edges(non_js_edges)
    cycled = sorted(path for path in non_js if path in reach.get(path, ()))
    if not cycled:
        return None
    return (
        "Non-JavaScript packages cannot form a `depends_on` cycle: "
        + ", ".join(f"`{path}`" for path in cycled)
        + ". Break the cycle by replacing a reverse edge with `impact_inputs` "
        "naming the shared files."
    )


def _outside_cycle_guidance(packages: list[Group]) -> str | None:
    reach = reachable(packages)
    entries = [
        f"`{group['path']}` -> `{dependency}`"
        for group in packages
        for dependency in group["depends_on"]
        if dependency in reach.get(dependency, ())
        and group["path"] not in reach[dependency]
    ]
    if not entries:
        return None
    return (
        "These packages depend on a member of a dependency cycle they are not "
        "part of, so every change in that cycle checks them: "
        + ", ".join(entries)
        + ". Replace each edge with `impact_inputs` naming the files the package "
        "reads from that member."
    )


def dependency_review_guidance(packages: list[Group]) -> str | None:
    if len(packages) >= 2:
        missing = [group["path"] for group in packages if "depends_on" not in group]
        if missing:
            return (
                "Review `depends_on` in hard-eng.gates.json for "
                + ", ".join(missing)
                + "; list direct internal dependencies, including root "
                "packages that supply shared lockfiles or tools. Use [] only after "
                "review confirms none."
            )
    if declared_problem := _validate_declared_depends_on(packages):
        return declared_problem
    if len(packages) < 2:
        return None
    return _non_js_cycle_guidance(packages) or _outside_cycle_guidance(packages)


def _reachable_edges(edges: dict[str, set[str]]) -> dict[str, set[str]]:
    reach: dict[str, set[str]] = {}
    for start, direct in edges.items():
        seen: set[str] = set()
        pending = list(direct)
        while pending:
            if (node := pending.pop()) not in seen:
                seen.add(node)
                pending.extend(edges.get(node, ()))
        reach[start] = seen
    return reach


def reachable(packages: list[Group]) -> dict[str, set[str]]:
    edges: dict[str, set[str]] = {}
    for group in packages:
        edges.setdefault(group["path"], set()).update(group["depends_on"])
    return _reachable_edges(edges)


def expand_dependents(
    packages: list[Group], by_path: dict[str, Group], selected: set[str]
) -> set[str]:
    dependents: dict[str, list[str]] = {name: [] for name in by_path}
    for group in packages:
        for dependency in group["depends_on"]:
            if dependency not in by_path:
                raise ValueError(f"Unknown package dependency: {dependency}")
            dependents[dependency].append(group["path"])
    pending = deque(selected)
    while pending:
        for dependent in dependents[pending.popleft()]:
            if dependent not in selected:
                selected.add(dependent)
                pending.append(dependent)
    return selected


def cycle_members(
    packages: list[Group], by_path: dict[str, Group], selected: set[str]
) -> set[str]:
    """Selected packages plus the ones they share a cycle with, as Fallow coverage needs."""
    if any("depends_on" not in group for group in packages):
        return selected
    reached = expand_dependents(packages, by_path, set(selected))
    return {
        path
        for path in reached
        if selected & expand_dependents(packages, by_path, {path})
    }


def is_workflow(name: str) -> bool:
    path = PurePosixPath(name)
    return path.parent == PurePosixPath(".github/workflows") and path.suffix in {
        ".yml",
        ".yaml",
    }


DOCS_ROLES = frozenset(("secrets-files", "secrets-history", "workflows", "ci-security"))


def shared_only(shared: Group, names: set[str]) -> Group:
    """No package reads the change; workflow edits still need workflow linting."""
    roles = {"secrets-files", "secrets-history"}
    if any(name.startswith(".github/workflows/") for name in names):
        print("No package reads this change; running workflow and secret checks.")
        roles |= DOCS_ROLES
    else:
        print("No package reads this change; running the secret scan only.")
    checks = [gate for gate in shared["checks"] if gate.get("role") in roles]
    return {**shared, "checks": checks}


def readers_above(by_path: dict[str, Group], name: str, nearest: str) -> set[str]:
    """A file of another language than its group is also read by the nearest group above it of its own."""
    suffix = Path(name).suffix
    nearest_language = by_path[nearest].get("language")
    if nearest_language and suffix in SOURCE_SUFFIXES.get(nearest_language, ()):
        return set()
    languages = {key for key, kinds in SOURCE_SUFFIXES.items() if suffix in kinds}
    if not languages or nearest_language in languages:
        return set()
    above = [
        path
        for path, group in by_path.items()
        if group.get("language") in languages
        and path != nearest
        and Path(nearest).is_relative_to(path)
    ]
    return {max(above, key=len)} if above else set()


def biome_children(
    root: Path,
    group: Group,
    gate: Gate,
    groups: list[Group],
    all_groups: list[Group] | None = None,
) -> tuple[Path, ...]:
    command = gate["command"]
    language = group.get("language")
    if language == "deno" and gate.get("role") == "typing-style":
        base = (root / group["path"]).resolve()
        return tuple(
            root / child["path"]
            for child in (groups if all_groups is None else all_groups)
            if child["path"] != group["path"]
            and child.get("language") in {"deno", "javascript"}
            and (root / child["path"]).resolve().is_relative_to(base)
        )
    if (
        language != "javascript"
        or gate.get("role") not in {"format-lint", "focused-tests", "typing-style"}
        or gate.get("report")
        or command[:2] not in (["biome", "ci"], ["biome", "lint"])
        or "." not in command
        or any(
            arg not in {".", "--error-on-warnings"} and not arg.startswith("--only=")
            for arg in command[2:]
        )
    ):
        return ()
    base = (root / group["path"]).resolve()
    js_children = (
        [
            root / child["path"]
            for child in child_groups(group, gate.get("role"), groups)
            if any(
                check.get("role") == gate.get("role") and check["command"] == command
                for check in child["checks"]
            )
        ]
        if group["path"] == "."
        else []
    )
    deno_children = [
        root / child["path"]
        for child in (groups if all_groups is None else all_groups)
        if child["path"] != group["path"]
        and child.get("language") == "deno"
        and (root / child["path"]).resolve().is_relative_to(base)
    ]
    return tuple(dict.fromkeys((*js_children, *deno_children)))


def require_shared_roles(
    root: Path, config: GateConfig, files: list[Path], secrets: bool
) -> set[str]:
    """Files decide the mandatory shared roles; a gate that names a role's tool fills it."""
    from gate_config import has_workflows, require_roles
    from project_setup import (
        is_deployment_file,
        project_shell_scripts,
        require_listed_shell_scripts,
    )
    from tool_setup import ROLE_TOOLS, require_role_tool

    required = {"secrets-files", "secrets-history"} if secrets else set()
    if has_workflows(root, files):
        required.update({"workflows", "ci-security"})
    if next(project_shell_scripts(root, files), None) is not None:
        required.add("shell")
    if any(is_deployment_file(path) for path in files):
        required.add("deployment")
    roles = {gate.get("role", "") for gate in config["shared"]}
    for gate in config["shared"]:
        command = gate["command"]
        require_role_tool("shared", gate, command)
        roles.update(
            role
            for role, tool in ROLE_TOOLS["shared"].items()
            if Path(command[0]).name == tool[0]
        )
        if Path(command[0]).name == "trivy" and "config" in command[1:]:
            roles.add("deployment")
    require_roles("shared", required, roles)
    require_listed_shell_scripts(root, files, config["shared"])
    return roles
