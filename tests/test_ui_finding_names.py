"""A measure finding names each element it compares, the values and the limit, so no one reads the Hard Eng source to learn why a rule fired."""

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
) -> int:
    seen: list[str] = []

    def record(_site: object, _format: str, *args: object) -> None:
        seen.append(str(args[0]))

    monkeypatch.setattr(Site, "log_message", record)
    measure_html(tmp_path, site, browser, COUNT_NAME_READS + body)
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
