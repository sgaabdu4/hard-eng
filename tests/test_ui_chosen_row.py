"""A list row that the page marks as chosen: its fill covers every control of the row, and no divider line touches the fill."""

import json
from pathlib import Path
from types import ModuleType

import pytest
from test_browser import plain_step, session
from ui_capture import WIDTHS, capture

FILL = "background:#dbeafe"
DIVIDER = "border-top:1px solid #9ca3af"
ROW_BUTTON = "flex:1;min-height:44px;text-align:left;font-size:16px;border:0;background:transparent"


GREY = "background:#f3f4f6"
PIN = "width:44px;height:44px;border:0;background:transparent"
PIN_ON = "width:44px;height:44px;border:0;background:#fde68a"


def item(
    n: int,
    row: str = "",
    button: str = "",
    mark: str = "",
    attrs: str = "",
    pin: str = "",
) -> str:
    return (
        f"<li {attrs} style='display:flex;align-items:center;margin:0;padding:0;{row}'>"
        f"<input type=checkbox aria-label='Pick {n}' style='width:24px;height:24px;margin:10px'>"
        f"{pin}<button {mark} style='{ROW_BUTTON};{button}'>Unit {n}</button></li>"
    )


def rows(
    chosen_row: str = "",
    chosen_button: str = "",
    rest: str = "",
    mark: str = 'aria-pressed="true"',
    attrs: str = "",
    pins: bool = False,
    panel: str = "",
) -> str:
    off = f"<button aria-label='Pin' aria-pressed=false style='{PIN}'>*</button>"
    on = f"<button aria-label='Pin' aria-pressed=true style='{PIN_ON}'>*</button>"
    return (
        f"<ul style='margin:0;padding:0;list-style:none;{panel}'>"
        f"{item(1, rest, pin=off if pins else '')}"
        f"{item(2, f'{rest};{chosen_row}', chosen_button, mark, attrs, on if pins else '')}"
        f"{item(3, rest, pin=off if pins else '')}</ul>"
    )


def parent(n: int, selected: bool = False) -> str:
    mark = " aria-selected='true'" if selected else ""
    head = FILL if selected else ""
    return (
        f"<li style='margin:0;padding:0'><div style='display:flex;align-items:center;{head}'>"
        f"<input type=checkbox aria-label='Pick {n}' style='width:24px;height:24px;margin:10px'>"
        f"<button{mark} style='{ROW_BUTTON}'>Group {n}</button></div>"
        "<ul style='margin:0;padding:0 0 0 40px;list-style:none'><li style='margin:0'>"
        f"<a href='/c{n}' style='display:block;padding:12px'>Child {n}</a></li></ul></li>"
    )


def grid_row(n: int, selected: bool) -> str:
    fill = f";{FILL}" if selected else ""
    return (
        f"<div role=row aria-selected={str(selected).lower()} "
        f"style='display:flex;{DIVIDER}{fill}'>"
        f"<span role=gridcell style='padding:12px'>Cell {n}</span></div>"
    )


PRESSED = f"<button aria-label='Pin' aria-pressed=true style='{PIN_ON}'>*</button>"
RULE = "<hr style='margin:0;border:0;border-top:1px solid {}'>"
HIDDEN_RULE = "<hr style='margin:0;border:0;border-top:1px solid #9ca3af;{}'>"
LIST = "<ul style='margin:0;padding:0;list-style:none'>"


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
    "only-the-row-above-has-a-divider-on-its-bottom-edge": (
        rows(f"{FILL};border-bottom:0", "", "border-bottom:1px solid #9ca3af"),
        1,
    ),
    "only-the-row-below-has-a-divider-on-its-top-edge": (
        rows(f"{FILL};border-top:0", "", DIVIDER),
        1,
    ),
    "a-painted-divider-across-a-gap-does-not-touch": (
        rows(
            f"{FILL};margin:4px 0;border-bottom:0",
            "",
            "border-bottom:1px solid #9ca3af",
        ),
        0,
    ),
    "fill-on-the-row-with-a-divider-line-between-rows": (
        (
            f"{LIST}{item(1)}{RULE.format('#9ca3af')}"
            f"{item(2, FILL, '', 'aria-pressed=true')}{RULE.format('#9ca3af')}{item(3)}</ul>"
        ),
        1,
    ),
    "selected-row-with-a-painted-button": (
        rows("", FILL, mark="", attrs="aria-selected=true"),
        1,
    ),
    "mark-on-one-of-two-buttons-is-not-the-row-mark": (
        rows("", FILL, mark='aria-selected="true"', pins=True),
        0,
    ),
    "status-badge-before-the-selected-action": (
        rows("", FILL).replace(
            '<button aria-pressed="true"',
            '<span style="padding:0 8px">New</span><button aria-pressed="true"',
        ),
        1,
    ),
    "pressed-toggle-in-a-row-with-a-permanent-tint": (
        rows("background:#fef3c7", "", DIVIDER, mark="").replace(
            "Unit 2</button>", f"Unit 2</button>{PRESSED}"
        ),
        0,
    ),
    "hidden-rule-between-rows-with-zero-opacity": (
        (
            f"{LIST}{item(1)}{HIDDEN_RULE.format('opacity:0')}"
            f"{item(2, FILL, '', 'aria-pressed=true')}{HIDDEN_RULE.format('opacity:0')}{item(3)}</ul>"
        ),
        0,
    ),
    "hidden-rule-between-rows-with-hidden-visibility": (
        (
            f"{LIST}{item(1)}{HIDDEN_RULE.format('visibility:hidden')}"
            f"{item(2, FILL, '', 'aria-pressed=true')}{HIDDEN_RULE.format('visibility:hidden')}{item(3)}</ul>"
        ),
        0,
    ),
    "white-rows-on-a-grey-panel": (
        rows("", FILL, "background:#fff", panel=GREY),
        1,
    ),
    "hidden-row-between-the-fill-and-the-next-divider": (
        (
            f"{LIST}{item(1, DIVIDER)}{item(2, f'{FILL};border-top:0', '', 'aria-pressed=true')}"
            f"<li hidden style='display:none'>x</li>{item(3, DIVIDER)}</ul>"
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
    "dividers-and-no-chosen-row": (rows("", "", DIVIDER, mark=""), 0),
    "empty-current-value-on-rows-with-a-permanent-fill": (
        rows("", "", f"background:#fff;{DIVIDER}", mark='aria-current=""', panel=GREY),
        0,
    ),
    "permanent-row-fill-and-a-narrow-pressed-toggle": (
        rows("", "", f"background:#fff;{DIVIDER}", mark="", pins=True, panel=GREY),
        0,
    ),
    "clear-rule-between-rows": (
        (
            f"{LIST}{item(1)}{RULE.format('transparent')}"
            f"{item(2, FILL, '', 'aria-pressed=true')}{RULE.format('transparent')}{item(3)}</ul>"
        ),
        0,
    ),
    "selected-parent-with-nested-child-links": (
        f"{LIST}{parent(1)}{parent(2, True)}{parent(3)}</ul>",
        0,
    ),
    "selected-grid-row": (
        f"<div role=grid>{grid_row(1, False)}{grid_row(2, True)}{grid_row(3, False)}</div>",
        0,
    ),
    "striped-rows": (
        LIST
        + "".join(
            item(
                n,
                f"{DIVIDER};{GREY}" if n % 2 else DIVIDER,
                "",
                "aria-pressed=true" if n == 3 else "",
            )
            for n in range(1, 6)
        )
        + "</ul>",
        0,
    ),
    "a-list-of-one-row-has-nothing-to-compare": (
        f"{LIST}{item(1, '', FILL, 'aria-pressed=true')}</ul>",
        0,
    ),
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
        ).replace("Unit 2</button>", f"Unit 2</button>{PRESSED}"),
        0,
    ),
}


@pytest.mark.parametrize(("body", "count"), CHOSEN.values(), ids=CHOSEN)
def test_a_chosen_row_is_filled_whole_and_no_divider_touches_the_fill(
    tmp_path: Path, site: str, browser: ModuleType, body: str, count: int
) -> None:
    assert counts(tmp_path, site, browser, body) == [count] * len(WIDTHS)


def test_a_hovered_row_is_not_a_chosen_row(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    (tmp_path / "pages/rows.html").write_text(
        "<!doctype html><html lang=en><title>Rows</title>"
        "<style>body{margin:0;font:16px sans-serif}"
        "li button:hover{background:#dbeafe !important}</style>"
        f"<body>{rows(mark='')}</body>"
    )
    name = session()
    plain_step(tmp_path, name, "set", "viewport", "1280", "900")
    plain_step(tmp_path, name, "open", f"{site}/rows.html")
    try:
        plain_step(tmp_path, name, "hover", "li:nth-child(2) button")
        code = browser.browser_command(
            tmp_path, ["measure", "--session", name, "--name", "state"]
        )
        assert code == 0
        record = json.loads(
            (tmp_path / ".hard-eng/browser/state-1280.json").read_text()
        )
        assert [
            item for item in record["findings"] if item["rule"] == "chosen-row"
        ] == []
    finally:
        plain_step(tmp_path, name, "close")
