"""The measure records the glyph box and baseline of each text in one row, so "same baseline" and "same row height" are measured facts."""

from pathlib import Path
from types import ModuleType
from typing import cast

from measure_pages import measure_html

BUTTON = (
    "<button style='border:0;background:none;padding:0;font:inherit;"
    "text-decoration:underline'>{}</button>"
)


def lines_of(record: dict[str, object]) -> list[dict[str, object]]:
    measured = cast(dict[str, object], record["measured"])
    return cast(list[dict[str, object]], measured.get("lines", []))


def row(body: str) -> str:
    return f"<div style='display:flex;align-items:baseline;gap:16px'>{body}</div>"


def test_a_plain_value_and_an_underlined_button_value_have_one_baseline(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    record = measure_html(
        tmp_path, site, browser, row(f"<span>Static 12</span>{BUTTON.format('Open 7')}")
    )
    by_name = {item["at"]: item for item in lines_of(record)}
    assert set(by_name) == {"Static 12", "Open 7"}
    first, second = by_name["Static 12"], by_name["Open 7"]
    assert abs(cast(float, first["base"]) - cast(float, second["base"])) <= 1
    assert first["group"] == second["group"]
    assert cast(float, first["bottom"]) > cast(float, first["top"])


def test_texts_of_different_sizes_keep_their_different_baselines(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = (
        "<div style='display:flex;align-items:flex-start;gap:16px'>"
        "<span style='font-size:32px'>Big</span><span style='font-size:12px'>Small</span></div>"
    )
    by_name = {
        item["at"]: item
        for item in lines_of(measure_html(tmp_path, site, browser, body))
    }
    gap = abs(
        cast(float, by_name["Big"]["base"]) - cast(float, by_name["Small"]["base"])
    )
    assert gap > 10


def test_a_table_row_with_a_plain_value_and_a_button_value_records_a_line(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = (
        "<table><tbody><tr><td>Static 12</td>"
        f"<td>{BUTTON.format('Open 7')}</td></tr></tbody></table>"
    )
    by_name = {
        item["at"]: item
        for item in lines_of(measure_html(tmp_path, site, browser, body))
    }
    assert set(by_name) == {"Static 12", "Open 7"}
    assert (
        abs(
            cast(float, by_name["Static 12"]["base"])
            - cast(float, by_name["Open 7"]["base"])
        )
        <= 1
    )


def test_one_grid_with_hundreds_of_cells_records_at_most_the_line_limit(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    cells = "".join(f"<span>Cell {n}</span>" for n in range(300))
    body = (
        f"<div style='display:grid;grid-template-columns:repeat(10,1fr)'>{cells}</div>"
    )
    assert len(lines_of(measure_html(tmp_path, site, browser, body))) <= 80


def test_a_lone_text_and_a_stacked_pair_record_no_line(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = (
        "<div style='display:flex'><span>Alone</span></div>"
        "<div style='display:flex;flex-direction:column'><span>Top</span><span>Under</span></div>"
    )
    assert lines_of(measure_html(tmp_path, site, browser, body)) == []
