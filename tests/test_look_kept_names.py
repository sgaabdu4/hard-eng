"""Invariant K of `features/backlog-batch-45/PLAN.md`: a run leaves the record of its head unwritten only when the stored file names are the names of its pictures. Else a later head looks up a file that is gone and takes the capture record of an equal picture."""

import json
from dataclasses import replace
from pathlib import Path
from types import SimpleNamespace
from typing import NamedTuple, cast

import look
import look_dispute
import look_records
import pytest
import shipping
import ui_proof
from conftest import commit
from test_look import PNG
from test_look_entries import (
    KEYS,
    LABEL,
    Record,
    Scene,
    project,
    reviewer,
    scene,
)
from test_look_facts import values
from test_look_record_files import CITE, DISPROVED, Make
from test_shipping import FakeGitHub, Fixture, _check, _pull
from test_ui_quality import (
    _UI_BODY,
    _UNDO,
    WIDTHS,
    ready,
    serve_attachments,
    ship_setup,
)

__all__ = ["project", "reviewer", "scene"]

MOVED = "z-moved"
DATA = PNG + b"a"
SOURCE = {"src/part-0.ts": "export const part = 0;\n"}


class Family(NamedTuple):
    """Pictures of equal bytes with their measured values at the first head, the one that gets a new name there, and the measured value that this one has at the next head."""

    pixels: dict[str, int]
    moved: str
    later: int


UNREAD = Family({"copy": 16, "mv": 16, "part": 6}, "mv", 99)
VALID = Family({"one": 6, "part": 16}, "part", 16)
FAMILIES = {"unread-change-stops": UNREAD, "valid-carry-passes": VALID}


def capture(folder: Path, head: str, pixels: dict[str, int]) -> list[Path]:
    """The pictures of equal bytes with their capture records at this head, and each page at the other widths; no other file stays."""
    folder.mkdir(parents=True, exist_ok=True)
    for old in folder.iterdir():
        old.unlink()
    for page, own in pixels.items():
        for width in WIDTHS:
            image = folder / f"{page}-{width}.png"
            image.write_bytes(DATA if width == WIDTHS[0] else image.name.encode())
            corner = {"at": "Chip", "px": own, "corners": [own] * 4, "clamped": False}
            record: Record = {
                "image": image.name,
                "sha256": look.sha256(image.read_bytes()),
                "route": "/account",
                "width": width,
                "findings": [],
                "commit": head,
                "dirty": False,
                "measured": values(radii=[corner]),
            }
            image.with_suffix(".json").write_text(json.dumps(record))
    return [folder / f"{page}-{WIDTHS[0]}.png" for page in pixels]


def looked(root: Path, head: str, images: list[Path]) -> tuple[Path, Record]:
    look.look_command(root, ["--host", "codex", *map(str, images)])
    digests = [look.sha256(image.read_bytes()) for image in images]
    path = look.record_path(root, head, digests)
    return path, cast(Record, json.loads(path.read_text()))


def renamed(family: Family, value: int) -> dict[str, int]:
    """The measured values with the new name in the place of the old one."""
    return {
        (MOVED if name == family.moved else name): (
            value if name == family.moved else own
        )
        for name, own in family.pixels.items()
    }


def rerun_after_the_rename(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, family: Family
) -> tuple[Fixture, FakeGitHub, Path, Record]:
    """A pull request whose pictures got a clean read, then the new name and a second run at the same head."""
    fixture, fake = ship_setup(tmp_path, monkeypatch, committed=SOURCE)
    folder = fixture.root / ".hard-eng/browser"
    looked(fixture.root, fixture.head, capture(folder, fixture.head, family.pixels))
    now = renamed(family, family.pixels[family.moved])
    images = capture(folder, fixture.head, now)
    path, record = looked(fixture.root, fixture.head, images)
    return fixture, fake, path, record


def at_a_later_head(fixture: Fixture, family: Family) -> tuple[Fixture, list[Path]]:
    """A commit that changes only a test, with new captures of the pictures."""
    root = fixture.root
    (root / "tests").mkdir(exist_ok=True)
    (root / "tests/test_part.py").write_text("def test_part() -> None: ...\n")
    later = replace(fixture, head=commit(root, "a test"))
    now = renamed(family, family.later)
    return later, capture(root / ".hard-eng/browser", later.head, now)


def as_findings(record: Record, name: str) -> Record:
    """The record with a counted Fail on this entry."""
    said = f"{name}: {LABEL} [judgement]"
    rules = [f"Alignment: Fail — {said} Fix: move it."]
    return {**record, "outcome": "findings", "rules": rules}


def disputed(root: Path, name: str, images: list[Path]) -> int:
    item = f"{name}: {LABEL} [judgement]"
    asked = ["--host", "codex", "--dispute", item, "--cite", CITE, *map(str, images)]
    return look.look_command(root, asked)


def answers(monkeypatch: pytest.MonkeyPatch) -> None:
    """The reviewer of a dispute opens each picture and says that the cited line disproves the item."""
    opened: dict[str, str] = {}

    def first(_host: str, folder: Path, *_: object) -> tuple[object, ...]:
        opened.update({image.name: "now" for image in folder.glob("image-*.png")})
        skipped: list[str] = []
        return "claude", False, SimpleNamespace(stdout=""), "", skipped

    def proof(*_: object) -> tuple[dict[str, str], str, str]:
        return opened, "session", DISPROVED

    monkeypatch.setattr(look_dispute, "run_first_reviewer", first)
    monkeypatch.setattr(look_dispute, "folder_proof", proof)


@pytest.mark.usefixtures("reviewer")
@pytest.mark.parametrize("family", FAMILIES.values(), ids=FAMILIES)
def test_ship_ready_after_a_rename_and_a_rerun_checks_the_renamed_picture(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, family: Family
) -> None:
    """The results are those of develop at `aa1445486`."""
    fixture, fake, _, record = rerun_after_the_rename(tmp_path, monkeypatch, family)
    later, _ = at_a_later_head(fixture, family)
    body = f"{_UI_BODY}\n{look.block_text(record)}\n{_UNDO}"
    fake.pulls[0] = _pull(later, body=body)
    fake.check_payload = [{"total_count": 1, "check_runs": [_check(later.head)]}]
    serve_attachments(monkeypatch, DATA)
    if family is VALID:
        ready(later.root, later)
        return
    with pytest.raises(shipping.ShippingError, match="Look review: no record for"):
        ready(later.root, later)


@pytest.mark.usefixtures("reviewer")
@pytest.mark.parametrize("family", FAMILIES.values(), ids=FAMILIES)
def test_a_dispute_after_a_rename_and_a_rerun_checks_the_renamed_picture(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, family: Family
) -> None:
    """The results are those of develop at `aa1445486`."""
    fixture, _, path, record = rerun_after_the_rename(tmp_path, monkeypatch, family)
    path.write_text(json.dumps(as_findings(record, "image-1.png")))
    later, images = at_a_later_head(fixture, family)
    answers(monkeypatch)
    if family is VALID:
        assert disputed(later.root, "image-1.png", images) == 0
        return
    with pytest.raises(ValueError, match="no findings record at this head"):
        disputed(later.root, "image-1.png", images)


def move(at: Scene, places: tuple[int, ...], value: int | None = None) -> list[Path]:
    """Give the pictures at these places new names, with the same measured value or with this one."""
    images = list(at.images)
    for place in places:
        old = images[place]
        images[place] = old.rename(old.with_name(f"{MOVED}-{place}.png"))
        old.with_suffix(".json").unlink()
        own = at.pixels.pop(old)
        at.pixels[images[place]] = own if value is None else value
    at.capture()
    return images


def files(record: Record) -> list[str]:
    return sorted(str(item["file"]) for item in entries(record))


def entries(record: Record) -> list[Record]:
    return cast(list[Record], record["images"])


def without_names(record: Record) -> Record:
    named = ("file", "read_as")
    images = [
        {key: value for key, value in item.items() if key not in named}
        for item in entries(record)
    ]
    return {**record, "images": images}


ENDS: dict[str, tuple[str, list[str]]] = {
    "clean, each picture has its read": ("clean", []),
    "findings": ("findings", []),
    "clean, one read is missing, the reviewer gives no answer": ("no pass", []),
    "clean, --all, the reviewer gives no answer": ("clean", ["--all"]),
}


@pytest.mark.parametrize(("state", "extra"), ENDS.values(), ids=ENDS)
@pytest.mark.parametrize("same", [True, False], ids=["one-key", "own-keys"])
def test_a_run_that_keeps_the_verdict_after_a_rename_saves_only_the_new_names(
    scene: Make,
    monkeypatch: pytest.MonkeyPatch,
    same: bool,
    state: str,
    extra: list[str],
) -> None:
    at = scene("aab", same)
    at.capture()
    at.reviewer.repeat = {PNG + b"b"} if state == "findings" else set()
    before = at.run(at.images)
    path = at.path(at.images)
    if state == "no pass":
        entries(before)[0]["passes"] = []
        path.write_text(json.dumps(before))
    images = move(at, (1, 2))
    at.reviewer.frames = {}

    def silent(*_: object) -> tuple[object, ...]:
        skipped: list[str] = []
        return "claude", False, None, "no answer", skipped

    if state == "no pass" or extra:
        monkeypatch.setattr(look, "run_first_reviewer", silent)
    look.look_command(at.project, ["--host", "codex", *extra, *map(str, images)])
    after = cast(Record, json.loads(path.read_text()))
    assert files(after) == sorted(image.name for image in images)
    assert without_names(after) == without_names(before)
    assert look_records.failing_images(after) == look_records.failing_images(before)
    assert at.reviewer.frames == {}


def test_a_run_with_the_stored_names_leaves_the_record_as_it_is(scene: Make) -> None:
    at = scene("aab", False)
    at.capture()
    at.run(at.images)
    before = at.path(at.images).read_bytes()
    at.run(at.images[::-1])
    assert at.path(at.images).read_bytes() == before


def test_equal_pictures_that_swap_captures_ask_no_second_verdict_of_a_findings_head(
    scene: Make,
) -> None:
    """The result is that of develop at `aa1445486`."""
    at = scene("aa", False)
    at.capture()
    at.reviewer.repeat = {PNG + b"a"}
    before = at.run(at.images)
    one, two = at.images
    at.pixels = {one: at.pixels[two], two: at.pixels[one]}
    at.capture()
    at.reviewer.repeat = set()
    at.reviewer.frames = {}
    assert (at.run(at.images), at.reviewer.frames) == (before, {})


@pytest.mark.parametrize(
    ("pattern", "same"), [("ab", True), ("aa", True), ("aa", False)]
)
def test_a_renamed_picture_beside_a_new_one_is_carried_from_its_own_head(
    scene: Make, pattern: str, same: bool
) -> None:
    """Closed end (b) of the plan: no finished run at this head read the picture under its new name."""
    at = scene(pattern, same)
    at.capture()
    at.run(at.images)
    images = move(at, (1,))
    at.run(images)
    new = images[0].with_name("new.png")
    new.write_bytes(PNG + b"new")
    at.pixels[new] = 6
    at.capture()
    found = entries(at.run([*images, new]))
    assert [item.get("carried_from") for item in found] == [None, at.head, None]


def test_a_rename_in_another_order_keeps_the_dispute_and_the_item_of_each_picture(
    scene: Make,
) -> None:
    at = scene("abc", True)
    at.capture()
    record = at.run(at.images)
    item = {"rule": "Alignment", "reason": "new in a closing read"}
    record["not_counted"] = [{**item, "item": f"image-1.png: {LABEL}"}]
    record["disputes"] = [{**at.dispute(0, "holds"), "places": [1]}]
    at.path(at.images).write_text(json.dumps(record))
    images = move(at, (2,))[::-1]
    after = at.run(images)
    assert [entry["file"] for entry in entries(after)] == [i.name for i in images]
    assert after["not_counted"] == [{**item, "item": f"image-3.png: {LABEL}"}]
    assert after["disputes"] == [{**at.dispute(0, "holds"), "places": [3]}]


def test_names_that_move_along_equal_pictures_ask_no_second_verdict_of_a_findings_head(
    scene: Make,
) -> None:
    at = scene("aa", False)
    at.capture()
    at.reviewer.repeat = {PNG + b"a"}
    before = at.run(at.images)
    one, two = at.images
    last = two.rename(two.with_name(f"{MOVED}.png"))
    one.rename(two)
    one.with_suffix(".json").unlink()
    at.pixels = {two: at.pixels[one], last: at.pixels[two]}
    at.capture()
    at.reviewer.repeat = set()
    at.reviewer.frames = {}
    after = at.run([two, last])
    assert [item["file"] for item in entries(after)] == [two.name, last.name]
    assert (without_names(after), at.reviewer.frames) == (without_names(before), {})


def test_a_dispute_at_the_head_of_a_rename_names_the_renamed_picture(
    scene: Make, monkeypatch: pytest.MonkeyPatch
) -> None:
    at = scene("ab", True)
    at.capture()
    at.reviewer.repeat = {PNG + b"b"}
    at.run(at.images)
    images = move(at, (1,))
    at.run(images)
    names = sorted(image.name for image in images)
    answers(monkeypatch)
    with pytest.raises(ValueError, match="dispute"):
        disputed(at.project, "image-9.png", images)
    assert files(json.loads(at.path(images).read_text())) == names
    assert disputed(at.project, "image-2.png", images) == 0
    assert files(json.loads(at.path(images).read_text())) == names


def test_a_new_item_on_a_renamed_picture_counts_at_a_later_head(scene: Make) -> None:
    """The result is that of develop at `aa1445486`: the read under the earlier name does not make the first read of other bytes a closing read."""
    at = scene("a", True)
    at.capture()
    at.run(at.images)
    images = move(at, (0,))
    at.run(images)
    images[0].write_bytes(PNG + b"drawn again")
    at.reviewer.repeat = {images[0].read_bytes()}
    (at.project / "notes.txt").write_text("a change that no picture shows\n")
    at.head = commit(at.project, "notes")
    at.capture()
    later = at.run(images)
    assert (later["outcome"], "not_counted" in later) == ("findings", False)


def places(pattern: str) -> list[tuple[int, ...]]:
    every = tuple(range(len(pattern)))
    return [*((place,) for place in every), *([every] if len(every) > 1 else [])]


MOVES = [(*key, moved) for key in KEYS for moved in places(key[0])]


@pytest.mark.parametrize("value", [None, 50], ids=["kept", "changed"])
@pytest.mark.parametrize(("pattern", "same", "moved"), MOVES)
def test_after_a_rename_and_a_run_no_changed_picture_passes_unread(
    scene: Make,
    monkeypatch: pytest.MonkeyPatch,
    pattern: str,
    same: bool,
    moved: tuple[int, ...],
    value: int | None,
) -> None:
    at = scene(pattern, same)
    at.capture()
    at.run(at.images)
    images = move(at, moved, value)
    record = at.run(images)
    assert files(record) == sorted(image.name for image in images)
    path, after = at.path(images), [image.read_bytes() for image in images]
    (at.project / "tests").mkdir()
    (at.project / "tests/test_part.py").write_text("def test_part() -> None: ...\n")
    at.head = commit(at.project, "a test")
    answers(monkeypatch)
    clean, own = json.dumps(record), dict(at.pixels)
    frame = str(next(i["name"] for i in entries(record) if "carried_from" not in i))
    passed: list[object] = []
    for changed in (None, *images):
        at.pixels = {**own, **({changed: 99} if changed else {})}
        at.capture()
        path.write_text(clean)
        problem = ui_proof.look_problem(
            at.project, at.head, look.block_text(record), after, "", "", ""
        )
        path.write_text(json.dumps(as_findings(record, frame)))
        try:
            answer: object = disputed(at.project, frame, images)
            at.path(images).unlink()
        except ValueError as error:
            answer = str(error)
        passed += [(changed, problem is None, answer == 0)]
    assert passed == [(None, True, True), *((image, False, False) for image in images)]
