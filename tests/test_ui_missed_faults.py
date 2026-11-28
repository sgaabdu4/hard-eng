"""Faults of the measure that real pages hit: low contrast, text in a filled box and a pale tonal button."""

from pathlib import Path
from types import ModuleType

import pytest
from ui_capture import WIDTHS, capture

BUTTON = "min-height:44px;min-width:44px;font-size:16px;border:0"
OVERLAY = "<div style='position:absolute;inset:0;pointer-events:none'></div>"


def count_at_each_width(
    tmp_path: Path, site: str, browser: ModuleType, body: str, rule: str
) -> list[int]:
    (tmp_path / "pages/page.html").write_text(
        "<!doctype html><html lang=en><title>Page</title>"
        f"<style>body{{margin:0;font:16px sans-serif}}</style><body>{body}</body>"
    )
    found = capture(browser, tmp_path, site, "page")
    return [found[width][rule] for width in WIDTHS]


def overlaid(text: str) -> str:
    return f"<div style='position:relative'>{text}{OVERLAY}</div>"


CONTRAST = {
    "small-red": (
        "<p style='font-size:14px;color:#ef4444;margin:0'>Overdue rent</p>",
        1,
    ),
    "button-text": (
        f"<button style='{BUTTON};color:#ef4444;background:#fff'>Remove unit</button>",
        1,
    ),
    "large-at-24": ("<p style='font-size:24px;color:#ef4444;margin:0'>Overdue</p>", 0),
    "large-bold-at-18.66": (
        "<p style='font-size:18.66px;font-weight:700;color:#ef4444;margin:0'>Overdue</p>",
        0,
    ),
    "bold-just-under-large": (
        "<p style='font-size:18.5px;font-weight:700;color:#ef4444;margin:0'>Overdue</p>",
        1,
    ),
    "regular-at-18.66": (
        "<p style='font-size:18.66px;font-weight:400;color:#ef4444;margin:0'>Overdue</p>",
        1,
    ),
    "enough": ("<p style='font-size:14px;color:#6b6b6b;margin:0'>Paid in full</p>", 0),
    "overlaid-small-red": (
        overlaid("<p style='font-size:14px;color:#ef4444;margin:0'>Overdue rent</p>"),
        1,
    ),
    "overlaid-large": (
        overlaid("<p style='font-size:24px;color:#ef4444;margin:0'>Overdue</p>"),
        0,
    ),
    "overlaid-enough": (
        overlaid("<p style='font-size:14px;color:#6b6b6b;margin:0'>Paid in full</p>"),
        0,
    ),
    "disabled-button": (
        f"<button disabled style='{BUTTON};color:#ef4444;background:#fff'>Remove unit</button>",
        0,
    ),
}


@pytest.mark.parametrize(("body", "count"), CONTRAST.values(), ids=CONTRAST)
def test_text_under_the_contrast_floor_gives_one_finding(
    tmp_path: Path, site: str, browser: ModuleType, body: str, count: int
) -> None:
    assert count_at_each_width(tmp_path, site, browser, body, "contrast") == [
        count
    ] * len(WIDTHS)
