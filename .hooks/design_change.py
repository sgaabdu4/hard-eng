"""HE-UI-SOURCE: what a branch adds to the design system needs a person's yes."""

import json
from pathlib import Path, PurePosixPath

from decision_lines import answered_names, normal, owner_quotes, scan_decisions
from gate_config import changed_files
from generated_marks import generated_sources
from plan_controls import new_part
from plan_coverage import changed_plans, plan_records_yes
from plan_texts import batch_git_texts
from plans import _is_test as is_test_path
from plans import _parse_sections, default_branch_point
from project_files import UNOWNED
from ui_library import component_files, library_entry, parts_by_language

SETTINGS = "hard-eng.gates.json"
DESIGN_HEADER = (
    "HE-UI-SOURCE: A person says yes to each new library part and library folder. "
    "Autonomous work can use each part that UI-LIBRARY.md lists. "
    "It cannot approve a new part or folder. "
    "The rules are in .agents/skills/he/references/ui-source.md."
)
YES_STEP = (
    "In a web library, move each name that draws nothing on the screen to a `.ts` file. "
    "With no person to answer, remove the new part and use the other parts in UI-LIBRARY.md. "
    "List the part that you want in the plan. "
    "When a person can answer, show them a picture of the part and ask. "
    "Then write their answer in the ux_reference section of the plan: "
    '`Decision: add "<part>" — asked "Add the new part <part>?", the owner said "yes" <YYYY-MM-DD>`'
)
ENTRY_STEP = (
    "Add one for each file to the `Controls:` line of the plan: "
    "<control> — new `<file>` — mockup ![<name>](<image in the repository>)"
)
FOLDER_STEP = (
    "Remove the entry, or show the person the folder and ask. "
    "After a yes, add this row to the Sources + coverage section of the plan: "
    "- Library folder: Proposal — add `<entry>` to ui_library; yes — user, <place of the answer, such as chat of 2026-12-22>"
)


def library_parts_of(texts: dict[str, str]) -> dict[tuple[str, str], list[str]]:
    return component_files(parts_by_language(texts))


def base_library(root: Path, point: str) -> list[str]:
    """The `ui_library` entries of the commit where the branch started; none when its settings hold none."""
    text = batch_git_texts(root, [spec := f"{point}:{SETTINGS}"]).get(spec, "")
    try:
        found = json.loads(text)["shipping"]["ui_library"]
    except (ValueError, KeyError, TypeError):
        return []
    return (
        [entry for entry in found if isinstance(entry, str)]
        if isinstance(found, list)
        else []
    )


def added_parts(
    root: Path, point: str, names: set[str], library: list[str], before: list[str]
) -> list[tuple[str, str]]:
    """The file and the name of each part that the library files of the branch hold and those files did not hold at `point`, by language and name."""
    held = sorted(
        name
        for name in names
        if library_entry(name, [*library, *before]) is not None
        and not name.startswith(UNOWNED)
        and not is_test_path(PurePosixPath(name))
    )
    texts = {
        name: (root / name).read_text(errors="replace")
        for name in held
        if library_entry(name, library) and (root / name).is_file()
    }
    if not (found := library_parts_of(texts)):
        return []
    old = batch_git_texts(root, [f"{point}:{name}" for name in held])
    known = library_parts_of({spec.partition(":")[2]: t for spec, t in old.items()})
    added = [
        (name, key[1])
        for key, files in found.items()
        if key not in known
        for name in files
    ]
    skipped = generated_sources(root, [name for name, _ in added]) if added else ()
    return [(name, part) for name, part in added if name not in skipped]


def asked_names(texts: list[str]) -> set[str]:
    """The names that a person agreed to in answer to a quoted question; other quoted words can refuse the name that they hold."""
    return {
        name
        for text in texts
        for _, _, decision in scan_decisions(text)
        if decision and owner_quotes(decision.approval)[1]
        for name in answered_names(decision)
    }


def new_entry_files(texts: list[str]) -> set[str]:
    """The file of each `new` entry in the `Controls:` lines."""
    return {
        entry.partition(" — new `")[2].partition("`")[0]
        for text in texts
        for line in _parse_sections(text, allow_placeholders=True)[0]
        .get("ux_reference", "")
        .splitlines()
        if line.startswith("Controls:")
        for entry in line[9:].strip().split("; ")
        if new_part(entry)[0]
    }


def with_step(found: list[str], step: str) -> list[str]:
    return [*found, step] if found else []


def part_problems(
    root: Path, names: set[str], added: list[tuple[str, str]]
) -> list[str]:
    plans = changed_plans(root, names)
    agreed, entered = asked_names(plans), new_entry_files(plans)
    unasked: list[str] = []
    unlisted: list[str] = []
    for name, part in added:
        if normal(part) not in agreed:
            unasked.append(f"{name}: the new part {part} has no yes from a person.")
        elif name not in entered:
            unlisted.append(f"{name}: the new part {part} has no `new` entry.")
    return [*with_step(unasked, YES_STEP), *with_step(unlisted, ENTRY_STEP)]


def folder_problems(root: Path, names: set[str], added: list[str]) -> list[str]:
    plans = changed_plans(root, names) if added else []
    found = [
        f"{SETTINGS}: ui_library adds {entry} with no yes."
        for entry in added
        if not plan_records_yes(plans, f"`{entry}`")
    ]
    return with_step(found, FOLDER_STEP)


def design_problems(
    root: Path, changed: set[str], base: str | None, library: list[str]
) -> list[str]:
    """The problems of the whole branch, from the commit where it left its base; a base with no library is a first setup and is not judged."""
    point = default_branch_point(root) or base
    if point is None:
        return []
    names = changed_files(root, point) or changed
    before = base_library(root, point) if SETTINGS in names else library
    if not before:
        return []
    added = added_parts(root, point, names, library, before)
    found = folder_problems(root, names, [e for e in library if e not in before])
    return [*found, *(part_problems(root, names, added) if added else [])]
