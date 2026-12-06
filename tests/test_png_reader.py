"""The PNG reader restores the rows of every filter."""

import zlib
from pathlib import Path

import png_reader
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


def png_with_filters(
    folder: Path, kinds: list[int], colour_type: int, step: int
) -> tuple[Path, list[bytes]]:
    width = 7
    rows = [
        bytes((x * 37 + y * 91 + x * y) % 256 for x in range(width * step))
        for y in range(len(kinds))
    ]
    raw, above = b"", bytes(width * step)
    for kind, row in zip(kinds, rows, strict=True):
        raw += bytes([kind]) + filtered(kind, row, above, step)
        above = row
    header = width.to_bytes(4, "big") + len(rows).to_bytes(4, "big")
    image = folder / "filters.png"
    image.write_bytes(
        b"\x89PNG\r\n\x1a\n"
        + png_chunk(b"IHDR", header + bytes([8, colour_type, 0, 0, 0]))
        + png_chunk(b"IDAT", zlib.compress(raw))
        + png_chunk(b"IEND", b"")
    )
    return image, rows


@pytest.mark.parametrize(("colour_type", "step"), [(2, 3), (6, 4)])
def test_decode_restores_the_rows_of_every_png_filter(
    tmp_path: Path, colour_type: int, step: int
) -> None:
    kinds = [y % 5 for y in range(10)]
    image, rows = png_with_filters(tmp_path, kinds, colour_type, step)
    assert decode(image) == (7, len(rows), rows, step)


def test_decode_computes_the_paeth_predictor_only_for_paeth_rows(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    calls = []

    def counted(left: int, above: int, corner: int) -> int:
        calls.append(1)
        return real(left, above, corner)

    real = png_reader.paeth
    monkeypatch.setattr(png_reader, "paeth", counted)
    image, _ = png_with_filters(tmp_path, [0, 1, 2, 3] * 5, 2, 3)
    decode(image)
    assert not calls
    image, _ = png_with_filters(tmp_path, [4, 0, 2, 4], 2, 3)
    decode(image)
    assert len(calls) == 2 * 7 * 3
