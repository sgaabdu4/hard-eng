"""Alignment rules of `browser measure` judge only what a user sees together: real cards, near boxes and list headers that label columns."""

from pathlib import Path
from types import ModuleType

import pytest
from measure_pages import REPRO_SCALE, found, measure_page_text, repro_near, repro_page

FACT_LIST = (
    '<dl style="display:grid;grid-template-columns:repeat(3,1fr);gap:12px;margin:0">'
    + "".join(
        f'<div><dt>{term}</dt><dd style="margin:0">{value}</dd></div>'
        for term, value in (("Rooms", "2"), ("Floors", "1"), ("Kind", "Flat"))
    )
    + "</dl>"
)
CHIP = '<span style="display:inline-flex;padding:2px 10px;border-radius:999px;background:#ddd">{text}</span>'


def header_rows(
    tmp_path: Path, site: str, browser: ModuleType, head: str, rows: str = FACT_LIST
) -> list[tuple[object, ...]]:
    page = repro_page(f'<main style="padding:16px;width:420px">{head}{rows}</main>')
    record = measure_page_text(
        tmp_path, site, browser, page, width=1280, design=REPRO_SCALE
    )
    return [
        (item["at"], item["header"], item["row"])
        for item in found(record, "list-header-edge")
    ]


def test_a_row_of_chips_above_a_list_is_not_a_header_row(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    chips = "".join(CHIP.format(text=text) for text in ("First", "Second", "Third"))
    head = f'<div style="display:flex;gap:6px;align-items:center"><span>Shown on</span>{chips}</div>'
    assert header_rows(tmp_path, site, browser, head) == []


AMOUNT_LIST = (
    '<ul style="list-style:none;margin:0;padding:0">'
    + "".join(
        f'<li style="display:flex;justify-content:space-between"><span>{name}</span><span style="padding-right:8px">{amount}</span></li>'
        for name, amount in (("First person", "12"), ("Second person", "40"))
    )
    + "</ul>"
)


def test_a_title_and_a_count_above_a_list_are_not_a_header_row(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    head = '<div style="display:flex;justify-content:space-between"><div>Open items</div><div>3</div></div>'
    assert header_rows(tmp_path, site, browser, head, AMOUNT_LIST) == []


GRID = "display:grid;grid-template-columns:repeat(3,1fr);gap:12px"
TABLE_LIST = (
    "<div>"
    + "".join(
        f'<div style="{GRID}"><span>{a}</span><span>{b}</span><span>{c}</span></div>'
        for a, b, c in (("Two", "One", "Flat"), ("Three", "Two", "House"))
    )
    + "</div>"
)


def test_square_painted_labels_over_their_columns_are_still_a_header_row(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    labels = "".join(
        f'<span style="padding-left:6px;border-bottom:1px solid #999;background:#f4f4f4">{text}</span>'
        for text in ("Rooms", "Floors", "Kind")
    )
    head = f'<div style="{GRID}">{labels}</div>'
    assert header_rows(tmp_path, site, browser, head, TABLE_LIST) == [
        ("Rooms", 22, 16),
        ("Floors", 166, 160),
        ("Kind", 310, 304),
    ]


DOT = (
    '<img alt="" width="8" height="8" src="data:image/gif;base64,R0lGODlhAQABAAAAACw=">'
)
RULED = '<div style="border-top:1px solid #333;padding-top:16px;height:120px"><h2>Heading</h2><p>Text</p></div>'
PHOTO = f'<div style="margin:24px auto;width:280px;height:280px;border-radius:50%;background:#dde">{DOT}</div>'
SCREEN = f'<div style="border:9px solid #fff;border-radius:20px;background:#fff;height:200px">{DOT}</div>'


def card_pairs(
    tmp_path: Path, site: str, browser: ModuleType, inner: str
) -> list[tuple[object, ...]]:
    page = repro_page(f'<main style="padding:16px">{inner}</main>')
    record = measure_page_text(
        tmp_path, site, browser, page, width=390, design=REPRO_SCALE
    )
    return [(item["at"], item["above"]) for item in found(record, "stacked-card-edges")]


def test_a_round_photo_and_a_ruled_heading_are_not_cards(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    assert card_pairs(tmp_path, site, browser, RULED + PHOTO + SCREEN) == []


def test_a_narrow_shadow_card_above_a_framed_card_is_still_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    shadow = '<div style="box-shadow:0 2px 8px #0003;margin:0 48px 16px 0;height:100px">Shadow card</div>'
    framed = '<div style="border:1px solid #ccc;border-radius:12px;height:100px">Framed card</div>'
    assert card_pairs(tmp_path, site, browser, RULED + shadow + framed) == [
        ("Framed card", "Shadow card")
    ]


def test_framed_screens_in_two_work_items_are_not_one_stack(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    item = '<article><p>{text}</p><div style="margin-left:{inset}px;border:6px solid #fff;border-radius:16px;box-shadow:0 8px 24px #0006;height:{h}px">{dot}</div></article>'
    inner = item.format(text="First item", inset=170, h=116, dot=DOT) + item.format(
        text="Second item", inset=250, h=216, dot=DOT
    )
    assert card_pairs(tmp_path, site, browser, inner) == []


BAND = '<div style="border:{border}px solid #ccc;border-radius:12px"><div style="height:80px;margin-right:{gap}px;background:#eee">Band</div><div style="margin:16px;padding:12px;border:1px solid #ccc;border-radius:12px;height:100px">Inner card</div></div>'


@pytest.mark.parametrize(
    ("border", "gap", "pairs"),
    [
        (1, 0, []),
        (2, 0, []),
        (1, 24, [("Inner card", "Band")]),
        (1, 3, [("Inner card", "Band")]),
    ],
    ids=["1px-border", "2px-border", "band-24px-short", "band-3px-short"],
)
def test_a_band_across_a_bordered_card_is_not_stacked_with_the_card_below_it(
    border: int,
    gap: int,
    pairs: list[tuple[str, str]],
    tmp_path: Path,
    site: str,
    browser: ModuleType,
) -> None:
    inner = BAND.format(border=border, gap=gap)
    assert card_pairs(tmp_path, site, browser, inner) == pairs


def edges_of(
    tmp_path: Path, site: str, browser: ModuleType, inner: str
) -> list[object]:
    page = repro_page(f"<main>{inner}</main>")
    record = measure_page_text(
        tmp_path, site, browser, page, width=390, design=REPRO_SCALE
    )
    return [item["edges"] for item in found(record, "near-edge")]


SPACER = '<div style="height:{h}px"></div>'


def test_boxes_more_than_a_screen_apart_in_different_sections_are_not_paired(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    inner = (
        '<section><p style="margin-left:76px">Note near the top</p></section>'
        + SPACER.format(h=1300)
        + '<section><p style="margin-left:88px">Item far below</p></section>'
    )
    assert edges_of(tmp_path, site, browser, inner) == []


def test_near_boxes_are_still_paired_when_a_far_box_shares_their_edge(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    inner = (
        '<section><p style="margin-left:76px">First line</p><p style="margin-left:88px">Second line</p></section>'
        + SPACER.format(h=1300)
        + '<section><p style="margin-left:77px">Far line</p></section>'
    )
    assert edges_of(tmp_path, site, browser, inner) == [[76, 88]]


ARTICLE = '<article style="border:1px solid #ccc;border-radius:12px;height:100px;margin:0 {right}px 16px 0">{text}</article>'


def test_sibling_article_cards_with_unequal_edges_are_still_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    inner = ARTICLE.format(right=0, text="Wide card") + ARTICLE.format(
        right=48, text="Narrow card"
    )
    assert card_pairs(tmp_path, site, browser, inner) == [("Narrow card", "Wide card")]


def test_cards_each_in_its_own_section_with_nothing_between_are_still_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    inner = (
        f"<section>{ARTICLE.format(right=0, text='Wide card')}</section>"
        f"<section>{ARTICLE.format(right=48, text='Narrow card')}</section>"
    )
    assert card_pairs(tmp_path, site, browser, inner) == [("Narrow card", "Wide card")]


def test_a_card_in_a_two_column_row_above_a_wide_band_is_not_a_stack(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    card = '<{tag} style="border:1px solid #ccc;border-radius:12px;min-height:{h}px">{text}</{tag}>'
    row = (
        '<div style="display:grid;grid-template-columns:2fr 1fr;gap:24px;margin-bottom:24px">'
        f"{card.format(tag='section', h=200, text='Form card')}"
        f"<aside><p>Contact</p>{card.format(tag='div', h=80, text='Side card')}</aside></div>"
    )
    band = card.format(tag="div", h=120, text="Wide band")
    assert card_pairs(tmp_path, site, browser, row + band) == []


def test_ragged_cards_in_a_column_beside_a_side_column_are_still_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    column = ARTICLE.format(right=0, text="Wide card") + ARTICLE.format(
        right=48, text="Narrow card"
    )
    inner = (
        '<div style="display:grid;grid-template-columns:2fr 1fr;gap:24px">'
        f"<div>{column}</div><aside><p>Side text</p></aside></div>"
    )
    assert card_pairs(tmp_path, site, browser, inner) == [("Narrow card", "Wide card")]


PLACED = '<div style="position:absolute;top:{top}px;left:{left}px;width:{w}px;height:100px;border:1px solid #ccc;border-radius:12px">{text}</div>'
FLOWED = '<div style="border:1px solid #ccc;border-radius:12px;height:100px;margin:0 {side}px 16px">{text}</div>'


@pytest.mark.parametrize(
    ("narrow", "pairs"),
    [
        (PLACED.format(top=130, left=50, w=200, text="Narrow card"), []),
        (
            PLACED.format(top=130, left=20, w=200, text="Narrow card"),
            [("Narrow card", "Wide card")],
        ),
        (FLOWED.format(side=50, text="Narrow card"), [("Narrow card", "Wide card")]),
    ],
    ids=["placed-centred", "placed-off-centre", "flowed-centred"],
)
def test_a_placed_card_centred_under_a_wide_card_passes_and_others_are_found(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    narrow: str,
    pairs: list[tuple[str, str]],
) -> None:
    if narrow.startswith('<div style="position'):
        wide = PLACED.format(top=0, left=0, w=300, text="Wide card")
        inner = f'<div style="position:relative;width:300px;height:240px">{wide}{narrow}</div>'
    else:
        inner = f'<div style="width:300px">{FLOWED.format(side=0, text="Wide card")}{narrow}</div>'
    assert card_pairs(tmp_path, site, browser, inner) == pairs


def test_a_field_and_a_note_panel_with_equal_outer_edges_are_not_paired_by_their_text(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    inner = (
        '<div style="padding:16px"><select style="display:block;width:100%;height:44px;padding:0 12px;border:1px solid #888;background:#fff;font:inherit"><option>First month</option></select>'
        '<div style="margin-top:16px;padding:12px 20px;border:1px solid #888;background:#eee">Note text</div></div>'
    )
    assert edges_of(tmp_path, site, browser, inner) == []


def test_two_like_panels_with_equal_outer_edges_and_unequal_text_are_still_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    panel = '<div style="margin-top:16px;padding:12px {pad}px;border:1px solid #888;background:#eee">Panel text</div>'
    inner = (
        f'<div style="padding:16px">{panel.format(pad=12)}{panel.format(pad=20)}</div>'
    )
    assert edges_of(tmp_path, site, browser, inner) == [[29, 37]]


def test_a_filled_selected_row_with_its_text_off_the_other_rows_is_still_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    row = '<div style="padding:12px {pad}px;border-bottom:1px solid #888{fill}">{text}</div>'
    inner = (
        row.format(pad=12, fill="", text="First row")
        + row.format(pad=24, fill=";background:#eee", text="Picked row")
        + row.format(pad=12, fill="", text="Last row")
    )
    assert edges_of(tmp_path, site, browser, inner) == [[12, 24]]


BAR = '<div style="background:#eee;padding:12px 20px"><a href="#b" style="display:flex;gap:8px;align-items:center"><svg width="16" height="16" aria-hidden="true"><path d="M12 2 4 8l8 6" stroke="#333" fill="none"/></svg>Back label</a></div>'
NOTE = '<div style="margin:16px 0 0 20px;background:#eee;padding:12px {pad}px">Card text</div>'


@pytest.mark.parametrize(("pad", "edges"), [(21, []), (8, [[36, 44]])])
def test_a_label_after_an_icon_is_judged_from_its_icon(
    pad: int, edges: list[list[int]], tmp_path: Path, site: str, browser: ModuleType
) -> None:
    inner = f'<div style="padding:16px">{BAR}{NOTE.format(pad=pad)}</div>'
    assert edges_of(tmp_path, site, browser, inner) == edges


FIELD = '<select style="display:block;width:100%;height:44px;margin-top:16px;padding:0 {pad}px;border:1px solid #888;background:#fff;font:inherit"><option>First month</option></select>'
PANEL = '<div style="margin-top:16px;padding:12px {pad}px;border:1px solid #888;background:#eee">Panel text</div>'


@pytest.mark.parametrize(
    "parts",
    [
        (FIELD.format(pad=12), PANEL.format(pad=12), PANEL.format(pad=20)),
        (PANEL.format(pad=12), FIELD.format(pad=16), PANEL.format(pad=20)),
    ],
)
def test_two_like_panels_with_a_field_above_or_between_them_are_still_found(
    parts: tuple[str, ...], tmp_path: Path, site: str, browser: ModuleType
) -> None:
    inner = f'<div style="padding:16px">{"".join(parts)}</div>'
    assert edges_of(tmp_path, site, browser, inner) == [[29, 37]]


def test_a_line_one_screen_below_a_line_on_a_far_shared_edge_is_still_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    inner = (
        '<section><p style="margin-left:20px">Top line</p></section>'
        + SPACER.format(h=850)
        + '<section><p style="margin-left:20px">Middle line</p></section>'
        + SPACER.format(h=850)
        + '<section><p style="margin-left:28px">Bottom line</p></section>'
    )
    assert edges_of(tmp_path, site, browser, inner) == [[20, 28]]


def test_a_column_header_row_inside_a_list_under_a_title_and_count_is_still_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    head = '<div style="display:flex;justify-content:space-between"><div>Open items</div><div>3</div></div>'
    labels = "".join(
        f'<b style="padding-left:6px;font-weight:400">{text}</b>'
        for text in ("Rooms", "Floors", "Kind")
    )
    rows = TABLE_LIST.replace("<div>", f'<div><div style="{GRID}">{labels}</div>', 1)
    assert header_rows(tmp_path, site, browser, head, rows) == [
        ("Rooms", 22, 16),
        ("Floors", 166, 160),
        ("Kind", 310, 304),
    ]


def test_a_line_2px_off_its_edge_through_a_1px_step_is_still_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    inner = "".join(
        f'<p style="margin-left:{left}px">Line at {left}</p>' for left in (20, 21, 22)
    )
    assert edges_of(tmp_path, site, browser, inner) == [[20, 22]]


def lines_in_sections(*lines: tuple[int, int]) -> str:
    parts: list[str] = []
    top = 0
    for at, left in lines:
        if at > top:
            parts.append(SPACER.format(h=at - top))
        parts.append(
            f'<section><p style="margin-left:{left}px">Line at {at}</p></section>'
        )
        top = at + 24
    return "".join(parts)


@pytest.mark.parametrize(
    "lines",
    [
        ((0, 28), (450, 28), (950, 28), (1750, 20)),
        ((50, 28), (950, 28), (1800, 20)),
        ((0, 20), (40, 28), (80, 28), (120, 28)),
    ],
)
def test_a_lower_edge_seen_by_one_line_of_an_aligned_run_is_found_once(
    lines: tuple[tuple[int, int], ...], tmp_path: Path, site: str, browser: ModuleType
) -> None:
    inner = lines_in_sections(*lines)
    assert edges_of(tmp_path, site, browser, inner) == [[20, 28]]


def test_a_tall_aligned_run_reports_a_lower_edge_once_on_each_screen(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    run = tuple((top, 28) for top in range(40, 2100, 400))
    inner = lines_in_sections((0, 20), *run, (2100, 20))
    assert edges_of(tmp_path, site, browser, inner) == [[20, 28], [20, 28]]


def test_a_lower_edge_past_many_far_lines_is_still_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    far = tuple((3000 + 40 * n, 21) for n in range(24))
    inner = lines_in_sections((0, 20), (100, 28), *far)
    assert edges_of(tmp_path, site, browser, inner) == [[20, 28]]


PHONE = '<svg width="20" height="20" aria-hidden="true"><path d="M4 2h4l2 5-3 2a11 11 0 0 0 5 5l2-3 5 2v4a2 2 0 0 1-2 2A17 17 0 0 1 2 4a2 2 0 0 1 2-2" fill="none" stroke="#333"/></svg>'
TILE = (
    '<span style="display:grid;place-items:center;width:44px;height:44px;border-radius:12px;background:#ede3d3">'
    + PHONE
    + "</span>"
)
WRAPPED = f'<span style="display:flex">{PHONE}</span>'


def dialog(inner: str, pad: int = 23, tile: str = TILE, border: int = 0) -> str:
    return (
        f'<div role="dialog" aria-label="Detail" style="position:fixed;top:68px;left:0;right:0;margin:0 auto;width:min(100% - 32px,448px);max-height:760px;overflow:auto;background:#f6f1ea;border:{border}px solid #ccc;border-radius:16px">'
        f'<header style="position:sticky;top:0;display:flex;gap:12px;align-items:center;padding:16px {pad}px;background:#f6f1ea;border-bottom:1px solid #ddd">'
        f'{tile}<div><h2 style="font-size:20px">Person name</h2><p>Status</p></div></header>'
        f'<div style="padding:16px 23px">{inner}</div></div>'
    )


DIALOG = dialog(
    '<h3 style="margin:0 0 12px">History</h3>'
    '<ul style="list-style:none;margin:0;padding:12px 17px;border:1px solid #ccc;border-radius:12px">'
    f'<li style="display:flex;gap:11px">{WRAPPED}'
    "<div><p><b>First caller</b>, Monday</p><p>Second line</p></div></li></ul>"
)


@pytest.mark.parametrize("width", [390, 768])
def test_text_after_lead_icons_of_unequal_width_in_a_header_and_a_card_is_not_paired(
    width: int, tmp_path: Path, site: str, browser: ModuleType
) -> None:
    assert repro_near(tmp_path, site, browser, DIALOG, width=width) == []


OUTCOME = '<button style="display:block;width:100%;margin-top:8px;padding:12px;border:1px solid #ccc;border-radius:12px;background:none;font:inherit;text-align:left">{text}</button>'
OUTCOMES = "".join(OUTCOME.format(text=text) for text in ("First", "Second", "Third"))
PICKER = (
    '<label style="display:block;margin-bottom:8px">Owner</label>'
    '<select style="display:block;width:100%;height:44px;padding:0 12px;border:1px solid #888;border-radius:12px;background:#fff;font:inherit"><option>First person</option></select>'
    + OUTCOMES
)
QUESTION = '<h3 style="margin:0 0 4px">What happened?</h3>' + OUTCOMES
SMALL_TILE = TILE.replace("44px", "36px")


@pytest.mark.parametrize(
    ("body", "width", "edges"),
    [
        (dialog(PICKER), 390, []),
        (dialog(PICKER), 768, []),
        (dialog(QUESTION, tile=SMALL_TILE), 390, []),
        (dialog(QUESTION, tile=SMALL_TILE), 768, []),
        (dialog(PICKER, pad=30), 390, [[39, 46]]),
        (dialog(PICKER, border=1), 390, []),
        (dialog(PICKER, border=2), 768, []),
        (dialog(QUESTION, tile=SMALL_TILE, border=2), 390, []),
        (dialog(QUESTION, tile=SMALL_TILE, border=1), 768, []),
        (dialog(PICKER, pad=30, border=1), 390, [[39, 46]]),
        (dialog(PICKER + SPACER.format(h=1200), border=1), 390, []),
    ],
    ids=[
        "select-and-buttons-390",
        "select-and-buttons-768",
        "question-and-buttons-390",
        "question-and-buttons-768",
        "tile-7px-off-the-box-edge",
        "select-and-buttons-390-1px-border",
        "select-and-buttons-768-2px-border",
        "question-and-buttons-390-2px-border",
        "question-and-buttons-768-1px-border",
        "tile-7px-off-the-box-edge-1px-border",
        "scrolling-dialog-390-1px-border",
    ],
)
def test_a_lead_tile_lines_up_with_box_edges_not_with_text_inside_boxes(
    body: str,
    width: int,
    edges: list[list[int]],
    tmp_path: Path,
    site: str,
    browser: ModuleType,
) -> None:
    assert repro_near(tmp_path, site, browser, body, width=width) == edges


CARD = '<li style="display:flex;gap:{gap}px;align-items:{align};margin-bottom:12px;padding:12px {pad}px;border:1px solid #ccc;border-radius:12px">{lead}<div><p>{text}</p>{more}</div></li>'
SLOT = '<span style="flex:none;width:20px;height:20px"></span>'


def card(
    gap: int, pad: int, lead: str, text: str, lines: int = 2, align: str = "center"
) -> str:
    more = "".join(f"<p>Line {n}</p>" for n in range(2, lines + 1))
    return CARD.format(gap=gap, pad=pad, lead=lead, text=text, more=more, align=align)


WIDE = '<img alt="" width="120" height="80" src="data:image/gif;base64,R0lGODlhAQABAAAAACw=">'


@pytest.mark.parametrize(
    ("cards", "edges"),
    [
        (
            card(11, 16, WRAPPED, "Icon card") + card(12, 23, TILE, "Tile card"),
            [[33, 40]],
        ),
        (
            card(12, 16, WIDE, "Image card") + card(0, 155, "", "Plain card"),
            [[165, 172]],
        ),
        (
            card(11, 16, WRAPPED, "Icon card", lines=4)
            + card(12, 23, TILE, "Tile card", lines=4),
            [[33, 40]],
        ),
        (
            card(11, 16, WRAPPED, "Icon card", lines=5, align="stretch")
            + card(12, 23, TILE, "Tile card"),
            [[33, 40]],
        ),
        (
            card(11, 16, SLOT, "Slot card") + card(0, 54, "", "Plain card"),
            [[64, 71]],
        ),
        (card(11, 12, WRAPPED, "One") + card(11, 12, WRAPPED, "Two"), []),
        (card(11, 12, WRAPPED, "Icon card") + card(0, 12, "", "Plain card"), []),
        (
            card(11, 12, WRAPPED, "Icon card") + card(0, 19, "", "Plain card"),
            [[29, 36]],
        ),
    ],
    ids=[
        "leads-7px-apart",
        "wide-image-is-no-lead",
        "leads-centred-beside-four-lines",
        "wrapped-icon-in-a-tall-stretched-row",
        "empty-slot-is-no-lead",
        "icon-cards-at-one-box-edge",
        "icon-card-beside-plain-card",
        "plain-text-7px-off-the-icon",
    ],
)
def test_like_cards_are_judged_by_their_leads(
    cards: str,
    edges: list[list[int]],
    tmp_path: Path,
    site: str,
    browser: ModuleType,
) -> None:
    body = f'<main style="padding:16px"><ul style="list-style:none;margin:0;padding:0">{cards}</ul></main>'
    assert repro_near(tmp_path, site, browser, body) == edges


def test_two_plain_labels_7px_apart_in_one_list_are_still_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    rows = "".join(
        f'<li style="padding-left:{left}px">Label at {left}</li>' for left in (0, 7)
    )
    body = f'<main style="padding:16px"><ul style="list-style:none;margin:0;padding:0">{rows}</ul></main>'
    assert repro_near(tmp_path, site, browser, body) == [[16, 23]]
