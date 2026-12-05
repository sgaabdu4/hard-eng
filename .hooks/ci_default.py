"""The push check that an absent shipping key means: CI, when the CI requirements hold in the tree that is read."""

import importlib.util
from collections.abc import Callable, Mapping
from functools import partial
from pathlib import Path, PurePosixPath

GATES = "hard-eng.gates.json"
WORKFLOWS = ".github/workflows/"


def lacks_history_scan(payload: Mapping[str, object]) -> bool:
    shared = payload.get("shared")
    return payload.get("scan_git_history", True) is False or not any(
        isinstance(gate, dict) and gate.get("role") == "secrets-history"
        for gate in (shared if isinstance(shared, list) else [])
    )


def is_sharded(payload: Mapping[str, object]) -> bool:
    packages = payload.get("packages")
    return any(
        isinstance(gate, dict) and "shards" in gate
        for package in (packages if isinstance(packages, list) else [])
        if isinstance(package, dict)
        for gate in (package.get("checks") or [])
    )


def needs_workflow(gap: str) -> str:
    return f"a workflow that runs `hard-eng.py check` on every pull request: {gap}"


def default_gap(
    payload: Mapping[str, object],
    workflows: Callable[[], dict[str, str]] | None,
) -> str | None:
    """Why an absent key stays "local", or None when the requirements hold. The cheap facts come first; `workflows` None skips the workflow judge."""
    block = payload.get("shipping")
    if isinstance(block, dict) and block.get("forge") == "gitlab":
        return "the project uses GitLab, whose pipeline this default does not read"
    if lacks_history_scan(payload):
        return "it needs the secrets-history gate and scan_git_history on"
    if workflows is None:
        return None
    texts = workflows()
    if not texts:
        return f"it needs {needs_workflow('no workflow in .github/workflows')}"
    if importlib.util.find_spec("yaml") is None:
        return "PyYAML is not installed here, so the workflows were not read"
    from ci_jobs import parse_workflows, workflow_gap

    gap = workflow_gap(parse_workflows(texts), is_sharded(payload))
    return None if gap is None else f"it needs {needs_workflow(gap)}"


def disk_workflows(root: Path) -> dict[str, str]:
    from ci_jobs import project_workflows

    return {path.name: path.read_text() for path in project_workflows(root)}


def revision_workflows(root: Path, revision: str) -> dict[str, str]:
    from ci_jobs import is_project_workflow
    from shipping import ShippingError, git

    try:
        names = git(root, "ls-tree", "--name-only", revision, WORKFLOWS).splitlines()
        return {
            PurePosixPath(name).name: git(
                root, "cat-file", "blob", f"{revision}:{name}"
            )
            for name in names
            if is_project_workflow(name)
        }
    except ShippingError:
        return {}


def gates_at(root: Path, revision: str | None) -> Mapping[str, object] | None:
    from project_files import parse_project_text, read_project_file
    from shipping import ShippingError, git

    try:
        payload = (
            read_project_file(root / GATES, root)
            if revision is None
            else parse_project_text(
                git(root, "cat-file", "blob", f"{revision}:{GATES}"), GATES
            )
        )
    except (OSError, ValueError, ShippingError):
        return None
    return payload if isinstance(payload, dict) else None


def default_push_checks(root: Path, revision: str | None = None) -> str:
    """ "ci" when the tree of the working checkout (`revision` None) or of a revision holds the CI requirements, else "local"."""
    payload = gates_at(root, revision)
    if payload is None:
        return "local"
    return "local" if default_gap(payload, workflows_reader(root, revision)) else "ci"


def workflows_reader(root: Path, revision: str | None) -> Callable[[], dict[str, str]]:
    if revision is None:
        return partial(disk_workflows, root)
    return partial(revision_workflows, root, revision)


def write_push_checks(
    root: Path, config: Mapping[str, object], changes: Mapping[str, str | None]
) -> None:
    """Setup writes `"ci"` into a shipping block that lacks the key when the planned workflows and the gates meet the requirements."""
    from ci_jobs import is_project_workflow

    block = config.get("shipping")
    if not isinstance(block, dict) or "pre_push_checks" in block:
        return
    planned = disk_workflows(root)
    for name, text in changes.items():
        if (
            name.startswith(WORKFLOWS)
            and "/" not in name[len(WORKFLOWS) :]
            and is_project_workflow(name)
        ):
            planned.pop(PurePosixPath(name).name, None)
            if text is not None:
                planned[PurePosixPath(name).name] = text
    if default_gap(config, lambda: planned) is None:
        block["pre_push_checks"] = "ci"
