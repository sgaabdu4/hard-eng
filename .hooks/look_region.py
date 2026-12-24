"""Whether the element of a judgement item looks the same as on the base: its measured boxes lie in pixels that the head picture and the base capture of the same screen share (see references/look.md). The new-page rule of `ui_new_page` compares a shared part of two routes with the same reader."""

import hashlib
import re
import zlib
from collections.abc import Mapping
from itertools import accumulate
from pathlib import Path
from typing import NamedTuple, cast

from look_answer import Item
from look_ends import clean_captures
from look_facts import NO_NAME, fact_key
from look_pictures import Pictures, nearest_captures

MARGIN = 8
SAMPLES = {0: 1, 2: 3, 4: 2, 6: 4}
NOT_CUT = ("", "the window")
NUMBER_KEY = re.compile(r" #\d+$")
Box = tuple[int, int, int, int, str, str]
Area = tuple[int, int, int, int]
Rows = dict[int, tuple[bytes, bytes]]


class Scan(NamedTuple):
    """An 8-bit PNG that is not interlaced, with its rows still filtered."""

    width: int
    height: int
    bpp: int
    data: bytes

    def line(self, y: int) -> bytes:
        step = self.width * self.bpp + 1
        return self.data[y * step : (y + 1) * step]


def scan_of(png: bytes) -> Scan | None:
    """The scan of these bytes, or None for any other kind of picture."""
    if png[:8] != b"\x89PNG\r\n\x1a\n" or png[12:16] != b"IHDR":
        return None
    width, height = int.from_bytes(png[16:20]), int.from_bytes(png[20:24])
    depth, colour, interlace = png[24], png[25], png[28]
    if depth != 8 or colour not in SAMPLES or interlace or not width or not height:
        return None
    packed: list[bytes] = []
    at = 8
    while at + 12 <= len(png):
        size = int.from_bytes(png[at : at + 4])
        if png[at + 4 : at + 8] == b"IDAT":
            packed.append(png[at + 8 : at + 8 + size])
        at += size + 12
    length = height * (width * SAMPLES[colour] + 1)
    try:
        data = zlib.decompressobj().decompress(b"".join(packed), length + 1)
    except zlib.error:
        return None
    if len(data) != length:
        return None
    return Scan(width, height, SAMPLES[colour], data)


def _paeth(line: bytes, above: bytes, bpp: int) -> bytes:
    out = bytearray(len(line))
    for channel in range(bpp):
        left = corner = 0
        at = channel
        for byte, up in zip(line[channel::bpp], above[channel::bpp], strict=True):
            if up == corner:
                guess = left
            elif left == corner:
                guess = up
            else:
                from_left, from_up = up - corner, left - corner
                from_corner = abs(from_left + from_up)
                from_left, from_up = abs(from_left), abs(from_up)
                if from_left <= from_up and from_left <= from_corner:
                    guess = left
                else:
                    guess = up if from_up <= from_corner else corner
            left = out[at] = (byte + guess) & 255
            corner = up
            at += bpp
    return bytes(out)


def unfilter(kind: int, line: bytes, above: bytes, bpp: int) -> bytes:
    """The pixels of a filtered row, from the pixels of the row above it."""
    size = len(line)
    if kind == 0:
        return line
    if kind == 2:
        low = int.from_bytes(b"\x7f" * size)
        high = int.from_bytes(b"\x80" * size)
        a, b = int.from_bytes(line), int.from_bytes(above)
        return (((a & low) + (b & low)) ^ ((a ^ b) & high)).to_bytes(size)
    if kind == 4:
        return _paeth(line, above, bpp)
    out = bytearray(line)
    if kind == 1:
        for channel in range(bpp):
            out[channel::bpp] = bytes(map((255).__and__, accumulate(out[channel::bpp])))
    elif kind == 3:
        for at in range(size):
            left = out[at - bpp] if at >= bpp else 0
            out[at] = (out[at] + ((left + above[at]) >> 1)) & 255
    else:
        raise ValueError(f"PNG filter {kind} is unknown")
    return bytes(out)


class _Pixels:
    """The pixel rows of a scan, read in rising order; a row of filter 0 or 1 needs no row above it, so the read starts at the last such row."""

    def __init__(self, scan: Scan) -> None:
        self.scan = scan
        self.at = -1
        self.row = b""

    def get(self, y: int) -> bytes:
        start = y
        while start > self.at + 1 and self.scan.line(start)[0] > 1:
            start -= 1
        width = self.scan.width * self.scan.bpp
        above = self.row if start == self.at + 1 and self.row else bytes(width)
        for n in range(start, y + 1):
            line = self.scan.line(n)
            above = unfilter(line[0], line[1:], above, self.scan.bpp)
        self.at, self.row = y, above
        return above


def differing_rows(base: Scan, head: Scan, last: int = 0) -> Rows:
    """Each row whose pixels differ, with its base and its head pixels, by its place in the compared part: the rows from the top that both scans have, or the `last` rows of each scan. The scans have one width. Equal filtered bytes under an equal row are an equal row, so such a row is not read."""
    before, after = _Pixels(base), _Pixels(head)
    count = min(base.height, head.height, last or base.height)
    low, high = (base.height - count, head.height - count) if last else (0, 0)
    rows: Rows = {}
    equal_above = not low and not high
    for y in range(count):
        if equal_above and base.line(low + y) == head.line(high + y):
            continue
        a, b = before.get(low + y), after.get(high + y)
        equal_above = a == b
        if not equal_above:
            rows[y] = (a, b)
    return rows


def same_area(base: Scan, head: Scan, before: Area, after: Area) -> bool:
    """Whether two areas (x, y, width, height) have one size, lie in their pictures and hold equal pixels."""
    x, y, width, height = before
    u, v = after[:2]
    if after[2:] != (width, height) or min(x, y, u, v) < 0 or min(width, height) <= 0:
        return False
    inside = x + width <= base.width and u + width <= head.width
    inside = inside and y + height <= base.height and v + height <= head.height
    if not inside or base.bpp != head.bpp:
        return False
    old, new, bpp = _Pixels(base), _Pixels(head), base.bpp
    return all(
        old.get(y + n)[x * bpp : (x + width) * bpp]
        == new.get(v + n)[u * bpp : (u + width) * bpp]
        for n in range(height)
    )


def picture_of(evidence: Path, record: Mapping[str, object]) -> Scan | None:
    """The scan of the picture of a capture record, or None when the file is gone, has other bytes or cannot be compared."""
    from ui_proof import KEPT_CAPTURES

    folder = KEPT_CAPTURES.get() or evidence / ".hard-eng/browser"
    name = str(record.get("image"))
    if Path(name).name != name:
        return None
    try:
        png = (folder / name).read_bytes()
    except OSError:
        return None
    if hashlib.sha256(png).hexdigest() != record.get("sha256"):
        return None
    return scan_of(png)


class Compared(NamedTuple):
    head: dict[str, list[Box]]
    base: dict[str, list[Box]]
    rows: Rows
    foot: Rows
    size: tuple[int, int, int]
    window: tuple[int, int]

    def clear(self, rows: Rows, x: int, y: int, width: int, height: int) -> bool:
        """True when the box lies in the part that both pictures have and no pixel differs in it or within `MARGIN` of it."""
        wide, high, bpp = self.size
        if min(x, y) < 0 or min(width, height) <= 0:
            return False
        if x + width > wide or y + height > high:
            return False
        left, right = max(0, x - MARGIN) * bpp, min(wide, x + width + MARGIN) * bpp
        return all(
            pair[0][left:right] == pair[1][left:right]
            for n in range(max(0, y - MARGIN), min(high, y + height + MARGIN))
            if (pair := rows.get(n))
        )

    def same(self, box: Box) -> bool:
        """True when no inner box cuts the element and its pixels are equal. A box inside the first window can be a fixed element, which the full-page picture draws in its last window, so it must be equal there too."""
        x, y, width, height, cut, _ = box
        if cut not in NOT_CUT or not self.clear(self.rows, x, y, width, height):
            return False
        across, down = self.window
        inside = x + width <= across + 1 and y + height <= down + 1
        return not inside or self.clear(self.foot, x, y, width, height)


def view_of(
    record: Mapping[str, object],
) -> tuple[tuple[int, int], dict[str, list[Box]]] | None:
    """The window of the capture and the sorted boxes of each element name, or None when the record has no view."""
    measured = record.get("measured")
    view = measured.get("view") if isinstance(measured, dict) else None
    if not isinstance(view, dict):
        return None
    window, items = view.get("window"), view.get("items")
    if not isinstance(window, list) or len(window) != 2 or not isinstance(items, list):
        return None
    boxes: dict[str, list[Box]] = {}
    for row in cast(list[list[object]], items):
        x, y, width, height = cast(list[int], row[2:6])
        box = (x, y, width, height, str(row[6] or ""), str(row[7] or ""))
        boxes.setdefault(fact_key(row[0]).casefold(), []).append(box)
    for found in boxes.values():
        found.sort()
    return (cast(int, window[0]), cast(int, window[1])), boxes


class SameAsBase:
    """Whether the element of an item looks the same as on the base, for the pictures of one run, (file name, digest) by frame."""

    def __init__(
        self,
        root: Path,
        head: str,
        start: str,
        known: Pictures,
        pictures: dict[str, tuple[str, str]],
    ) -> None:
        self.root, self.head, self.start = root, head, start
        self.known, self.pictures = known, pictures
        self._compared: dict[str, list[Compared]] = {}

    def __call__(self, item: Item) -> bool:
        """True when every base capture of the screen agrees that each box of the element, and of each element that the note names, is where it was and in equal pixels."""
        if item.frame not in self._compared:
            self._compared[item.frame] = self._compare(item.frame)
        compared = self._compared[item.frame]
        return bool(compared) and all(self._holds(each, item) for each in compared)

    @staticmethod
    def _holds(compared: Compared, item: Item) -> bool:
        known = {*compared.head, *compared.base} - {NO_NAME}
        element = item.element.casefold()
        own = {element, NUMBER_KEY.sub("", element)} & known
        if not own:
            return False
        note = item.note.casefold()
        names = own | {
            name
            for name in known
            if re.search(rf"(?<!\w){re.escape(name)}(?!\w)", note)
        }
        return all(
            (boxes := compared.head.get(name, []))
            and boxes == compared.base.get(name)
            and all(compared.same(box) for box in boxes)
            for name in names
        )

    def _compare(self, frame: str) -> list[Compared]:
        """The compare with each nearest base capture of the screen; empty when the head capture does not say that its picture holds each element where it was measured, or when one base picture cannot be compared."""
        from ui_regress import _same_screen

        if frame not in self.pictures:
            return []
        own = self.known.current(
            self.root, self.head, *self.pictures[frame], unique=True
        )
        if not own or own.get("unmoved") is not True:
            return []
        shown = view_of(own)
        after = picture_of(self.root, own)
        if not shown or not after or shown[0][0] != after.width:
            return []
        same = [
            record
            for record in self.known.captures
            if record is not own and _same_screen(record, own)
        ]
        eligible = clean_captures(self.root, self.start, same, self.head)
        found: list[Compared] = []
        for record in nearest_captures(self.root, self.start, eligible):
            view = view_of(record)
            before = picture_of(self.root, record)
            if not view or not before or view[0] != shown[0]:
                return []
            if (before.width, before.bpp) != (after.width, after.bpp):
                return []
            both = min(before.height, after.height)
            taller = max(before.height, after.height)
            found.append(
                Compared(
                    shown[1],
                    view[1],
                    rows := differing_rows(before, after),
                    differing_rows(before, after, shown[0][1])
                    if taller > shown[0][1]
                    else rows,
                    (after.width, both if both == taller else both - MARGIN, after.bpp),
                    shown[0],
                )
            )
        return found
