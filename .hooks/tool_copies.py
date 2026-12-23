"""Which copy of a pinned tool a check started: its version and path, a copy with another version, and a tool that is missing."""

import json
import shutil
from collections.abc import Iterable
from pathlib import Path

from scan_findings import OTHER_VERSION, TOOL_MISSING
from tool_setup import PACKAGES, TOOL_VERSIONS

FOUND_BY = ("env: ", "xargs: ")


def print_started(batch: Iterable[str]) -> None:
    """The version and the path of each native tool that the check just prepared; the setup proved that the path holds this version."""
    names = {
        f"{package}@{TOOL_VERSIONS[name]}": name for name, package in PACKAGES.items()
    }
    for spec in batch:
        if (name := names.get(spec)) and (path := shutil.which(name)):
            print(f"Tool: {name} {TOOL_VERSIONS[name]} at {path}", flush=True)


def missing_program(output: str) -> str | None:
    """The program that the last line of this kind names, in the words of dash, bash, zsh, Bun, env and xargs."""
    for line in reversed(output.splitlines()):
        text = line.strip()
        before, zsh, name = text.partition("command not found: ")
        if zsh and before.endswith(": "):
            return name.strip() or None
        for ending in (": command not found", ": not found"):
            if text.endswith(ending) and ": " in (head := text.removesuffix(ending)):
                return head.rpartition(": ")[2]
        ending = ": No such file or directory"
        if text.startswith(FOUND_BY) and text.endswith(ending):
            return text.partition(": ")[2].removesuffix(ending).strip("'‘’")
    return None


def missing_tool_note(output: str) -> str:
    """The step for a gate that ended with exit 127 because a program is missing; empty when no line names one."""
    if (name := missing_program(output)) is None:
        return ""
    step = f"install `{name}`, or add it to the project's dependencies and install them"
    if pin := TOOL_VERSIONS.get(name):
        step = f"Hard Eng installs {name} {pin} only for a gate whose command it can read: write the gate as `{name} <arguments>`, or as `bun run <script>` where the script is exactly that command"
    return f"\n{TOOL_MISSING} `{name}` was not found. {step[0].upper()}{step[1:]}; then run the check again.\n"


def copy_with(tool: str, version: str, directory: Path) -> str:
    """The installed package of this version that a command in the folder finds first, as Bun and npm look for it."""
    for folder in [directory.resolve(), *directory.resolve().parents]:
        manifest = folder / "node_modules" / tool / "package.json"
        try:
            if json.loads(manifest.read_text()).get("version") == version:
                return str(manifest.parent)
        except (OSError, ValueError, AttributeError):
            continue
    return "a copy that Hard Eng cannot see from the gate's folder"


def refuse_other_version(report: Path, directory: Path) -> None:
    """A gate that starts Fallow through a command that Hard Eng cannot read can run a stale copy; its own report says which version wrote it."""
    try:
        version = json.loads(report.read_text()).get("version")
    except (OSError, ValueError, AttributeError):
        return
    pin = TOOL_VERSIONS["fallow"]
    if isinstance(version, str) and version != pin:
        raise ValueError(
            f"fallow {version} ran from {copy_with('fallow', version, directory)}, but Hard Eng pins fallow {pin}, {OTHER_VERSION}: "
            "write the gate as `fallow <arguments>`, or as `bun run <script>` where the script is exactly that command, so Hard Eng starts its own copy"
        )
