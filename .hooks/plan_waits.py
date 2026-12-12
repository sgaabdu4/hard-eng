"""The stage at which a Stop judges the unfinished plans: HE Build keeps a plan Ready until its final gate, a Ready plan may wait on an outside issue or PR, and a branch may hold plans unchanged from the commit it was made from."""

import re
import subprocess
from pathlib import Path

from plan_parent import carried_by_steps
from plans import (
    CHECKBOX_LABEL,
    STAGES,
    field,
    header_status,
    plan_files,
    plan_sections,
    plan_status,
)

OUTSIDE = re.compile(
    r"(?<![\w&/])#\d+\b|https://github\.com/[\w.-]+/[\w.-]+/(?:issues|pull)/\d+"
)


def building(text: str) -> bool:
    sections = plan_sections(text, allow_placeholders=True)
    return (
        header_status(text) == "Ready"
        and field(sections["Verification"], "Result") == "Pending"
    )


def waits_outside(text: str) -> bool:
    """A Ready plan whose open checkbox lines, the ones a Complete plan refuses, each name an issue or PR."""
    open_lines = [
        line
        for line in text.splitlines()
        if (box := CHECKBOX_LABEL.match(line)) and box[1].lower() != "x"
    ]
    return (
        header_status(text) == "Ready"
        and bool(open_lines)
        and all(OUTSIDE.search(line) for line in open_lines)
    )


def inherited(root: Path, paths: list[Path]) -> set[Path]:
    """The plans whose text the branch's creation commit already held; none when git keeps no record of that commit."""
    from challenge import branch_reflog, git_text

    made = branch_reflog(root)
    if not made or not made[-1][1]:
        return set()
    names = [str(path.relative_to(root)) for path in paths]
    held = git_text(root, "ls-tree", "-z", made[-1][0], "--", *names).split("\0")
    blobs = {
        name: meta.split()[2]
        for meta, _, name in (entry.partition("\t") for entry in held if entry)
    }
    now = git_text(root, "hash-object", "--", *names).split()
    return {
        path
        for path, name, blob in zip(paths, names, now, strict=True)
        if blobs.get(name) == blob
    }


def stop_stage(root: Path, changed: set[str]) -> str | None:
    """The lowest stage of the unfinished plans when each is mid-build, waits outside or came unchanged with the branch; None asks for Complete. The reflog is read only when the text alone asks for Complete."""
    paths = plan_files(root)
    selected = [path for path in paths if str(path.relative_to(root)) in changed]
    try:
        carried = carried_by_steps(root, selected or paths, building)
        active = {
            path: text
            for path, text in carried.items()
            if plan_status(text) not in {None, "Complete"}
        }
        rest = [
            path
            for path, text in active.items()
            if not (building(text) or waits_outside(text))
        ]
        if not active or (rest and set(rest) - inherited(root, rest)):
            return None
        return min(map(header_status, active.values()), key=STAGES.index)
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError):
        return None
