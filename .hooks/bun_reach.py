"""How the check tools reach Bun: a link outside the mise data folder, and the `node` shim that runs on Bun."""

import os
import shlex
import shutil
import subprocess
import sys
import tempfile
from collections.abc import Iterable, Mapping
from contextlib import suppress
from itertools import pairwise
from pathlib import Path
from typing import IO, TYPE_CHECKING

if TYPE_CHECKING:
    from gate_config import Group

TEST_ROLES = frozenset({"tests", "tests-behind-utc"})
BUN_NAMES = frozenset({"bun", "bunx"})
SHELLS = frozenset({"sh", "bash"})
PASSED_OVER = frozenset({"exec", "command", "env", "time"})
SETS_UP = frozenset({"install", "i", "add", "remove", "update", "pm"}) | frozenset(
    {"--version", "-v", "--revision"}
)
MAKES, STARTS = "makes coverage only with", "starts Bun through a shell and needs"
# The prune of the shared tool folder writes it in a tool folder that it may remove later.
UNNAMED_TOOL_MARK = ".hard-eng-unnamed"
MISSING_PIN = (
    "The tests gate {does} the pinned Bun {pin}, and the tool store "
    "has no bun of it; the gate's own {name} is Bun {found}. Run "
    "`python3 .hooks/hard-eng.py check --full` once with a network connection to "
    "install the pinned tools."
)
INCOMPLETE_PIN = (
    "The tests gate {does} the pinned Bun {pin}, and the tool "
    "store's Bun {pin} is incomplete: its {name} is absent or cannot run. Remove "
    "the folder `{folder}`, then run `python3 .hooks/hard-eng.py check --full` once "
    "with a network connection to install the pinned tools."
)


BUN_MOVED = (
    "\nHard Eng moves its pinned Bun from {old} to {new}. It gives that Bun to these "
    "tests gates: {gates}. Other gates use the Bun on PATH."
)


def script_bun(script: str) -> str | None:
    """The first command of a shell script that is `bunx`, or `bun` with a word that can start tests, both without a path."""
    if "bun" not in script:
        return None
    from workflow_shell import (
        ENV_ASSIGN,
        SHELL_KEYWORDS,
        logical_shell_lines,
        split_shell_segments,
    )

    for _, line, _ in logical_shell_lines(script):
        for segment in split_shell_segments(line):
            for word, after in pairwise([*segment.tokens, ""]):
                # With no word after it, the name is a pattern of `case` or a function, or Bun prints its help.
                if word in BUN_NAMES and (
                    not after or (word == "bun" and after in SETS_UP)
                ):
                    break
                if word in BUN_NAMES:
                    return word
                if not (
                    word in SHELL_KEYWORDS
                    or word in PASSED_OVER
                    or ENV_ASSIGN.match(word)
                ):
                    break
    return None


def bun_start(command: list[str]) -> tuple[str, list[str], list[str] | None] | None:
    """How a command starts Bun: its name, the command that asks the gate's own Bun for its version, and Bun's own words, or None when a shell starts it."""
    first, program = command[0], Path(command[0]).name
    if program in BUN_NAMES:
        return (program, [first, "--version"], command[1:])
    if program == "npx":
        at = 2 if command[1:2] in (["--yes"], ["-y"]) else 1
        if command[at : at + 1] == ["bun"]:
            # npx runs its own copy of the npm package and does not read PATH.
            version = [first, "--no", "--offline", "bun", "--version"]
            return ("bun", version, command[at + 1 :])
    elif program in SHELLS and any("bun" in word for word in command[2:]):
        return shell_bun_start(command)
    return None


def shell_bun_start(
    command: list[str],
) -> tuple[str, list[str], list[str] | None] | None:
    from update_gates import _shell_script

    script = _shell_script(command)
    name = script_bun(script) if script else None
    if script is None or name is None:
        return None
    shell = command[: command.index(script)]
    for before, word in pairwise(shell):
        # Any other word is a script file, and the rest are its arguments.
        if word[:1] not in "-+" and before[-1:] not in "oO":
            return None
    return (name, [*shell, f"{name} --version"], None)


def starts_bun_tests(role: object, command: list[str]) -> bool:
    return role in TEST_ROLES and bool(command) and bun_start(command) is not None


def bun_move_note(root: Path, changes: Mapping[str, str | None]) -> str:
    """The line that an update adds to its text when it moves the pinned Bun of a project whose tests gates start Bun, else an empty string; `changes` are not written yet."""
    from update_gates import PIN_FILE, gate_table, pins

    planned = changes.get(PIN_FILE)
    if planned is None:
        return ""
    old, new = pins((root / PIN_FILE).read_text()).get("bun"), pins(planned).get("bun")
    if not old or not new or old == new:
        return ""
    table = changes.get("hard-eng.gates.json")
    gates = gate_table(table or (root / "hard-eng.gates.json").read_text())
    names = [
        key
        for key, (_, gate) in gates.items()
        if starts_bun_tests(gate.get("role"), gate["command"])
    ]
    if not names:
        return ""
    return BUN_MOVED.format(old=old, new=new, gates=", ".join(names))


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
    """A tests gate that starts Bun runs the store's `bun`, `bunx` as `bun x`, with the store first on PATH for its children, as CI does; a shell keeps its command and finds the store's Bun on PATH."""
    start = bun_start(command)
    if start is None:
        return command
    pin, folder = pinned_bun()
    name, version, words = start
    needed = "bun" if words is not None else name
    program, does = folder / needed, STARTS if words is None else MAKES
    if program.is_file() and os.access(program, os.X_OK):
        environment["PATH"] = os.pathsep.join([str(folder), environment["PATH"]])
        if words is None:
            return command
        return [str(program), *(["x"] if name == "bunx" else []), *words]
    if folder.parent.is_dir():
        raise ValueError(
            INCOMPLETE_PIN.format(does=does, pin=pin, name=needed, folder=folder.parent)
        )
    try:
        answer = subprocess.run(
            version,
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
    raise ValueError(MISSING_PIN.format(does=does, pin=pin, name=name, found=found))


def unmark_tools(data: str, folders: Iterable[str]) -> None:
    """A tool that a revision names or provisions is in use, so its folder loses the age mark. The installs folder holds a mark of its own while any tool folder has one, so a check with none looks at one file only."""
    installs = f"{data}{os.sep}installs"
    if not os.path.lexists(f"{installs}{os.sep}{UNNAMED_TOOL_MARK}"):
        return
    for folder in folders:
        with suppress(OSError):
            os.unlink(os.path.join(installs, folder, UNNAMED_TOOL_MARK))


def shared_lock(path: Path) -> IO[str]:
    """Share-lock the file that the path names once the lock is held: a prune may have removed the one first opened, and a lock on it holds nothing."""
    import fcntl

    while True:
        handle = path.open("a")
        fcntl.flock(handle, fcntl.LOCK_SH)
        try:
            if os.fstat(handle.fileno()).st_ino == os.stat(path).st_ino:
                return handle
        except FileNotFoundError:
            pass
        handle.close()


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


def install_launcher(
    installation: Path, environment: dict[str, str], timeout: float
) -> None:
    """Install the pinned mise with Bun into its version folder; a failed or wrong install leaves none."""
    from tool_setup import MISE_BINARY, MISE_PACKAGE

    staging = Path(tempfile.mkdtemp(prefix=".staging-", dir=installation.parent))
    try:
        (staging / "package.json").write_text('{"private": true}\n')
        package = f"{MISE_PACKAGE}@{installation.name}"
        result = subprocess.run(
            ["bun", "add", "--minimum-release-age=0", package],
            cwd=staging,
            env=environment,
            text=True,
            timeout=timeout,
            capture_output=True,
            check=False,
        )
        print(result.stderr, file=sys.stderr, end="")
        result.check_returncode()
        reported = subprocess.run(
            [str(staging / MISE_BINARY), "--version"],
            text=True,
            timeout=timeout,
            capture_output=True,
            check=False,
        ).stdout.split()
        if reported[:1] != [installation.name]:
            raise ValueError(f"mise {installation.name} failed its installation check")
        staging.rename(installation)
    except BaseException:
        shutil.rmtree(staging, ignore_errors=True)
        raise


def cached_yaml() -> str:
    """The PyYAML release that uv's cache holds for this Python, stored since this uv was installed, so it needs no network; else empty."""
    uv = shutil.which("uv")
    if uv is None or os.environ.get("UV_NO_CACHE"):
        return ""
    cache = os.environ.get("UV_CACHE_DIR") or Path(
        os.environ.get("XDG_CACHE_HOME") or Path.home() / ".cache", "uv"
    )
    mirror = os.environ.get("UV_DEFAULT_INDEX") or os.environ.get("UV_INDEX_URL")
    index = "index/*" if mirror else "pypi"
    build = f"{sys.implementation.cache_tag}{sys.abiflags}"
    built = Path(cache).glob(f"wheels-v*/{index}/pyyaml/*/yaml/_yaml.{build}-*.so")
    stored = {path.parents[1]: path.parents[1].lstat().st_ctime for path in built}
    newest = max(stored, key=stored.__getitem__, default=None)
    if newest is None or stored[newest] < os.stat(uv).st_ctime:
        return ""
    return f"pyyaml=={newest.name.partition('-')[0]}"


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
