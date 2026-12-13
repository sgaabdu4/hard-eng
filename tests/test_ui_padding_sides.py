"""A measured padding fact names its side, and each measured part names the element it belongs to."""

from pathlib import Path
from types import ModuleType
from typing import cast

from measure_pages import measure_html

CARDS = "".join(
    f"<div class=card><p>Figure {n}</p><p>Value {n}</p></div>" for n in range(1, 4)
)
CSS = ".card{padding:0 24px 0 0;border-bottom:1px solid #ccc}"


def parts_of(record: dict[str, object]) -> list[dict[str, object]]:
    measured = cast(dict[str, object], record["measured"])
    return cast(list[dict[str, object]], measured["parts"])


def test_the_record_names_the_side_of_each_padding_value(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    record = measure_html(tmp_path, site, browser, CARDS, CSS)
    measured = cast(dict[str, object], record["measured"])
    assert measured["padding_sides"] == ["top", "right", "bottom", "left"]
    [part, *_] = parts_of(record)
    sides = cast(list[str], measured["padding_sides"])
    assert dict(zip(sides, cast(list[float], part["padding"]), strict=True)) == {
        "top": 0,
        "right": 24,
        "bottom": 0,
        "left": 0,
    }


def test_each_measured_part_names_its_element(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    record = measure_html(tmp_path, site, browser, CARDS, CSS)
    assert [part["at"] for part in parts_of(record)] == ["Figure 1"]
