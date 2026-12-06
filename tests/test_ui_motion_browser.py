"""Motion rules of `browser measure`, and the share of empty space on the first screen."""

from pathlib import Path
from types import ModuleType
from typing import cast

from measure_pages import found, measure_html


def motion(
    tmp_path: Path, site: str, browser: ModuleType, body: str, css: str
) -> list[dict[str, object]]:
    return found(measure_html(tmp_path, site, browser, body, css), "motion-limits")


def test_a_width_transition_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "<div class=panel>Panel</div>"
    css = ".panel{width:200px;background:#eee;transition:width .2s ease-out}"
    items = motion(tmp_path, site, browser, body, css)
    assert [(item["at"], item["why"]) for item in items] == [("Panel", "width")]


def test_an_accordion_height_transition_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = (
        "<details open><summary>More</summary><div class=body>Details</div></details>"
        "<button aria-expanded=true aria-controls=p1>Less</button>"
        "<div id=p1 class=body>Panel body</div>"
    )
    css = ".body{transition:height .3s ease-out}"
    assert motion(tmp_path, site, browser, body, css) == []


def test_a_progress_bar_width_transition_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "<div role=progressbar aria-valuenow=40 aria-label=Upload class=bar></div>"
    css = ".bar{width:200px;height:8px;background:#ccc;transition:width .3s linear}"
    assert motion(tmp_path, site, browser, body, css) == []


SPIN = (
    "@keyframes spin{to{transform:rotate(1turn)}}"
    ".spin{display:inline-block;width:16px;height:16px;animation:spin 1s linear infinite}"
    ".track{width:200px;height:8px;background:#ccc}.fill{height:8px;width:40%;background:#36c;transition:width .3s linear}"
)


def test_a_spinner_inside_a_status_or_busy_wrapper_and_a_fill_inside_a_progressbar_pass(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = (
        "<div role=status><i class=spin aria-hidden=true>A</i><span>Loading</span></div>"
        "<div aria-busy=true><i class=spin aria-hidden=true>B</i><span>Saving</span></div>"
        "<div role=progressbar aria-valuenow=40 aria-label=Upload class=track><div class=fill></div></div>"
    )
    assert motion(tmp_path, site, browser, body, SPIN) == []


def test_a_spinner_outside_a_wrapper_and_a_fill_beside_a_progressbar_are_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = (
        "<div><i class=spin aria-hidden=true>A</i><span>Alone</span></div>"
        "<div aria-busy=false><i class=spin aria-hidden=true>B</i><span>Done</span></div>"
        "<div role=progressbar aria-valuenow=40 aria-label=Upload class=track></div>"
        "<div class=track><div class=fill>Beside</div></div>"
    )
    items = motion(tmp_path, site, browser, body, SPIN)
    assert sorted((item["at"], item["why"]) for item in items) == [
        ("A", "endless"),
        ("B", "endless"),
        ("Beside", "width"),
    ]


def test_a_transition_over_500ms_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "<div class=fade>Slow fade</div>"
    css = ".fade{transition:opacity 600ms ease-out}"
    items = motion(tmp_path, site, browser, body, css)
    assert [(item["at"], item["why"]) for item in items] == [("Slow fade", "duration")]


def test_ease_in_on_a_dialog_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "<div role=dialog aria-label=Confirm class=sheet>Sure?</div>"
    css = ".sheet{position:fixed;right:0;bottom:0;background:#fff;border:1px solid #ccc;transition:transform 200ms ease-in}"
    items = motion(tmp_path, site, browser, body, css)
    assert [item["why"] for item in items] == ["ease-in"]


def test_ease_in_out_on_a_dialog_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "<div role=dialog aria-label=Confirm class=sheet>Sure?</div>"
    css = ".sheet{position:fixed;right:0;bottom:0;background:#fff;border:1px solid #ccc;transition:transform 200ms ease-in-out}"
    assert motion(tmp_path, site, browser, body, css) == []


def test_a_short_opacity_fade_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "<div class=fade>Quick fade</div>"
    assert (
        motion(tmp_path, site, browser, body, ".fade{transition:opacity 200ms ease}")
        == []
    )


def empty_share(record: dict[str, object]) -> float:
    return cast(float, cast(dict[str, object], record["measured"])["empty_share"])


def test_the_empty_share_of_a_sparse_page_is_recorded(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "<h1 style='margin:0'>Dashboard</h1>"
    record = measure_html(tmp_path, site, browser, body, "main{min-height:800px}")
    assert empty_share(record) >= 0.75


def test_a_full_list_records_a_low_share(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    rows = "".join(f"<li>Row {n}</li>" for n in range(30))
    body = f"<ul style='list-style:none;margin:0;padding:0'>{rows}</ul>"
    record = measure_html(tmp_path, site, browser, body, "li{padding:6px 0}")
    assert empty_share(record) < 0.5
