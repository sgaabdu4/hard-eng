"""A project file that only drops the paths a verified update deletes is part of that update, so the update alone may still bring the first debt record."""

import shutil
from collections.abc import Callable
from pathlib import Path

import debt
import debt_change
import pytest
import update
from conftest import commit, git
from test_debt_schedule import recorded
from test_debt_update import answers
from test_updates import fixed_revision

SKILL = ".agents/skills/client-report"
LIST = "scripts/ci_paths.py"
KEPT = ".hooks/hard-eng.py"
NOTES = "docs/notes.md"
FILLER = [f"docs/page{number:03}.md" for number in range(250)]
SHAPES: dict[str, Callable[[list[str]], str]] = {
    "one joined line": lambda items: (
        "PATHS = '" + "\\n".join(items) + "'.splitlines()\n"
    ),
    "one path per line": lambda items: (
        "PATHS = [\n" + "".join(f'    "{item}",\n' for item in items) + "]\n"
    ),
}
EDITS: dict[str, tuple[bool, Callable[[str], list[str]], str]] = {
    "the deleted paths dropped": (True, lambda first: [KEPT, NOTES, first], ""),
    "each deleted path dropped with one joiner only": (
        True,
        lambda first: [KEPT, NOTES, first],
        "one joiner",
    ),
    "a name added": (False, lambda first: [KEPT, NOTES, first, "docs/new.md"], ""),
    "a kept installed path dropped": (False, lambda first: [NOTES, first], ""),
    "a deleted path cut out of a longer name": (
        False,
        lambda _: [KEPT, NOTES, ".orig"],
        "",
    ),
    "one other character changed": (
        False,
        lambda first: [KEPT, NOTES, first],
        "rename",
    ),
    "one more unrelated edit in another file": (
        False,
        lambda first: [KEPT, NOTES, first],
        "other file",
    ),
}


@pytest.mark.parametrize("edit", EDITS)
@pytest.mark.parametrize("shape", SHAPES)
def test_a_project_file_that_only_drops_deleted_paths_is_part_of_the_update(
    release: tuple[Path, Path, str],
    monkeypatch: pytest.MonkeyPatch,
    shape: str,
    edit: str,
) -> None:
    source, target, _ = release
    alone, after, extra = EDITS[edit]
    deleted = git(target, "ls-files", "--", SKILL).splitlines()
    longer = deleted[0] + ".orig"
    before = [deleted[0], *FILLER, KEPT, *deleted[1:-1], NOTES, longer, deleted[-1]]
    (target / "scripts").mkdir(exist_ok=True)
    (target / LIST).write_text(old := SHAPES[shape](before))
    base = commit(target, "the project's CI path list")
    shutil.rmtree(source / SKILL)
    revision = commit(source, "release without the skill")
    monkeypatch.setattr(update, "latest_verified", fixed_revision(revision))
    update.update(target)
    monkeypatch.setattr(update, "verified_revision", answers(True))
    text = SHAPES[shape]([*FILLER, *after(longer)])
    if extra == "one joiner":
        text = old
        for name in deleted:
            text = text.replace(f'"{name}",', "").replace(f"{name}\\n", "")
    (target / LIST).write_text(
        text.replace("PATHS", "PATH_S") if extra == "rename" else text
    )
    if extra == "other file":
        (target / NOTES).parent.mkdir(exist_ok=True)
        (target / NOTES).write_text("An unrelated edit.\n")
    recorded(target, 2, 2, 0)
    commit(target, "Update Hard Eng")
    assert (debt_change.first_record_kind(target, base) == "sole") is alone
    for full in (False, True):
        if alone:
            debt.require_shrink(target, base, full=full)
        else:
            with pytest.raises(ValueError, match="holds the Hard Eng update alone"):
                debt.require_shrink(target, base, full=full)
