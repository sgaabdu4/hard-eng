"""A chosen or hovered list row: its fill covers every control of the row, and no divider line touches the fill."""

import json
from pathlib import Path
from types import ModuleType

import pytest
from test_browser import plain_step, session
from ui_capture import WIDTHS, capture

FILL = "background:#dbeafe"
DIVIDER = "border-top:1px solid #9ca3af"
ROW_BUTTON = "flex:1;min-height:44px;text-align:left;font-size:16px;border:0;background:transparent"


def item(n: int, row: str = "", button: str = "", mark: str = "") -> str:
    return (
        f"<li style='display:flex;align-items:center;margin:0;padding:0;{row}'>"
        f"<input type=checkbox aria-label='Pick {n}' style='width:24px;height:24px;margin:10px'>"
        f"<button {mark} style='{ROW_BUTTON};{button}'>Unit {n}</button></li>"
    )


def rows(
    chosen_row: str = "",
    chosen_button: str = "",
    rest: str = "",
    mark: str = 'aria-pressed="true"',
) -> str:
    return (
        "<ul style='margin:0;padding:0;list-style:none'>"
        f"{item(1, rest)}{item(2, f'{rest};{chosen_row}', chosen_button, mark)}{item(3, rest)}</ul>"
    )


def counts(tmp_path: Path, site: str, browser: ModuleType, body: str) -> list[int]:
    (tmp_path / "pages/rows.html").write_text(
        "<!doctype html><html lang=en><title>Rows</title>"
        f"<style>body{{margin:0;font:16px sans-serif}}</style><body>{body}</body>"
    )
    found = capture(browser, tmp_path, site, "rows")
    return [found[width]["chosen-row"] for width in WIDTHS]


CHOSEN = {
    "fill-on-the-button-only-with-dividers": (rows("", FILL, DIVIDER), 1),
    "fill-on-the-button-only-without-dividers": (rows("", FILL), 1),
    "fill-on-the-row-with-dividers": (rows(FILL, "", DIVIDER), 1),
    "fill-on-the-row-with-dividers-only-above": (
        rows(f"{FILL};{DIVIDER}", "", "border-top:0"),
        1,
    ),
    "fill-on-the-row-with-dividers-only-below": (
        rows(FILL, "", "border-bottom:1px solid #9ca3af"),
        1,
    ),
    "fill-on-the-row-with-a-divider-line-between-rows": (
        (
            "<ul style='margin:0;padding:0;list-style:none'>"
            f"{item(1)}<hr style='margin:0;border:0;border-top:1px solid #9ca3af'>"
            f"{item(2, FILL, '', 'aria-pressed=true')}"
            "<hr style='margin:0;border:0;border-top:1px solid #9ca3af'>"
            f"{item(3)}</ul>"
        ),
        1,
    ),
    "selected-mark": (rows("", FILL, mark='aria-selected="true"'), 1),
    "current-mark": (rows("", FILL, mark='aria-current="true"'), 1),
    "fill-on-the-row-without-dividers": (rows(FILL), 0),
    "fill-on-the-row-with-clear-dividers": (
        rows(FILL, "", "border-top:1px solid transparent"),
        0,
    ),
    "fill-on-the-row-with-gaps-between-rows": (
        rows(FILL, "", "margin-bottom:4px"),
        0,
    ),
    "dividers-and-no-chosen-row": (rows("", "", DIVIDER, mark=""), 0),
    "button-fill-and-dividers-but-not-chosen": (
        rows("", FILL, DIVIDER, mark='aria-pressed="false"'),
        0,
    ),
    "current-mark-off": (rows("", FILL, DIVIDER, mark='aria-current="false"'), 0),
    "small-pressed-toggle-in-the-row": (
        rows(
            "",
            "",
            DIVIDER,
            mark="",
        ).replace(
            "Unit 2</button>",
            "Unit 2</button><button aria-pressed=true style='width:44px;height:44px;border:0;background:#fde68a'>*</button>",
        ),
        0,
    ),
}


@pytest.mark.parametrize(("body", "count"), CHOSEN.values(), ids=CHOSEN)
def test_a_chosen_row_is_filled_whole_and_no_divider_touches_the_fill(
    tmp_path: Path, site: str, browser: ModuleType, body: str, count: int
) -> None:
    assert counts(tmp_path, site, browser, body) == [count] * len(WIDTHS)


def hovered_count(
    tmp_path: Path, site: str, browser: ModuleType, hover: bool, style: str
) -> int:
    (tmp_path / "pages/rows.html").write_text(
        "<!doctype html><html lang=en><title>Rows</title>"
        f"<style>body{{margin:0;font:16px sans-serif}}{style}</style>"
        f"<body>{rows(mark='')}</body>"
    )
    name = session()
    plain_step(tmp_path, name, "set", "viewport", "1280", "900")
    plain_step(tmp_path, name, "open", f"{site}/rows.html")
    try:
        if hover:
            plain_step(tmp_path, name, "hover", "li:nth-child(2) button")
        code = browser.browser_command(
            tmp_path, ["measure", "--session", name, "--name", "state"]
        )
        assert code == 0
        record = json.loads(
            (tmp_path / ".hard-eng/browser/state-1280.json").read_text()
        )
        return sum(item["rule"] == "chosen-row" for item in record["findings"])
    finally:
        plain_step(tmp_path, name, "close")


HOVER = {
    "fill-on-the-button-only": (
        "li button:hover{background:#dbeafe !important}",
        True,
        1,
    ),
    "fill-on-the-row": ("li:hover{background:#dbeafe}", True, 0),
    "fill-on-the-button-only-while-the-pointer-is-away": (
        "li button:hover{background:#dbeafe !important}",
        False,
        0,
    ),
}


@pytest.mark.parametrize(("style", "hover", "count"), HOVER.values(), ids=HOVER)
def test_a_hovered_row_is_filled_whole_like_a_chosen_row(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    style: str,
    hover: bool,
    count: int,
) -> None:
    assert hovered_count(tmp_path, site, browser, hover, style) == count
