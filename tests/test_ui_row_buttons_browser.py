"""Row buttons in `browser measure`: a wide unpainted button is judged by its text when nothing sits in front of it, and by its icon otherwise."""

from pathlib import Path
from types import ModuleType

import pytest
from measure_pages import repro_near

FILTER = '<main><aside style="margin-left:322px;width:320px"><select style="display:block;width:200px;height:40px;padding:0 12px;border:1px solid #888;background:#fff;font:inherit"><option>All</option></select>{rows}</aside></main>'
ROW = '<button style="display:block;width:100%;padding:8px {pad}px;border:1px solid transparent;background:none;font:inherit;text-align:left">{inner}</button>'
TILE = '<div style="display:flex;gap:8px;align-items:center"><span style="width:22px;height:22px;background:#2a6"></span><span>{text}</span></div>'
INITIALS = '<div style="display:flex;gap:8px;align-items:center"><span style="display:grid;place-items:center;width:32px;height:32px;border-radius:8px;background:#2a6">A</span><span>Row one</span></div>'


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
        (
            ROW.replace("transparent", "#ccc").format(
                pad=12, inner="<span>Row one</span>"
            )
            * 2,
            [],
        ),
        (ROW.format(pad=12, inner=TILE.format(text="Row one")) * 2, []),
        (
            ROW.format(
                pad=0,
                inner=TILE.format(text="Row one").replace(
                    "center", "center;padding-left:12px", 1
                ),
            )
            * 2,
            [],
        ),
        (
            ROW.format(
                pad=0,
                inner='<div style="display:flex;gap:8px;align-items:center;padding-left:12px"><span style="display:grid;place-items:center;width:32px;height:32px;border-radius:8px;background:#2a6">A</span><span>Row one</span></div>',
            )
            * 2,
            [],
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
        "visible-border-row",
        "tile-led-row",
        "tile-in-a-padded-wrapper",
        "initials-tile-in-a-padded-wrapper",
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
    rows = (
        '<label style="display:block">Status</label>'
        + ROW.format(pad=12, inner="<span>Row one</span>") * 2
    )
    assert (
        repro_near(tmp_path, site, browser, FILTER.format(rows=rows), width=1280) == []
    )


@pytest.mark.parametrize("width", [1280, 768, 390])
def test_a_label_at_the_select_edge_above_rows_with_a_painted_square_on_the_second_line_is_no_finding(
    width: int, tmp_path: Path, site: str, browser: ModuleType
) -> None:
    rows = (
        '<label style="display:block">Status</label>'
        + ROW.format(pad=12, inner="<div>Row one</div>" + TILE.format(text="Meta")) * 2
    )
    assert (
        repro_near(tmp_path, site, browser, FILTER.format(rows=rows), width=width) == []
    )


@pytest.mark.parametrize("width", [1280, 768, 390])
def test_rows_led_by_an_initials_tile_are_not_paired_with_the_select_edge(
    width: int, tmp_path: Path, site: str, browser: ModuleType
) -> None:
    rows = ROW.format(pad=12, inner=INITIALS) * 2
    assert (
        repro_near(tmp_path, site, browser, FILTER.format(rows=rows), width=width) == []
    )


@pytest.mark.parametrize("width", [1280, 768, 390])
def test_initials_tiles_that_do_not_line_up_with_a_neighbouring_list_still_give_a_finding(
    width: int, tmp_path: Path, site: str, browser: ModuleType
) -> None:
    rows = (
        ROW.format(pad=12, inner=INITIALS) * 2 + ROW.format(pad=19, inner=INITIALS) * 2
    )
    edges = repro_near(tmp_path, site, browser, FILTER.format(rows=rows), width=width)
    assert [335, 342] in edges
    assert not any(322 in pair for pair in edges)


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
