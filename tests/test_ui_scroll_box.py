"""A box that scrolls its own rows must show at least one whole row, at each captured width."""

import json
from pathlib import Path
from types import ModuleType

import pytest
from ui_capture import WIDTHS, capture

ROW = "height:60px;box-sizing:border-box;padding:18px 12px;margin:0;border-bottom:1px solid #d1d5db"
COLUMN = "display:flex;flex-direction:column;height:100vh;margin:0"


def cards(height: int) -> str:
    return "".join(
        f"<section style='flex:none;height:{height}px;margin:0;padding:12px;box-sizing:border-box'>Notice {n}</section>"
        for n in range(1, 4)
    )


def list_box(style: str, count: int = 12) -> str:
    rows = "".join(f"<li style='{ROW}'>Row {n}</li>" for n in range(1, count + 1))
    return f"<ul style='list-style:none;padding:0;margin:0;{style}'>{rows}</ul>"


def page(card_height: int, style: str, count: int = 12) -> str:
    return f"<div style='{COLUMN}'>{cards(card_height)}{list_box(style, count)}</div>"


SCROLL = "flex:1;min-height:0;overflow-y:auto"
ROWS_OF_TABLE = "<tr style='height:60px'><td>Row</td></tr>" * 12
BOXES = {
    "a-scroll-box-squeezed-below-one-row": (page(290, SCROLL), 1),
    "a-scroll-box-with-scroll-forced-on": (
        page(290, "flex:1;min-height:0;overflow-y:scroll"),
        1,
    ),
    "a-scroll-box-that-shows-whole-rows": (page(150, SCROLL), 0),
    "a-squeezed-box-that-hides-its-overflow-is-not-a-scroll-box": (
        page(290, "flex:1;min-height:0;overflow-y:hidden"),
        0,
    ),
    "a-box-that-scrolls-sideways-only": (
        page(150, "flex:none;display:flex;overflow-x:auto").replace(
            f"<li style='{ROW}'>", f"<li style='{ROW};flex:none;width:300px'>"
        ),
        0,
    ),
    "a-scroll-box-whose-rows-all-fit": (page(150, SCROLL, 2), 0),
    "a-box-under-half-the-window-that-shows-exactly-two-whole-rows": (
        list_box("height:120px;overflow-y:auto"),
        0,
    ),
    "a-box-under-half-the-window-that-shows-one-whole-row-and-a-half": (
        list_box("height:90px;overflow-y:auto"),
        0,
    ),
    "a-box-under-half-the-window-that-cuts-its-first-row": (
        list_box("height:45px;overflow-y:auto"),
        1,
    ),
    "a-squeezed-box-with-a-wrapper-around-its-list": (
        f"<div style='{COLUMN}'>{cards(290)}<div style='{SCROLL}'><div>{list_box('')}</div></div></div>",
        1,
    ),
    "a-squeezed-box-around-a-table": (
        (
            "<div style='height:30px;overflow-y:auto'><table style='border-collapse:collapse'>"
            "<thead><tr style='height:60px'><th>Head</th></tr></thead>"
            f"<tbody>{ROWS_OF_TABLE}</tbody></table></div>"
        ),
        1,
    ),
    "a-page-scroller-with-one-content-child": (
        "<main style='height:100vh;overflow-y:auto'><section style='height:3000px'>Long</section></main>",
        0,
    ),
    "a-code-block-in-a-short-scroll-box": (
        f"<div style='height:100px;overflow-y:auto'><pre style='margin:0'><code>{'line\n' * 40}</code></pre></div>",
        0,
    ),
    "a-short-scroll-box-of-a-heading-and-a-text": (
        (
            "<div style='height:45px;overflow-y:auto'><h2 style='margin:0;height:60px'>Title</h2>"
            "<p style='margin:0;height:200px'>Body</p></div>"
        ),
        0,
    ),
    "a-box-over-half-the-window-with-taller-rows": (
        "<ul style='list-style:none;margin:0;padding:0;height:500px;overflow-y:auto'>"
        + "<li style='height:600px'>Row</li>" * 3
        + "</ul>",
        0,
    ),
}


def counts(tmp_path: Path, site: str, browser: ModuleType, body: str) -> list[int]:
    (tmp_path / "pages/box.html").write_text(
        "<!doctype html><html lang=en><title>Box</title>"
        f"<style>body{{margin:0;font:16px sans-serif}}</style><body>{body}</body>"
    )
    found = capture(browser, tmp_path, site, "box")
    return [found[width]["short-scroll-box"] for width in WIDTHS]


@pytest.mark.parametrize(("body", "count"), BOXES.values(), ids=BOXES)
def test_a_scroll_box_shows_at_least_one_whole_row(
    tmp_path: Path, site: str, browser: ModuleType, body: str, count: int
) -> None:
    assert counts(tmp_path, site, browser, body) == [count] * len(WIDTHS)


def test_the_finding_names_the_box_both_heights_and_the_window(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    counts(tmp_path, site, browser, page(290, SCROLL))
    record = json.loads((tmp_path / ".hard-eng/browser/box-1280.json").read_text())
    [finding] = [
        item for item in record["findings"] if item["rule"] == "short-scroll-box"
    ]
    assert finding["at"].startswith("Row 1")
    assert (finding["height"], finding["row"]) == (30, 60)
    assert finding["viewport"] == [1280, 900]
