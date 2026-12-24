"""The action of the first row under the page title has no far claim, whatever markup holds the title and the row; an action in a card or in a later row keeps it (#1254)."""

import json
from pathlib import Path
from types import ModuleType

import pytest
from look_facts import reach_facts
from test_browser import plain_step, session
from test_look_reach_browser import BUTTON, STYLE
from ui_capture import WIDTHS

ACTION = f"<button style='{BUTTON}'>Add a visit</button>"
ROW = f"<div class=bar style='width:1200px'><span>12 visits</span>{ACTION}</div>"
LATER = f"<div class=bar style='width:1200px'><span>Unit 5</span><button style='{BUTTON}'>Open unit</button></div>"
TITLE = "<h1>Visits</h1>"
GRID = "display:grid;grid-template-columns:1fr 120px;width:1200px"
FULL = "<h1 style='grid-column:1/-1'>Visits</h1>"
GONE = "<div style='display:contents'></div>"


def page(main: str) -> str:
    return f"<!doctype html><html lang=en><title>Visits</title>{STYLE}<body><main>{main}</main></body>"


def painted(row_style: str, wrapper_style: str = "") -> str:
    row = ROW.replace("width:1200px", f"width:1200px;{row_style}")
    return page(
        f"<div style='{wrapper_style}'><header>{TITLE}</header>{row}{LATER}</div>"
    )


def far_claims(
    tmp_path: Path, site: str, browser: ModuleType, html: str
) -> list[bool | None]:
    """At each capture width: True when `Add a visit` has no far claim because it belongs to the title, else None when it has a reach fact."""
    (tmp_path / "pages/forms.html").write_text(html)
    name = session()
    seen: list[bool | None] = []
    plain_step(tmp_path, name, "open", f"{site}/forms.html")
    try:
        for width in WIDTHS:
            plain_step(tmp_path, name, "set", "viewport", str(width), "900")
            assert (
                browser.browser_command(
                    tmp_path, ["measure", "--session", name, "--name", "state"]
                )
                == 0
            )
            record = json.loads(
                (tmp_path / f".hard-eng/browser/state-{width}.json").read_text()
            )
            facts = {
                fact.key: fact.ok
                for fact in reach_facts(record["measured"])
                if fact.key in ("Add a visit", "Open unit")
            }
            assert facts.get("Open unit", False) is False
            assert facts.get("Add a visit", False) is False
            [reach] = [
                item
                for item in record["measured"]["reach"]
                if item["at"] == "Add a visit"
            ]
            seen.append(reach.get("grouped"))
    finally:
        plain_step(tmp_path, name, "close")
    return seen


GROUPED = {
    "a-header-with-the-title-directly-in-main": page(
        f"<header>{TITLE}</header>{ROW}{LATER}"
    ),
    "an-empty-contents-wrapper-before-the-row": page(
        f"<div><header>{TITLE}</header>{GONE}{ROW}{LATER}</div>"
    ),
    "a-grid-with-a-count-cell-and-an-action-cell": page(
        f"<div style='{GRID}'>{FULL}<span>12 visits</span>{ACTION}</div>{LATER}"
    ),
    "a-row-in-the-colour-of-its-wrapper": painted("background:#fff", "background:#fff"),
    "an-empty-live-region-before-the-row": page(
        f"<div><header>{TITLE}</header><div role=status></div>{ROW}{LATER}</div>"
    ),
    "an-empty-live-region-directly-in-main": page(
        f"<header>{TITLE}</header><div role=status></div>{ROW}{LATER}"
    ),
    "a-visually-hidden-line-before-the-row": page(
        f"<div><header>{TITLE}</header><p style='position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0,0,0,0)'>Loaded</p>{ROW}{LATER}</div>"
    ),
}
FAR = {
    "a-bare-title-directly-in-main": page(f"{TITLE}{ROW}{LATER}"),
    "a-line-of-text-between-the-header-and-the-row": page(
        f"<header>{TITLE}</header><p>Showing this week</p>{ROW}{LATER}"
    ),
    "a-contents-wrapper-that-holds-a-line-of-text": page(
        f"<div><header>{TITLE}</header><div style='display:contents'><p>Showing this week</p></div>{ROW}{LATER}</div>"
    ),
    "a-grid-action-on-the-second-row": page(
        f"<div style='{GRID}'>{FULL}<span>12 visits</span><span>3 today</span><span>Last visit</span>{ACTION}</div>{LATER}"
    ),
    "a-row-in-another-colour": painted("background:#dbeafe", "background:#fff"),
    "the-first-row-of-a-list-under-a-header-in-main": page(
        f"<header>{TITLE}</header><div>{ROW}{LATER}</div>"
    ),
    "a-row-with-a-border": painted("border:1px solid #888"),
    "a-row-with-a-ring": painted("box-shadow:0 0 0 1px #888"),
    "a-gradient-card": painted("background:linear-gradient(#fff,#dbeafe)"),
    "a-toolbar-of-buttons-above-the-row": page(
        f"<div><header>{TITLE}</header><div><div class=end><button style='{BUTTON}'>Filter</button><button style='{BUTTON}'>Sort</button></div>{ROW}</div>{LATER}</div>"
    ),
}


@pytest.mark.parametrize("html", GROUPED.values(), ids=GROUPED)
def test_an_action_in_the_first_row_under_the_title_has_no_far_claim(
    tmp_path: Path, site: str, browser: ModuleType, html: str
) -> None:
    assert far_claims(tmp_path, site, browser, html) == [True] * len(WIDTHS)


@pytest.mark.parametrize("html", FAR.values(), ids=FAR)
def test_an_action_in_a_card_or_a_later_row_keeps_its_far_claim(
    tmp_path: Path, site: str, browser: ModuleType, html: str
) -> None:
    assert far_claims(tmp_path, site, browser, html) == [None] * len(WIDTHS)
