"""Shift rules of `browser measure`: a pressed control that moves, and a content-visibility element with no size."""

from pathlib import Path
from types import ModuleType

from measure_pages import found, measure_html

FOLD = (
    "<header><div id=banner class=banner>Banner</div><button id=fold>Fold header</button></header>"
    "<p>Page text</p><script>fold.onclick = () => { banner.hidden = true; };</script>"
)
ACCORDION = (
    "<button id=more>Show more</button><div id=extra class=banner hidden>Extra text</div>"
    "<p>Page text</p><script>more.onclick = () => { extra.hidden = false; };</script>"
)
FIXED = (
    "<div id=note class=banner hidden>Note</div><article><p>Article text</p>"
    "<button id=fab style=position:fixed;bottom:20px;right:20px>Add note</button></article>"
    "<script>fab.onclick = () => { note.hidden = false; };</script>"
)
CONTAINED = (
    "<div id=note class=banner hidden>Note</div><article style=contain:layout><p>Article text</p>"
    "<button id=fab style=position:fixed;bottom:20px;right:20px>Contained note</button></article>"
    "<script>fab.onclick = () => { note.hidden = false; };</script>"
)
TRANSLATED = (
    "<div id=note class=banner hidden>Note</div><article style=translate:0><p>Article text</p>"
    "<button id=fab style=position:fixed;bottom:20px;right:20px>Translated note</button></article>"
    "<script>fab.onclick = () => { note.hidden = false; };</script>"
)
TWICE = (
    "<header><div id=banner class=banner>Banner</div><button id=fold>Fold twice</button></header>"
    "<p>Page text</p><script>fold.onclick = () => { banner.hidden = true; "
    "requestAnimationFrame(() => requestAnimationFrame(() => { banner.hidden = false; })); };</script>"
)
BANNER = ".banner{height:80px;background:#eee}article{background:#f6f6f6;height:300px}"


def test_a_pressed_control_that_moves_in_the_shift_after_the_press_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    folded = measure_html(
        tmp_path, site, browser, FOLD, BANNER, name="fold", steps=[("click", "#fold")]
    )
    assert [item["at"] for item in found(folded, "pressed-shift")] == ["Fold header"]
    twice = measure_html(
        tmp_path, site, browser, TWICE, BANNER, name="twice", steps=[("click", "#fold")]
    )
    assert [item["at"] for item in found(twice, "pressed-shift")] == ["Fold twice"]
    opened = measure_html(
        tmp_path,
        site,
        browser,
        ACCORDION,
        BANNER,
        name="accordion",
        steps=[("click", "#more")],
    )
    assert found(opened, "pressed-shift") == []
    fixed = measure_html(
        tmp_path, site, browser, FIXED, BANNER, name="fixed", steps=[("click", "#fab")]
    )
    assert found(fixed, "pressed-shift") == []
    contained = measure_html(
        tmp_path,
        site,
        browser,
        CONTAINED,
        BANNER,
        name="contained",
        steps=[("click", "#fab")],
    )
    assert [item["at"] for item in found(contained, "pressed-shift")] == [
        "Contained note"
    ]
    translated = measure_html(
        tmp_path,
        site,
        browser,
        TRANSLATED,
        BANNER,
        name="translated",
        steps=[("click", "#fab")],
    )
    assert [item["at"] for item in found(translated, "pressed-shift")] == [
        "Translated note"
    ]


def test_content_visibility_auto_with_no_intrinsic_size_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = (
        "<section class=lazy>Lazy section</section>"
        "<section class=sized>Sized section</section>"
        "<div style=height:3000px></div><section class=lazy>Far lazy section</section>"
    )
    css = ".lazy{content-visibility:auto}.sized{content-visibility:auto;contain-intrinsic-size:auto 500px}"
    record = measure_html(tmp_path, site, browser, body, css)
    assert sorted(str(item["at"]) for item in found(record, "hidden-size")) == [
        "Far lazy section",
        "Lazy section",
    ]
