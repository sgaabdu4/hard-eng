"""A Ready parent ticks each row that its Complete steps prove; the full check runs this, the hooks do not."""

import re
from pathlib import Path
from typing import NamedTuple

from plan_parent import find_plan, parent_name, steps

JOINERS = re.compile(r"(?i)[\s+,.;&`]|\b(?:and|plus|both)\b")


class Row(NamedTuple):
    line: int
    ticked: bool
    names: frozenset[str]
    proof: str
    only_names: bool


def _rows(text: str) -> list[Row]:
    """Each acceptance row with the `path::test` names and `REQ-` IDs it names, and its proof: the text after its last arrow."""
    from plan_tests import acceptance_span
    from plans import CHECKBOX_LABEL, TEST_REFERENCE, line_references
    from requirement_registry import REQUIREMENT_ID

    span = acceptance_span(text)
    if span is None:
        return []
    first = text.count("\n", 0, span[0]) + 1
    found = []
    for offset, line in enumerate(text[span[0] : span[1]].split("\n")):
        if marker := CHECKBOX_LABEL.match(line):
            names = {f"{path}::{test}" for path, test in line_references(line)}
            names |= {i for i in REQUIREMENT_ID.findall(line) if i.startswith("REQ-")}
            proof = line[marker.end() :].rsplit("→", 1)[-1].strip()
            rest = REQUIREMENT_ID.sub("", TEST_REFERENCE.sub("", proof))
            only = not JOINERS.sub("", rest)
            found.append(
                Row(
                    first + offset,
                    marker[1].lower() == "x",
                    frozenset(names),
                    proof,
                    only,
                )
            )
    return found


def progress_check(root: Path, point: str | None) -> None:
    """The full check judges each Ready parent that the branch changes, or whose Complete step it changes."""
    from gate_config import changed_files
    from plans import header_status, plan_files

    changed = changed_files(root, point or "HEAD") or set()
    for path in plan_files(root):
        if (name := path.relative_to(root).as_posix()) not in changed:
            continue
        status, above = header_status(path.read_text()), parent_name(path)
        if above is None and status == "Ready":
            progress_problem(root, name, path)
        elif above and status == "Complete" and (parent := find_plan(root, above)):
            progress_problem(root, above, parent)


def progress_problem(root: Path, name: str, parent: Path) -> None:
    """A Ready parent ticks each row that Complete steps prove, in the change that completes the step: the steps name every test and requirement of the row, and the row asks for nothing else or a step row gives the same proof."""
    from plans import header_status

    if header_status(parent.read_text()) != "Ready":
        return
    proven: set[str] = set()
    proofs: set[str] = set()
    for step in steps(root, parent):
        if header_status(text := step.read_text()) == "Complete":
            for row in _rows(text):
                proven |= row.names
                proofs.add(row.proof)
    if lines := [
        str(row.line)
        for row in _rows(parent.read_text())
        if not row.ticked
        and row.names
        and row.names <= proven
        and (row.only_names or row.proof in proofs)
    ]:
        raise ValueError(
            f"Parent {name} line {', '.join(lines)}: rows proven by Complete steps; "
            "tick them in the change that completes the step"
        )
