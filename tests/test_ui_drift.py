"""Drift between screens: one repeated part that two captured screens draw with different padding fails the proof, and a change to the shared library needs two captured routes."""

import json
import re
import subprocess
from pathlib import Path
from types import ModuleType, SimpleNamespace
from typing import cast

import pytest
import ui_drift
from conftest import git
from measure_pages import measure_html, measure_page_text
from test_local_ui_proof import clear_ci, web_change_repo, write_clean_browser
from test_ui_quality import REAL_UX, full_ship, ready
from ui_proof import on_route

ROWS = (
    ".row{display:flex;align-items:center;gap:8px;border-bottom:1px solid #ddd;padding:{pad}px}"
    "ul{list-style:none;margin:0;padding:0}"
)
LIST = "<ul>{rows}</ul>"
ROW = "<li class=row><span>Name {n}</span><span>Role</span></li>"


def list_page(
    tmp_path: Path, site: str, browser: ModuleType, name: str, pad: int, region: str
) -> dict[str, object]:
    rows = "".join(ROW.format(n=n) for n in range(3))
    body = LIST.format(rows=rows)
    if region != "main":
        body = f"<nav>{body}</nav>"
    return measure_html(
        tmp_path, site, browser, body, ROWS.replace("{pad}", str(pad)), name=name
    )


def test_two_screens_with_different_row_padding_fail(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    first = list_page(tmp_path, site, browser, "one", 12, "main")
    second = list_page(tmp_path, site, browser, "two", 16, "main")
    [problem] = ui_drift.drift_problem([first, second])
    assert "one-1280.png" in problem
    assert "two-1280.png" in problem
    assert "padding" in problem


def test_a_nav_list_and_a_main_list_pass(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    first = list_page(tmp_path, site, browser, "one", 12, "main")
    second = list_page(tmp_path, site, browser, "two", 16, "nav")
    assert ui_drift.drift_problem([first, second]) == []


def test_the_same_screen_twice_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    first = list_page(tmp_path, site, browser, "one", 12, "main")
    second = list_page(tmp_path, site, browser, "two", 12, "main")
    assert ui_drift.drift_problem([first, second]) == []


FIGURES = (
    ".figures{display:flex;border-top:1px solid #ddd}"
    ".figures>figure{margin:0;padding:16px 24px;border-left:1px solid #ddd}"
    ".figures>figure:first-child{border-left:0;padding-left:{first}px}"
    ".figures>figure+figure{padding-left:{rest}px}"
)
FIGURE = "<figure><strong>{n}</strong><figcaption>Sold</figcaption></figure>"


def figure_row(
    tmp_path: Path, site: str, browser: ModuleType, name: str, first: int, rest: int
) -> dict[str, object]:
    css = FIGURES.replace("{first}", str(first)).replace("{rest}", str(rest))
    body = f"<div class=figures>{''.join(FIGURE.format(n=n) for n in range(3))}</div>"
    return measure_html(tmp_path, site, browser, body, css, name=name)


def test_a_figure_row_whose_first_cell_has_no_left_padding_passes_on_two_screens(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    first = figure_row(tmp_path, site, browser, "one", 0, 24)
    second = figure_row(tmp_path, site, browser, "two", 0, 24)
    lefts = {
        cast(list[int], part["padding"])[3] for part in ui_drift.measured_parts(first)
    }
    assert lefts == {0, 24}
    assert ui_drift.drift_problem([first, second]) == []


def test_a_figure_row_with_every_cell_at_0_on_one_screen_and_24_on_the_other_fails(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    first = figure_row(tmp_path, site, browser, "one", 0, 0)
    second = figure_row(tmp_path, site, browser, "two", 24, 24)
    problems = ui_drift.drift_problem([first, second])
    assert problems
    assert all("padding left 0 against 24" in problem for problem in problems)


def screen(
    name: str, parts: list[dict[str, object]], width: int = 1280
) -> dict[str, object]:
    return {
        "image": f"{name}-{width}.png",
        "width": width,
        "measured": {"parts": parts},
    }


def drift_records(
    first: tuple[int, ...], second: tuple[int, ...]
) -> list[dict[str, object]]:
    return [
        screen(name, [part(pad, "/") for pad in pads])
        for name, pads in (("one", first), ("two", second))
    ]


def test_a_part_with_padding_16_on_one_screen_and_24_on_the_other_fails() -> None:
    [problem] = ui_drift.drift_problem(drift_records((16,), (24,)))
    assert "one-1280.png and two-1280.png" in problem
    assert "padding 16 against 24" in problem


@pytest.mark.parametrize(
    ("first", "second"),
    [((0, 24), (24,)), ((0,), (0, 24))],
    ids=["first-cell-on-one-screen-only", "one-cell-against-three"],
)
def test_a_screen_whose_paddings_all_appear_on_the_other_screen_passes(
    first: tuple[int, ...], second: tuple[int, ...]
) -> None:
    assert ui_drift.drift_problem(drift_records(first, second)) == []


def test_paddings_that_each_screen_alone_holds_fail() -> None:
    [problem] = ui_drift.drift_problem(drift_records((16, 24), (0, 24)))
    assert "padding 16 against 24" in problem


def sided(*padding: int) -> dict[str, object]:
    return {**part(0, "/"), "padding": list(padding)}


@pytest.mark.parametrize(
    ("first", "second", "named"),
    [
        ((0, 24, 0, 0), (0, 24, 0, 24), "padding left 0 against 24"),
        ((0, 8, 0, 8), (8, 8, 8, 8), "padding top and bottom 0 against 8"),
        (
            (0, 8, 8, 0),
            (8, 8, 0, 8),
            "padding top and left 0 against 8 and padding bottom 8 against 0",
        ),
        ((0, 0, 0, 24), (24, 24, 24, 24), "padding top, right and bottom 0 against 24"),
    ],
    ids=["one side", "two sides", "two pairs", "three sides"],
)
def test_a_same_part_finding_names_the_side_of_each_length(
    first: tuple[int, ...], second: tuple[int, ...], named: str
) -> None:
    [problem] = ui_drift.drift_problem(
        [screen("one", [sided(*first)]), screen("two", [sided(*second)])]
    )
    assert named in problem


SAME = "one-1280.png and two-1280.png draw the same part"
FIX = "use one part on both screens, or give one of them a different region, structure, border or background"


def test_two_drifted_parts_at_one_width_give_two_lines() -> None:
    records = [
        screen("one", two_parts(8, 4, "/")),
        screen("two", two_parts(16, 12, "/")),
    ]
    assert ui_drift.drift_problem(records) == [
        f"{SAME} (Name `li` and Name `li`) with padding 8 against 16 (limit 1 px) at 1280 px; {FIX}",
        f"{SAME} (Total `li` and Total `li`) with gap 4 against 12 (limit 1 px) at 1280 px; {FIX}",
    ]


def test_a_part_whose_padding_and_gap_both_drift_gives_one_line_naming_both() -> None:
    records = [
        screen("one", [part(8, "/", gap=4)]),
        screen("two", [part(16, "/", gap=12)]),
    ]
    assert ui_drift.drift_problem(records) == [
        f"{SAME} (Name `li` and Name `li`) with padding 8 against 16 and gap 4 against 12 (limit 1 px) at 1280 px; {FIX}"
    ]


def test_a_part_that_drifts_at_two_widths_gives_one_line_for_each_width() -> None:
    records = [
        screen(name, [part(pad, "/")], width)
        for width in (390, 1280)
        for name, pad in (("one", 8), ("two", 16))
    ]
    assert ui_drift.drift_problem(records) == [
        f"{SAME} (Name `li` and Name `li`) with padding 8 against 16 (limit 1 px) at 1280 px; {FIX}",
        f"{SAME.replace('1280', '390')} (Name `li` and Name `li`) with padding 8 against 16 (limit 1 px) at 390 px; {FIX}",
    ]


def test_three_screens_where_one_differs_give_one_line_for_the_part() -> None:
    records = drift_records((8,), (16,))
    records.append({**records[1], "image": "three-1280.png"})
    assert ui_drift.drift_problem(records) == [
        f"{SAME} (Name `li` and Name `li`) with padding 8 against 16 (limit 1 px) at 1280 px; {FIX}"
    ]


UNRELATED = {
    "table-name-cell-and-breadcrumb-bar": (
        1280,
        (
            ".tablecard{border:1px solid #ccc;overflow-x:auto}table{border-collapse:collapse}"
            "th,td{padding:12px 16px;height:48px;text-align:left}th a{display:inline-flex}"
        ),
        "<div><div class=tablecard><table><tbody><tr><th><a href=#>Ada Byron</a></th>"
        + "<td>Admin</td>" * 5
        + "</tr></tbody></table></div><div><p>Five people</p><p>Two invited</p></div></div>",
        (
            ".head{border:1px solid #ccc;background:#f6f6f8}.bar{display:flex;align-items:center;gap:16px;padding:0 32px;height:72px}"
            ".bar p,.bar a{display:flex;align-items:center;gap:8px;margin:0}"
        ),
        (
            "<div><div class=head><div class=bar><p><a href=#><svg width=12 height=12><rect width=12 height=12 /></svg>Back</a>"
            "<svg width=12 height=12><rect width=12 height=12 /></svg><span>Order 12</span></p></div></div>"
            "<div><p>Placed today</p><p>Two items</p></div></div>"
        ),
    ),
    "item-count-row-and-tinted-call-box": (
        1280,
        ".count p{display:flex;flex-wrap:wrap;gap:8px 16px;margin:0}.count p>span:first-child{display:flex;gap:8px}.top p{margin:0}",
        (
            "<div><div class=top><div class=count><p><span><span>Items</span><b>12</b></span><span>Open 4</span><span>Late 1</span>"
            "<span>Done 7</span><span><a href=#>All items</a></span></p></div><div><p>Updated today</p></div></div>"
            "<div><p>First item</p><p>Second item</p></div></div>"
        ),
        ".tint{display:flex;gap:12px 16px;padding:12px 16px;background:#e8eefc}.tint p{margin:0}",
        (
            "<div><div><p>Plan</p><p>Billing</p></div><div class=tint><div><p>Call us to change your plan</p>"
            "<p>We answer within a day</p></div><a href=#>Call</a></div>"
            "<dl><dt>Seats</dt><dd>4</dd></dl><details><summary>More</summary></details>"
            "<div><p>Usage</p><p>Limits</p></div></div>"
        ),
    ),
    "card-footer-pair-and-facts-table-row": (
        390,
        ".foot{display:flex;flex-wrap:wrap;gap:2px 16px;margin:0}.foot>div{display:flex;gap:8px}dd{margin:0}",
        "<div><dl class=foot><div><dt>Due</dt><dd>4 May</dd></div><div><dt>Owner</dt><dd>Ada</dd></div></dl></div>",
        (
            ".facts{display:grid;gap:1px;border:1px solid #ccc;background:#ccc;margin:0}"
            ".facts>div{display:flex;gap:12px;padding:12px 16px;background:#fff}dd{margin:0}"
        ),
        (
            "<div><dl class=facts><div><dt>Status</dt><dd>Open</dd></div><div><dt>Area</dt><dd>North</dd></div>"
            "<div><dt>Created</dt><dd>2 May</dd></div></dl></div>"
        ),
    ),
    "stats-strip-and-boxed-fact-cells": (
        1280,
        (
            ".strip{display:flex}.strip dl{margin:0;padding:0 24px 0 0;border-right:1px solid #ccc}"
            ".strip dl+dl{padding-left:24px}dt{font-size:13.5px;line-height:20px}dd{margin:0}"
            ".strip dd{font-size:26px;line-height:32px;font-weight:600}"
        ),
        (
            "<div class=strip><dl><dt>Due</dt><dd>4</dd></dl><dl><dt>Done</dt><dd>0</dd></dl>"
            "<dl><dt>Left</dt><dd>4</dd></dl></div>"
        ),
        (
            ".facts{display:grid;grid-template-columns:repeat(3,1fr);border:1px solid #ccc}"
            ".facts dl{margin:0;padding:12px 16px;border-right:1px solid #ccc}"
            "dt{font-size:13.5px;line-height:20px}dd{margin:0}.facts dd{font-size:15px;line-height:22px}"
        ),
        (
            "<div class=facts><dl><dt>Seats</dt><dd>4 of 10 in use</dd></dl><dl><dt>Plan</dt><dd>Team</dd></dl>"
            "<dl><dt>Region</dt><dd>Not<br>set</dd></dl></div>"
        ),
    ),
    "icon-link-and-text-link-rows": (
        1280,
        (
            ".nav>div{display:flex;align-items:center;padding:8px 12px;border-bottom:1px solid #ccc}"
            ".nav a{display:inline-flex;align-items:center;gap:12px}"
        ),
        (
            "<div class=nav><div><a href=#><svg width=20 height=20><rect width=20 height=20 /></svg>Home</a></div>"
            "<div><a href=#><svg width=20 height=20><rect width=20 height=20 /></svg>Orders</a></div></div>"
        ),
        (
            ".nav>div{display:flex;align-items:center;padding:8px 12px;border-bottom:1px solid #ccc}"
            ".nav a{display:inline-flex;align-items:center;gap:12px}"
        ),
        "<div class=nav><div><a href=#>Home</a></div><div><a href=#>Orders</a></div></div>",
    ),
    "logo-bar-and-back-link-bar": (
        768,
        (
            ".bar{border-bottom:1px solid #ccc;background:#f6f6f8}"
            ".row{display:flex;align-items:center;justify-content:space-between;min-height:64px;padding:0 20px}"
            ".row p{margin:0;display:flex;align-items:center}.row a{display:inline-flex;align-items:center;gap:8px;height:44px}"
        ),
        (
            "<div><div class=bar><div class=row><p><svg width=120 height=40><rect width=120 height=40 /></svg></p>"
            "<a href=#>Open the shop</a></div></div><div><p>Shop settings</p><p>Two changes</p></div></div>"
        ),
        (
            ".bar{border-bottom:1px solid #ccc;background:#f6f6f8}"
            ".row{display:flex;align-items:center;justify-content:space-between;min-height:64px;padding:0 20px}"
            ".row p{margin:0;display:flex;align-items:center}.row a{display:inline-flex;align-items:center;gap:8px;height:44px}"
        ),
        (
            "<div><div class=bar><div class=row><p><a href=#><svg width=16 height=16><rect width=16 height=16 /></svg>"
            "Orders</a></p></div></div><div><p>Order 12</p><p>Placed today</p></div></div>"
        ),
    ),
}


@pytest.mark.parametrize("pair", list(UNRELATED))
def test_unrelated_parts_on_two_routes_are_not_one_part(
    tmp_path: Path, site: str, browser: ModuleType, pair: str
) -> None:
    width, first_css, first, second_css, second = UNRELATED[pair]
    records = [
        measure_html(tmp_path, site, browser, body, css, name=name, width=width)
        for name, css, body in (("one", first_css, first), ("two", second_css, second))
    ]
    assert ui_drift.drift_problem(records) == []


CARDS = ".cards>div{border:1px solid #ccc;border-radius:8px;margin-bottom:16px}.cards p,.cards h3{margin:0}.p-4{padding:16px}.p-6{padding:24px}"


@pytest.mark.parametrize(
    ("first", "second"),
    [
        (("p-4", "Orders", 1), ("p-4", "Orders", 1)),
        (("p-4", "Orders", 1), ("p-6", "Orders", 1)),
        (("p-4", "Orders", 1), ("p-4", "People", 1)),
    ],
    ids=["same-markup", "different-classes", "different-text"],
)
def test_one_card_with_different_padding_on_two_routes_is_still_one_part(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    first: tuple[str, str, int],
    second: tuple[str, str, int],
) -> None:
    def cards(name: str, spec: tuple[str, str, int], pad: int) -> dict[str, object]:
        kind, title, extra = spec
        card = f"<div class={kind}><h3>{title}</h3>{'<p>Body text</p>' * extra}</div>"
        css = CARDS + ("" if kind == "p-6" else f".p-4{{padding:{pad}px}}")
        return measure_html(
            tmp_path,
            site,
            browser,
            f"<div class=cards>{card * 3}</div>",
            css,
            name=name,
        )

    second_pad = 24 if second[0] == "p-4" else 16
    [problem] = ui_drift.drift_problem(
        [cards("one", first, 16), cards("two", second, second_pad)]
    )
    assert "padding 16 against 24" in problem


CHIPS = ".chips>div{display:flex;gap:8px;border-bottom:1px solid #ccc}"


def test_one_row_with_more_chips_on_another_route_is_still_one_part(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    records = [
        measure_html(
            tmp_path,
            site,
            browser,
            f"<div class=chips>{f'<div>{chip}</div>' * 3}</div>",
            CHIPS + f".chips>div{{padding:{pad}px}}",
            name=name,
        )
        for name, chip, pad in (
            ("one", "<span>Red</span><span>Blue</span>", 8),
            ("two", "<span>Red</span><span>Blue</span><span>Green</span>", 16),
        )
    ]
    [problem] = ui_drift.drift_problem(records)
    assert "padding 8 against 16" in problem


MENU = (
    ".menu{padding-top:12px;border-top:1px solid #ccc}.item{display:flex;align-items:center;gap:12px;padding:6px 12px}"
    ".item>span{display:grid;place-items:center;text-align:start;width:36px;height:36px;border-radius:50%;background:#dde}"
)


def test_a_letter_centred_in_a_circle_has_one_text_offset_for_every_letter(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    records = [
        measure_html(
            tmp_path,
            site,
            browser,
            f"<div><div class=menu>{f'<div class=item><span>{letter}</span><div>{letter}ay</div></div>' * 2}</div></div>",
            MENU,
            name=name,
        )
        for name, letter in (("one", "F"), ("two", "M"))
    ]
    assert ui_drift.drift_problem(records) == []


BOXES = ".boxes{display:grid;grid-template-columns:repeat(4,60px);gap:8px}.boxes>*{display:block;height:24px;background:#eee;border:0;padding:{pad}px}"


def boxes_page(
    tmp_path: Path, site: str, browser: ModuleType, name: str, box: str, pad: int
) -> dict[str, object]:
    body = f"<div class=boxes>{box * 4}</div>"
    return measure_html(
        tmp_path, site, browser, body, BOXES.replace("{pad}", str(pad)), name=name
    )


def test_empty_repeated_boxes_with_different_padding_on_two_routes_pass(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    first = boxes_page(tmp_path, site, browser, "one", "<div></div>", 2)
    second = boxes_page(tmp_path, site, browser, "two", "<div></div>", 0)
    assert ui_drift.drift_problem([first, second]) == []


@pytest.mark.parametrize(
    "box",
    [
        "<div>7</div>",
        "<input aria-label=Day>",
        '<div><img alt="" width=12 height=12 src="data:image/svg+xml,%3Csvg xmlns=%22http://www.w3.org/2000/svg%22/%3E"></div>',
        "<div><svg width=12 height=12 aria-hidden=true><rect width=12 height=12 /></svg></div>",
    ],
    ids=["filled-cell", "input", "picture-cell", "icon-cell"],
)
def test_filled_cells_and_inputs_with_different_padding_on_two_routes_fail(
    tmp_path: Path, site: str, browser: ModuleType, box: str
) -> None:
    first = boxes_page(tmp_path, site, browser, "one", box, 2)
    second = boxes_page(tmp_path, site, browser, "two", box, 8)
    [problem] = ui_drift.drift_problem([first, second])
    assert "padding 2 against 8" in problem


def view_record(
    tmp_path: Path, site: str, browser: ModuleType, name: str, at: str
) -> dict[str, object]:
    page = "<!doctype html><html lang=en><title>Reports</title><body><main><p>Reports</p></main></body>"
    (tmp_path / "pages/reports.html").write_text(page)
    return measure_page_text(tmp_path, site, browser, page, name=name, at=at)


@pytest.mark.parametrize(
    "views",
    [("?view=a", "?view=b"), ("#/users", "#/orders")],
    ids=["query", "hash"],
)
def test_two_views_of_one_page_each_meet_the_library_rule(
    tmp_path: Path, site: str, browser: ModuleType, views: tuple[str, str]
) -> None:
    routes = [f"/reports.html{view}" for view in views]
    records = [
        view_record(tmp_path, site, browser, name, route)
        for name, route in zip(("one", "two"), routes, strict=True)
    ]
    assert ui_drift.library_problem("src/ui/Button.tsx", routes, records) is None


@pytest.mark.parametrize(
    ("captured", "missing"),
    [(("/", "/#/orders"), None), (("/#/orders",), "/"), (("/",), "/#/orders")],
    ids=["one-capture-each", "hash-capture-only", "home-capture-only"],
)
def test_a_home_route_and_a_hash_route_each_need_their_own_capture(
    captured: tuple[str, ...], missing: str | None
) -> None:
    records = [{"route": route} for route in captured]
    problem = ui_drift.library_problem("src/ui/Button.tsx", ["/", "/#/orders"], records)
    if missing is None:
        assert problem is None
    else:
        assert problem is not None
        assert f"no capture shows the route {missing};" in problem


def test_one_capture_of_a_page_with_no_query_meets_neither_query_route(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    record = view_record(tmp_path, site, browser, "one", "/reports.html")
    for view in ("a", "b"):
        assert not on_route(str(record["route"]), f"/reports.html?view={view}")
        problem = ui_drift.library_problem(
            "src/ui/Button.tsx",
            [f"/reports.html?view={view}", "/reports.html"],
            [record],
        )
        assert problem is not None
        assert f"no capture shows the route /reports.html?view={view}" in problem


def test_a_secret_query_or_hash_value_never_reaches_the_record(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    at = "/reports.html?view=a&token=k3pt0ut1#state=open&access_token=k3pt0ut2"
    record = view_record(tmp_path, site, browser, "one", at)
    assert record["route"] == "/reports.html?view=a#state=open"
    assert on_route(str(record["route"]), "/reports.html?view=a")
    stored = (tmp_path / ".hard-eng/browser/one-1280.json").read_text()
    assert "k3pt0ut" not in stored


def library_repo(tmp_path: Path, monkeypatch: pytest.MonkeyPatch, ux: str) -> Path:
    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path, ux=ux, design="# Design\n\n## Overview\nNavy.\n")
    (root / "src/ui/Button.tsx").write_text(
        "export const Button = () => <button>Stop</button>;\n"
    )
    return root


def test_a_library_change_with_one_route_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import local_ui_proof
    from conftest import commit

    root = library_repo(tmp_path, monkeypatch, REAL_UX)
    commit(root, "library change")
    write_clean_browser(root, route="/account")
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None
    assert "src/ui/Button.tsx" in problem
    assert "2 or more routes" in problem


def test_a_screen_only_change_with_one_route_passes(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import local_ui_proof

    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path, design="# Design\n\n## Overview\nNavy.\n")
    write_clean_browser(root, route="/account")
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is None or "2 or more routes" not in problem


def test_a_library_change_under_a_plan_with_no_surface_route_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import local_ui_proof
    from conftest import commit

    ux = REAL_UX.replace("/account, rendered", "the account page, rendered")
    root = library_repo(tmp_path, monkeypatch, ux)
    commit(root, "library change")
    write_clean_browser(root, route="/account")
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None and "2 or more routes" in problem


def test_a_small_library_change_with_no_plan_needs_no_surface_routes(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import local_ui_proof
    from conftest import commit, git

    root = library_repo(tmp_path, monkeypatch, REAL_UX)
    git(root, "checkout", "HEAD~1", "--", "PLAN.md")
    commit(root, "library change with no plan")
    write_clean_browser(root, route="/account")
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None and problem.startswith("Look review: no record")


def test_a_one_route_screen_change_beside_a_library_test_and_helper_passes(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import local_ui_proof
    from conftest import commit

    clear_ci(monkeypatch)
    root = web_change_repo(
        tmp_path, design="# Design\n\n## Overview\nNavy.\n", commit_work=False
    )
    (root / "src/ui/Button.test.tsx").write_text("export const seen = 1;\n")
    (root / "src/ui/format.ts").write_text(
        "export const twice = (n: number) => n * 2;\n"
    )
    commit(root, "screen change with a library test and helper")
    write_clean_browser(root, route="/account")
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None and problem.startswith("Look review: no record")


LIBRARY_FILE: dict[str, object] = {
    "filename": "src/ui/Button.tsx",
    "patch": "+export const Button = () => <button>Stop</button>;",
}


def ship_library(root: Path, plan_text: str, after: bytes) -> str | None:
    import ui_proof
    from conftest import git

    head = git(root, "rev-parse", "HEAD").strip()
    url = "https://example.test/after.png"
    return ui_proof.ship_problem(
        root,
        head,
        "",
        [LIBRARY_FILE],
        ["src/**", "app/**"],
        plan_text,
        [url],
        "main",
        downloaded={url: after},
    )


def test_ship_judges_the_surface_routes_only_under_a_visual_plan(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from conftest import commit

    root = library_repo(tmp_path, monkeypatch, REAL_UX)
    commit(root, "library change")
    after = write_clean_browser(root, route="/account")
    planned = ship_library(root, (root / "PLAN.md").read_text(), after)
    assert planned is not None and "2 or more routes" in planned
    unplanned = ship_library(root, "", after)
    assert unplanned is not None and unplanned.startswith("Look review: no record")


def test_ship_needs_no_surface_routes_beside_an_unchanged_plan(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from conftest import commit, git
    from test_ui_quality import UNCHANGED_UX, write_pair

    root = library_repo(tmp_path, monkeypatch, UNCHANGED_UX)
    commit(root, "library change shown unchanged")
    base = git(root, "rev-parse", "origin/main").strip()
    write_pair(root, base, git(root, "rev-parse", "HEAD").strip())
    after = (root / ".hard-eng/browser/after-390.png").read_bytes()
    unchanged = ship_library(root, (root / "PLAN.md").read_text(), after)
    assert unchanged is not None and unchanged.startswith("Look review: no record")


def part(
    pad: int, route: str, *, gap: int = 8, lines: int = 1, at: str = "Name"
) -> dict[str, object]:
    return {
        "key": ["main", "li", "ul", 0, lines, 0, "SPAN", True, 16],
        "at": at,
        "selector": "li",
        "padding": [pad, pad, pad, pad],
        "gap": gap,
        "radius": 0,
        "offset": 0,
        "route": route,
    }


def two_parts(pad: int, gap: int, route: str) -> list[dict[str, object]]:
    return [part(8, route, gap=gap, lines=2, at="Total"), part(pad, route)]


BOTH = r"a-\d+\.png and b-\d+\.png draw the same part "


def test_ship_refuses_drift_between_two_captured_screens(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import local_ui_proof

    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path, design="# Design\n\n## Overview\nNavy.\n")
    folder = root / ".hard-eng/browser"
    write_clean_browser(root, name="a", route="/account")
    write_clean_browser(root, name="b", route="/account")
    for name, pad, gap in (("a", 12, 4), ("b", 16, 12)):
        for path in folder.glob(f"{name}-*.json"):
            data = json.loads(path.read_text())
            data["measured"] = {"parts": two_parts(pad, gap, "/account")}
            path.write_text(json.dumps(data))
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None
    assert re.search(
        BOTH + r"\(Name `li` and Name `li`\) with padding 12 against 16 \(limit 1 px\)",
        problem,
    )
    assert re.search(
        BOTH + r"\(Total `li` and Total `li`\) with gap 4 against 12 \(limit 1 px\)",
        problem,
    )


def test_the_measured_verdict_fails_on_drift_and_names_both_images(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import look_records
    from conftest import git

    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path, design="# Design\n\n## Overview\nNavy.\n")
    folder = root / ".hard-eng/browser"
    digests = []
    for name, pad, gap in (("a", 12, 4), ("b", 16, 12)):
        write_clean_browser(root, name=name, route="/account")
        for path in folder.glob(f"{name}-*.json"):
            data = json.loads(path.read_text())
            data["measured"] = {"parts": two_parts(pad, gap, "/account")}
            path.write_text(json.dumps(data))
            digests.append(data["sha256"])
    head = git(root, "rev-parse", "HEAD").strip()
    verdict, text = look_records.measure_verdict(root, head, digests)
    assert verdict == "Fail"
    assert re.search(
        BOTH + r"\(Name `li` and Name `li`\) with padding 12 against 16 \(limit 1 px\)",
        text,
    )
    assert re.search(
        BOTH + r"\(Total `li` and Total `li`\) with gap 4 against 12 \(limit 1 px\)",
        text,
    )
    assert "\n" not in text


def change_asks(root: Path, monkeypatch: pytest.MonkeyPatch) -> list[list[str]]:
    """Write captures of 3 known commits that are not on the branch, and record each git command that capture_fresh runs from now on."""
    folder = root / ".hard-eng/browser"
    tree = git(root, "rev-parse", "HEAD~1^{tree}").strip()
    model = json.loads(next(folder.glob("*.json")).read_text())
    for index in range(3):
        made = git(root, "commit-tree", tree, "-m", f"side {index}").strip()
        record = model | {"image": f"side{index}.png", "sha256": f"{index:064x}"}
        (folder / f"side{index}.json").write_text(json.dumps(record | {"commit": made}))
    return git_asks(monkeypatch)


def git_asks(monkeypatch: pytest.MonkeyPatch) -> list[list[str]]:
    """Record the first two words of each git command that capture_fresh runs from now on."""
    import capture_fresh

    asked: list[list[str]] = []
    real_run = subprocess.run

    def spy(
        command: list[str],
        *,
        cwd: Path,
        capture_output: bool,
        text: bool,
        check: bool,
        input: str | None = None,
    ) -> subprocess.CompletedProcess[str]:
        asked.append(command[:2])
        return real_run(
            command,
            cwd=cwd,
            capture_output=capture_output,
            text=text,
            check=check,
            input=input,
        )

    monkeypatch.setattr(
        capture_fresh,
        "subprocess",
        SimpleNamespace(run=spy, CalledProcessError=subprocess.CalledProcessError),
    )
    return asked


def test_a_ready_check_asks_git_once_for_the_changes_of_its_known_capture_commits(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture, _, _ = full_ship(tmp_path, monkeypatch)
    asked = change_asks(fixture.root, monkeypatch)
    ready(fixture.root, fixture)
    assert asked.count(["git", "diff"]) + asked.count(["git", "diff-tree"]) == 1


def test_the_pre_push_check_asks_git_once_for_the_changes_of_its_known_capture_commits(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import gate_runner
    from test_capture_freshness import looked_branch
    from test_push_text_checks import push_check

    root = looked_branch(tmp_path, monkeypatch)
    asked = change_asks(root, monkeypatch)
    assert push_check(gate_runner, root, monkeypatch) == 0
    assert asked.count(["git", "diff"]) + asked.count(["git", "diff-tree"]) == 1


@pytest.mark.parametrize("changed", ["src/App.tsx", "widgets", "features/c/shot.png"])
def test_a_batched_change_query_counts_only_the_captures_whose_screen_files_did_not_change(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, changed: str
) -> None:
    import capture_fresh
    from test_capture_freshness import ui_repo, write_capture
    from ui_proof import browser_record_files

    root = ui_repo(tmp_path)
    (root / ".gitmodules").write_text(
        '[submodule "widgets"]\n\tpath = widgets\n\turl = ./w\n\tignore = all\n'
    )
    (root / "features/c").mkdir(parents=True)
    (root / "features/c/PLAN.md").symlink_to("../a/PLAN.md")
    git(root, "add", ".gitmodules", "features/c/PLAN.md")
    git(root, "update-index", "--add", "--cacheinfo", f"160000,{'1' * 40},widgets")
    git(root, "commit", "-qm", "pin")
    first = git(root, "rev-parse", "HEAD").strip()
    write_capture(root, "first")
    if changed == "widgets":
        git(root, "update-index", "--cacheinfo", f"160000,{'2' * 40},widgets")
    else:
        (root / changed).write_text("changed\n")
        git(root, "add", changed)
    git(root, "commit", "-qm", "a screen change")
    second = git(root, "rev-parse", "HEAD").strip()
    write_capture(root, "second", image=lambda width: f"second-{width}".encode())
    (root / "tests").mkdir(exist_ok=True)
    (root / "tests/test_app.py").write_text("def test_n() -> None: ...\n")
    git(root, "add", "tests/test_app.py")
    git(root, "commit", "-qm", "a test")
    head = git(root, "rev-parse", "HEAD").strip()
    asked = git_asks(monkeypatch)
    current = ui_drift.current_records(root, head, root)
    stale = next(r for _, r in browser_record_files(root) if r["commit"] == first)
    assert [record["commit"] for record in current] == [second] * 3
    assert changed in capture_fresh.not_current_reason(root, stale, head)
    assert asked.count(["git", "diff"]) == 0
    assert asked.count(["git", "diff-tree"]) == 1
