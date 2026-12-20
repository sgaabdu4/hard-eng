"""The page measure records, for a control, the gap to the nearest text before it in the same row and the width of that row."""

import json
from pathlib import Path
from types import ModuleType

from look_facts import reach_facts
from test_browser import plain_step, session

BUTTON = "min-height:44px;min-width:100px;font-size:16px"
PAGE = (
    "<!doctype html><html lang=en><title>Reach</title>"
    "<style>body{margin:0;font:16px sans-serif}.row{display:flex;justify-content:space-between;align-items:center}"
    ".pin>span{width:150px;text-align:right;white-space:nowrap}.pin>button{width:120px;box-sizing:border-box}</style>"
    "<body><main>"
    "<h1>Units</h1>"
    f"<div class='row pin' style='width:340px'><span>412 3rd Ave</span><button style='{BUTTON}'>Call tenant</button></div>"
    f"<div class='row pin' style='width:1200px'><span>Unit 4</span><button style='{BUTTON}'>Call landlord</button></div>"
    f"<div style='width:1200px'><span>Unit 5</span> <button style='{BUTTON}'>Open unit</button></div>"
    "<table style='width:1200px'><tr><td><a href='#'>Unit 6</a></td><td style='width:900px'></td>"
    f"<td><button style='{BUTTON}'>Pay rent</button></td></tr></table>"
    f"<div class=row style='width:1200px'><button style='{BUTTON}'>Edit first</button><span>Unit 7</span></div>"
    "<div style='display:grid;grid-template-columns:1fr 120px;width:1200px'>"
    f"<div style='display:contents'><span>Unit 8</span><button style='{BUTTON}'>Reopen</button></div></div>"
    "<p style='width:1200px'>Terms apply, "
    "<a href='#' style='display:inline-block;min-height:44px;min-width:44px'>read the terms</a></p>"
    "</main></body>"
)


def measured_page(
    tmp_path: Path, site: str, browser: ModuleType, page: str, html: str
) -> str:
    (tmp_path / f"pages/{page}.html").write_text(html)
    name = session()
    plain_step(tmp_path, name, "set", "viewport", "1280", "900")
    plain_step(tmp_path, name, "open", f"{site}/{page}.html")
    try:
        code = browser.browser_command(
            tmp_path, ["measure", "--session", name, "--name", "state"]
        )
        assert code == 0
    finally:
        plain_step(tmp_path, name, "close")
    return (tmp_path / ".hard-eng/browser/state-1280.json").read_text()


def test_the_measure_records_the_gap_and_row_of_a_control_and_its_text(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    record = json.loads(measured_page(tmp_path, site, browser, "reach", PAGE))
    rows = {item["at"]: item for item in record["measured"]["reach"]}
    assert rows["Call tenant"]["row"] == 340
    assert rows["Call tenant"]["to"] == "412 3rd Ave"
    assert rows["Call tenant"]["gap"] == 340 - 120 - 150
    assert rows["Call landlord"]["row"] == 1200
    assert rows["Call landlord"]["gap"] == 1200 - 120 - 150
    assert rows["Open unit"]["gap"] < 20
    assert rows["Pay rent"]["to"] == "Unit 6"
    assert 1180 < rows["Pay rent"]["row"] <= 1200
    assert rows["Pay rent"]["gap"] > 900
    assert rows["Reopen"]["to"] == "Unit 8"
    assert rows["Reopen"]["row"] == 1200
    assert rows["Reopen"]["gap"] > 900
    assert rows["read the terms"]["gap"] < 20
    assert "Edit first" not in rows
    far = {fact.key: fact.ok for fact in reach_facts(record["measured"])}
    assert far["Call tenant"] is True
    assert far["Call landlord"] is False
    assert far["Open unit"] is True
    assert far["Pay rent"] is False
    assert far["Reopen"] is False
    assert far["read the terms"] is True


ICON = "<svg width=16 height=16 aria-hidden=true><circle cx=8 cy=8 r=6 /></svg>"
STYLE = (
    "<style>body{margin:0;font:16px sans-serif}"
    ".bar{display:flex;justify-content:space-between;align-items:center;width:1280px}"
    ".end{display:flex;gap:8px;align-items:center}</style>"
)
ACTIONS = (
    "<div class=end>"
    f"<button aria-label='Ask' style='{BUTTON}'>{ICON}</button>"
    f"<button aria-label='Notifications' style='{BUTTON}'>{ICON}</button>"
    f"<button style='{BUTTON}'>Logout</button></div>"
)
PERIODS = (
    "<article style='width:1200px'><header class=bar style='width:1200px'>"
    "<span>Showing: 1 Nov to 7 Nov</span>"
    + "".join(
        f"<button style='{BUTTON}'>{name}</button>"
        for name in ("This Week", "This Month", "Last Month", "Custom")
    )
    + "</header></article>"
)
STICKY_BAR = (
    "<!doctype html><html lang=en><title>Bars</title>"
    f"{STYLE}<body><main>"
    f"<header class=bar style='position:sticky;top:0'><span>Acme</span><span>Admin Portal</span>{ACTIONS}</header>"
    f"<h1>Units</h1>{PERIODS}"
    "<nav class=bar style='position:sticky;top:0;width:800px'><span>Section</span>"
    f"<a href='#' style='{BUTTON}'>Go on</a></nav>"
    "<nav class=bar style='position:sticky;top:0;width:800px'><span>Other</span>"
    f"<a href='#' style='{BUTTON}'>Go on</a></nav>"
    "<div role=toolbar class=bar style='width:1200px'><span>Bulk</span>"
    f"<button style='{BUTTON}'>Archive</button></div>"
    "<div role=tablist class=bar style='width:1200px'><span>Views</span>"
    f"<button role=tab style='{BUTTON}'>Tab end</button></div>"
    "<div class=bar style='width:1200px'><span>Unit 4</span>"
    f"<button style='{BUTTON}'>Call landlord</button></div>"
    "<div class=bar style='width:340px'><span>412 3rd Ave</span>"
    f"<button style='{BUTTON}'>Call tenant</button></div>"
    "</main>"
    f"<footer class=bar><span>Terms</span><button style='{BUTTON}'>Contact us</button></footer>"
    "</body>"
)
WIDE_BAR = (
    "<!doctype html><html lang=en><title>Wide bars</title>"
    f"{STYLE}<style>html,body{{height:100%}}</style><body>"
    f"<header class=bar><span>Acme</span><span>Admin Portal</span>{ACTIONS}</header>"
    f"<main><div style='height:200px'></div>{PERIODS}"
    "<nav class=bar style='width:1200px'><span>Section</span>"
    f"<a href='#' style='{BUTTON}'>Go on</a></nav>"
    "<div style='height:1000px'></div>"
    "<footer class=bar style='width:1200px'><span>Card</span>"
    f"<button style='{BUTTON}'>Card footer</button></footer>"
    "<div style='height:200px'></div></main></body>"
)
SIDEBAR = (
    "<!doctype html><html lang=en><title>Sidebar</title>"
    f"{STYLE}<style>body{{display:flex}}</style><body>"
    "<nav style='width:200px'><a href='#'>Listings</a> <a href='#'>Landlords</a></nav>"
    "<main style='width:1000px'><div style='display:flex;justify-content:flex-end'>"
    "<select aria-label='Property type' style='min-height:44px'><option>Any</option><option>House</option><option>Flat</option></select></div>"
    "<div class=bar style='width:340px'><span>412 3rd Ave</span>"
    f"<button style='{BUTTON}'>Call tenant</button></div></main></body>"
)
CARD_BUTTONS = ["Custom", "Last Month", "This Month", "This Week"]


def reach_of(
    tmp_path: Path, site: str, browser: ModuleType, page: str, html: str
) -> tuple[list[str], list[str], dict[str, bool | None]]:
    record = json.loads(measured_page(tmp_path, site, browser, page, html))
    reach = record["measured"]["reach"]
    facts = sorted(item["at"] for item in reach if "gap" in item)
    marked = sorted(item["at"] for item in reach if item.get("grouped") is True)
    far = {fact.key: fact.ok for fact in reach_facts(record["measured"])}
    return facts, marked, far


def test_a_control_in_a_sticky_or_wide_page_bar_or_a_control_group_has_no_reach_fact(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    facts, marked, far = reach_of(tmp_path, site, browser, "bars", STICKY_BAR)
    assert facts == sorted([*CARD_BUTTONS, "Call landlord", "Call tenant"]), facts
    assert marked == [
        "Archive",
        "Ask",
        "Contact us",
        "Go on",
        "Go on",
        "Logout",
        "Notifications",
        "Tab end",
    ], marked
    assert far["Call landlord"] is False
    assert far["Call tenant"] is True


def test_a_header_at_the_page_top_is_a_page_bar_and_a_card_header_or_footer_is_not(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    facts, marked, _ = reach_of(tmp_path, site, browser, "wide", WIDE_BAR)
    assert marked == ["Ask", "Logout", "Notifications"], marked
    assert facts == sorted([*CARD_BUTTONS, "Card footer", "Go on"]), facts


def test_a_control_is_never_paired_with_text_from_another_page_region(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    record = json.loads(measured_page(tmp_path, site, browser, "sidebar", SIDEBAR))
    pairs = {
        item["at"]: item["to"] for item in record["measured"]["reach"] if "gap" in item
    }
    assert pairs == {"Landlords": "Listings", "Call tenant": "412 3rd Ave"}, pairs
    marked = [
        item["at"]
        for item in record["measured"]["reach"]
        if item.get("grouped") is True
    ]
    assert marked == ["Property type"], marked


NAMED_SELECTS = (
    "<!doctype html><html lang=en><title>Selects</title>"
    "<style>body{margin:0;font:16px sans-serif}</style><body><main><h1>Search</h1>"
    "<label for=kind>Property type</label>"
    "<select id=kind style='min-height:44px'><option>Any</option><option>House</option><option>Flat</option></select>"
    "<select aria-label='Sort order' style='min-height:44px'><option>Newest</option><option>Oldest</option></select>"
    "<span id=beds>Bedrooms</span>"
    "<select aria-labelledby=beds style='min-height:44px'><option>One</option><option>Two</option></select>"
    "<label><span aria-hidden=true>home</span> Colour "
    "<select style='min-height:44px'><option>Red</option><option>Blue</option></select></label>"
    "</main></body>"
)


def test_a_native_select_is_named_by_its_label_and_not_by_its_options(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    record = json.loads(
        measured_page(tmp_path, site, browser, "selects", NAMED_SELECTS)
    )
    measured = record["measured"]
    names = sorted(item["at"] for item in measured["sizes"]["controls"])
    assert names == ["Bedrooms", "Colour", "Property type", "Sort order"], names
    reached = sorted(item["at"] for item in measured["reach"])
    assert reached == ["Bedrooms", "Colour", "Property type", "Sort order"], reached
    assert {fact.key for fact in reach_facts(measured)} >= {"Property type"}


TITLE_ROW = (
    "<!doctype html><html lang=en><title>Title row</title>"
    f"{STYLE}<body><main>"
    "<div class=bar><h1>Units</h1><div class=end>"
    f"<button style='{BUTTON}'>Export</button><button style='{BUTTON}'>New unit</button>"
    "</div></div>"
    "<form><h2>Contact</h2><div class=bar style='width:1200px'><span>Email</span>"
    f"<button style='{BUTTON}'>Verify email</button></div></form>"
    "<article><div class=bar style='width:1200px'><h2>Revenue</h2>"
    f"<button style='{BUTTON}'>View revenue</button></div></article>"
    "</main></body>"
)


def test_actions_at_the_right_of_the_page_title_row_are_a_page_bar(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    _, marked, far = reach_of(tmp_path, site, browser, "title", TITLE_ROW)
    assert marked == ["Export", "New unit"], marked
    assert far["Verify email"] is False
    assert far["View revenue"] is False


def test_a_hidden_heading_before_the_shown_page_title_is_not_the_page_title(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = TITLE_ROW.replace("<main>", "<main><h1 style='display:none'>Units</h1>", 1)
    _, marked, _ = reach_of(tmp_path, site, browser, "hidden", page)
    assert marked == ["Export", "New unit"], marked


APP_HEADER = (
    "<!doctype html><html lang=en><title>App header</title>"
    f"{STYLE}<body><div id=root>"
    "<header class=bar><h1>Acme</h1><a href='#'>Account</a></header>"
    "<main><div class=bar><h2>Units</h2>"
    f"<button style='{BUTTON}'>Export units</button></div></main>"
    "</div></body>"
)


def test_a_logo_heading_in_the_app_header_is_not_the_page_title(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    _, marked, _ = reach_of(tmp_path, site, browser, "app", APP_HEADER)
    assert "Export units" in marked, marked


HEAD_BLOCK = (
    "<!doctype html><html lang=en><title>Head block</title>"
    f"{STYLE}<body><main>"
    "<div><div class=bar><h1>Visits</h1><a href='#'>Help</a></div>"
    "<div class=bar style='width:1200px'><span>12 visits</span>"
    f"<button style='{BUTTON}'>Add a visit</button></div></div>"
    "<div class=bar style='width:1200px'><span>Unit 5</span>"
    f"<button style='{BUTTON}'>Open unit</button></div>"
    "</main></body>"
)


def test_an_action_on_the_row_under_the_page_title_is_grouped(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    _, marked, far = reach_of(tmp_path, site, browser, "head", HEAD_BLOCK)
    assert marked == ["Add a visit", "Help"], marked
    assert far["Open unit"] is False
    page = HEAD_BLOCK.replace("</a></div>", "</a></div><p>Every visit this week</p>", 1)
    _, marked, far = reach_of(tmp_path, site, browser, "subtitle", page)
    assert marked == ["Help"], marked
    assert far["Add a visit"] is False
    action = f"<button style='{BUTTON}'>Add a visit</button>"
    page = HEAD_BLOCK.replace(
        action, f"<input type=button aria-label='Add a visit' style='{BUTTON}'>"
    )
    _, marked, _ = reach_of(tmp_path, site, browser, "input", page)
    assert marked == ["Add a visit", "Help"], marked
    for name, opening, tag in (
        ("form", "form", "form"),
        ("card", "article", "article"),
        ("region", "div role=region aria-label=Visits", "div"),
    ):
        page = HEAD_BLOCK.replace(
            "<div class=bar style='width:1200px'><span>12",
            f"<{opening} class=bar style='width:1200px'><span>12",
        ).replace(f"{action}</div>", f"{action}</{tag}>")
        _, marked, far = reach_of(tmp_path, site, browser, name, page)
        assert marked == ["Help"], marked
        assert far["Add a visit"] is False


META_ROW = (
    "<div class=bar style='width:1200px;margin-top:12px'>"
    "<div><span>12 visits</span> <span>3 today</span></div>"
    f"<div><button style='{BUTTON}'>Add a visit</button></div></div>"
)
LISTED_HEAD = (
    "<!doctype html><html lang=en><title>Listed head</title>"
    f"{STYLE}<body><main><div style='padding:32px'>"
    "<header><div><h1>Visits</h1><p>Every visit this week</p></div></header>"
    f"{META_ROW}<div><p>Two updates</p></div>"
    "<ul><li>Unit 4 visit</li><li>Unit 5 visit</li></ul>"
    "</div></main></body>"
)


def test_an_action_on_the_first_row_after_the_title_block_is_grouped_above_a_list(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    _, marked, _ = reach_of(tmp_path, site, browser, "listed", LISTED_HEAD)
    assert marked == ["Add a visit"], marked
    contents = LISTED_HEAD.replace(
        META_ROW, f"<div style='display:contents'>{META_ROW}</div>"
    )
    _, marked, _ = reach_of(tmp_path, site, browser, "contents", contents)
    assert marked == ["Add a visit"], marked
    lower = "<div class=bar style='width:1200px'><span>Last visit</span>"
    lower += f"<button style='{BUTTON}'>Open visit</button></div>"
    joined = LISTED_HEAD.replace(META_ROW, f"<div>{META_ROW}{lower}</div>")
    _, marked, far = reach_of(tmp_path, site, browser, "joined", joined)
    assert marked == ["Add a visit"], marked
    assert far["Open visit"] is False
    short = LISTED_HEAD.replace(META_ROW, f"<div><div>3 today</div>{lower}</div>")
    _, _, far = reach_of(tmp_path, site, browser, "short", short)
    assert far["Open visit"] is False
    second = LISTED_HEAD.replace("</header>", "</header><p>Showing this week</p>")
    in_item = LISTED_HEAD.replace(META_ROW, f"<ul><li>{META_ROW}</li></ul>")
    card = LISTED_HEAD.replace("margin-top:12px", "border:1px solid #888")
    ring = LISTED_HEAD.replace("margin-top:12px", "box-shadow:0 0 0 1px #888")
    pages = (("second", second), ("item", in_item), ("card", card), ("ring", ring))
    for page, html in pages:
        _, marked, far = reach_of(tmp_path, site, browser, page, html)
        assert marked == [], marked
        assert far["Add a visit"] is False


def settings_page(names: tuple[str, ...], *, wrapped: bool) -> str:
    head = "<h1>Settings</h1>" + "".join(
        f"<div class=bar style='width:1200px'><span>{name}</span>"
        f"<button role=switch aria-checked=false aria-label='{name} switch' "
        f"style='{BUTTON}'>{ICON}</button></div>"
        for name in names
    )
    return (
        "<!doctype html><html lang=en><title>Settings</title>"
        f"{STYLE}<body><main>{f'<div>{head}</div>' if wrapped else head}</main></body>"
    )


def test_a_far_switch_on_a_settings_row_under_the_page_title_is_still_far(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    pages = {
        "settings": settings_page(("Email alerts", "Dark mode"), wrapped=False),
        "wrapped": settings_page(("Email alerts", "Dark mode"), wrapped=True),
        "one": settings_page(("Email alerts",), wrapped=True),
    }
    for page, html in pages.items():
        _, marked, far = reach_of(tmp_path, site, browser, page, html)
        assert marked == [], marked
        assert far["Email alerts switch"] is False
