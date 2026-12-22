"""Invariant F of `features/backlog-batch-45/PLAN.md`: a record names the pictures of its own run, so a later head checks the capture record of each of them. The expected results are those of develop at `aa1445486`."""

import json
from collections.abc import Callable
from pathlib import Path
from typing import NamedTuple, cast

import look
import look_dispute
import look_records
import pytest
import ui_proof
from conftest import commit
from test_look_entries import KEYS, LABEL, Record, Scene, project, reviewer, scene

__all__ = ["project", "reviewer", "scene"]

Make = Callable[[str, bool], Scene]
CITE = "src/part-0.ts:1-1"
DISPROVED = "Premise: the cited line\nDISPUTE: disproved\nRelies on: cite 1 line 1"


class Case(NamedTuple):
    """A second run at one head that holds a picture by the read of an equal picture: the pictures of the first run, the new name of the first of them, the pictures of the second run, their measured values, and the picture with another value at the next head."""

    pattern: str
    first: list[int]
    moved: bool
    second: list[str]
    pixels: list[int]
    changed: str = ""


ONE, TWO, MOVED = "part-0.png", "part-1.png", "z-moved.png"
CASES = {
    "new-copy-changes": Case("a", [0], False, [ONE, TWO], [6, 6], TWO),
    "renamed-copy-changes": Case("a", [0], True, [MOVED, ONE], [6, 6], MOVED),
    "swapped-names": Case("a", [0], False, [ONE, TWO], [7, 6]),
    "renamed-beside-its-twin": Case("bba", [0, 1], True, ["part-2.png", MOVED], [8, 6]),
    "renamed-and-name-reused": Case("a", [0], True, [MOVED, ONE], [6, 7]),
}


def second_run(scene: Make, case: Case) -> tuple[Scene, list[Path], Record]:
    at = scene(case.pattern, False)
    at.capture()
    at.run([at.images[place] for place in case.first])
    old = at.images[0]
    data = old.read_bytes()
    if case.moved:
        old.with_suffix(".json").unlink()
        old.rename(old.with_name(MOVED))
        del at.pixels[old]
    images = [old.with_name(name) for name in case.second]
    for image, pixels in zip(images, case.pixels, strict=True):
        if not image.exists():
            image.write_bytes(data)
        at.pixels[image] = pixels
    at.capture()
    return at, images, at.run(images)


def next_head(at: Scene, case: Case, images: list[Path]) -> None:
    (at.project / "tests").mkdir()
    (at.project / "tests/test_part.py").write_text("def test_part() -> None: ...\n")
    at.head = commit(at.project, "a test")
    if case.changed:
        at.pixels[images[0].with_name(case.changed)] = 99
        at.capture()


@pytest.mark.parametrize("case", CASES.values(), ids=CASES)
def test_ship_ready_checks_the_capture_record_of_each_picture_of_the_run(
    scene: Make, case: Case
) -> None:
    at, images, record = second_run(scene, case)
    next_head(at, case, images)
    carried = look_records.carried_record(at.project, at.head, record)
    found = look_records.records_for(at.project, at.head)
    after = [image.read_bytes() for image in images]
    digests = sorted(look.sha256(data) for data in after)
    same = [
        each
        for each in found
        if sorted(str(i["sha256"]) for i in cast(list[Record], each["images"]))
        == digests
    ]
    problem = ui_proof.look_problem(
        at.project, at.head, look.block_text(record), after, "", "", ""
    )
    stopped = bool(case.changed)
    assert (carried is None, same == [], problem is not None) == (stopped,) * 3


@pytest.mark.parametrize("case", CASES.values(), ids=CASES)
def test_a_dispute_at_a_later_head_finds_the_record_only_while_each_picture_is_unchanged(
    scene: Make, case: Case, monkeypatch: pytest.MonkeyPatch
) -> None:
    at, images, record = second_run(scene, case)
    now = f"run-{at.reviewer.runs}"
    entries = cast(list[Record], record["images"])
    read = next((item for item in entries if item["read_at"] == now), entries[0])
    item = f"{read['name']}: {LABEL} [judgement]"
    rules = [f"Alignment: Fail — {item} Fix: move it."]
    failed = {**record, "outcome": "findings", "rules": rules}
    at.path(images).write_text(json.dumps(failed))
    next_head(at, case, images)

    def answered(*_: object) -> tuple[dict[str, str], str, str]:
        return dict.fromkeys(at.reviewer.frames, "now"), "session", DISPROVED

    monkeypatch.setattr(look_dispute, "run_first_reviewer", at.reviewer.first)
    monkeypatch.setattr(look_dispute, "folder_proof", answered)
    asked = ["--host", "codex", "--dispute", item, "--cite", CITE, *map(str, images)]
    if case.changed:
        with pytest.raises(ValueError, match="no findings record at this head"):
            look.look_command(at.project, asked)
    else:
        assert look.look_command(at.project, asked) == 0


@pytest.mark.parametrize(("pattern", "same"), KEYS)
def test_each_record_names_the_pictures_of_its_own_run(
    scene: Make, pattern: str, same: bool
) -> None:
    at = scene(pattern, same)
    at.capture()
    runs = [[image] for image in at.images]
    runs += [at.images, at.images[::-1]]
    for place, image in enumerate(at.images):
        moved = image.with_name(f"moved-{place}.png")
        copy = image.with_name(f"copy-{place}.png")
        runs += [[*at.images, copy], [moved, *at.images[place + 1 :], copy]]
        copy.write_bytes(image.read_bytes())
        moved.write_bytes(image.read_bytes())
        at.pixels |= {copy: at.pixels[image], moved: at.pixels[image]}
    at.capture()
    for images in runs:
        path = at.path(images)
        before = path.read_bytes() if path.exists() else b""
        record = at.run(images)
        names = [str(entry["file"]) for entry in cast(list[Record], record["images"])]
        wanted = [image.name for image in images]
        if path.read_bytes() == before:
            names, wanted = sorted(names), sorted(wanted)
        assert names == wanted
