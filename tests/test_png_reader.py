"""The PNG reader restores the rows of every filter."""

import zlib
from pathlib import Path

import pytest
from png_reader import decode


def png_chunk(kind: bytes, body: bytes) -> bytes:
    return (
        len(body).to_bytes(4, "big")
        + kind
        + body
        + zlib.crc32(kind + body).to_bytes(4, "big")
    )


def filtered(kind: int, row: bytes, above: bytes, step: int) -> bytes:
    out = bytearray(row)
    for x, value in enumerate(row):
        left = row[x - step] if x >= step else 0
        corner = above[x - step] if x >= step else 0
        guess = left + above[x] - corner
        near = min(abs(guess - left), abs(guess - above[x]), abs(guess - corner))
        predicted = [
            0,
            left,
            above[x],
            (left + above[x]) // 2,
            next(v for v in (left, above[x], corner) if abs(guess - v) == near),
        ][kind]
        out[x] = (value - predicted) % 256
    return bytes(out)


@pytest.mark.parametrize(("colour_type", "step"), [(2, 3), (6, 4)])
def test_decode_restores_the_rows_of_every_png_filter(
    tmp_path: Path, colour_type: int, step: int
) -> None:
    width = 7
    rows = [
        bytes((x * 37 + y * 91 + x * y) % 256 for x in range(width * step))
        for y in range(10)
    ]
    raw, above = b"", bytes(width * step)
    for y, row in enumerate(rows):
        kind = y % 5
        raw += bytes([kind]) + filtered(kind, row, above, step)
        above = row
    header = width.to_bytes(4, "big") + len(rows).to_bytes(4, "big")
    image = tmp_path / "filters.png"
    image.write_bytes(
        b"\x89PNG\r\n\x1a\n"
        + png_chunk(b"IHDR", header + bytes([8, colour_type, 0, 0, 0]))
        + png_chunk(b"IDAT", zlib.compress(raw))
        + png_chunk(b"IEND", b"")
    )
    assert decode(image) == (width, len(rows), rows, step)
