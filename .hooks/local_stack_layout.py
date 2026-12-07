"""Where a project keeps its local stack: the start script, the local values file and the E2E test folders; plan checks read these without loading the stack rules."""

from __future__ import annotations

from pathlib import Path, PurePosixPath
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from gate_config import JsonObject

SCRIPT = "scripts/local-stack.sh"
LOCAL_FILE = "environments/local.json"
E2E_FOLDERS = frozenset({"e2e", "integration_test", "test_driver"})
MCP_MODE = '[ "${1:-}" = mcp ]'


def is_e2e_test(path: str) -> bool:
    """A test in the E2E suite that the local stack runs: under an `e2e`, `integration_test` or `test_driver` folder."""
    return bool(E2E_FOLDERS & set(PurePosixPath(path).parts[:-1]))


def plan_stack_root(plan: Path) -> Path | None:
    """The nearest folder at or above the plan's folder that holds the start script, up to the Git top folder, so a plan under a package folder finds the root script."""
    for folder in plan.parents:
        if (folder / SCRIPT).is_file():
            return folder
        if (folder / ".git").exists():
            return None
    return None


def start_script_text(root: Path) -> str | None:
    """The start script the project has, else the one setup writes for it in the same pass."""
    script = root / SCRIPT
    if script.exists():
        return script.read_text() if script.is_file() else None
    from local_stack_setup import local_stack_backends, start_script

    backends = local_stack_backends(root)
    return start_script(root, backends)[0] if backends else None


def local_appwrite_server(root: Path) -> JsonObject | None:
    """The start script's `mcp` mode, which reads the key from the owner-only `.local-stack/appwrite-key`, so no key reaches the MCP config."""
    text = start_script_text(root)
    if text is None or MCP_MODE not in text:
        return None
    return {"command": "sh", "args": [SCRIPT, "mcp"]}
