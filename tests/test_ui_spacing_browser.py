"""Spacing rules of `browser measure`: gaps and padding against the DESIGN.md scale, equal gaps between equal siblings, and repeated parts that drift."""

from pathlib import Path
from types import ModuleType

from measure_pages import found, measure_html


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
