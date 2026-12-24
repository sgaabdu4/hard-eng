"""The drag probe fails a list that moves its other items, and its record names the page's host."""

import json
from pathlib import Path
from types import ModuleType
from urllib.parse import urlsplit

import pytest
import ui_drag_probe
from test_browser import site
from test_ui_drag_probe import GOOD, frame, good_log, run_drag
from ui_drag_probe import Log, drag_faults

__all__ = ["site"]

FAULT = "other than making room"
# Item 1 is dragged to place 3 of a list of five rows; rows differ in height.
ROWS = [
    [16.0, 100.0, 300.0, 56.0],
    [16.0, 156.0, 300.0, 56.0],
    [16.0, 212.0, 300.0, 80.0],
    [16.0, 292.0, 300.0, 40.0],
    [16.0, 332.0, 300.0, 56.0],
]
# A grid of three tiles by two; tile 1 is dragged to place 4.
TILES = [
    [16.0 + 100 * column, 100.0 + 100 * row, 90.0, 90.0]
    for row in range(2)
    for column in range(3)
]


def moved(box: list[float], x: float = 0, y: float = 0) -> list[float]:
    return [box[0] + x, box[1] + y, box[2], box[3]]


def judged(
    slots: list[list[float]],
    at: int,
    aim: int,
    held: list[list[float]],
    settled: list[list[float]],
    markers: list[list[float]] | None = None,
) -> list[str]:
    """The move faults of a drag whose other items go from `slots` to `held`, then to `settled`."""
    others = slots[:at] + slots[at + 1 :]
    log: Log = good_log()
    log["start"]["item"] = slots[at]
    log["order"] = [at, aim, aim]
    log["markers"] = markers or []
    log["frames"] = [
        frame(False, None, [slots[at]], sibs=others),
        *[frame(True, [40.0, 220.0], [slots[at]], sibs=held)] * 3,
        *[frame(False, [40.0, 330.0], [slots[aim]], sibs=settled, anims=1)] * 3,
    ]
    return [fault for fault in drag_faults(log) if FAULT in fault]


# Rows 2 and 3 go up by the dragged row's height; rows 0 and 4 stay.
ROOM = [ROWS[0], moved(ROWS[2], y=-56), moved(ROWS[3], y=-56), ROWS[4]]
STILL = ROWS[:1] + ROWS[2:]
# Chips of one row, each of its own width; chip 0 is dragged to place 2.
CHIPS = [
    [16.0, 100.0, 90.0, 40.0],
    [106.0, 100.0, 40.0, 40.0],
    [146.0, 100.0, 40.0, 40.0],
]
CHIPS_ROOM = [moved(CHIPS[1], x=-90), moved(CHIPS[2], x=-90)]
GRID_ROOM = [TILES[0], TILES[1], TILES[2], TILES[3], TILES[5]]


@pytest.mark.parametrize(
    ("slots", "at", "aim", "held", "settled"),
    [
        (ROWS, 1, 3, ROOM, ROOM),
        (ROWS, 1, 3, STILL, ROOM),
        (
            ROWS,
            3,
            1,
            [ROWS[0], moved(ROWS[1], y=40), moved(ROWS[2], y=40), ROWS[4]],
            [ROWS[0], moved(ROWS[1], y=40), moved(ROWS[2], y=40), ROWS[4]],
        ),
        (TILES, 1, 4, GRID_ROOM, GRID_ROOM),
        (CHIPS, 0, 2, CHIPS_ROOM, CHIPS_ROOM),
        (ROWS, 1, 3, [ROWS[0], [0.0, 0.0, 0.0, 0.0], *ROOM[2:]], ROOM),
    ],
    ids=[
        "room made",
        "drop marker",
        "upwards",
        "grid tiles wrap",
        "chips of other widths",
        "replaced row",
    ],
)
def test_items_that_make_room_are_no_fault(
    slots: list[list[float]],
    at: int,
    aim: int,
    held: list[list[float]],
    settled: list[list[float]],
) -> None:
    assert judged(slots, at, aim, held, settled) == []


@pytest.mark.parametrize(
    ("held", "settled"),
    [
        ([moved(box, y=30) for box in STILL], ROOM),
        ([moved(ROWS[0], y=-30), *ROOM[1:]], ROOM),
        (ROOM, [*ROOM[:3], moved(ROWS[4], y=30)]),
        (ROOM, [*ROOM[:3], moved(ROWS[4], y=-56)]),
    ],
    ids=[
        "a row loads above during the drag",
        "an item above moves mid-drag",
        "a row after the target ends lower",
        "a row after the target ends higher",
    ],
)
def test_an_item_that_moves_for_another_reason_is_a_fault(
    held: list[list[float]], settled: list[list[float]]
) -> None:
    assert judged(ROWS, 1, 3, held, settled)


def column(*heights: float, gap: float = 0) -> list[list[float]]:
    top = 100.0
    boxes: list[list[float]] = []
    for height in heights:
        boxes.append([16.0, top, 300.0, height])
        top += height + gap
    return boxes


def shifted(
    slots: list[list[float]], at: int, offsets: dict[int, float]
) -> list[list[float]]:
    """The items other than the one at `at`, each moved down by its offset."""
    return [moved(box, y=offsets.get(i, 0)) for i, box in enumerate(slots) if i != at]


def placed(
    slots: list[list[float]], at: int, places: dict[int, int]
) -> list[list[float]]:
    """The items other than the one at `at`, some of them moved to the slot of another."""
    return [slots[places.get(i, i)] for i in range(len(slots)) if i != at]


LAST_TALL = column(56, 56, 56, 56, 100)
LAST_UP = shifted(LAST_TALL, 4, dict.fromkeys(range(4), 100))
SPACED = column(56, 56, 56, 56, 56, gap=12)
EVEN = column(56, 56, 56, 56, 56)
LINE = [300.0, 2.0, 0.0, 0.0]
FULL = [300.0, 56.0, 0.0, 0.0]
# A template or a hidden input is a child of the list with no box.
NONE = [0.0, 0.0, 0.0, 0.0]
BOXLESS = [*ROWS[:2], NONE, *ROWS[2:]]
BOXLESS_ROOM = [ROOM[0], NONE, *ROOM[1:]]
TILE = [90.0, 90.0, 0.0, 0.0]
# A full placeholder before tile 4 while the dimmed tile 1 stays: tiles 4 and 5 go one cell on.
NEXT_CELL = [*TILES[:1], *TILES[2:4], TILES[5], moved(TILES[3], y=100)]


@pytest.mark.parametrize(
    ("slots", "at", "aim", "held", "settled", "markers"),
    [
        (LAST_TALL, 4, 0, LAST_UP, LAST_UP, []),
        (SPACED, 1, 3, shifted(SPACED, 1, {4: 14}), shifted(SPACED, 1, {}), [LINE]),
        (EVEN, 1, 3, shifted(EVEN, 1, {4: 56}), shifted(EVEN, 1, {}), [FULL]),
        (
            EVEN,
            1,
            3,
            shifted(EVEN, 1, {4: 14}),
            shifted(EVEN, 1, {}),
            [[300.0, 2.0, 0.0, 12.0]],
        ),
        (TILES, 1, 3, NEXT_CELL, placed(TILES, 1, {}), [TILE]),
        (BOXLESS, 1, 4, BOXLESS_ROOM, BOXLESS_ROOM, []),
        (EVEN, 1, 3, placed(EVEN, 1, {3: 1}), placed(EVEN, 1, {3: 1}), []),
        (EVEN, 1, 3, placed(EVEN, 1, {2: 1}), placed(EVEN, 1, {3: 1}), []),
    ],
    ids=[
        "the taller last item goes up",
        "a drop line in the list",
        "a placeholder with the dimmed item in place",
        "a drop line with its own margins",
        "a placeholder tile in a grid",
        "a child with no box",
        "a swap",
        "a swap that passes over a row",
    ],
)
def test_room_made_for_any_item_marker_or_swap_is_no_fault(
    slots: list[list[float]],
    at: int,
    aim: int,
    held: list[list[float]],
    settled: list[list[float]],
    markers: list[list[float]],
) -> None:
    assert judged(slots, at, aim, held, settled, markers) == []


@pytest.mark.parametrize(
    ("slots", "at", "aim", "held", "markers"),
    [
        (LAST_TALL, 4, 0, [moved(LAST_TALL[0], y=160), *LAST_UP[1:]], []),
        (SPACED, 1, 3, shifted(SPACED, 1, {4: 40}), [LINE]),
        (EVEN, 1, 3, shifted(EVEN, 1, {4: 90}), [FULL]),
        (TILES, 1, 3, [*NEXT_CELL[:4], moved(TILES[5], x=-200, y=100)], [TILE]),
        (
            BOXLESS,
            1,
            4,
            [ROOM[0], NONE, moved(ROWS[2], x=-10, y=-100), *ROOM[2:]],
            [],
        ),
        (EVEN, 1, 3, placed(EVEN, 1, {3: 1, 4: 0}), []),
        (EVEN, 1, 3, placed(EVEN, 1, {4: 1}), []),
    ],
    ids=[
        "past the dragged item's size",
        "past the drop line",
        "past the placeholder",
        "two tiles past the placeholder",
        "a row moves beside a child with no box",
        "a swap that moves a second row",
        "a row that is not the target takes the start place",
    ],
)
def test_a_move_past_the_room_is_a_fault(
    slots: list[list[float]],
    at: int,
    aim: int,
    held: list[list[float]],
    markers: list[list[float]],
) -> None:
    assert judged(slots, at, aim, held, held, markers)


# Chips of other widths on two lines; a new order wraps them again.
WRAPPED = [
    [16.0, 100.0, 120.0, 40.0],
    [136.0, 100.0, 200.0, 40.0],
    [16.0, 140.0, 250.0, 40.0],
    [266.0, 140.0, 60.0, 40.0],
]
REWRAPPED = [[16.0, 100.0, 200.0, 40.0], [216.0, 100.0, 60.0, 40.0], WRAPPED[0]]


def test_wrapped_items_of_other_sizes_are_not_judged_and_named() -> None:
    assert judged(WRAPPED, 0, 2, REWRAPPED, REWRAPPED) == []
    log = good_log()
    for slots, named in (
        (WRAPPED, True),
        (ROWS, False),
        (TILES, False),
        (CHIPS, False),
    ):
        log["start"]["item"], log["order"] = slots[0], [0, 1, 1]
        log["frames"] = [frame(False, None, [], sibs=slots[1:])]
        assert bool(ui_drag_probe.not_judged(log)) == named


def marker_page(kept: bool) -> str:
    """The GOOD list with a drop line before row 9 during the drag; `kept` leaves it, as a row that loads."""
    body = GOOD.replace(
        'li.classList.add("lift");',
        'li.classList.add("lift"); document.getElementById("i9").insertAdjacentHTML('
        '"beforebegin", \'<li class=mark style="height:2px;margin:12px 0"></li>\');',
    )
    if kept:
        return body
    return body.replace(
        "const { li, from, over } = held; held = null;",
        'const { li, from, over } = held; held = null; document.querySelector(".mark").remove();',
    )


@pytest.mark.parametrize(
    ("kept", "failed"), [(False, False), (True, True)], ids=["line", "loaded row"]
)
def test_a_drop_line_is_allowed_and_a_row_that_stays_is_not(
    tmp_path: Path, site: str, browser: ModuleType, kept: bool, failed: bool
) -> None:
    _, found, _ = run_drag(tmp_path, site, browser, marker_page(kept), "--to", "#i7")
    assert bool([fault for fault in found if FAULT in fault]) == failed, found


LOADING = GOOD.replace(
    'li.classList.add("lift");',
    'li.classList.add("lift"); document.getElementById("i9").style.height = "90px";',
)


@pytest.mark.parametrize(
    ("body", "failed"), [(GOOD, False), (LOADING, True)], ids=["still", "loading"]
)
def test_the_drag_record_holds_the_host_and_a_loading_list_fails(
    tmp_path: Path, site: str, browser: ModuleType, body: str, failed: bool
) -> None:
    _, found, _ = run_drag(tmp_path, site, browser, body, "--to", "#i7")
    record = json.loads((tmp_path / ".hard-eng/browser/photos-drag.json").read_text())
    assert record["host"] == urlsplit(site).netloc
    assert record["not_judged"] == []
    assert bool([fault for fault in found if FAULT in fault]) == failed, found


def dropped(open_it: str, close_it: str) -> str:
    """The GOOD list with a drop place before row 8 that opens on the press and may close on the drop."""
    body = GOOD.replace(
        "let held = null;",
        'document.getElementById("i8").insertAdjacentHTML("beforebegin", "<div class=slot></div>");'
        ' const slot = document.querySelector(".slot"), next = document.getElementById("i8"); let held = null;',
    )
    body = body.replace(
        'li.classList.add("lift");', f'li.classList.add("lift"); {open_it};'
    )
    return body.replace(
        "const { li, from, over } = held; held = null;",
        f"const {{ li, from, over }} = held; held = null; {close_it};",
    )


OPENINGS = {
    f"a slot of {size} px": (
        f'slot.style.height = "{size}px"',
        'slot.style.height = ""',
    )
    for size in (16, 24, 40, 56)
} | {
    "a margin on a row": ('next.style.marginTop = "40px"', 'next.style.marginTop = ""'),
    "padding on a row": (
        'next.style.paddingTop = "40px"',
        'next.style.paddingTop = ""',
    ),
    "a hidden drop place": (
        'slot.style.cssText = "display:block;height:40px"',
        'slot.style.cssText = ""',
    ),
    "padding on the list": (
        'list.style.paddingTop = "24px"',
        'list.style.paddingTop = ""',
    ),
}


@pytest.mark.parametrize("closes", [True, False], ids=["closes", "stays open"])
@pytest.mark.parametrize("case", OPENINGS)
def test_a_drop_place_that_grows_is_room_only_when_it_closes(
    tmp_path: Path, site: str, browser: ModuleType, case: str, closes: bool
) -> None:
    open_it, close_it = OPENINGS[case]
    body = dropped(open_it, close_it if closes else "")
    if case == "a hidden drop place":
        body = body.replace("</style>", ".slot{display:none}</style>")
    _, found, _ = run_drag(tmp_path, site, browser, body, "--to", "#i7")
    assert bool([fault for fault in found if FAULT in fault]) != closes, found


def test_a_log_with_no_frames_keeps_its_record() -> None:
    log = good_log()
    log["frames"] = []
    assert ui_drag_probe.not_judged(log) == []
    assert any("no held pointer frame" in fault for fault in drag_faults(log))


# The dragged row holds its space above it only.
ABOVE = [
    [16.0, 100.0, 300.0, 56.0],
    [16.0, 172.0, 300.0, 56.0],
    [16.0, 228.0, 300.0, 56.0],
    [16.0, 284.0, 300.0, 56.0],
    [16.0, 340.0, 300.0, 56.0],
]
REVERSED = EVEN[::-1]


@pytest.mark.parametrize(
    ("slots", "step"),
    [(ABOVE, -72), (REVERSED, 56)],
    ids=["a margin on one side of the dragged row", "a reversed column"],
)
@pytest.mark.parametrize("twice", [False, True], ids=["room", "two steps"])
def test_the_step_takes_the_wider_gap_and_the_list_direction(
    slots: list[list[float]], step: int, twice: bool
) -> None:
    held = shifted(slots, 1, dict.fromkeys((2, 3), step * (2 if twice else 1)))
    assert bool(judged(slots, 1, 3, held, held)) == twice
