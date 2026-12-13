"""A measure finding names each element it compares, the values and the limit, so no one reads the Hard Eng source to learn why a rule fired."""

from pathlib import Path
from types import ModuleType
from typing import cast

import pytest
import ui_drift
from measure_pages import (
    REPRO_SCALE,
    found,
    measure_html,
    measure_page_text,
    repro_page,
)
from test_browser import Site
from test_ui_accent_block import badge, screen, tile
from test_ui_quality import pair
from test_ui_row_buttons_browser import FILTER

BORDERED = (
    '<button style="display:block;width:calc(100% - 13px);margin-left:13px;padding:8px 12px;'
    'border:1px solid #ccc;background:none;font:inherit;text-align:left"><span>Row one</span></button>'
)


def test_a_near_edge_finding_names_both_elements_both_values_and_the_limit(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = repro_page(FILTER.format(rows=BORDERED * 2))
    record = measure_page_text(
        tmp_path, site, browser, page, width=1280, design=REPRO_SCALE
    )
    [first, *_] = found(record, "near-edge")
    assert first["edges"] == [322, 335]
    assert (first["with"], first["at"]) == ("All", "Row one")
    assert first["limit"] == [2, 16]
    assert (first["with_selector"], first["selector"]) == ("select", "button")


def test_an_accent_colours_finding_names_each_colour_and_an_element_that_shows_it(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = screen(
        f"<div><p style='margin:0'>Rent due</p>{badge('#b00')}{tile(22, '#060')}"
        f"{pair('#00b', 'transparent')}</div>"
    )
    record = measure_html(tmp_path, site, browser, body)
    [finding] = found(record, "accent-colours")
    which = cast(list[dict[str, str]], finding["which"])
    assert len(which) == finding["colours"]
    assert {"rgb(187, 0, 0)", "rgb(0, 102, 0)", "rgb(0, 0, 187)"} <= {
        item["colour"] for item in which
    }
    assert all(item["at"] and item["selector"] for item in which)


def test_a_same_style_finding_names_the_two_lines(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = (
        "<table><tr><td><div>Fix the build</div><div>Due Monday</div></td></tr></table>"
    )
    css = "td{padding:4px 0;vertical-align:top}"
    [item] = found(measure_html(tmp_path, site, browser, body, css), "same-style-facts")
    assert item["lines"] == ["Fix the build", "Due Monday"]
    assert item["selectors"] == ["div", "div"]


COUNT_NAME_READS = (
    "<script>const real = Element.prototype.getAttribute;"
    "Element.prototype.getAttribute = function (attr) {"
    " if (attr === 'name') new Image().src = '/read-name?' + Math.random();"
    " return real.call(this, attr); };</script>"
)


def name_reads(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    body: str,
    css: str = "",
) -> int:
    seen: list[str] = []

    def record(_site: object, _format: str, *args: object) -> None:
        seen.append(str(args[0]))

    monkeypatch.setattr(Site, "log_message", record)
    measure_html(tmp_path, site, browser, COUNT_NAME_READS + body, css)
    return sum("/read-name" in line for line in seen)


def test_a_block_under_the_accent_limit_computes_no_selector(
    tmp_path: Path, site: str, browser: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    body = screen(f"<div><p style='margin:0'>Rent due</p>{pair('#00b', '#00b')}</div>")
    assert name_reads(tmp_path, site, browser, monkeypatch, body) == 0


def test_a_block_over_the_accent_limit_computes_a_selector_for_each_named_colour(
    tmp_path: Path, site: str, browser: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    body = screen(
        f"<div><p style='margin:0'>Rent due</p>{badge('#b00')}{tile(22, '#060')}"
        f"{pair('#00b', 'transparent')}</div>"
    )
    assert name_reads(tmp_path, site, browser, monkeypatch, body) >= 3


def test_an_accent_colours_finding_names_at_most_eight_of_its_colours(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    fills = [f"hsl({hue}, 80%, 40%)" for hue in range(0, 360, 36)]
    tiles = "".join(tile(22, fill) for fill in fills)
    body = screen(f"<div>{tiles}{pair('#00b', 'transparent')}</div>")
    [finding] = found(measure_html(tmp_path, site, browser, body), "accent-colours")
    assert finding["colours"] == 11
    assert len(cast(list[object], finding["which"])) == 8


TABLE_CSS = (
    "table{border-collapse:collapse;table-layout:fixed;width:600px}"
    "th,td{text-align:left;padding:4px 0;font-weight:400;vertical-align:top}"
)
LIST_CSS = (
    ".head,.rows li{display:flex}.head span,.rows li>div{width:200px}"
    ".rows{list-style:none;margin:0;padding:0}.cell{display:flex;align-items:center;gap:12px}"
    ".icon{width:24px;height:24px;background:#ccc;flex:none}"
)
LEAD_CSS = (
    ".item{display:flex;gap:12px}.tile{flex:none;width:32px;height:32px;background:#c9d6ea}"
    ".text{line-height:24px}"
)
CARD_CSS = (
    ".card{border:1px solid #ccc;border-radius:8px;padding:16px;min-height:80px;"
    "margin-bottom:12px;background:#fff}.fit{width:260px}"
)


ALIGNMENT_CASES = {
    "cell-baseline": (
        (
            "<table><tr><th>Name</th><th>Owner</th></tr>"
            '<tr><td name="left-cell">Ann</td><td name="right-cell">Bo</td></tr></table>'
        ),
        TABLE_CSS + "td:nth-child(2){padding-top:7px}",
    ),
    "column-edge": (
        (
            '<table><tr><th>Name</th><th name="col-head">Owner</th></tr>'
            '<tr><td>Ann</td><td name="col-cell">Bo</td></tr></table>'
        ),
        TABLE_CSS + "td:nth-child(2){padding-left:4px}",
    ),
    "column-edge-align": (
        (
            '<table><tr><th>Name</th><th name="col-head">Total</th></tr>'
            '<tr><td>Ann</td><td name="col-cell">9</td></tr></table>'
        ),
        TABLE_CSS + "td:nth-child(2){text-align:right}",
    ),
    "list-header-edge": (
        (
            '<div class=head><span name="head-col">Name</span><span>Role</span></div>'
            '<ul class=rows><li><div name="row-col" class=cell><span class=icon></span>'
            "<span>Ann</span></div><div>Admin</div></li>"
            "<li><div class=cell><span class=icon></span><span>Bo</span></div>"
            "<div>Lead</div></li></ul>"
        ),
        LIST_CSS,
    ),
    "leading-align": (
        (
            '<div class=item><span name="lead-tile" class=tile style="margin-top:14px" '
            'aria-hidden=true></span><div name="lead-copy" class=text>'
            "<div>Fix the build</div><div>Due Monday</div><div>Owned by Ann</div></div></div>"
        ),
        LEAD_CSS,
    ),
    "stacked-card-edges": (
        (
            '<div name="top-card" class="card fit">Short summary</div>'
            '<div name="bottom-card" class="card">Full width card</div>'
        ),
        CARD_CSS,
    ),
}

ALIGNMENT_PAIR = {
    "cell-baseline": (
        "Bo",
        'td[name="right-cell"]',
        "with",
        "Ann",
        'td[name="left-cell"]',
        1,
    ),
    "column-edge": (
        "Bo",
        'td[name="col-cell"]',
        "with",
        "Owner",
        'th[name="col-head"]',
        1,
    ),
    "column-edge-align": (
        "9",
        'td[name="col-cell"]',
        "with",
        "Total",
        'th[name="col-head"]',
        1,
    ),
    "list-header-edge": (
        "Name",
        'span[name="head-col"]',
        "with",
        "Ann",
        'div[name="row-col"]',
        1,
    ),
    "leading-align": (
        "Fix the build",
        'div[name="lead-copy"]',
        "lead",
        "span",
        'span[name="lead-tile"]',
        2,
    ),
    "stacked-card-edges": (
        "Full width card",
        'div[name="bottom-card"]',
        "above",
        "Short summary",
        'div[name="top-card"]',
        1,
    ),
}


@pytest.mark.parametrize("case", ALIGNMENT_CASES)
def test_paired_alignment_findings_name_both_elements_selectors_values_and_limit(
    tmp_path: Path, site: str, browser: ModuleType, case: str
) -> None:
    body, css = ALIGNMENT_CASES[case]
    rule = "column-edge" if case.startswith("column-edge") else case
    [item] = found(measure_html(tmp_path, site, browser, body, css), rule)
    at, sel, other_key, other, other_sel, limit = ALIGNMENT_PAIR[case]
    assert (item["at"], item["selector"]) == (at, sel)
    assert (item[other_key], item[f"{other_key}_selector"]) == (other, other_sel)
    assert item["limit"] == limit
    if case == "cell-baseline":
        lo, hi = cast(list[float], item["baselines"])
        assert 2.5 < hi - lo < 3.5
    elif case.startswith("column-edge"):
        lo, hi = cast(list[int], item["values"])
        assert hi - lo == 4 if case == "column-edge" else hi > lo
    elif case == "list-header-edge":
        assert cast(int, item["row"]) - cast(int, item["header"]) > 1
    elif case == "leading-align":
        lead_top, line_top = cast(list[int], item["values"])
        assert lead_top - line_top == item["top"]
    else:
        left_edges = cast(list[int], item["left_edges"])
        right_edges = cast(list[int], item["right_edges"])
        assert abs(left_edges[0] - left_edges[1]) == item["left"]
        assert abs(right_edges[0] - right_edges[1]) == item["right"]


def test_clean_aligned_and_spaced_pages_compute_no_selector(
    tmp_path: Path, site: str, browser: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    body = (
        "<table><tr><th>Name</th><th>Owner</th></tr>"
        "<tr><td>Ann</td><td>Bo</td></tr></table>"
        "<div class=head><span>Name</span><span>Role</span></div>"
        "<ul class=rows><li><div>Ann</div><div>Admin</div></li>"
        "<li><div>Bo</div><div>Lead</div></li></ul>"
        "<div class=item><span class=tile aria-hidden=true></span>"
        "<div class=text><div>Fix the build</div><div>Due Monday</div>"
        "<div>Owned by Ann</div></div></div>"
        '<div class="card">Card one</div><div class="card">Card two</div>'
        '<section style="margin-top:16px">'
        '<div style="height:20px;background:#eee">A</div>'
        '<div style="margin-top:8px;height:20px;background:#eee">B</div>'
        '<div style="margin-top:8px;height:20px;background:#eee">C</div></section>'
    )
    css = TABLE_CSS + LIST_CSS + LEAD_CSS + CARD_CSS
    assert name_reads(tmp_path, site, browser, monkeypatch, body, css) == 0


SPACING_CASES = {
    "uneven-gap": (
        (
            "<section>"
            '<div name="row-a" style="height:20px;background:#eee">Alpha</div>'
            '<div name="row-b" style="margin-top:8px;height:20px;background:#eee">Beta</div>'
            '<div name="row-c" style="margin-top:8px;height:20px;background:#eee">Gamma</div>'
            '<div name="row-d" style="margin-top:16px;height:20px;background:#eee">Delta</div>'
            "</section>"
        ),
        "",
    ),
    "part-drift": (
        (
            '<ul style="list-style:none;margin:0;padding:0">'
            '<li name="item-1" class=row><span>One</span></li>'
            '<li name="item-2" class=row><span>Two</span></li>'
            '<li name="item-3" class=row><span>Three</span></li>'
            "</ul>"
        ),
        (
            ".row{display:flex;align-items:center;gap:8px;border-bottom:1px solid #ddd;padding:12px}"
            ".row:nth-child(3){padding:12px 18px}"
        ),
    ),
}


@pytest.mark.parametrize("rule", SPACING_CASES)
def test_paired_spacing_findings_name_both_elements_selectors_values_and_limit(
    tmp_path: Path, site: str, browser: ModuleType, rule: str
) -> None:
    body, css = SPACING_CASES[rule]
    [item] = found(measure_html(tmp_path, site, browser, body, css), rule)
    assert item["limit"] == 1
    if rule == "uneven-gap":
        assert (item["at"], item["selector"]) == ("Delta", 'div[name="row-d"]')
        assert (item["with"], item["with_selector"]) == ("Beta", 'div[name="row-b"]')
        assert item["gaps"] == [8, 8, 16] and item["values"] == [8, 16]
    else:
        assert (item["at"], item["selector"]) == ("Three", 'li[name="item-3"]')
        assert (item["with"], item["with_selector"]) == ("One", 'li[name="item-1"]')
        assert item["values"] == [12, 12, 18] and item["pair"] == [12, 18]


def test_drift_problem_names_both_elements_selectors_values_and_limit(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    css = (
        ".row{display:flex;align-items:center;gap:8px;border-bottom:1px solid #ddd;padding:%dpx}"
        "ul{list-style:none;margin:0;padding:0}"
    )

    def page(name: str, attr: str, label: str, pad: int) -> dict[str, object]:
        rows = "".join(
            f'<li name="{attr}" class=row><span>{label} {n}</span><span>Open</span></li>'
            for n in range(3)
        )
        return measure_html(
            tmp_path, site, browser, f"<ul>{rows}</ul>", css % pad, name=name
        )

    first = page("one", "order-row", "Orders", 12)
    second = page("two", "team-row", "People", 18)
    [problem] = ui_drift.drift_problem([first, second])
    assert "\n" not in problem
    assert (
        'one-1280.png and two-1280.png draw the same part (Orders 0 `li[name="order-row"]` '
        'and People 0 `li[name="team-row"]`) with padding 12 against 18 (limit 1 px) at 1280 px;'
    ) in problem
    legacy = [
        {
            "image": "a-1280.png",
            "width": 1280,
            "measured": {
                "parts": [
                    {
                        "key": ["main", "li", "ul", 0, 1, 0, "SPAN", True, 16],
                        "at": "Alpha",
                        "padding": [8, 8, 8, 8],
                        "gap": 8,
                        "radius": 0,
                        "offset": 0,
                    }
                ]
            },
        },
        {
            "image": "b-1280.png",
            "width": 1280,
            "measured": {
                "parts": [
                    {
                        "key": ["main", "li", "ul", 0, 1, 0, "SPAN", True, 16],
                        "at": "Beta",
                        "padding": [16, 16, 16, 16],
                        "gap": 8,
                        "radius": 0,
                        "offset": 0,
                    }
                ]
            },
        },
    ]
    [legacy_problem] = ui_drift.drift_problem(legacy)
    assert (
        "(Alpha `li` and Beta `li`) with padding 8 against 16 (limit 1 px)"
        in legacy_problem
    )


def test_skipped_elements_are_reported_once_per_capture_with_reason(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = (
        '<div name="zero-box" style="height:0">Collapsed banner</div>'
        '<div name="zero-box" style="height:0">Collapsed banner</div>'
        '<div style="width:0;height:0">Zero box</div>'
        '<div style="width:200px;height:1px">Thin bar</div>'
        '<div style="display:contents">Group wrapper</div>'
        '<div style="position:absolute;left:-9999px;width:100px;height:20px">Off screen</div>'
        '<span style="display:inline-block;width:20px;height:20px;clip-path:inset(50%)">'
        "Clipped label</span>"
        "<table><tr><td><button>Edit</button></td><td>Plain</td></tr></table>"
        '<section style="display:flex;flex-direction:column;height:140px">'
        '<div style="width:200px;height:20px;background:#eee">First</div>'
        '<div style="width:200px;margin-top:8px;height:20px;background:#eee">Second</div>'
        '<div style="width:200px;margin-top:auto;height:20px;background:#eee">Pushed</div>'
        "</section>"
        '<div style="display:none"><p>Hidden child</p></div>'
        '<div style="visibility:hidden">Invisible</div>'
        '<div style="opacity:0">Transparent</div>'
        "<div inert><p>Inert block</p></div>"
        "<hr>"
    )
    record = measure_html(tmp_path, site, browser, body)
    measured = cast(dict[str, object], record["measured"])
    skipped = cast(list[dict[str, str]], measured["skipped"])
    expected = [
        {
            "at": "Collapsed banner",
            "selector": 'div[name="zero-box"]',
            "why": "zero-height box",
        },
        {"at": "Zero box", "selector": "div", "why": "zero-size box"},
        {"at": "Thin bar", "selector": "div", "why": "box <= 1 px"},
        {
            "at": "Group wrapper",
            "selector": "div",
            "why": "display: contents has no box",
        },
        {"at": "Off screen", "selector": "div", "why": "off-screen"},
        {"at": "Clipped label", "selector": "span", "why": "clipped out"},
        {
            "at": "Edit",
            "selector": "td",
            "why": "cell-baseline: cell starts with a control",
        },
        {"at": "Pushed", "selector": "div", "why": "uneven-gap: auto margin"},
    ]
    for item in expected:
        assert skipped.count(item) == 1
    ats = {item["at"] for item in skipped}
    assert ats.isdisjoint(
        {"Hidden child", "Invisible", "Transparent", "Inert block", "hr"}
    )
    clean = measure_html(
        tmp_path, site, browser, "<main><p>Plain page</p></main>", name="clean"
    )
    assert cast(dict[str, object], clean["measured"])["skipped"] == []
