"""How the check tools reach Bun: a link outside the mise data folder, and the `node` shim that runs on Bun."""

import os
import shlex
import shutil
import subprocess
from collections.abc import Iterable
from pathlib import Path
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from gate_config import Group

TEST_ROLES = frozenset({"tests", "tests-behind-utc"})
BUN_NAMES = frozenset({"bun", "bunx"})
MISSING_PIN = (
    "The tests gate makes coverage only with the pinned Bun {pin}, and the tool store "
    "has no {name} of it; the gate's own {name} is Bun {found}. Run "
    "`python3 .hooks/hard-eng.py check --full` once with a network connection to "
    "install the pinned tools."
)
INCOMPLETE_PIN = (
    "The tests gate makes coverage only with the pinned Bun {pin}, and the tool "
    "store's Bun {pin} is incomplete: its {name} is absent or cannot run. Remove "
    "the folder `{folder}`, then run `python3 .hooks/hard-eng.py check --full` once "
    "with a network connection to install the pinned tools."
)


def starts_bun_tests(role: object, command: list[str]) -> bool:
    return role in TEST_ROLES and bool(command) and Path(command[0]).name in BUN_NAMES


def pinned_bun() -> tuple[str, Path]:
    """The one Bun version that makes coverage, and its folder in the tool store."""
    from project_files import shared_tool_folder
    from tool_setup import TOOL_VERSIONS, native_data_dir

    pin = TOOL_VERSIONS["bun"]
    return pin, native_data_dir(shared_tool_folder()) / "installs" / "bun" / pin / "bin"


def bun_tests_batch(groups: Iterable["Group"]) -> list[str]:
    """The pinned Bun joins the tool batch when a selected tests gate starts Bun."""
    if not any(
        starts_bun_tests(gate.get("role"), gate["command"])
        for group in groups
        for gate in group["checks"]
    ):
        return []
    return [f"bun@{pinned_bun()[0]}"]


def without_store_bun(paths: list[str]) -> list[str]:
    """The store folders that a tool batch adds to the check's PATH, less the pinned Bun: the check keeps its own Bun, and only a tests gate gets the store's."""
    from tool_setup import TOOL_VERSIONS

    folder = os.path.join(os.sep, "installs", "bun", TOOL_VERSIONS["bun"], "bin")
    return [path for path in paths if not path.endswith(folder)]


def pinned_test_command(
    command: list[str], directory: Path, environment: dict[str, str]
) -> list[str]:
    """A tests gate that starts Bun runs the store's executable of the same name, with the store first on PATH for its children, as CI does."""
    pin, folder = pinned_bun()
    program = folder / Path(command[0]).name
    if program.is_file() and os.access(program, os.X_OK):
        environment["PATH"] = os.pathsep.join([str(folder), environment["PATH"]])
        return [str(program), *command[1:]]
    if folder.parent.is_dir():
        raise ValueError(
            INCOMPLETE_PIN.format(pin=pin, name=program.name, folder=folder.parent)
        )
    try:
        answer = subprocess.run(
            [command[0], "--version"],
            cwd=directory,
            env=environment,
            capture_output=True,
            text=True,
            timeout=30,
            check=False,
        )
        found = answer.stdout.strip() or "none"
    except OSError:
        found = "none"
    raise ValueError(MISSING_PIN.format(pin=pin, name=program.name, found=found))


def link_bun_outside_mise(storage: Path, environment: dict[str, str]) -> None:
    """mise runs an npm install without the paths of its own tools; a Bun that only mise installed gets a link in a folder outside its data."""
    bun = shutil.which("bun", path=environment.get("PATH"))
    data = environment.get("MISE_DATA_DIR")
    if bun is None or data is None:
        return
    real = Path(bun).resolve()
    if not real.is_relative_to(Path(data).resolve()):
        return
    folder = storage / "bun-link"
    link = folder / "bun"
    if not (link.is_symlink() and link.resolve() == real):
        folder.mkdir(parents=True, exist_ok=True)
        fresh = folder / f".bun-{os.getpid()}"
        fresh.unlink(missing_ok=True)
        fresh.symlink_to(real)
        fresh.replace(link)
    environment["PATH"] = os.pathsep.join([str(folder), environment["PATH"]])


def bun_node(storage: Path, environment: dict[str, str]) -> None:
    """Run `#!/usr/bin/env node` tools on Bun, so checks prove the Bun runtime."""
    bun = shutil.which("bun", path=environment.get("PATH"))
    if bun is None:
        return
    from tool_setup import replace_file

    shims = storage / "bun-node"
    search = os.pathsep.join(
        entry
        for entry in environment.get("PATH", "").split(os.pathsep)
        if Path(entry).parent != shims
    )
    node = shutil.which("node", path=search)
    script = "#!/bin/sh\n"
    if node is not None:
        # Under Bun, miniflare's typegen fetch reaches a real parked domain, not workerd.
        script += (
            'case "$*" in *node_modules/.bin/wrangler*|*node_modules/wrangler/*|'
            "*node_modules/.bin/miniflare*|*node_modules/miniflare/*) "
            f'exec {shlex.quote(node)} "$@";; esac\n'
        )
        # Under Bun, React Doctor waits 30 s for an idle worker before it exits.
        script += (
            'case "$*" in *npm-react-doctor/*|*node_modules/.bin/react-doctor*|'
            f'*node_modules/react-doctor/*) exec {shlex.quote(node)} "$@";; esac\n'
        )
    # Node runs a piped script when no script or -e/-p is named; Bun prints help and exits 0.
    script += (
        "piped=1\nvalue=0\n"
        'for argument in "$@"; do\n  [ "$value" = 1 ] && { value=0; continue; }\n'
        '  case "$argument" in\n'
        "    -r|--require|--import|--loader) value=1;;\n"
        "    -e*|-p*|-c|-i|-h|-v|-|--eval*|--print*|--check|--interactive|--help"
        "|--version|--test*) piped=0;;\n    -*) ;;\n    *) piped=0;;\n  esac\ndone\n"
        'if [ "$piped" = 1 ]; then\n  source=$(cat)\n  [ -z "$source" ] && exit 0\n'
        f'  printf "%s\\n" "$source" | {shlex.quote(bun)} "$@" -\n  exit $?\nfi\n'
    )
    script += f'exec {shlex.quote(bun)} "$@"\n'
    import hashlib

    # Another Hard Eng revision in this checkout, such as a pushed update, writes its own.
    directory = shims / hashlib.sha256(script.encode()).hexdigest()[:16]
    directory.mkdir(parents=True, exist_ok=True)
    shim = directory / "node"
    if shim.is_symlink() or not shim.is_file() or shim.read_text() != script:
        replace_file(shim, script, 0o755)
    for target in (environment, os.environ):
        target["PATH"] = os.pathsep.join(
            [str(directory), target.get("PATH", os.defpath)]
        )
