"""A judgement item whose element lies in pixels that the head picture and the base capture share does not count; every item that this cannot show counts as before."""

import json
import random
import zlib
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path

import pytest
import ui_measure
from png_reader import paeth
from test_look import (
    install_agent,
    look_project,
    make_images,
    next_head,
    run_look,
)
from test_look_ends import branch_off, not_counted
from test_look_facts import text_fact, values
from test_look_findings_cover import answer

project = pytest.fixture(look_project)

SAMPLES = {0: 1, 2: 3, 4: 2, 6: 4}
WIDTH, HEIGHT = 390, 200
TOP = [10, 10, 100, 20]
BOTTOM = [10, 150, 100, 20]
SAME = "same on the base"
OLD_ITEM = "image-1.png: Order 1 [judgement] looks off"
NEW_ITEM = "image-1.png: Order 9 [judgement] looks off"


def filtered(kind: int, row: bytes, above: bytes, step: int) -> bytes:
    out = bytearray()
    for x, byte in enumerate(row):
        left = row[x - step] if x >= step else 0
        corner = above[x - step] if x >= step else 0
        guess = (
            0,
            left,
            above[x],
            (left + above[x]) // 2,
            paeth(left, above[x], corner),
        )
        out.append((byte - guess[kind]) % 256)
    return bytes(out)


def png(
    rows: list[bytes],
    width: int,
    colour: int = 2,
    filters: tuple[int, ...] = (0, 1, 2, 3, 4),
    interlace: int = 0,
) -> bytes:
    step = SAMPLES[colour]
    above, raw = bytes(width * step), bytearray()
    for y, row in enumerate(rows):
        kind = filters[y % len(filters)]
        raw += bytes([kind]) + filtered(kind, row, above, step)
        above = row

    def chunk(name: bytes, body: bytes) -> bytes:
        check = zlib.crc32(name + body).to_bytes(4)
        return len(body).to_bytes(4) + name + body + check

    header = width.to_bytes(4) + len(rows).to_bytes(4)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header + bytes([8, colour, 0, 0, interlace]))
        + chunk(b"IDAT", zlib.compress(bytes(raw)))
        + chunk(b"IEND", b"")
    )


def page(height: int, changed: tuple[tuple[int, int], ...] = ()) -> list[bytes]:
    """Rows of a patterned picture, with these pixels changed."""
    rows = [
        bytearray((x // 3 * 7 + y * 3) % 251 for x in range(WIDTH * 3))
        for y in range(height)
    ]
    for x, y in changed:
        rows[y][x * 3] ^= 1
    return [bytes(row) for row in rows]


def item(name: str, box: list[int], cut: str = "", cover: str = "") -> list[object]:
    return [name, 0, *box, cut, cover]


ITEMS = [item("Order 1", TOP), item("Order 9", BOTTOM)]


def capture(
    project: Path,
    image: Path,
    items: list[list[object]],
    window: int = HEIGHT,
    unmoved: bool = True,
) -> None:
    view = {"window": [WIDTH, window], "items": items, "coverRule": 1}
    measured = values(texts=[text_fact("Order 1", align="start", centred=False)])
    measured["view"] = view
    record = ui_measure.write_record(
        project, image, WIDTH, [], "/orders", measured=measured
    )
    if unmoved:
        data = json.loads(record.read_text())
        record.write_text(json.dumps({**data, "unmoved": True}))


@dataclass(frozen=True)
class Setup:
    """How the base capture and the head capture of `screens` differ."""

    changed: tuple[tuple[int, int], ...] = ((20, 160),)
    base_items: list[list[object]] | None = None
    head_items: list[list[object]] | None = None
    window: int = HEIGHT
    unmoved: bool = True
    design: bool = False
    base: Callable[[Path], None] | None = None
    base_picture: bytes = b""
    rows: list[bytes] | None = None


def screens(project: Path, setup: Setup = Setup()) -> list[Path]:
    """A base capture of the page on the base branch, then a capture of the changed page on the branch. `setup.base` then changes the base capture."""
    if setup.design:
        (project / "DESIGN.md").write_text("# Design\n\nCards are plain.\n")
    branch_off(project)
    images = make_images(project, 1)
    before = images[0].with_name("before-0.png")
    before.write_bytes(setup.base_picture or png(page(HEIGHT), WIDTH))
    capture(project, before, setup.base_items or ITEMS, setup.window)
    if setup.base:
        setup.base(before)
    if setup.design:
        (project / "DESIGN.md").write_text("# Design\n\nCards have a rule above.\n")
    next_head(project)
    images[0].write_bytes(png(setup.rows or page(HEIGHT, setup.changed), WIDTH))
    capture(project, images[0], setup.head_items or ITEMS, setup.window, setup.unmoved)
    return images


def read(tmp_path: Path, project: Path, images: list[Path], items: str) -> list[str]:
    """The items that this read did not count, each as the same as on the base."""
    install_agent(tmp_path, "claude", 1, answer(1, items))
    record = run_look(project, "claude", images)
    assert {entry["reason"] for entry in not_counted(record)} <= {SAME}
    return [str(entry["item"]) for entry in not_counted(record)]


def test_a_change_elsewhere_leaves_an_old_item_not_counted(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    images = screens(project)
    assert read(tmp_path, project, images, f"{OLD_ITEM}; {NEW_ITEM}") == [OLD_ITEM]
    assert f"{OLD_ITEM} ({SAME})" in capsys.readouterr().out


def gone(before: Path) -> None:
    before.unlink()


def redrawn(before: Path) -> None:
    before.write_bytes(png(page(HEIGHT, ((300, 5),)), WIDTH))


def taller_window(before: Path) -> None:
    record = before.with_suffix(".json")
    data = json.loads(record.read_text())
    data["measured"]["view"]["window"] = [WIDTH, HEIGHT + 50]
    record.write_text(json.dumps(data))


LONG = page(600)


def taller(at: int, rows: int = 30, window: int = 100) -> Setup:
    """A long page to which the change adds rows at this height, or from which it takes them."""
    added = [bytes([9]) * (WIDTH * 3)] * rows
    head = LONG[:at] + added + LONG[at - min(rows, 0) :]
    return Setup(base_picture=png(LONG, WIDTH), rows=head, window=window)


SECOND: list[list[object]] = [*ITEMS, ["Order 1", 1, 200, 150, 100, 20, "", ""]]
NUMBERED: list[list[object]] = [item("Order #12", TOP), item("Order", BOTTOM)]
CASES: dict[str, tuple[Setup, str, bool]] = {
    "a change 9 px under the box": (Setup(changed=((20, 38),)), OLD_ITEM, False),
    "a change 9 px right of the box": (Setup(changed=((118, 15),)), OLD_ITEM, False),
    "a change 8 px under the box": (Setup(changed=((20, 37),)), OLD_ITEM, True),
    "a change 8 px right of the box": (Setup(changed=((117, 15),)), OLD_ITEM, True),
    "a change 8 px above the box": (Setup(changed=((20, 2),)), OLD_ITEM, True),
    "a change in the box": (Setup(changed=((20, 15),)), OLD_ITEM, True),
    "no measured box has the element name": (
        Setup(),
        "image-1.png: Footer [judgement] looks off",
        True,
    ),
    "the element moved": (
        Setup(base_items=[item("Order 1", [10, 40, 100, 20]), ITEMS[1]]),
        OLD_ITEM,
        True,
    ),
    "the element was added": (Setup(base_items=[ITEMS[1]]), OLD_ITEM, True),
    "the element was removed": (Setup(head_items=[ITEMS[1]]), OLD_ITEM, True),
    "no base capture": (
        Setup(base=lambda path: path.with_suffix(".json").unlink()),
        OLD_ITEM,
        True,
    ),
    "the base picture is gone": (Setup(base=gone), OLD_ITEM, True),
    "the base picture has other bytes": (Setup(base=redrawn), OLD_ITEM, True),
    "the base picture has another width": (
        Setup(base_picture=png([row[:-3] for row in page(HEIGHT)], WIDTH - 1)),
        OLD_ITEM,
        True,
    ),
    "the base picture is interlaced": (
        Setup(base_picture=png(page(HEIGHT), WIDTH, interlace=1)),
        OLD_ITEM,
        True,
    ),
    "the head capture does not say unmoved": (Setup(unmoved=False), OLD_ITEM, True),
    "an inner box cuts the element": (
        Setup(
            base_items=[item("Order 1", TOP, cut="List"), ITEMS[1]],
            head_items=[item("Order 1", TOP, cut="List"), ITEMS[1]],
        ),
        OLD_ITEM,
        True,
    ),
    "a cover that the base has too": (
        Setup(
            base_items=[item("Order 1", TOP, cover="Banner"), ITEMS[1]],
            head_items=[item("Order 1", TOP, cover="Banner"), ITEMS[1]],
        ),
        OLD_ITEM,
        False,
    ),
    "a cover that the base does not have": (
        Setup(head_items=[item("Order 1", TOP, cover="Banner"), ITEMS[1]]),
        OLD_ITEM,
        True,
    ),
    "a longer page, equal where a fixed element is drawn": (
        Setup(window=100),
        OLD_ITEM,
        False,
    ),
    "a longer page, changed where a fixed element is drawn": (
        Setup(window=100, changed=((20, 115),)),
        OLD_ITEM,
        True,
    ),
    "rows added far below the element": (taller(400), OLD_ITEM, False),
    "rows removed far below the element": (taller(400, -30), OLD_ITEM, False),
    "rows added far below an element under the first window": (
        taller(400),
        NEW_ITEM,
        False,
    ),
    "rows added above the element": (taller(2), OLD_ITEM, True),
    "rows added right under the element": (taller(33), OLD_ITEM, True),
    "rows added at the end, right under the element": (
        Setup(
            base_picture=png(LONG[:175], WIDTH),
            rows=[*LONG[:175], *[bytes(WIDTH * 3)] * 30],
            window=100,
        ),
        NEW_ITEM,
        True,
    ),
    "rows added where a fixed element is drawn": (taller(520), OLD_ITEM, True),
    "the note names an element that changed": (
        Setup(),
        "image-1.png: Order 1 [judgement] crowds Order 9",
        True,
    ),
    "the note names an element that did not change": (
        Setup(changed=((300, 90),)),
        "image-1.png: Order 1 [judgement] crowds Order 9",
        False,
    ),
    "a second element of the name changed": (
        Setup(base_items=SECOND, head_items=SECOND, changed=((220, 160),)),
        OLD_ITEM,
        True,
    ),
    "a number key of a second element whose name stayed": (
        Setup(base_items=SECOND, head_items=SECOND),
        "image-1.png: Order 1 #2 [judgement] looks off",
        False,
    ),
    "a name that ends in a number sign is not read as another element": (
        Setup(base_items=NUMBERED, head_items=NUMBERED, changed=((20, 15),)),
        "image-1.png: Order #12 [judgement] looks off",
        True,
    ),
    "the base window has another height": (
        Setup(base=lambda path: taller_window(path)),
        OLD_ITEM,
        True,
    ),
    "a design file differs from the base": (Setup(design=True), OLD_ITEM, True),
    "an item of a measured kind": (
        Setup(),
        "image-1.png: Order 1 [align] the order is not centred",
        True,
    ),
}


@pytest.mark.parametrize(("setup", "said", "counted"), CASES.values(), ids=CASES)
def test_an_item_that_the_rule_cannot_place_in_equal_pixels_counts(
    tmp_path: Path,
    project: Path,
    setup: Setup,
    said: str,
    counted: bool,
) -> None:
    images = screens(project, setup)
    assert read(tmp_path, project, images, said) == ([] if counted else [said])


@pytest.mark.parametrize("colour", SAMPLES)
@pytest.mark.parametrize(
    "filters",
    [(0,), (1,), (2,), (3,), (4,), (1, 2, 4, 2, 3), (0, 4, 4, 3, 2, 2, 1)],
    ids=str,
)
def test_the_compare_finds_each_differing_row_of_any_filter(
    colour: int, filters: tuple[int, ...]
) -> None:
    from look_region import differing_rows, scan_of

    width, height, step = 23, 40, SAMPLES[colour]
    dice = random.Random(colour * 100 + sum(filters))
    before = [dice.randbytes(width * step) for _ in range(height)]
    before[5:9] = [before[4]] * 4
    after = list(before)
    for y in (0, 6, 7, 19, 39):
        row = bytearray(after[y])
        row[dice.randrange(width * step)] ^= 128
        after[y] = bytes(row)
    after[25] = bytes(width * step)
    for head_filters in (filters, filters[::-1], (4, 1, 2)):
        base = scan_of(png(before, width, colour, filters))
        head = scan_of(png(after, width, colour, head_filters))
        assert base and head
        assert differing_rows(base, head) == {
            y: (before[y], after[y]) for y in (0, 6, 7, 19, 25, 39)
        }
    whole = png(before, width, colour, filters)
    assert scan_of(whole[:-30]) is None
    assert scan_of(b"\x89PNG\r\n\x1a\n" + bytes(40)) is None


def test_a_dirty_base_capture_is_not_a_base(tmp_path: Path, project: Path) -> None:
    def dirtied(before: Path) -> None:
        record = before.with_suffix(".json")
        record.write_text(record.read_text().replace('"dirty": false', '"dirty": true'))

    images = screens(project, Setup(base=dirtied))
    assert read(tmp_path, project, images, OLD_ITEM) == []
