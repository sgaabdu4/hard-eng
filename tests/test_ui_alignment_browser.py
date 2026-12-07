"""Alignment rules of `browser measure`: shared edges, columns, baselines, list headers, leads, stacked cards, cut labels and the type scale."""

from pathlib import Path
from types import ModuleType
from typing import cast

import pytest
from measure_pages import (
    REPRO_SCALE,
    found,
    measure_html,
    measure_page_text,
    repro_page,
)
from ui_alignment import ALIGNMENT_RULES

FIXTURES = Path(__file__).parent / "fixtures/alignment"
EDGE_RULES = ("near-edge", "column-edge")


def edge_findings(record: dict[str, object]) -> list[tuple[object, ...]]:
    return sorted(
        (item["rule"], *cast(list[int], item["edges"]))
        for rule in EDGE_RULES
        for item in found(record, rule)
    )


def near(record: dict[str, object]) -> list[list[int]]:
    return [cast(list[int], item["edges"]) for item in found(record, "near-edge")]


TABS = "<div class=tabs><a href=#>Open</a><a href=#>Closed</a></div>"
TABLE = "<table><tr><th>Name</th><th>Role</th></tr><tr><td>Ann</td><td>Lead</td></tr></table>"
PLAIN = ".tabs a{margin-right:16px;color:#1d1d1f}table{border-collapse:collapse}th,td{text-align:left;padding:8px 12px 8px 0}"


def test_a_table_12px_in_from_the_tabs_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = f"{TABS}<p>3 results</p>{TABLE}"
    record = measure_html(
        tmp_path, site, browser, body, PLAIN + "table{margin-left:12px}"
    )
    assert near(record) == [[24, 36]]


@pytest.mark.parametrize(("offset", "edges"), [("2px", [[24, 26]]), ("1.9px", [])])
def test_a_heading_2px_off_the_list_edge_is_found_and_under_2px_passes(
    offset: str, edges: list[list[int]], tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = f"<h2 style='margin:0 0 8px {offset}'>Tasks</h2><ul class=plain><li>First</li><li>Second</li></ul>"
    css = ".plain{list-style:none;margin:0;padding:0}"
    assert near(measure_html(tmp_path, site, browser, body, css)) == edges


def test_chip_text_inside_its_padding_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "<p>Plain line</p><span class=chip>Open</span>"
    css = (
        ".chip{display:inline-block;background:#e8eef7;padding:0 8px;border-radius:8px}"
    )
    assert near(measure_html(tmp_path, site, browser, body, css)) == []


def test_a_nested_list_indent_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "<p>Heading line</p><ul><li>One<ul><li>Child</li></ul></li></ul>"
    css = "ul{list-style:none;margin:0;padding:0}ul ul{padding-left:12px}"
    assert near(measure_html(tmp_path, site, browser, body, css)) == []


def test_a_subpixel_offset_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "<h2 style='margin:0 0 8px 0.3px'>Tasks</h2><p>Count line</p>"
    assert near(measure_html(tmp_path, site, browser, body)) == []


def test_an_icon_led_line_24px_in_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    icon = "<svg width=16 height=16 aria-hidden=true style='margin-right:8px'><circle cx=8 cy=8 r=6 fill=none stroke=#555 /></svg>"
    body = f"<p>Plain line</p><p>{icon}Led line</p>"
    assert near(measure_html(tmp_path, site, browser, body)) == []


def test_visually_hidden_text_off_the_edge_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "<p>Plain line</p><span class=sr>Only for readers</span><p>Next line</p>"
    css = ".sr{position:absolute;left:44px;width:1px;height:1px;overflow:hidden;clip:rect(0 0 0 0)}"
    assert near(measure_html(tmp_path, site, browser, body, css)) == []


def test_a_second_line_9px_in_inside_a_cell_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "<table><tr><td>First line<br><span style='margin-left:9px'>second</span></td></tr></table>"
    css = "table{border-collapse:collapse}td{padding:0}"
    assert near(measure_html(tmp_path, site, browser, body, css)) == []


TILES = (
    "ul{list-style:none;margin:0 0 16px;padding:0}"
    ".row{display:flex;gap:12px;align-items:center;border:1px solid #ddd;border-radius:12px;padding:12px;margin-bottom:8px}"
    ".tile{width:40px;height:40px;flex-shrink:0;border-radius:4px;background:#c9d6ea;font-size:14px;font-weight:600}"
    ".grid{display:grid;place-items:center}.flex{display:flex;justify-content:center;align-items:center}"
    ".auto{display:flex}.auto span{margin:auto}.deep{padding-left:24px}"
    ".wrap{display:flex;justify-content:center;align-items:center}.wrap span{display:contents}"
    ".vert{display:flex;flex-direction:column;justify-content:center}"
    ".band{background:#f4f4f6;margin-bottom:8px}.b1,.b4{display:flex;justify-content:center}"
    ".b2{display:flex;flex-direction:column;align-items:center}.b3{display:grid;justify-items:center}"
    ".b5,.b6{display:grid;justify-content:center;margin-bottom:8px}"
)
BARE = (
    ".bare .tile{background:none}.bare .row{border:0}"
    "table{border-collapse:collapse}th,td{text-align:left;padding:8px 12px 8px 0}"
    ".hd,.it{display:flex;gap:12px}.hd span:first-child{width:40px}"
)


def band(kind: str, width: int) -> str:
    if kind in ("b5", "b6"):
        paint = " band" if kind == "b5" else ""
        return f"<div class='{kind}{paint}' style='grid-template-columns:{width}px'>Heading</div>"
    inner = (
        "<p style='width:{w}px'>Plain paragraph</p>"
        if kind == "b4"
        else "<div style='width:{w}px'><h2>Heading</h2></div>"
    )
    return f"<div class='band {kind}'>{inner.format(w=width)}</div>"


BANDS = "".join(
    band(kind, width)
    for kind, wide in (
        ("b1", 744),
        ("b2", 624),
        ("b3", 524),
        ("b4", 424),
        ("b5", 324),
        ("b6", 224),
    )
    for width in (wide, wide - 24)
)


def tile_row(kind: str, initials: str) -> str:
    text = f"<span><b>{initials}</b></span>" if kind in ("auto", "wrap") else initials
    return f"<li class=row><span class='tile {kind}' aria-hidden=true>{text}</span><span>Item {initials}</span></li>"


def test_initials_centred_in_tiles_pass_and_labels_12px_apart_are_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    tiles = "".join(
        tile_row(kind, initials)
        for kind in ("grid", "flex", "auto", "wrap")
        for initials in ("IO", "IT")
    )
    labels = "<li class=row><span class=vert>Due</span></li><li class='row deep'><span class=vert>Owner</span></li>"
    record = measure_html(
        tmp_path, site, browser, f"<ul>{tiles}</ul><ul>{labels}</ul>{BANDS}", TILES
    )
    assert sorted(near(record)) == [
        [37, 49],
        [268, 280],
        [328, 340],
        [378, 390],
        [428, 440],
        [478, 490],
        [528, 540],
    ]
    assert alignment_rules(record) == ["near-edge"] * 7


def alignment_rules(record: dict[str, object]) -> list[object]:
    items = cast(list[dict[str, object]], record["findings"])
    return [item["rule"] for item in items if item["rule"] in ALIGNMENT_RULES]


def test_centred_initials_in_bare_tiles_a_table_column_and_under_a_list_header_pass(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    initials = ("I", "WM")
    bare = "".join(
        tile_row(kind, text) for kind in ("grid", "flex", "auto") for text in initials
    )
    cells = "".join(
        f"<tr><td><span class='tile grid'>{text}</span></td><td>Ann</td></tr>"
        for text in initials
    )
    rows = "".join(
        f"<li class=it><span class='tile flex'>{text}</span><span>Ann</span></li>"
        for text in initials
    )
    body = (
        f"<ul class=bare>{bare}</ul>"
        f"<table><tr><th>Who</th><th>Name</th></tr>{cells}</table>"
        f"<div class=hd><span>Who</span><span>Name</span></div><ul>{rows}</ul>"
    )
    record = measure_html(tmp_path, site, browser, body, TILES + BARE)
    assert alignment_rules(record) == []


PAGE_BOXES = (
    "main{padding:24px 24px 24px 322px}.tabs a{margin-right:16px}"
    ".bar,.row{display:block;margin:0 0 4px;border:{edge} solid transparent;padding:6px 12px}"
    ".bar{background:#e8eef7}.row{border-bottom:1px solid #ddd}.picked{background:#dbe6f6}"
    ".pull{margin-left:-12px;border-left-width:0}"
    "input{display:block;box-sizing:border-box;width:240px;margin:0 0 4px;border:1px solid #888;padding:6px 12px;font:inherit}"
)
BOX_BODY = (
    "{tabs}<p class=count>3 results</p>"
    "<div class='bar{pull}'>Task name</div>"
    "<input aria-label=Filter value=Filter>"
    "<div class='row picked{pull}'>Picked row</div>"
    "<div class=row>Other row</div><div class=row>Last row</div>"
    "<p>Footer line</p>"
)


def box_page(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    *,
    pull: bool,
    edge: str,
    field: str = "1px",
) -> dict[str, object]:
    body = BOX_BODY.format(tabs=TABS, pull=" pull" if pull else "")
    css = PAGE_BOXES.replace("{edge}", edge) + f"input{{border-width:{field}}}"
    return measure_html(tmp_path, site, browser, body, css)


def test_boxes_pulled_12px_left_are_found_when_text_agrees(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    record = box_page(tmp_path, site, browser, pull=True, edge="1px")
    assert [
        (item["group"], item["edges"], item["at"])
        for item in found(record, "near-edge")
    ] == [
        ("box", [310, 322], "Open"),
        ("text", [322, 335], "input"),
        ("text", [322, 335], "Other row"),
    ]


def test_the_fixed_box_page_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    record = box_page(tmp_path, site, browser, pull=False, edge="1px")
    assert found(record, "near-edge") == []


def test_inner_text_2px_apart_in_boxes_with_equal_outer_edges_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    record = box_page(tmp_path, site, browser, pull=False, edge="1px", field="3px")
    assert found(record, "near-edge") == []


def test_inner_text_1px_apart_without_the_matching_border_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    record = box_page(tmp_path, site, browser, pull=False, edge="0")
    assert found(record, "near-edge") == []


def test_the_before_list_gives_its_three_visible_edge_findings(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = (FIXTURES / "list-before.html").read_text()
    record = measure_page_text(tmp_path, site, browser, page)
    assert edge_findings(record) == [
        ("column-edge", 549, 551),
        ("column-edge", 662, 676),
        ("near-edge", 321, 334),
    ]


def test_the_after_list_gives_no_edge_finding(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = (FIXTURES / "list-after.html").read_text()
    record = measure_page_text(tmp_path, site, browser, page)
    assert edge_findings(record) == []


def grid(rows: list[list[str]], css: str = "") -> tuple[str, str]:
    head = "".join(f"<th>{cell}</th>" for cell in rows[0])
    body = "".join(
        "<tr>" + "".join(f"<td>{cell}</td>" for cell in row) + "</tr>"
        for row in rows[1:]
    )
    style = f"table{{border-collapse:collapse;table-layout:fixed;width:600px}}th,td{{text-align:left;padding:4px 0;font-weight:400;vertical-align:baseline}}{css}"
    return f"<table><tr>{head}</tr>{body}</table>", style


def test_a_header_2px_off_its_column_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body, css = grid(
        [["Name", "Owner"], ["Ann", "Bo"], ["Cy", "Di"]],
        "td:nth-child(2){padding-left:2px}",
    )
    items = found(measure_html(tmp_path, site, browser, body, css), "column-edge")
    assert [(item["column"], item["edges"]) for item in items] == [(2, [324, 326])]


def test_one_cell_14px_off_its_column_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body, css = grid(
        [["Name", "Due"], ["Ann", "Mon"], ["Bo", "Tue"], ["Cy", "Wed"]],
        "tr:nth-child(3) td:nth-child(2){padding-left:14px}",
    )
    items = found(measure_html(tmp_path, site, browser, body, css), "column-edge")
    assert [(item["column"], item["edges"]) for item in items] == [(2, [324, 338])]


def test_a_right_aligned_number_column_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body, css = grid(
        [["Name", "Total"], ["Ann", "9"], ["Bo", "1,250"]],
        "th:last-child,td:last-child{text-align:right}",
    )
    assert found(measure_html(tmp_path, site, browser, body, css), "column-edge") == []


def test_a_header_aligned_unlike_its_cells_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body, css = grid(
        [["Name", "Total"], ["Ann", "9"], ["Bo", "1,250"]],
        "td:last-child{text-align:right}",
    )
    items = found(measure_html(tmp_path, site, browser, body, css), "column-edge")
    assert [item["column"] for item in items] == [2]


def test_a_cell_baseline_off_by_3px_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body, css = grid(
        [["Name", "Owner"], ["Ann", "Bo"]],
        "td{vertical-align:top}td:nth-child(2){padding-top:7px}",
    )
    items = found(measure_html(tmp_path, site, browser, body, css), "cell-baseline")
    assert len(items) == 1
    assert 2.5 < cast(float, items[0]["off"]) < 3.5


def test_a_row_label_on_its_own_line_above_its_cells_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = (
        "<table style='width:100%'><tr style='display:grid;grid-template-columns:repeat(3,1fr)'>"
        "<th style='grid-column:1/-1;text-align:left'>Row label</th><td>One</td><td>Two</td><td>Three</td></tr></table>"
    )
    record = measure_html(tmp_path, site, browser, body, width=390)
    assert found(record, "cell-baseline") == []


def test_a_16px_title_and_13px_meta_on_one_baseline_pass(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body, css = grid(
        [["Name", "Owner"], ["Ann", "Bo"]],
        "td:first-child{font-size:16px}td:nth-child(2){font-size:13px}",
    )
    record = measure_html(tmp_path, site, browser, body, css)
    assert found(record, "cell-baseline") == []


FACTS = "td{padding:4px 0;vertical-align:top}.meta{font-size:13px;color:#555}"


def test_two_stacked_facts_in_one_style_are_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = (
        "<table><tr><td><div>Fix the build</div><div>Due Monday</div></td></tr></table>"
    )
    items = found(
        measure_html(tmp_path, site, browser, body, FACTS), "same-style-facts"
    )
    assert [(item["size"], item["weight"]) for item in items] == [(16, 400)]


def test_a_16px_title_and_13px_meta_stack_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "<table><tr><td><div>Fix the build</div><div class=meta>Due Monday</div></td></tr></table>"
    assert (
        found(measure_html(tmp_path, site, browser, body, FACTS), "same-style-facts")
        == []
    )


ICON_ROWS = (
    ".head{display:flex}.head span{width:160px}.rows{list-style:none;margin:0;padding:0}"
    ".rows li{display:flex}.cell{display:flex;gap:10px;width:160px;align-items:center}"
    ".rows li span{width:160px}.ic{width:28px;height:28px;flex:none;background:#ccd}"
)
ROWS = (
    "<ul class=rows>"
    + "".join(
        f"<li><span class=cell><i class=ic></i><b>{name}</b></span><span>{role}</span></li>"
        for name, role in (("Ann", "Lead"), ("Bo", "Dev"))
    )
    + "</ul>"
)


def test_a_list_header_over_an_icon_led_cell_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = f"<div class=head><span>Name</span><span>Role</span></div>{ROWS}"
    items = found(
        measure_html(tmp_path, site, browser, body, ICON_ROWS), "list-header-edge"
    )
    assert [(item["header"], item["row"]) for item in items] == [(24, 62)]


def test_a_list_header_with_the_icon_gutter_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = f"<div class='head gutter'><span>Name</span><span>Role</span></div>{ROWS}"
    css = (
        ICON_ROWS + ".gutter span:first-child{box-sizing:border-box;padding-left:38px}"
    )
    assert (
        found(measure_html(tmp_path, site, browser, body, css), "list-header-edge")
        == []
    )


@pytest.mark.parametrize(
    "bar",
    [
        "<div class=bar><h2>Recent orders</h2><span>12 items</span></div>",
        "<div class=bar><span>Recent orders</span><a href=#>View all</a></div>",
    ],
)
def test_a_heading_bar_or_title_and_link_bar_above_a_list_is_not_a_column_header(
    tmp_path: Path, site: str, browser: ModuleType, bar: str
) -> None:
    css = (
        ICON_ROWS + ".bar{display:flex;justify-content:space-between}.bar h2{margin:0}"
    )
    record = measure_html(tmp_path, site, browser, bar + ROWS, css)
    assert found(record, "list-header-edge") == []


@pytest.mark.parametrize(
    "head",
    [
        "<h2>Team</h2><div class=head><span>Name</span><span>Role</span></div>",
        "<div class=head><span><a href=#>Name</a></span><span><a href=#>Role</a></span></div>",
    ],
)
def test_a_column_header_of_links_or_under_a_heading_is_still_found(
    tmp_path: Path, site: str, browser: ModuleType, head: str
) -> None:
    record = measure_html(tmp_path, site, browser, head + ROWS, ICON_ROWS)
    items = found(record, "list-header-edge")
    assert [(item["header"], item["row"]) for item in items] == [(24, 62)]


AMOUNTS = (
    ".head,.rows li{display:flex}.head span,.rows li span{width:160px}"
    ".rows{list-style:none;margin:0;padding:0}.end{text-align:right}.pad{padding-right:12px;box-sizing:border-box}"
)


def amount_rows(header: str, cell: str) -> str:
    rows = "".join(
        f"<li><span>{name}</span><span class='{cell}'>{amount}</span></li>"
        for name, amount in (("Ann", "$12"), ("Bo", "$1,250"))
    )
    head = (
        f"<div class=head><span>Name</span><span class='{header}'>Amount</span></div>"
    )
    return f"{head}<ul class=rows>{rows}</ul>"


def test_a_right_aligned_list_column_under_a_right_aligned_header_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = amount_rows("end", "end")
    record = measure_html(tmp_path, site, browser, body, AMOUNTS)
    assert found(record, "list-header-edge") == []


def test_a_right_aligned_list_column_off_its_header_or_under_a_left_header_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    off = measure_html(
        tmp_path, site, browser, amount_rows("end", "end pad"), AMOUNTS, name="off"
    )
    assert [(i["header"], i["row"]) for i in found(off, "list-header-edge")] == [
        (344, 332)
    ]
    left = measure_html(
        tmp_path, site, browser, amount_rows("", "end"), AMOUNTS, name="left"
    )
    assert [i["header"] for i in found(left, "list-header-edge")] == [184]


def test_a_table_header_gives_no_list_header_finding(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body, css = grid(
        [["Name", "Owner"], ["Ann", "Bo"], ["Cy", "Di"]],
        "td:nth-child(2){padding-left:30px}",
    )
    record = measure_html(tmp_path, site, browser, body, css)
    assert found(record, "list-header-edge") == []


LEAD = ".item{display:flex;gap:12px;margin-bottom:12px}.tile{flex:none;width:{size}px;height:{size}px;margin-top:{top}px;background:#c9d6ea}.text{line-height:24px}"


def lead_page(
    tmp_path: Path, site: str, browser: ModuleType, *, size: int, top: int
) -> dict[str, object]:
    css = LEAD.replace("{size}", str(size)).replace("{top}", str(top))
    body = "<div class=item><span class=tile aria-hidden=true></span><div class=text><div>Fix the build</div><div>Due Monday</div><div>Owned by Ann</div></div></div>"
    return measure_html(tmp_path, site, browser, body, css)


def test_a_lead_off_both_lines_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    record = lead_page(tmp_path, site, browser, size=32, top=14)
    assert len(found(record, "leading-align")) == 1


def test_a_top_aligned_tile_beside_three_lines_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    record = lead_page(tmp_path, site, browser, size=48, top=0)
    assert found(record, "leading-align") == []


def test_an_icon_centred_on_the_title_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    record = lead_page(tmp_path, site, browser, size=16, top=4)
    assert found(record, "leading-align") == []


RAIL = "nav{width:120px}nav a{display:block;width:100%;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}"
RAIL_BODY = "<nav><a href=#>Quarterly planning overview</a><a href=#>Home</a></nav>"


def test_a_cut_nav_label_is_found_at_desktop(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    items = found(measure_html(tmp_path, site, browser, RAIL_BODY, RAIL), "cut-label")
    assert [item["at"] for item in items] == ["Quarterly planning overview"]


def test_the_same_rail_at_390_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    record = measure_html(tmp_path, site, browser, RAIL_BODY, RAIL, width=390)
    assert found(record, "cut-label") == []


def sizes_page(count: int) -> tuple[str, str]:
    body = "".join(
        f"<p style='font-size:{10 + 2 * i}px;margin:0'>Line {i}</p>"
        for i in range(count)
    )
    return body, ""


def test_nine_font_sizes_on_one_screen_are_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body, css = sizes_page(9)
    items = found(measure_html(tmp_path, site, browser, body, css), "type-scale")
    assert [item["count"] for item in items] == [9]


def test_five_font_sizes_pass(tmp_path: Path, site: str, browser: ModuleType) -> None:
    body, css = sizes_page(5)
    assert found(measure_html(tmp_path, site, browser, body, css), "type-scale") == []


CARD = ".card{border:1px solid #ccc;border-radius:8px;padding:12px;background:#fff;margin-bottom:8px}"


def test_a_thick_left_stripe_on_a_rounded_card_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    css = (
        CARD
        + ".card{border-left:4px solid #0b57d0;border-top:0;border-right:0;border-bottom:0}"
    )
    body = "<div class=card>Status card</div>"
    items = found(measure_html(tmp_path, site, browser, body, css), "corner-stripe")
    assert [(item["side"], item["width"]) for item in items] == [("left", 4)]


def test_a_full_border_on_a_rounded_card_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "<div class=card>Status card</div>"
    assert (
        found(measure_html(tmp_path, site, browser, body, CARD), "corner-stripe") == []
    )


STACK = ".card{border:1px solid #ccc;border-radius:8px;padding:12px;background:#fff;min-height:60px;margin-bottom:12px}.row{display:flex}.fit{width:fit-content}.two{display:grid;grid-template-columns:1fr 1fr;gap:12px}"


def test_a_short_card_above_a_full_width_card_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = (
        "<div class=row><div class='card fit'>Short summary</div></div>"
        "<div class='card two'><div>Left cell</div><div>Right cell</div></div>"
    )
    items = found(
        measure_html(tmp_path, site, browser, body, STACK), "stacked-card-edges"
    )
    assert len(items) == 1
    assert items[0]["left"] == 0
    assert cast(int, items[0]["right"]) > 100


def test_stacked_cards_with_equal_edges_pass(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "<div class=card>One</div><div class=card>Two</div>"
    assert (
        found(measure_html(tmp_path, site, browser, body, STACK), "stacked-card-edges")
        == []
    )


def test_two_cards_in_a_row_above_a_wide_card_pass(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = (
        "<div class=two><div class=card>Half</div><div class=card>Half</div></div>"
        "<div class=card>Full width</div>"
    )
    assert (
        found(measure_html(tmp_path, site, browser, body, STACK), "stacked-card-edges")
        == []
    )


def test_a_short_inline_button_above_a_card_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "<button class=pill>Add</button><div class=card>Full width</div>"
    css = (
        STACK
        + ".pill{display:block;width:100px;height:64px;border:1px solid #888;background:#fff}"
    )
    assert (
        found(measure_html(tmp_path, site, browser, body, css), "stacked-card-edges")
        == []
    )


SHELL = (
    "<!doctype html><html lang=en><title>T</title><style>"
    "body{margin:0;font:16px/1.5 system-ui,sans-serif;color:#1d1d1f;background:#fff}"
    ".top,.foot{min-height:64px;background:#1d2a44;color:#fff;padding:0 24px}"
    ".page{max-width:800px;margin:0 auto;min-height:200px;border:1px solid #ccc;padding:24px}"
    "{css}</style><body>{body}</body>"
)


@pytest.mark.parametrize(
    "body",
    [
        "<header class=top>Brand</header><main class=page>Body</main><footer class=foot>Foot</footer>",
        "<div role=banner class=top>Brand</div><div role=main class=page>Body</div><div role=contentinfo class=foot>Foot</div>",
        "<nav class=top>Links</nav><aside class=page>Side</aside>",
        "<div role=navigation class=top>Links</div><div role=complementary class=page>Side</div>",
    ],
)
def test_page_landmarks_of_different_widths_are_not_stacked_cards(
    tmp_path: Path, site: str, browser: ModuleType, body: str
) -> None:
    page = SHELL.replace("{css}", STACK).replace("{body}", body)
    record = measure_page_text(tmp_path, site, browser, page)
    assert found(record, "stacked-card-edges") == []


@pytest.mark.parametrize(
    "inner",
    [
        (
            "<div class=row><div class='card fit'>Short summary</div></div>"
            "<div class='card two'><div>Left cell</div><div>Right cell</div></div>"
        ),
        "<article><header class='card fit'>Short title</header><div class=card>Full width</div></article>",
    ],
)
def test_cards_inside_a_landmark_page_and_a_painted_article_header_are_still_found(
    tmp_path: Path, site: str, browser: ModuleType, inner: str
) -> None:
    body = f"<header class=top>Brand</header><main class=page>{inner}</main>"
    page = SHELL.replace("{css}", STACK).replace("{body}", body)
    items = found(
        measure_page_text(tmp_path, site, browser, page), "stacked-card-edges"
    )
    assert len(items) == 1 and items[0]["left"] == 0


INSET = (
    ".box{border:1px solid #ccc;margin-bottom:8px}.col{display:flex;flex-direction:column}"
    ".col p{margin:0;text-align:justify}.fixed{margin:0 12px!important}"
    ".auto{width:calc(100% - 24px);margin:0 auto!important}"
)
WORDS = " ".join(["Steady wording that wraps across the line"] * 8)


def test_text_with_fixed_equal_margins_is_judged_and_auto_margins_stay_centred(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "".join(
        f"<div class=box><div class=col><p>Plain line</p><p class={kind}>{kind.title()} {WORDS}</p></div></div>"
        for kind in ("fixed", "auto")
    )
    record = measure_html(tmp_path, site, browser, body, INSET)
    assert near(record) == [[25, 37]]


def repro_near(
    tmp_path: Path, site: str, browser: ModuleType, body: str, width: int = 390
) -> list[list[int]]:
    page = repro_page(body)
    return near(
        measure_page_text(
            tmp_path, site, browser, page, width=width, design=REPRO_SCALE
        )
    )


def test_a_full_bleed_band_is_not_paired_with_gutter_content(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = '<main><section style="background:#ddd;padding:32px 0"><p style="margin:0 16px">Band text</p></section><h1 style="margin:32px 16px 0">Heading at the gutter</h1></main>'
    assert repro_near(tmp_path, site, browser, body) == []


PANEL_CARD = '<div style="margin-left:12px;background:#eee;border:1px solid #ccc;padding:12px;height:80px"><p>Card</p></div>'
PANEL = "<p>Line</p>{wrap}" + PANEL_CARD + "{unwrap}"
SHOW = "<script>document.querySelector('dialog').showModal()</script>"


@pytest.mark.parametrize(
    "body",
    [
        f'<main><p>Body</p></main><dialog style="padding:16px">{PANEL.format(wrap="<header style=display:contents>", unwrap="</header>")}</dialog>{SHOW}',
        f'<main><p>Body</p></main><dialog style="padding:16px">{PANEL.format(wrap="<header style=position:sticky;top:0;height:0>", unwrap="</header>")}</dialog>{SHOW}',
        f'<main><p>Body</p></main><dialog style="padding:16px">{PANEL.format(wrap="<header style=visibility:hidden><div style=visibility:visible>", unwrap="</div></header>")}</dialog>{SHOW}',
        f'<main><p>Body</p><div role=dialog aria-modal=true style="margin:16px;padding:16px;background:#fff;border:1px solid #ccc">{PANEL.format(wrap="", unwrap="")}</div></main>',
        f'<header style="position:relative"><p>Site</p><div role=dialog aria-modal=true style="position:absolute;top:40px;left:16px;width:240px;padding:16px;background:#fff;border:1px solid #ccc">{PANEL.format(wrap="", unwrap="")}</div></header><main><p>Body</p></main>',
    ],
    ids=[
        "contents",
        "zero-height",
        "hidden",
        "modal-in-main",
        "placed-modal-in-header",
    ],
)
def test_a_landmark_the_measure_leaves_out_is_not_a_container(
    body: str, tmp_path: Path, site: str, browser: ModuleType
) -> None:
    assert [b - a for a, b in repro_near(tmp_path, site, browser, body)] == [12]


FILTER = '<main><aside style="margin-left:322px;width:320px"><select style="display:block;width:200px;height:40px;padding:0 12px;border:1px solid #888;background:#fff;font:inherit"><option>All</option></select>{rows}</aside></main>'
ROW = '<button style="display:block;width:100%;padding:8px {pad}px;border:1px solid transparent;background:none;font:inherit;text-align:left">{inner}</button>'


@pytest.mark.parametrize(
    ("rows", "edges"),
    [
        (ROW.format(pad=12, inner="<span>Row one</span>") * 2, []),
        (
            ROW.format(pad=12, inner="<div><div>Row one</div><div>Meta</div></div>")
            * 2,
            [],
        ),
        (
            '<button style="display:block;width:calc(100% - 13px);margin-left:13px;padding:8px 12px;border:1px solid #ccc;background:none;font:inherit;text-align:left"><span>Row one</span></button>'
            * 2,
            [[322, 335], [335, 348]],
        ),
        (
            ROW.format(
                pad=12,
                inner='Row one <svg width="12" height="12" aria-hidden="true"><rect width="12" height="12"/></svg>',
            )
            * 2,
            [],
        ),
        (ROW.format(pad=7, inner="<span>Row one</span>") * 2, [[330, 335]]),
        (
            ROW.format(pad=0, inner='<div style="padding-left:7px">Row one</div>') * 2,
            [[330, 335]],
        ),
        (
            ROW.format(
                pad=12,
                inner='<span style="display:contents"><span>Row one</span></span>',
            )
            * 2,
            [],
        ),
        (
            ROW.format(
                pad=12,
                inner='<div style="display:flex;gap:8px"><svg width="12" height="12" aria-hidden="true"><rect width="12" height="12"/></svg><span>Row one</span></div>',
            )
            * 2,
            [[322, 335]],
        ),
        (
            ROW.format(
                pad=12,
                inner='<div style="display:flex;gap:8px"><span style="display:flex"><svg width="12" height="12" aria-hidden="true"><rect width="12" height="12"/></svg></span><div><div>Row one</div><div>Meta</div></div></div>',
            )
            * 2,
            [[322, 335]],
        ),
    ],
    ids=[
        "transparent-row",
        "wrapped-row",
        "bordered-row-at-335",
        "trailing-icon",
        "text-at-330",
        "wrapper-text-at-330",
        "contents-wrapped-row",
        "icon-led-row",
        "icon-before-a-text-stack",
    ],
)
def test_text_in_a_transparent_row_button_lines_up_with_the_field_text(
    rows: str,
    edges: list[list[int]],
    tmp_path: Path,
    site: str,
    browser: ModuleType,
) -> None:
    body = FILTER.format(rows=rows)
    assert repro_near(tmp_path, site, browser, body, width=1280) == edges


def test_a_label_at_the_select_edge_above_text_led_rows_is_no_finding(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    rows = '<label style="display:block">Status</label>' + ROW.format(
        pad=12, inner="<span>Row one</span>"
    ) * 2
    assert repro_near(tmp_path, site, browser, FILTER.format(rows=rows), width=1280) == []


@pytest.mark.parametrize(("text_at", "edges"), [(32, []), (31, [[16, 31]])])
def test_edges_16px_apart_pass_and_15px_apart_are_found(
    text_at: int, edges: list[list[int]], tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = f'<main><div style="margin-left:16px;background:#eee;height:40px">Box at {text_at}</div><p style="margin-left:{text_at}px">Text at {text_at}</p></main>'
    assert repro_near(tmp_path, site, browser, body) == edges


QUESTION = '<div style="border:1px solid #ccc;border-radius:12px;margin-bottom:12px"><button style="display:flex;justify-content:space-between;width:100%;padding:12px;background:none;border:0;font:inherit;text-align:left"><span>{text}</span><span aria-hidden="true">v</span></button></div>'


def test_a_wide_unpainted_button_is_not_paired_with_its_own_label(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    questions = QUESTION.format(text="Question one") + QUESTION.format(
        text="Question two"
    )
    assert (
        repro_near(
            tmp_path, site, browser, f'<main style="padding:16px">{questions}</main>'
        )
        == []
    )


def test_a_wide_unpainted_button_is_not_paired_with_the_label_after_its_icon(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    button = '<button style="display:flex;gap:6px;width:100%;padding:12px;background:none;border:0;font:inherit"><svg width="4" height="4" aria-hidden="true"><rect width="4" height="4"/></svg><span>{text}</span></button>'
    body = f'<main style="padding:16px"><div style="border:1px solid #ccc">{button.format(text="Row one")}{button.format(text="Row two")}</div></main>'
    assert repro_near(tmp_path, site, browser, body) == []


GHOST = (
    '<aside style="width:240px;padding:16px;border-right:1px solid #ddd">'
    '<div style="display:flex;align-items:center;gap:12px;padding-left:{inset}px"><span style="display:grid;place-items:center;width:36px;height:36px;border-radius:50%;background:#edc">A</span><span>Name</span></div>'
    '<div style="display:grid;margin-top:4px">{buttons}</div></aside>'
)
GHOST_BUTTON = '<button style="display:flex;gap:12px;width:100%;height:44px;align-items:center;padding:0 12px;background:none;border:0;font:inherit"><svg width="16" height="16" aria-hidden="true"><circle cx="8" cy="8" r="6" fill="#333"/></svg>{label}</button>'


@pytest.mark.parametrize(("inset", "edges"), [(12, []), (0, [[16, 28]])])
def test_ghost_buttons_are_judged_by_their_icons_against_the_avatar(
    inset: int, edges: list[list[int]], tmp_path: Path, site: str, browser: ModuleType
) -> None:
    buttons = GHOST_BUTTON.format(label="Action one") + GHOST_BUTTON.format(
        label="Action two"
    )
    assert (
        repro_near(
            tmp_path,
            site,
            browser,
            GHOST.format(inset=inset, buttons=buttons),
            width=1280,
        )
        == edges
    )


@pytest.mark.parametrize(("shift", "edges"), [("1px", []), ("2px", [[16, 18]])])
def test_a_card_1px_off_the_gutter_passes_and_2px_off_is_found(
    shift: str, edges: list[list[int]], tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = f'<main style="padding:16px"><div style="background:#eee;border-radius:12px;padding:16px;margin-left:{shift}">Card {shift}</div><p style="margin-top:16px">Text at the gutter</p></main>'
    assert repro_near(tmp_path, site, browser, body) == edges


def repro_cards(
    tmp_path: Path, site: str, browser: ModuleType, body: str
) -> list[tuple[object, ...]]:
    record = measure_page_text(
        tmp_path, site, browser, repro_page(body), width=390, design=REPRO_SCALE
    )
    return [(item["at"], item["above"]) for item in found(record, "stacked-card-edges")]


GUTTER_CARD = '<div style="margin:16px;background:#fff;border:1px solid #ccc;border-radius:12px;height:100px;padding:16px">{text}</div>'


@pytest.mark.parametrize(
    "bar",
    [
        '<section style="background:#123;color:#fff;padding:40px 16px"><h2>Band</h2><p>Text</p></section>',
        '<div style="position:sticky;top:0;margin:0 8px;background:#fff;border-bottom:1px solid #ddd;height:64px">Sticky header</div>',
        '<div role=tablist style="display:flex;margin:0 8px;background:#f4f4f4;height:64px"><span role=tab>One</span><span role=tab>Two</span></div>',
    ],
)
def test_a_band_a_sticky_header_or_a_tab_bar_above_a_card_is_not_a_stacked_card(
    bar: str, tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = f"<main>{bar}{GUTTER_CARD.format(text='A card at the gutter')}</main>"
    assert repro_cards(tmp_path, site, browser, body) == []


def test_cards_of_different_widths_under_a_band_are_still_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    band = '<section style="background:#123;color:#fff;padding:40px 16px"><h2>Band</h2></section>'
    narrow = '<div style="margin:16px 48px 16px 16px;background:#fff;border:1px solid #ccc;border-radius:12px;height:100px">Narrow card</div>'
    body = f"<main>{band}{GUTTER_CARD.format(text='Wide card')}{narrow}</main>"
    assert repro_cards(tmp_path, site, browser, body) == [("Narrow card", "Wide card")]


def test_a_band_between_two_cards_keeps_them_from_being_stacked(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    narrow = '<div style="margin:16px 16px 16px 200px;background:#fff;border:1px solid #ccc;border-radius:12px;height:100px">Short card</div>'
    band = '<section style="background:#123;color:#fff;padding:40px 16px"><h2>Band between</h2></section>'
    body = f"<main>{narrow}{band}{GUTTER_CARD.format(text='Wide card')}</main>"
    assert repro_cards(tmp_path, site, browser, body) == []


LIST_AFTER = '<section style="margin-top:48px"><div><h2>Next</h2><p>Intro</p></div><div><a href="#a">One</a> <a href="#b">Two</a></div></section>'


COLUMNS_AFTER = (
    '<section style="margin-top:48px">'
    + '<div style="display:grid;grid-template-columns:1fr 1fr;gap:32px"><p>Name one</p><p style="padding-left:8px">Detail one</p></div>'
    * 2
    + "</section>"
)


def header_edges(
    tmp_path: Path, site: str, browser: ModuleType, before: str, after: str = LIST_AFTER
) -> list[object]:
    page = repro_page(f'<main style="padding:16px">{before}{after}</main>')
    record = measure_page_text(
        tmp_path, site, browser, page, width=390, design=REPRO_SCALE
    )
    return [item["at"] for item in found(record, "list-header-edge")]


def test_the_previous_section_is_not_the_next_lists_header(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    before = '<section style="display:grid;grid-template-columns:1fr 1fr;gap:32px"><div><p>Left</p><p>Copy</p></div><div><p>01 Point</p><p>Point line</p></div></section>'
    assert header_edges(tmp_path, site, browser, before) == []


def test_a_one_line_header_row_off_the_next_list_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    before = '<div style="display:grid;grid-template-columns:1fr 1fr;gap:32px"><span>Name</span><span>Detail</span></div>'
    assert header_edges(tmp_path, site, browser, before, COLUMNS_AFTER) == ["Detail"]


def facts(tmp_path: Path, site: str, browser: ModuleType, body: str) -> list[object]:
    record = measure_page_text(
        tmp_path, site, browser, repro_page(body), width=390, design=REPRO_SCALE
    )
    return [item["at"] for item in found(record, "same-style-facts")]


def test_footer_link_lists_and_footer_lines_are_not_stacked_facts(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = '<footer style="padding:32px 16px;background:#eee"><div><div><a href="#a" style="display:block">Link one</a><a href="#b" style="display:block">Link two</a></div><div style="margin-top:24px"><p>Line one</p><p>Line two</p></div></div></footer>'
    assert facts(tmp_path, site, browser, body) == []


ITEM = '<article style="border:1px solid #ccc;border-radius:12px;padding:16px;margin-bottom:12px"><h2>{title}</h2><div>{lines}</div></article>'
ACTIONS = '<a href="#{a}" style="display:block;font-weight:600;color:#636">Action one</a><a href="#{b}" style="display:block;font-weight:600;color:#636">Action two</a>'


def test_stacked_action_links_in_each_card_are_not_stacked_facts(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    cards = ITEM.format(title="Item", lines=ACTIONS.format(a="a", b="b")) + ITEM.format(
        title="Item", lines=ACTIONS.format(a="c", b="d")
    )
    assert (
        facts(tmp_path, site, browser, f'<main style="padding:16px">{cards}</main>')
        == []
    )


def test_two_plain_stacked_facts_in_each_card_are_still_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    lines = "<p>Fact one</p><p>Fact two</p>"
    cards = ITEM.format(title="Case one", lines=lines) + ITEM.format(
        title="Case two", lines=lines
    )
    assert facts(
        tmp_path, site, browser, f'<main style="padding:16px">{cards}</main>'
    ) == ["Case one", "Case two"]
