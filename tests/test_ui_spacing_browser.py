"""Spacing rules of `browser measure`: gaps and padding against the DESIGN.md scale, equal gaps between equal siblings, and repeated parts that drift."""

from pathlib import Path
from types import ModuleType

import pytest
from measure_pages import (
    REPRO_SCALE,
    found,
    measure_html,
    measure_page_text,
    repro_page,
)


def test_a_tailwind_style_rem_gap_off_the_scale_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "<div class=row><span>One</span><span>Two</span></div>"
    css = ".row{display:flex;gap:0.625rem}"
    items = found(measure_html(tmp_path, site, browser, body, css), "off-scale-space")
    assert [(item["part"], item["px"]) for item in items] == [("gap", 10)]


def test_a_margin_plus_a_gap_both_on_the_scale_pass(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "<div class=row><span class=a>One</span><span>Two</span></div>"
    css = ".row{display:flex;gap:12px}.a{margin-right:8px}"
    record = measure_html(tmp_path, site, browser, body, css)
    assert found(record, "off-scale-space") == []


def stack(margins: list[int], tag: str = "div") -> str:
    return "".join(
        f"<{tag} style='margin-top:{m}px;height:20px;background:#eee'>Item</{tag}>"
        for m in margins
    )


def test_one_wider_gap_between_equal_siblings_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = f"<section>{stack([0, 8, 8, 16])}</section>"
    items = found(measure_html(tmp_path, site, browser, body), "uneven-gap")
    assert [item["gaps"] for item in items] == [[8, 8, 16]]


def test_a_divider_between_siblings_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = f"<section>{stack([0, 8])}<hr style='margin:8px 0;border:0;border-top:1px solid #ccc'>{stack([16, 16])}</section>"
    assert found(measure_html(tmp_path, site, browser, body), "uneven-gap") == []


ROW = ".row{display:flex;align-items:center;gap:8px;border-bottom:1px solid #ddd;padding:12px}"


def rows(*cells: str) -> str:
    return (
        "<ul style='list-style:none;margin:0;padding:0'>"
        + "".join(f"<li class=row>{c}</li>" for c in cells)
        + "</ul>"
    )


def test_one_row_with_wider_padding_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = rows("<span>One</span>", "<span>Two</span>", "<span>Three</span>")
    css = ROW + ".row:nth-child(3){padding:12px 18px}"
    items = found(measure_html(tmp_path, site, browser, body, css), "part-drift")
    assert [(item["what"], item["values"]) for item in items] == [
        ("padding", [12, 12, 18])
    ]


def test_one_row_with_a_different_divider_inset_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    line = "<hr style='margin:0 0 0 {inset}px;border:0;border-top:1px solid #ccc;width:100px'>"
    body = rows(
        "<div><span>One</span>" + line.format(inset=0) + "</div>",
        "<div><span>Two</span>" + line.format(inset=0) + "</div>",
        "<div><span>Three</span>" + line.format(inset=32) + "</div>",
    )
    items = found(measure_html(tmp_path, site, browser, body, ROW), "part-drift")
    assert [(item["what"], item["values"]) for item in items] == [
        ("divider", [0, 0, 32])
    ]


def test_a_row_with_an_extra_badge_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = rows(
        "<span>One</span>",
        "<span>Two</span>",
        "<b style='width:40px'>New</b><span>Three</span>",
    )
    record = measure_html(tmp_path, site, browser, body, ROW)
    assert found(record, "part-drift") == []


FLUID = '<main style="display:grid;gap:clamp(16px,6vw,{top}px);padding:16px"><p>One</p><p>Two</p></main>'


def test_fluid_space_between_two_scale_steps_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = repro_page(FLUID.format(top=64))
    record = measure_page_text(
        tmp_path, site, browser, page, width=768, design=REPRO_SCALE
    )
    assert found(record, "off-scale-space") == []


def test_fluid_space_from_a_stylesheet_with_scale_bounds_in_a_shorthand_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    css = (
        "@media (min-width:1px){.band{--lo:16px;--hi:64px;background:#eee;padding:16px clamp(var(--lo),6vw,var(--hi))}}"
        ".capped{display:flex;gap:min(6vw,48px)}"
    )
    body = "<main><div class=band><p>Band one</p><p>Band two</p></div><div class=capped><p>Left</p><p>Right</p></div></main>"
    record = measure_page_text(
        tmp_path, site, browser, repro_page(body, css), width=768, design=REPRO_SCALE
    )
    assert found(record, "off-scale-space") == []


def test_fluid_space_with_a_bound_off_the_scale_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = repro_page(FLUID.format(top=72))
    items = found(
        measure_page_text(tmp_path, site, browser, page, width=768, design=REPRO_SCALE),
        "off-scale-space",
    )
    assert [(item["part"], item["px"]) for item in items] == [("gap", 46.1)]


UNIT_SCALE = '---\nspacing:\n  unit: "0.25rem"\n  panel: "320px"\n---\n# Unit scale\n'
GAP = '<main style="padding:16px"><div style="display:flex;flex-direction:column;gap:{gap}"><p>{word} one</p><p>{word} two</p></div></main>'


def test_every_whole_multiple_of_a_declared_unit_is_on_the_scale(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = repro_page(GAP.format(gap="32px", word="Step"))
    record = measure_page_text(tmp_path, site, browser, page, design=UNIT_SCALE)
    assert found(record, "off-scale-space") == []


def test_a_half_step_under_a_declared_unit_is_found_without_the_unit_advice(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = repro_page(GAP.format(gap="10px", word="Half"))
    items = found(
        measure_page_text(tmp_path, site, browser, page, design=UNIT_SCALE),
        "off-scale-space",
    )
    assert [(item["px"], "fix" in item) for item in items] == [(10, False)]


def test_a_four_px_step_off_a_listed_scale_advises_declaring_the_unit(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = GAP.format(gap="20px", word="Tailwind") + GAP.format(
        gap="10px", word="Other"
    )
    items = found(
        measure_page_text(
            tmp_path, site, browser, repro_page(body), design=REPRO_SCALE
        ),
        "off-scale-space",
    )
    assert [(item["px"], item.get("fix")) for item in items] == [
        (
            20,
            'declare unit: "0.25rem" in DESIGN.md spacing if the project uses Tailwind steps',
        ),
        (10, None),
    ]


def test_a_spacing_group_of_a_few_one_off_lengths_judges_nothing(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    design = (
        "---\nspacing:\n  glyph: 1.05em\n  offscreen: 10000px\n---\n# One-off lengths\n"
    )
    page = repro_page(GAP.format(gap="32px", word="Loose"))
    record = measure_page_text(tmp_path, site, browser, page, design=design)
    assert found(record, "off-scale-space") == []


def test_a_four_step_scale_still_judges_space(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    design = (
        "---\nspacing:\n  a: 4px\n  b: 8px\n  c: 16px\n  d: 24px\n---\n# Four steps\n"
    )
    page = repro_page(GAP.format(gap="12px", word="Short"))
    items = found(
        measure_page_text(tmp_path, site, browser, page, design=design),
        "off-scale-space",
    )
    assert [item["px"] for item in items] == [12]


EM_SCALE = "---\nspacing:\n  xs: 4px\n  sm: 8px\n  md: 12px\n  lg: 24px\n  glyph: 0.5em\n---\n# Em step\n"
EM_GAP = '<main style="padding:16px"><div style="display:flex;gap:16px;font-size:{size}px"><p>{word} one</p><p>{word} two</p></div></main>'


def test_an_em_step_is_read_at_the_elements_own_font_size(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = repro_page(EM_GAP.format(size=32, word="Large"))
    record = measure_page_text(tmp_path, site, browser, page, design=EM_SCALE)
    assert found(record, "off-scale-space") == []


def test_an_em_step_at_another_font_size_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = repro_page(EM_GAP.format(size=20, word="Medium"))
    items = found(
        measure_page_text(tmp_path, site, browser, page, design=EM_SCALE),
        "off-scale-space",
    )
    assert [item["px"] for item in items] == [16]


PILL = '<a href="#{ref}" style="display:flex;justify-content:{justify};padding:12px 24px;background:#135;color:#fff;border-radius:999px">{label}</a>'


def test_labels_centred_by_flex_in_equal_buttons_pass(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    pills = PILL.format(ref="a", justify="center", label="Go") + PILL.format(
        ref="b", justify="center", label="A longer label"
    )
    body = f'<main style="padding:16px"><div style="display:grid;gap:12px">{pills}</div></main>'
    record = measure_page_text(
        tmp_path, site, browser, repro_page(body), design=REPRO_SCALE
    )
    assert found(record, "part-drift") == []


def test_a_label_and_icon_centred_together_in_equal_buttons_pass(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    arrow = '<svg width="16" height="16" aria-hidden="true" style="margin-left:8px"><path d="M2 8h12" stroke="#fff"/></svg>'
    pills = PILL.format(ref="a", justify="center", label=f"Go{arrow}") + PILL.format(
        ref="b", justify="center", label=f"A longer label{arrow}"
    )
    body = f'<main style="padding:16px"><div style="display:grid;gap:12px">{pills}</div></main>'
    record = measure_page_text(
        tmp_path, site, browser, repro_page(body), design=REPRO_SCALE
    )
    assert found(record, "part-drift") == []


def test_digits_centred_in_equal_badges_pass(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    badge = '<li style="display:flex;gap:24px"><span style="display:grid;place-items:center;width:48px;height:48px;border:1px solid #888;border-radius:50%">{n}</span><p>{text}</p></li>'
    steps = "".join(
        badge.format(n=n, text=text)
        for n, text in (
            (1, "Step one text"),
            (2, "Step two text"),
            (3, "Step three text"),
        )
    )
    body = f'<main style="padding:16px"><ol style="list-style:none;margin:0;padding:0;display:grid;gap:16px">{steps}</ol></main>'
    record = measure_page_text(
        tmp_path, site, browser, repro_page(body), design=REPRO_SCALE
    )
    assert found(record, "part-drift") == []


def test_a_left_aligned_label_pushed_in_one_button_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    pills = PILL.format(
        ref="a", justify="flex-start", label="<span>Open</span>"
    ) + PILL.format(
        ref="b",
        justify="flex-start",
        label="<span style='margin-left:12px'>Pushed</span>",
    )
    body = f'<main style="padding:16px"><div style="display:grid;gap:12px">{pills}</div></main>'
    items = found(
        measure_page_text(
            tmp_path, site, browser, repro_page(body), design=REPRO_SCALE
        ),
        "part-drift",
    )
    assert [(item["what"], item["values"]) for item in items] == [
        ("text offset", [0, 12])
    ]


SECTION = '<section style="padding:{top}px 32px;background:{fill}"><div><h2>{title}</h2><p>Text</p></div></section>'
HERO = '<section style="background:#111;color:#fff;border-radius:8px;padding:0"><div style="padding:48px 32px"><h2>Title</h2><p>Line</p></div></section>'


def test_a_rounded_hero_is_not_compared_with_the_square_sections_after_it(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    sections = "".join(
        SECTION.format(top=64, fill=fill, title=title)
        for fill, title in (
            ("#f4f4f4", "Part A"),
            ("#eee", "Part B"),
            ("#f4f4f4", "Part C"),
        )
    )
    record = measure_page_text(
        tmp_path,
        site,
        browser,
        repro_page(f"<main>{HERO}{sections}</main>"),
        design=REPRO_SCALE,
    )
    assert found(record, "part-drift") == []


def test_one_square_section_with_less_padding_after_a_hero_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    sections = "".join(
        SECTION.format(top=top, fill=fill, title=title)
        for top, fill, title in (
            (64, "#f4f4f4", "Story"),
            (64, "#eee", "Craft"),
            (48, "#f4f4f4", "Reach"),
        )
    )
    items = found(
        measure_page_text(
            tmp_path,
            site,
            browser,
            repro_page(f"<main>{HERO}{sections}</main>"),
            design=REPRO_SCALE,
        ),
        "part-drift",
    )
    assert [(item["what"], item.get("side"), item["values"]) for item in items] == [
        ("padding", "top", [64, 64, 48])
    ]


def test_a_round_photo_and_a_framed_screen_are_not_one_part(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = (
        '<main style="padding:16px"><div style="position:relative;height:320px">'
        '<div style="width:300px;height:300px;border-radius:50%;background:#cde"></div>'
        '<div style="position:absolute;right:0;bottom:0;width:180px;height:110px;border-radius:16px;border:6px solid #fff;background:#fff;box-shadow:0 2px 8px #0003"></div>'
        "</div></main>"
    )
    record = measure_page_text(
        tmp_path, site, browser, repro_page(body), design=REPRO_SCALE
    )
    assert found(record, "part-drift") == []


DIVIDED = '<div style="display:flex;gap:8px{rule}"><dt>{term}</dt><dd style="margin:0">Value</dd></div>'
RULE = ";padding-bottom:{pad}px;border-bottom:1px solid #ddd"


def test_the_last_row_of_a_divided_list_without_its_divider_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    rows_html = DIVIDED.format(
        rule=RULE.format(pad=12), term="Term A"
    ) + DIVIDED.format(rule="", term="Term B")
    body = f'<main style="padding:16px"><dl style="display:grid;gap:12px;margin:0">{rows_html}</dl></main>'
    record = measure_page_text(
        tmp_path, site, browser, repro_page(body), design=REPRO_SCALE
    )
    assert found(record, "part-drift") == []


def test_one_divided_row_with_more_padding_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    rows_html = (
        DIVIDED.format(rule=RULE.format(pad=12), term="Office")
        + DIVIDED.format(rule=RULE.format(pad=16), term="Mobile")
        + DIVIDED.format(rule="", term="Post")
    )
    body = f'<main style="padding:16px"><dl style="display:grid;gap:12px;margin:0">{rows_html}</dl></main>'
    items = found(
        measure_page_text(
            tmp_path, site, browser, repro_page(body), design=REPRO_SCALE
        ),
        "part-drift",
    )
    assert [(item["what"], item.get("side"), item["values"]) for item in items] == [
        ("padding", "bottom", [12, 16])
    ]


GRID_META = (
    '<main style="padding:16px"><div style="display:grid;grid-template-columns:minmax(0,1fr) auto;align-items:baseline;column-gap:12px">'
    '<a href="#a" style="display:block;font-size:15px;line-height:22px">Item title<br>Code 1<br>Code 2</a>'
    '<span style="font-size:13px;line-height:20px">Late</span>{details}</div></main>'
)
DETAIL = '<span style="grid-column:1/-1;font-size:13px;line-height:20px;margin-top:{top}px">{text}</span>'


def test_a_short_cell_beside_a_tall_title_starts_no_uneven_gap(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    details = "".join(
        DETAIL.format(top=0, text=text)
        for text in ("Detail one", "Detail two", "Detail three")
    )
    page = repro_page(GRID_META.format(details=details))
    record = measure_page_text(
        tmp_path, site, browser, page, width=390, design=REPRO_SCALE
    )
    assert found(record, "uneven-gap") == []


def test_uneven_rows_under_a_short_cell_are_still_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    details = "".join(
        DETAIL.format(top=top, text=text)
        for top, text in ((0, "Detail four"), (4, "Detail five"), (12, "Detail six"))
    )
    page = repro_page(GRID_META.format(details=details))
    items = found(
        measure_page_text(tmp_path, site, browser, page, width=390, design=REPRO_SCALE),
        "uneven-gap",
    )
    assert [item["gaps"] for item in items] == [[0, 4, 12]]


PADDED_GRID_META = GRID_META.replace("column-gap:12px", "gap:4px 12px").replace(
    "display:block;", "display:block;padding:11px 0;margin:-11px 0;"
)


@pytest.mark.parametrize(
    ("tops", "gaps"), [((0, 0, 0), []), ((0, 4, 12), [[4, 8, 16]])]
)
def test_a_title_with_a_tap_area_pulled_in_by_negative_margins_ends_its_row_at_its_margin_box(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    tops: tuple[int, int, int],
    gaps: list[list[int]],
) -> None:
    details = "".join(
        DETAIL.format(top=top, text=text)
        for top, text in zip(tops, ("Detail one", "Detail two", "Detail three"))
    )
    page = repro_page(PADDED_GRID_META.format(details=details))
    items = found(
        measure_page_text(tmp_path, site, browser, page, width=390, design=REPRO_SCALE),
        "uneven-gap",
    )
    assert [item["gaps"] for item in items] == gaps


def test_a_tall_cell_spanning_rows_beside_a_column_of_equal_cells_starts_no_uneven_gap(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    cells = "".join(
        f"<p style='grid-column:2'>{word} cell</p>"
        for word in ("First", "Second", "Third")
    )
    body = f'<main style="padding:16px"><div style="display:grid;grid-template-columns:1fr 1fr;gap:12px"><div style="grid-row:1/span 3;height:300px;background:#eee">Tall</div>{cells}</div></main>'
    record = measure_page_text(
        tmp_path, site, browser, repro_page(body), width=390, design=REPRO_SCALE
    )
    assert found(record, "uneven-gap") == []


FIGURES = '<main style="padding:16px"><dl style="display:grid;grid-template-columns:repeat(3,1fr);margin:0">{cells}</dl></main>'
FIGURE = '<div style="padding:0 24px;{style}"><dt>{label}</dt><dd style="margin:2px 0 0;font-size:26px">{value}</dd></div>'


def figures(
    tmp_path: Path, site: str, browser: ModuleType, cells: str
) -> list[tuple[object, ...]]:
    page = repro_page(FIGURES.format(cells=cells))
    record = measure_page_text(tmp_path, site, browser, page, design=REPRO_SCALE)
    return [
        (item["what"], item.get("side"), item["values"])
        for item in found(record, "part-drift")
    ]


def test_a_first_column_without_its_left_inset_is_not_drift(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    rule = "border-right:1px solid #ddd;"
    cells = "".join(
        FIGURE.format(style=style, label=label, value=value)
        for style, label, value in (
            (rule + "padding-left:0", "Goal", "40"),
            (rule, "Done", "14"),
            ("", "Left", "26"),
        )
    )
    assert figures(tmp_path, site, browser, cells) == []


def test_one_padded_cell_off_the_other_padded_cells_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    styles = ("padding-left:0", "", "", "padding-left:0", "padding-left:32px", "")
    cells = "".join(
        FIGURE.format(style=style, label=f"Item {n}", value=n)
        for n, style in enumerate(styles, 1)
    )
    assert figures(tmp_path, site, browser, cells) == [
        ("padding", "left", [24, 24, 32, 24])
    ]


CARD_ROW = '<main style="padding:16px"><div style="display:grid;grid-template-columns:repeat(3,1fr);gap:16px">{cards}</div></main>'
ROW_CARD = '<article style="border:1px solid #ccc;border-radius:12px;padding:{pad}"><h2>{title}</h2><p>Text</p></article>'


def card_row(*pads: str) -> str:
    cards = "".join(
        ROW_CARD.format(pad=pad, title=title)
        for pad, title in zip(pads, ("One", "Two", "Three"), strict=True)
    )
    return CARD_ROW.format(cards=cards)


def drifts(
    tmp_path: Path, site: str, browser: ModuleType, body: str
) -> list[tuple[object, ...]]:
    record = measure_page_text(
        tmp_path, site, browser, repro_page(body), design=REPRO_SCALE
    )
    return [
        (item["what"], item.get("side"), item["values"])
        for item in found(record, "part-drift")
    ]


def test_one_card_in_a_row_with_less_top_padding_is_still_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = card_row("24px 16px 16px", "24px 16px 16px", "16px")
    assert drifts(tmp_path, site, browser, body) == [("padding", "top", [24, 24, 16])]


TALLY = (
    '<main style="padding:16px"><div style="width:280px;padding:16px 20px;border:1px solid #ccc">'
    '<div><h3 style="margin:0;font-size:15px">Visits this week</h3></div>'
    '<div style="margin-top:4px"><p style="font-size:26px">1 of 10</p></div>'
    '<div role=progressbar aria-valuenow=10 aria-label=Visits style="margin-top:12px;height:10px;background:#eee"><div style="width:10%;height:10px;background:#333"></div></div>'
    '<p style="margin-top:8px;font-size:13px">One done</p></div></main>'
)
TOOLBAR = (
    '<main style="padding:16px"><div style="display:flex;justify-content:space-between;height:44px"><p>Count line</p><button>Add</button></div>'
    '<div style="margin-top:16px;padding:12px 16px;border:1px solid #ccc;border-radius:16px;background:#f4f4f4">Notice text</div>'
    '<div role=tablist style="display:flex;gap:24px;margin-top:20px;height:44px"><button role=tab>Today</button><button role=tab>Later</button></div>'
    '<div style="display:grid;margin-top:20px;height:200px"><p>Content</p></div></main>'
)


def gaps_of(tmp_path: Path, site: str, browser: ModuleType, body: str) -> list[object]:
    record = measure_page_text(
        tmp_path, site, browser, repro_page(body), width=1280, design=REPRO_SCALE
    )
    return [item["gaps"] for item in found(record, "uneven-gap")]


def test_a_bar_or_a_card_among_plain_blocks_starts_no_uneven_gap(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    assert gaps_of(tmp_path, site, browser, TALLY + TOOLBAR) == []


def test_three_plain_blocks_with_uneven_gaps_are_still_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    blocks = "".join(
        f'<div style="margin-top:{top}px">Block {n}</div>'
        for n, top in ((1, 0), (2, 16), (3, 24))
    )
    assert gaps_of(
        tmp_path, site, browser, f'<main style="padding:16px">{blocks}</main>'
    ) == [[16, 24]]


def test_three_cards_in_one_row_with_unequal_side_padding_are_still_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = card_row("16px", "16px 24px", "16px")
    assert drifts(tmp_path, site, browser, body) == [("padding", "right", [16, 24, 16])]


TWO_CARDS = '<main style="padding:16px"><div style="display:grid;grid-template-columns:repeat(2,1fr);gap:16px">{cards}</div></main>'


@pytest.mark.parametrize(
    ("body", "drift"),
    [
        (
            TWO_CARDS.format(
                cards=ROW_CARD.format(pad="16px", title="One")
                + ROW_CARD.format(pad="16px 24px", title="Two")
            ),
            ("padding", "right", [16, 24]),
        ),
        (
            card_row("16px 16px 16px 32px", "16px", "16px"),
            ("padding", "left", [32, 16, 16]),
        ),
        (card_row("16px", "16px 0", "16px"), ("padding", "right", [16, 0, 16])),
    ],
)
def test_padded_row_edge_cards_and_a_bare_middle_card_are_still_compared(
    body: str,
    drift: tuple[object, ...],
    tmp_path: Path,
    site: str,
    browser: ModuleType,
) -> None:
    assert drifts(tmp_path, site, browser, body) == [drift]


BLOCKS = '<main style="padding:16px">{a}{b}</main>'
TOOLBAR_ROW = '<div style="display:flex;justify-content:space-between;gap:{gap}px"><div>Count line</div><div>Action</div></div>'
PANELS = '<div style="display:grid;grid-template-columns:2fr 1fr;gap:20px;margin-top:20px"><div style="background:#eee;height:120px">Panel one</div><div style="background:#eee;height:120px">Panel two</div></div>'


@pytest.mark.parametrize(
    ("second", "drift"),
    [(PANELS, []), (TOOLBAR_ROW.format(gap=20), [("gap", None, [24, 20])])],
)
def test_a_toolbar_and_a_panel_grid_are_not_one_part_while_two_toolbars_are(
    second: str,
    drift: list[tuple[object, ...]],
    tmp_path: Path,
    site: str,
    browser: ModuleType,
) -> None:
    body = BLOCKS.format(a=TOOLBAR_ROW.format(gap=24), b=second)
    assert drifts(tmp_path, site, browser, body) == drift
