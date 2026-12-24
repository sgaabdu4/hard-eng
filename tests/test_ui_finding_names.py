"""A measure finding names each element it compares, the values and the limit, so no one reads the Hard Eng source to learn why a rule fired."""

import json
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


def _probe_counts(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    script: str,
    body: str,
    tags: tuple[str, ...],
    css: str = "",
    name: str = "t",
) -> dict[str, int]:
    seen: list[str] = []

    def record(_site: object, _format: str, *args: object) -> None:
        seen.append(str(args[0]))

    monkeypatch.setattr(Site, "log_message", record)
    measure_html(tmp_path, site, browser, script + body, css, name=name)
    return {tag: sum(tag in line for line in seen) for tag in tags}


def name_reads(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    body: str,
) -> int:
    return _probe_counts(
        tmp_path,
        site,
        browser,
        monkeypatch,
        COUNT_NAME_READS,
        body,
        ("/read-name",),
    )["/read-name"]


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

MAIN = "html > body:nth-child(2) > main:nth-child(1)"
ALIGNMENT_PAIR = {
    "cell-baseline": (
        "Ann",
        ["Ann", "Bo"],
        [
            f"{MAIN} > table:nth-child(1) > tbody:nth-child(1) > tr:nth-child(2) > td:nth-child(1)",
            f"{MAIN} > table:nth-child(1) > tbody:nth-child(1) > tr:nth-child(2) > td:nth-child(2)",
        ],
        1,
    ),
    "column-edge": (
        "Owner",
        ["Owner", "Bo"],
        [
            f"{MAIN} > table:nth-child(1) > tbody:nth-child(1) > tr:nth-child(1) > th:nth-child(2)",
            f"{MAIN} > table:nth-child(1) > tbody:nth-child(1) > tr:nth-child(2) > td:nth-child(2)",
        ],
        1,
    ),
    "column-edge-align": (
        "Total",
        ["Total", "9"],
        [
            f"{MAIN} > table:nth-child(1) > tbody:nth-child(1) > tr:nth-child(1) > th:nth-child(2)",
            f"{MAIN} > table:nth-child(1) > tbody:nth-child(1) > tr:nth-child(2) > td:nth-child(2)",
        ],
        1,
    ),
    "list-header-edge": (
        "Name",
        ["Name", "Ann"],
        [
            f"{MAIN} > div:nth-child(1) > span:nth-child(1)",
            f"{MAIN} > ul:nth-child(2) > li:nth-child(1) > div:nth-child(1)",
        ],
        1,
    ),
    "leading-align": (
        "Fix the build",
        ["Fix the build", "span"],
        [
            f"{MAIN} > div:nth-child(1) > div:nth-child(2)",
            f"{MAIN} > div:nth-child(1) > span:nth-child(1)",
        ],
        2,
    ),
    "stacked-card-edges": (
        "Full width card",
        ["Full width card", "Short summary"],
        [f"{MAIN} > div:nth-child(2)", f"{MAIN} > div:nth-child(1)"],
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
    at, elements, selectors, limit = ALIGNMENT_PAIR[case]
    assert item["at"] == at and item["limit"] == limit
    if case in ("cell-baseline", "column-edge", "column-edge-align"):
        assert (item["elements"], item["selectors"]) == (elements, selectors)
    elif case == "list-header-edge":
        assert (item["at"], item["with"]) == tuple(elements)
        assert (item["selector"], item["with_selector"]) == tuple(selectors)
    elif case == "leading-align":
        assert (item["at"], item["lead"]) == tuple(elements)
        assert (item["selector"], item["lead_selector"]) == tuple(selectors)
    else:
        assert (item["at"], item["above"]) == tuple(elements)
        assert (item["selector"], item["above_selector"]) == tuple(selectors)
    if case == "cell-baseline":
        lo, hi = cast(list[float], item["baselines"])
        assert 2.5 < hi - lo < 3.5
    elif case.startswith("column-edge"):
        lo, hi = cast(list[float], item["values"])
        assert hi - lo == 4 if case == "column-edge" else hi > lo
        if case == "column-edge-align":
            assert item["aligns"] == ["start", "end"]
    elif case == "list-header-edge":
        assert cast(float, item["row"]) - cast(float, item["header"]) > 1
    elif case == "leading-align":
        lead_top, line_top = cast(list[float], item["values"])
        assert round(lead_top - line_top, 2) == item["top"]
    else:
        left_edges = cast(list[float], item["left_edges"])
        right_edges = cast(list[float], item["right_edges"])
        assert round(abs(left_edges[0] - left_edges[1]), 2) == item["left"]
        assert round(abs(right_edges[0] - right_edges[1]), 2) == item["right"]


COUNT_PATH_PROBES = (
    COUNT_NAME_READS
    + "<script>const prevGet = Object.getOwnPropertyDescriptor(Element.prototype, 'previousElementSibling').get;"
    "const seenPrev = new WeakSet();"
    "Object.defineProperty(Element.prototype, 'previousElementSibling', { configurable: true, get() {"
    " if (this.matches('.fl,.gr,.chip')) {"
    "  if (seenPrev.has(this)) new Image().src = '/extra-prev?' + Math.random();"
    "  seenPrev.add(this);"
    " }"
    " return prevGet.call(this); } });</script>"
)


def test_clean_aligned_and_spaced_pages_compute_no_selector(
    tmp_path: Path, site: str, browser: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    def page(count: int) -> str:
        items = "".join(
            f"<li><div>User {n}</div><div>Role</div></li>" for n in range(count)
        )
        flex_rows = "".join(
            f"<div class=fl><span>Flex {n}</span><span>Open</span></div>"
            for n in range(count)
        )
        grid_rows = (
            "<div class=gr><span>Grid A</span><span>Open</span></div>"
            "<div class=gr><span>Grid B</span><span>Open</span></div>"
        )
        chips = "".join(f"<span class=chip>Tag {n}</span>" for n in range(count))
        return (
            "<table><tr><th>Name</th><th>Owner</th></tr>"
            "<tr><td>Ann</td><td>Bo</td></tr></table>"
            "<div class=head><span>Name</span><span>Role</span></div>"
            f"<ul class=rows>{items}</ul>"
            "<div class=item><span class=tile aria-hidden=true></span>"
            "<div class=text><div>Fix the build</div><div>Due Monday</div>"
            "<div>Owned by Ann</div></div></div>"
            '<div class="card">Card one</div><div class="card">Card two</div>'
            '<section style="margin-top:16px">'
            '<div style="height:20px;background:#eee">A</div>'
            '<div style="margin-top:8px;height:20px;background:#eee">B</div>'
            '<div style="margin-top:8px;height:20px;background:#eee">C</div></section>'
            f"<section>{flex_rows}{grid_rows}</section>"
            f"<div>{chips}</div>"
        )

    css = (
        TABLE_CSS
        + LIST_CSS
        + LEAD_CSS
        + CARD_CSS
        + ".fl{display:flex;gap:8px;padding:12px;border:1px solid #ccc;margin-bottom:8px;background:#fff}"
        + ".gr{display:grid;grid-template-columns:1fr 1fr;gap:16px;padding:12px;border:1px solid #ccc;margin-bottom:8px;background:#fff}"
        + ".chip{display:inline-flex;padding:4px 8px;margin-right:4px;background:#eee}"
    )
    tags = ("/read-name", "/extra-prev")
    small = _probe_counts(
        tmp_path,
        site,
        browser,
        monkeypatch,
        COUNT_PATH_PROBES,
        page(2),
        tags,
        css,
        "small",
    )
    large = _probe_counts(
        tmp_path,
        site,
        browser,
        monkeypatch,
        COUNT_PATH_PROBES,
        page(30),
        tags,
        css,
        "large",
    )
    assert small["/read-name"] == 0 and large["/read-name"] == 0
    assert small["/extra-prev"] == 0 and large["/extra-prev"] == 0
    large_rec = json.loads((tmp_path / ".hard-eng/browser/large-1280.json").read_text())
    parts = cast(
        list[dict[str, object]], cast(dict[str, object], large_rec["measured"])["parts"]
    )
    assert {"Flex 0", "Grid A"} <= {part["at"] for part in parts}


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
        assert item["at"] == "Alpha"
        assert item["elements"] == ["Beta", "Delta"]
        assert item["selectors"] == [
            f"{MAIN} > section:nth-child(1) > div:nth-child(2)",
            f"{MAIN} > section:nth-child(1) > div:nth-child(4)",
        ]
        assert item["gaps"] == [8, 8, 16] and item["values"] == [8, 16]
    else:
        assert item["at"] == "One"
        assert item["elements"] == ["One", "Three"]
        assert item["selectors"] == [
            f"{MAIN} > ul:nth-child(1) > li:nth-child(1)",
            f"{MAIN} > ul:nth-child(1) > li:nth-child(3)",
        ]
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
        "one-1280.png and two-1280.png draw the same part "
        "(Orders 0 `html > body:nth-child(2) > main:nth-child(1) > ul:nth-child(1) > li:nth-child(1)` "
        "and People 0 `html > body:nth-child(2) > main:nth-child(1) > ul:nth-child(1) > li:nth-child(1)`) "
        "with padding 12 against 18 (limit 1 px) at 1280 px;"
    ) in problem
    key = ["main", "div", "section", 0, 1, 0, "SPAN", True, 16]
    mixed = [
        {
            "image": "a-1280.png",
            "width": 1280,
            "measured": {
                "parts": [
                    {
                        "key": key,
                        "at": "Orders",
                        "selector": "div",
                        "padding": [8] * 4,
                        "gap": 20,
                        "radius": 0,
                        "offset": 0,
                    },
                    {
                        "key": key,
                        "at": "Summary",
                        "selector": "div",
                        "padding": [24] * 4,
                        "gap": 4,
                        "radius": 0,
                        "offset": 0,
                    },
                ]
            },
        },
        {
            "image": "b-1280.png",
            "width": 1280,
            "measured": {
                "parts": [
                    {
                        "key": key,
                        "at": "People",
                        "selector": "div",
                        "padding": [16] * 4,
                        "gap": 20,
                        "radius": 0,
                        "offset": 0,
                    },
                    {
                        "key": key,
                        "at": "Totals",
                        "selector": "div",
                        "padding": [24] * 4,
                        "gap": 12,
                        "radius": 0,
                        "offset": 0,
                    },
                ]
            },
        },
    ]
    [mixed_line] = ui_drift.drift_problem(mixed)
    assert (
        "(Orders `div` and People `div`) with padding 8 against 16 and "
        "(Summary `div` and Totals `div`) with gap 4 against 12 (limit 1 px)"
    ) in mixed_line


def test_paired_findings_preserve_dedup_precision_and_disambiguate_identical_siblings(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    lead_row = (
        '<div class=item><span class=tile style="margin-top:14px" aria-hidden=true></span>'
        "<div class=text><div>Fix the build</div><div>Due Monday</div>"
        "<div>Owned by Ann</div></div></div>"
    )
    assert (
        len(
            found(
                measure_html(
                    tmp_path, site, browser, lead_row * 2, LEAD_CSS, name="dup"
                ),
                "leading-align",
            )
        )
        == 1
    )
    subpixel = (
        "<section>"
        '<div style="height:20px;background:#eee">A</div>'
        '<div style="margin-top:7.296875px;height:20px;background:#eee">B</div>'
        '<div style="margin-top:8.3125px;height:20px;background:#eee">C</div>'
        "</section>"
    )
    [gap_hit] = found(
        measure_html(tmp_path, site, browser, subpixel, name="sub"), "uneven-gap"
    )
    lo, hi = cast(list[float], gap_hit["values"])
    assert round(hi - lo, 6) > cast(float, gap_hit["limit"])
    same_text = (
        "<section><div class=p>Closed</div><div class=p>Open</div></section>"
        '<section><div class=p>Closed</div><div class="p wide">Open</div></section>'
    )
    same_css = (
        ".p{padding:12px;border:1px solid #ccc;margin-bottom:8px}.wide{padding:16px}"
    )
    [drift_hit] = found(
        measure_html(tmp_path, site, browser, same_text, same_css, name="same"),
        "part-drift",
    )
    sels = cast(list[str], drift_hit["selectors"])
    assert (
        len(sels) == 2 and all(":nth-child(" in s for s in sels) and sels[0] != sels[1]
    )
    mixed_align = (
        "<table><tr><th>Name</th><th>Total</th></tr>"
        "<tr><td>Ann</td><td>Total</td></tr></table>"
    )
    mixed_css = (
        "table{border-collapse:collapse;table-layout:fixed;width:240px}"
        "th,td{text-align:left;padding:4px 0;font-weight:400}"
        "th:nth-child(2){width:80px}td:nth-child(2){width:80px;text-align:right}"
    )
    [col_hit] = found(
        measure_html(tmp_path, site, browser, mixed_align, mixed_css, name="mix"),
        "column-edge",
    )
    assert col_hit["aligns"] == ["start", "end"]


def test_skipped_elements_are_reported_once_per_capture_with_reason(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    wrappers = "".join(
        f'<div style="display:contents">Wrap {n}</div>' for n in range(42)
    )
    body = (
        wrappers
        + '<div name="zero-box" style="height:0">Collapsed banner</div>'
        + '<div name="zero-box" style="height:0">Collapsed banner</div>'
        + '<div style="width:0;height:0">Zero box</div>'
        + '<div style="width:200px;height:1px">Thin bar</div>'
        + '<hr style="height:1px;border:0;background:#ccc">'
        + '<svg width="100" height="10"><rect width="100" height="1"/></svg>'
        + '<svg width="100" height="40"><foreignObject width="100" height="40">'
        + '<div style="width:20px;height:20px;clip-path:inset(50%)">SVG clipped</div>'
        + "</foreignObject></svg>"
        + '<div style="position:absolute;left:-9999px;width:100px;height:20px">Off screen</div>'
        + '<span style="display:inline-block;width:20px;height:20px;clip-path:inset(50%)">'
        + "Clipped label</span>"
        + '<table><tr><td style="text-align:center"><button>Edit</button></td>'
        + '<td><svg width="12" height="12"><rect width="12" height="12"/></svg></td>'
        + "<td>Plain</td></tr></table>"
        + '<section style="display:flex;flex-direction:column;height:180px">'
        + '<div style="width:200px;height:20px;background:#eee">First</div>'
        + '<div style="width:200px;margin-top:8px;height:20px;background:#eee">Second</div>'
        + '<div style="width:200px;margin-top:auto;height:20px;background:#eee">Pushed one</div>'
        + '<div style="width:200px;margin-top:auto;height:20px;background:#eee">Pushed two</div>'
        + "</section>"
        + '<div style="display:flex;gap:8px">'
        + '<div style="width:80px;height:20px;background:#eee"></div>'
        + '<div style="width:80px;height:20px;background:#eee"></div>'
        + "</div>"
        + '<div style="height:24px">Solo banner</div>'
        + '<div style="height:0">Solo banner</div>'
        + '<input type="checkbox" name="members[alice@example.com]" '
        + 'style="clip-path:inset(50%);width:10px;height:10px">'
        + '<div><span style="display:inline-flex;padding:4px;background:#eee">Badge A</span>'
        + '<span style="display:inline-flex;padding:4px;background:#eee">Badge B</span></div>'
        + '<div style="display:none"><p>Hidden child</p></div>'
        + '<div style="visibility:hidden">Invisible</div>'
        + '<div style="opacity:0">Transparent</div>'
        + '<div inert style="display:contents">Inert wrapper</div>'
        + "<div inert><p>Inert block</p></div>"
    )
    record = measure_html(tmp_path, site, browser, body)
    measured = cast(dict[str, object], record["measured"])
    skipped = cast(list[dict[str, str]], measured["skipped"])
    banners = [item for item in skipped if item["at"] == "Collapsed banner"]
    assert len(banners) == 2 and banners[0]["selector"] != banners[1]["selector"]
    assert all(item["why"] == "zero-height box" for item in banners)
    edits = [item for item in skipped if item["at"] == "Edit"]
    assert len(edits) == 1
    assert "cell-baseline: cell starts with a control" in edits[0]["why"]
    assert "column-edge: centred text" in edits[0]["why"]
    by_why = {(item["at"], item["why"]) for item in skipped}
    assert ("Wrap 41", "display: contents has no box") in by_why
    assert ("Zero box", "zero-size box") in by_why
    assert ("Thin bar", "box <= 1 px") in by_why
    assert ("hr", "box <= 1 px") in by_why
    assert ("rect", "box <= 1 px") in by_why
    assert ("Off screen", "off-screen") in by_why
    assert ("Clipped label", "clipped out") in by_why
    [svg_skip] = [item for item in skipped if item["at"] == "SVG clipped"]
    assert "> foreignObject:nth-child(1) > div:nth-child(1)" in svg_skip["selector"]
    assert ("td", "table-cell: no text") in by_why
    assert ("Pushed one", "uneven-gap: auto margin") in by_why
    assert ("Pushed two", "uneven-gap: auto margin") in by_why
    assert ("div", "part-drift: empty repeated part") in by_why
    assert ("Badge A", "part-drift: inline element") in by_why
    solo = [item for item in skipped if item["at"] == "Solo banner"]
    assert len(solo) == 1 and ":nth-child(" in solo[0]["selector"]
    assert "alice@example.com" not in json.dumps(record)
    assert any(
        item["why"] == "clipped out" and ":nth-child(" in item["selector"]
        for item in skipped
        if item["at"] == "input"
    )
    ats = {item["at"] for item in skipped}
    assert ats.isdisjoint(
        {"Hidden child", "Invisible", "Transparent", "Inert wrapper", "Inert block"}
    )
    clean = measure_html(
        tmp_path, site, browser, "<main><p>Plain page</p></main>", name="clean"
    )
    assert cast(dict[str, object], clean["measured"])["skipped"] == []


def test_drift_problem_disambiguates_same_label_flex_and_grid_rows(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    def page(name: str, flex_pad: int, grid_gap: int) -> dict[str, object]:
        css = (
            f".fl{{display:flex;gap:20px;padding:{flex_pad}px;border:1px solid #ccc;margin-bottom:8px}}"
            f".gr{{display:grid;grid-template-columns:1fr 1fr;gap:{grid_gap}px;padding:24px;border:1px solid #ccc;margin-bottom:8px}}"
        )
        flex_rows = "<div class=fl><span>Open</span><span>A</span></div>" * 2
        grid_rows = "<div class=gr><span>Open</span><span>A</span></div>" * 2
        body = f"<section>{flex_rows}</section><section>{grid_rows}</section>"
        return measure_html(tmp_path, site, browser, body, css, name=name)

    [problem] = ui_drift.drift_problem([page("one", 8, 4), page("two", 16, 12)])
    assert (
        "(Open `html > body:nth-child(2) > main:nth-child(1) > section:nth-child(1) > div:nth-child(1)` and "
        "Open `html > body:nth-child(2) > main:nth-child(1) > section:nth-child(1) > div:nth-child(1)`) "
        "with padding 8 against 16 and "
        "(Open `html > body:nth-child(2) > main:nth-child(1) > section:nth-child(2) > div:nth-child(1)` and "
        "Open `html > body:nth-child(2) > main:nth-child(1) > section:nth-child(2) > div:nth-child(1)`) "
        "with gap 4 against 12 (limit 1 px)"
    ) in problem


def test_baseline_witnesses_respect_first_overlap(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    grid_body = (
        "<div role=grid><div role=row class=grow>"
        "<div role=gridcell class=top>Top</div>"
        "<div role=gridcell class=span>Summary</div>"
        "<div role=gridcell class=low-a>Lower A</div>"
        "<div role=gridcell class=low-b>Lower B</div>"
        "</div></div>"
    )
    grid_css = (
        ".grow{display:grid;grid-template-columns:120px 120px 120px;grid-template-rows:40px 40px}"
        ".span{grid-row:1/3;grid-column:1;padding-top:4px}"
        ".top{grid-row:1;grid-column:2;padding-top:4px}"
        ".low-a{grid-row:2;grid-column:2;padding-top:4px}"
        ".low-b{grid-row:2;grid-column:3;padding-top:10px}"
    )
    [base_hit] = found(
        measure_html(tmp_path, site, browser, grid_body, grid_css, name="grid"),
        "cell-baseline",
    )
    assert base_hit["elements"] == ["Lower A", "Lower B"]
    assert 5.5 <= cast(float, base_hit["off"]) <= 6.5


def test_coarse_part_drift_preserves_row_edge_exception(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    dash_body = (
        "<section class=dash>"
        '<div class="dcard fl flush"><span>Card A</span></div>'
        '<div class="dcard gr inset"><span>Card B</span></div>'
        '<div class="dcard fl inset full"><span>Card C</span></div>'
        "</section>"
    )
    dash_css = (
        ".dash{display:flex;flex-wrap:wrap;width:400px}"
        ".dcard{box-sizing:border-box;width:200px;border-bottom:1px solid #ccc;padding:12px 12px 12px 8px}"
        ".fl{display:flex}.gr{display:grid}.flush{padding-left:0}.full{width:400px}"
    )
    assert (
        found(
            measure_html(tmp_path, site, browser, dash_body, dash_css, name="dash"),
            "part-drift",
        )
        == []
    )


def test_quoted_name_uses_positional_selector(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    toolbar = (
        '<ng:include style="display:block"><div style="display:flex">'
        "<button name='filters[\"owner\"]'>Owner</button>"
        '<button name=\'filters["status"]\' style="margin-left:8px">Status</button>'
        '<button name=\'filters["team"]\' style="margin-left:20px">Team</button>'
        "</div></ng:include>"
    )
    [gap_hit] = found(
        measure_html(tmp_path, site, browser, toolbar, name="paths"), "uneven-gap"
    )
    assert gap_hit["selectors"] == [
        f"{MAIN} > ng\\:include:nth-child(1) > div:nth-child(1) > button:nth-child(2)",
        f"{MAIN} > ng\\:include:nth-child(1) > div:nth-child(1) > button:nth-child(3)",
    ]


def test_duplicate_findings_skip_witness_selector_work(
    tmp_path: Path, site: str, browser: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    locate_probe = (
        COUNT_NAME_READS
        + "<script>const lnGet = Object.getOwnPropertyDescriptor(Element.prototype, 'localName').get;"
        "Object.defineProperty(Element.prototype, 'localName', { configurable: true, get() {"
        " if (new Error().stack.includes('pathOf') && this.matches('.item, .item *')) new Image().src = '/locate?' + Math.random();"
        " return lnGet.call(this); } });</script>"
    )

    def dup_rows(count: int) -> str:
        return "".join(
            '<div class=item><span class=tile style="margin-top:14px" aria-hidden=true></span>'
            f'<div class=text><div>Pending</div><div style="font-weight:600">Task {n}</div>'
            '<div style="color:#555">Owned by Ann</div></div></div>'
            for n in range(count)
        )

    few = _probe_counts(
        tmp_path,
        site,
        browser,
        monkeypatch,
        locate_probe,
        dup_rows(2),
        ("/read-name", "/locate"),
        LEAD_CSS,
        "dup-few",
    )
    many = _probe_counts(
        tmp_path,
        site,
        browser,
        monkeypatch,
        locate_probe,
        dup_rows(12),
        ("/read-name", "/locate"),
        LEAD_CSS,
        "dup-many",
    )
    assert few["/read-name"] == 0 and many["/read-name"] == 0
    assert few["/locate"] > 0 and many["/locate"] == few["/locate"]
