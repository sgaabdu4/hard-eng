"""A repeat of a quick run judges the inputs of a proved row without the modules of the proof (#1634)."""

import json
import os
import sys
from collections.abc import Callable
from typing import cast

import project_files
import proof_packages
import pytest
from gate_config import Gate, Group, listed_names
from gate_schedule import Check
from proof_packages import FixedRow
from test_proof_kept import CHANGES, Case, case
from test_proof_quick import PROOF_MODULES

import proof_owner

__all__ = ["case"]
OUTSIDE = {
    name
    for name in CHANGES
    if not name.split(", ")[1].startswith(
        ("commit ", "overlaid", "deleted", "target", "test ")
    )
}


def _row_record(project: Case) -> tuple[list[Check], FixedRow, dict[str, object]]:
    """The record that a proof of this project leaves, as its JSON form gives it back."""
    gate = cast(Gate, {"name": "tests", "role": "tests", "command": project.command})
    group = {"path": project.folder, "language": project.language, "checks": [gate]}
    gates = [(cast(Group, group), gate)]
    row = FixedRow(
        project.test, "tax", project.node, frozenset(project.files), project.fix, {}, {}
    )
    listed_names(project.repo)
    with project_files.keeping("references"):
        read, program = proof_packages._held_packages, proof_owner._dart_program
        made = proof_packages.row_inputs(project.repo, gates, row, read, program)
    assert made is not None
    record = proof_owner._record(project.repo, made, {})
    return gates, row, json.loads(json.dumps(record))


@pytest.mark.parametrize("name", sorted(OUTSIDE))
def test_a_repeat_sees_each_changed_input_without_the_proof_modules(
    case: Callable[[str], Case],
    monkeypatch: pytest.MonkeyPatch,
    name: str,
) -> None:
    """The digest from the record is the one of the proof modules, before and after the change."""
    language, change = CHANGES[name]
    project = case(language)
    gates, row, record = _row_record(project)

    def again() -> object:
        listed_names(project.repo)
        with monkeypatch.context() as patch, project_files.keeping("references"):
            for module in PROOF_MODULES:
                patch.setitem(sys.modules, module, None)
            made = proof_packages._from_record(project.repo, gates, row, record)
        return made and made[0]

    assert again() == record["inputs"]
    change(project)
    assert again() != record["inputs"]


@pytest.mark.parametrize("name", ["PATH", "HOME"])
def test_a_repeat_with_another_place_goes_to_the_proof_modules(
    case: Callable[[str], Case], monkeypatch: pytest.MonkeyPatch, name: str
) -> None:
    project = case("javascript")
    gates, row, record = _row_record(project)
    monkeypatch.setenv(name, f"/other{os.pathsep}{os.environ[name]}")
    assert proof_packages._from_record(project.repo, gates, row, record) is None
