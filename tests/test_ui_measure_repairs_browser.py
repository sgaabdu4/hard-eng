"""Two measure rules that reported faults a person cannot see: a framed sibling read by its text, and a stretched link read without its overlay."""

from pathlib import Path
from types import ModuleType

from measure_pages import found, measure_html

TOOLBAR = (
    ".bar{display:flex;flex-wrap:wrap;gap:8px}"
    ".switch{display:flex;width:100%;margin:0;padding:0;border:1px solid #888;border-radius:8px}"
    ".switch button{flex:1;min-height:44px;background:transparent;border:0}"
    ".out{min-height:44px;background:#fff;color:#1d1d1f;{frame}}"
)
BAR = "<div class=bar><fieldset class=switch><button>Open</button><button>Closed</button></fieldset><button class=out>Export list</button></div>"


def bar_edges(
    tmp_path: Path, site: str, browser: ModuleType, frame: str
) -> list[dict[str, object]]:
    css = TOOLBAR.replace("{frame}", frame)
    record = measure_html(tmp_path, site, browser, BAR, css, width=390)
    return found(record, "shared-edge")


def test_a_framed_sibling_is_read_by_its_frame_not_its_text(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    assert (
        bar_edges(tmp_path, site, browser, "border:1px solid #888;padding:0 20px") == []
    )


def test_an_unframed_sibling_is_still_read_by_its_text(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    items = bar_edges(
        tmp_path, site, browser, "border:0;padding:0 20px;background:transparent"
    )
    assert [item["edges"] for item in items] == [[0, 20]]


ROW = (
    ".row{position:relative;height:120px;padding:8px 0;border-bottom:1px solid #ddd}"
    ".row a{display:inline-block;line-height:23px;color:#0b57d0}{overlay}"
)
ROW_BODY = "<ul style='list-style:none;margin:0;padding:0'><li class=row><a href='#open'>Quarterly report</a><div>Updated today by the finance team</div></li></ul>"


def taps(
    tmp_path: Path, site: str, browser: ModuleType, overlay: str
) -> list[dict[str, object]]:
    css = ROW.replace("{overlay}", overlay)
    return found(
        measure_html(tmp_path, site, browser, ROW_BODY, css, width=390), "tap-size"
    )


def test_a_stretched_link_overlay_counts_as_the_tap_area(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    overlay = ".row a::after{content:'';position:absolute;inset:0}"
    assert taps(tmp_path, site, browser, overlay) == []


def test_a_short_link_without_an_overlay_is_still_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    items = taps(tmp_path, site, browser, "")
    assert [item["h"] for item in items] == [23]


def test_an_overlay_that_ignores_the_pointer_does_not_count(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    overlay = ".row a::after{content:'';position:absolute;inset:0;pointer-events:none}"
    assert len(taps(tmp_path, site, browser, overlay)) == 1
