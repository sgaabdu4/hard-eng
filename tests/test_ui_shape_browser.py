"""Shape rules of `browser measure`: radii against the DESIGN.md scale, against their parent corner and against each other."""

import re
from pathlib import Path
from types import ModuleType
from typing import cast

from measure_pages import (
    REPRO_SCALE,
    found,
    measure_html,
    measure_page_text,
    repro_page,
)

CARD = ".card{border:1px solid #ccc;border-radius:16px;padding:6px;background:#fff;margin-bottom:12px}"
TILE = ".tile{display:block;width:48px;height:48px;background:#c9d6ea}"


def tile_page(
    tmp_path: Path, site: str, browser: ModuleType, radius: str, padding: str
) -> dict[str, object]:
    css = f"{CARD}.card{{padding:{padding}}}{TILE}.tile{{border-radius:{radius}}}"
    body = "<div class=card><span class=tile aria-hidden=true></span></div>"
    return measure_html(tmp_path, site, browser, body, css)


def test_a_decorative_tile_has_a_shape_row(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    record = tile_page(tmp_path, site, browser, "14px", "6px")
    shapes = cast(dict[str, list[dict[str, object]]], record["measured"])["shapes"]
    assert any(
        row["corners"] == [14, 14, 14, 14] and row["at"] == "span" for row in shapes
    )


def test_an_off_scale_radius_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "<div class=box>Ten pixel corners</div>"
    css = ".box{border:1px solid #ccc;border-radius:10px;padding:8px;width:240px}"
    items = found(measure_html(tmp_path, site, browser, body, css), "off-scale-radius")
    assert [(item["at"], item["px"]) for item in items] == [("Ten pixel corners", 10)]


def test_a_rem_radius_and_a_pill_pass(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = (
        "<div class='box a'>Half a rem</div><div class='box b'>Seven and a half</div>"
        "<div class='box c'>Pill</div>"
    )
    css = (
        ".box{border:1px solid #ccc;padding:8px;width:240px;margin-bottom:8px}"
        ".a{border-radius:0.5rem}.b{border-radius:7.5px}.c{border-radius:9999px}"
    )
    record = measure_html(tmp_path, site, browser, body, css)
    assert found(record, "off-scale-radius") == []


def test_the_885_tile_is_found(tmp_path: Path, site: str, browser: ModuleType) -> None:
    items = found(tile_page(tmp_path, site, browser, "14px", "6px"), "nested-radius")
    assert [(item["px"], item["outer"], item["inset"]) for item in items] == [
        (14, 16, 7)
    ]


def test_a_concentric_tile_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    record = tile_page(tmp_path, site, browser, "8px", "6px")
    assert found(record, "nested-radius") == []


def test_a_tile_outside_the_corner_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    record = tile_page(tmp_path, site, browser, "14px", "20px")
    assert found(record, "nested-radius") == []


ROW = ".row{display:flex;gap:8px;align-items:center;border:1px solid #ccc;padding:12px;margin-bottom:8px;background:#fff}.tile{width:40px;height:40px;background:#c9d6ea}.chip{background:#e8eef7;padding:0 4px}.pill{background:#0b57d0;color:#fff;border:0;min-height:44px;padding:0 16px;border-radius:9999px}"


def rows(radii: tuple[str, str, str, str]) -> tuple[str, str]:
    card, tile, chip, mark = radii
    css = f"{ROW}.row{{border-radius:{card}}}.tile{{border-radius:{tile}}}.chip{{border-radius:{chip}}}.mark{{background:#dbe6f6;border-radius:{mark};padding:2px 6px}}"
    row = "<li class=row><span class=tile aria-hidden=true></span><span class=chip>Open</span><span class=mark>Picked</span><button class=pill>Assign</button></li>"
    return f"<ul style='list-style:none;margin:0;padding:0'>{row}{row}</ul>", css


def test_a_row_with_four_radii_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body, css = rows(("16px", "14px", "6px", "10px"))
    items = found(measure_html(tmp_path, site, browser, body, css), "radius-mix")
    assert len(items) == 1
    assert items[0]["radii"] == [6, 10, 14, 16]


def test_three_radii_with_a_pill_and_an_avatar_pass(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body, css = rows(("12px", "50%", "4px", "8px"))
    assert found(measure_html(tmp_path, site, browser, body, css), "radius-mix") == []


def test_a_tile_inset_by_half_the_outer_radius_does_not_nest(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    assert (
        found(tile_page(tmp_path, site, browser, "10px", "7px"), "nested-radius") == []
    )


def test_a_field_deep_inside_a_large_card_corner_does_not_nest(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = (
        '<main style="padding:16px"><div style="background:#f4f4f4;border-radius:22px;padding:20px">'
        '<label style="display:block">Field</label><select style="display:block;width:100%;height:48px;border-radius:14px;border:1px solid #888;background:#fff;font:inherit"><option>All</option></select>'
        "</div></main>"
    )
    page = repro_page(body)
    record = measure_page_text(
        tmp_path, site, browser, page, width=390, design=REPRO_SCALE
    )
    assert found(record, "nested-radius") == []


def test_every_rule_the_measure_can_report_is_in_its_rule_table() -> None:
    from ui_axe import AXE_NAMES, axe_findings
    from ui_measure import FINDING_RULES, measure_script

    page = set(re.findall(r'rule: "([a-z-]+)"', measure_script((), {})))
    unnamed = (
        '{"data": {"violations": [{"id": "new-check", "nodes": [{"target": ["p"]}]}]}}'
    )
    axe = {str(item["rule"]) for item in axe_findings(unnamed)} | set(
        AXE_NAMES.values()
    )
    assert len(page) > 30
    assert (page | axe) - set(FINDING_RULES) == set()
