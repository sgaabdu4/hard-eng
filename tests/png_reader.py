"""A small PNG reader for the screenshots that tests inspect."""

import zlib
from pathlib import Path


def paeth(left: int, above: int, corner: int) -> int:
    guess = left + above - corner
    from_left, from_above, from_corner = (
        abs(guess - left),
        abs(guess - above),
        abs(guess - corner),
    )
    if from_left <= from_above and from_left <= from_corner:
        return left
    return above if from_above <= from_corner else corner


def unfilter(kind: int, line: bytearray, above: bytes, step: int) -> bytes:
    if kind == 0:
        return bytes(line)
    if kind == 2:
        return bytes((a + b) % 256 for a, b in zip(line, above, strict=True))
    if kind not in (1, 3, 4):
        raise IndexError(kind)
    for x in range(len(line)):
        left = line[x - step] if x >= step else 0
        corner = above[x - step] if x >= step else 0
        if kind == 1:
            line[x] = (line[x] + left) % 256
        elif kind == 3:
            line[x] = (line[x] + (left + above[x]) // 2) % 256
        elif kind == 4:
            line[x] = (line[x] + paeth(left, above[x], corner)) % 256
    return bytes(line)


def decode(path: Path) -> tuple[int, int, list[bytes], int]:
    data = path.read_bytes()
    chunks: dict[bytes, bytes] = {}
    position = 8
    while position < len(data):
        size = int.from_bytes(data[position : position + 4], "big")
        kind = data[position + 4 : position + 8]
        chunks.setdefault(kind, b"")
        chunks[kind] += data[position + 8 : position + 8 + size]
        position += size + 12
    width, height = (
        int.from_bytes(chunks[b"IHDR"][:4], "big"),
        int.from_bytes(chunks[b"IHDR"][4:8], "big"),
    )
    step = {2: 3, 6: 4}[chunks[b"IHDR"][9]]
    raw = zlib.decompress(chunks[b"IDAT"])
    rows: list[bytes] = []
    for y in range(height):
        start = y * (width * step + 1)
        kind, line = raw[start], bytearray(raw[start + 1 : start + 1 + width * step])
        above = rows[-1] if rows else bytes(width * step)
        rows.append(unfilter(kind, line, above, step))
    return width, height, rows, step
