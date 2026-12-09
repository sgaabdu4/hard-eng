"""A repeated row that opens other content shows a cue that it opens something."""

import json
from pathlib import Path
from types import ModuleType

import pytest
from ui_capture import PRESS_STYLE, WIDTHS, capture

ROW = "display:flex;align-items:center;min-height:48px;margin:0;padding:0 12px;border-bottom:1px solid #d1d5db"
BUTTON = "flex:1;min-height:44px;text-align:left;font-size:16px;border:0;background:transparent;padding:0"
CHEVRON = (
    "<svg aria-hidden='true' width='16' height='16' viewBox='0 0 16 16' "
    "style='flex:none'><path d='M5 2l6 6-6 6' fill='none' stroke='#374151' "
    "stroke-width='2'/></svg>"
)
GLYPH = "<span aria-hidden='true' style='flex:none;font-size:20px'>&rsaquo;</span>"
PANE = "<section id='pane' style='padding:12px'>Detail</section>"
LIST = "<ul style='list-style:none;margin:0;padding:0'>{}</ul>"


def opening_rows(cue: str = "", count: int = 3) -> str:
    rows = "".join(
        f"<li style='{ROW}'><button aria-controls='pane' style='{BUTTON}'>Item {n}</button>{cue}</li>"
        for n in range(1, count + 1)
    )
    return LIST.format(rows) + PANE


def link_rows(link_style: str, cue: str = "") -> str:
    rows = "".join(
        f"<li style='{ROW}'><a href='/item{n}' style='flex:1;font-size:16px;min-height:44px;"
        f"display:flex;align-items:center;{link_style}'>Item {n}</a>{cue}</li>"
        for n in range(1, 4)
    )
    return LIST.format(rows)


def plain_rows(attrs: str) -> str:
    rows = "".join(
        f"<li style='{ROW}'><button {attrs} style='{BUTTON}'>Item {n}</button></li>"
        for n in range(1, 4)
    )
    return LIST.format(rows)


PLAIN_LINK = "color:inherit;text-decoration:none"
CASES = {
    "rows-open-a-detail-pane-and-show-no-cue": (opening_rows(), 1),
    "rows-open-a-detail-pane-and-show-a-chevron": (opening_rows(CHEVRON), 0),
    "rows-open-a-detail-pane-and-show-an-arrow-glyph": (opening_rows(GLYPH), 0),
    "rows-open-a-menu-and-show-no-cue": (plain_rows("aria-haspopup='menu'"), 1),
    "rows-are-plain-links-with-no-link-style": (link_rows(PLAIN_LINK), 1),
    "rows-are-links-in-link-style": (
        link_rows("color:#1d4ed8;text-decoration:underline"),
        0,
    ),
    "rows-are-links-with-a-chevron": (link_rows(PLAIN_LINK, CHEVRON), 0),
    "rows-are-click-targets-that-open-nothing": (plain_rows(""), 0),
    "rows-toggle-a-state-and-open-nothing": (plain_rows("aria-pressed='false'"), 0),
    "a-link-in-a-link-colour-without-an-underline": (
        link_rows("color:#1d4ed8;text-decoration:none"),
        0,
    ),
    "a-navigation-list": (f"<nav>{link_rows(PLAIN_LINK)}</nav>", 0),
    "a-footer-link-column": (f"<footer>{link_rows(PLAIN_LINK)}</footer>", 0),
    "a-header-menu": (f"<header>{link_rows(PLAIN_LINK)}</header>", 0),
    "a-tab-list": (
        f"<div role='tablist'>{opening_rows().replace('<ul', '<ul role=presentation')}</div>",
        0,
    ),
    "one-row-is-not-a-repeated-row": (opening_rows(count=1), 0),
    "a-leading-icon-is-not-a-cue": (
        opening_rows().replace("<button", CHEVRON + "<button"),
        1,
    ),
}


def counts(tmp_path: Path, site: str, browser: ModuleType, body: str) -> list[int]:
    (tmp_path / "pages/rows.html").write_text(
        "<!doctype html><html lang=en><title>Rows</title>"
        f"<style>body{{margin:0;font:16px sans-serif}}{PRESS_STYLE}</style><body>{body}</body>"
    )
    found = capture(browser, tmp_path, site, "rows")
    return [found[width]["row-cue"] for width in WIDTHS]


@pytest.mark.parametrize(("body", "count"), CASES.values(), ids=CASES)
def test_a_row_that_opens_other_content_shows_a_cue(
    tmp_path: Path, site: str, browser: ModuleType, body: str, count: int
) -> None:
    assert counts(tmp_path, site, browser, body) == [count] * len(WIDTHS)


def test_no_other_rule_reports_rows_that_show_no_cue(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    counts(tmp_path, site, browser, opening_rows())
    record = json.loads((tmp_path / ".hard-eng/browser/rows-1280.json").read_text())
    assert {item["rule"] for item in record["findings"]} == {"row-cue"}


def test_the_finding_names_the_row_and_what_it_opens(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    counts(tmp_path, site, browser, opening_rows())
    record = json.loads((tmp_path / ".hard-eng/browser/rows-1280.json").read_text())
    [finding] = [item for item in record["findings"] if item["rule"] == "row-cue"]
    assert finding["at"].startswith("Item 1")
    assert finding["opens"] == "#pane"
