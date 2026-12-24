"""HE-UI slow link in a capture: content that moves when a picture or a web font arrives late is a finding."""

from base64 import b64decode
from collections.abc import Callable, Generator
from contextlib import contextmanager
from pathlib import Path
from time import monotonic
from types import ModuleType

import pytest
from test_ui_loading_browser import HEADER, capture_findings, write_site
from ui_capture import shared_session
from ui_regress import compare_findings

PICTURE = (
    '<svg xmlns="http://www.w3.org/2000/svg" width="800" height="1200">'
    '<rect width="800" height="1200" fill="#565"/></svg>'
)
WIDE_LETTERS = (
    "d09GRgABAAAAAAJMAAoAAAAAAzQAAQAAAAAAAAAAAAAAAAAAAAAAAAAAAABPUy8yAAABZAAAAC4AAABgRQBJ6mNtYX"
    "AAAAGcAAAALgAAAPIAXwG+Z2x5ZgAAAdQAAAAfAAAAME0WdCBoZWFkAAAA9AAAADYAAAA2M5Yw/mhoZWEAAAEsAAAA"
    "IAAAACQI/gj+aG10eAAAAZQAAAAGAAAABgfQAABsb2NhAAABzAAAAAYAAAAGABgADG1heHAAAAFMAAAAFgAAACAABA"
    "AGbmFtZQAAAfQAAABKAAAAV0c9cG5wb3N0AAACQAAAAAwAAAAgAAMAAAABAAAAAQAAaSvEbF8PPPUAAwPoAAAAAOdR"
    "9rEAAAAA51H2sQAAAAAF3AK8AAAAAwACAAAAAAAAeJxjYGRgYFb4b8HAwH6BgYHxC+sdBqAICmAEAGKrBAt4nGNgZG"
    "BgYGJgYQDRIBYaAAABEgALAAB4nGNgZr/AOIGBlYGFgTBgRObYAwGQUmCoY1b4b8HAwKzAcAJNvQIDAwDxtwV1AAAH"
    "0AAAAAAAAHicY2BgYGJgYGAGYhEgyQimWRjuAWkWIATx6/7/B5IKYJIRKAYihzAEAMKYBhsAAAAAAAwAGAAAeJxjYG"
    "QAAtY7THsYmBkYDAUVBUHsvy4MOMQBxdQJ7wB4nC3IMQrAIBBE0b8qJCFgk7vkIDbWgosIVoL3zwYcGHgzQOBF+CNm"
    "th2HLY+Ey56Te9sReXKvmrStUSaZTkVJ1sZiUJgfznAJXgAAeJxjYGbACwAAfQAE"
)
WORDS = "Seeds and soil for the plot by the south wall. " * 12
AFTER = "<ul style='height:360px;background:#eee'><li>Tomatoes</li><li>Kale</li></ul>"
MOVING = (
    "<p id=frost>Late frost</p><script>setInterval(() => {"
    "frost.style.marginTop = frost.style.marginTop ? '' : '300px'; }, 90);</script>"
)


def picture(attributes: str) -> str:
    return f"<img src='/bed.svg' alt='The bed' {attributes}>{AFTER}"


def lettered(display: str, source: str = "url(/wide.woff)") -> str:
    face = f"@font-face{{font-family:Wide;src:{source};font-display:{display}}}"
    return f"<style>{face}</style><p style='font-family:Wide,sans-serif'>{WORDS}</p>{AFTER}"


BARE = picture("style='width:100%;height:auto'")
ICONS = "".join(
    f"<div><img src='/bed.svg?{n}' alt='' style='{{0}}'> Row {n}</div>"
    for n in range(12)
)
LOGO = (
    "<div style='display:flex;flex-wrap:wrap'><a href='/'>"
    "<img src='/logo.svg' alt='Home' style='width:100%;height:300px;object-fit:contain'>"
    f"</a><nav style='width:200px;height:200px'>Plots, seeds, tools</nav></div>{AFTER}"
)
SOURCED = (
    "<picture><source srcset='/bed.svg?wide' width=800 height=1200>"
    f"<img src='/bed.svg' alt='The bed' style='width:100%;height:auto'></picture>{AFTER}"
)
PADDED = "".join(
    f"<img src='/row.svg?{n}' alt='Bed {n}' width=800 height=200 style='display:block;"
    "width:100%;height:auto;padding:24px;box-sizing:border-box'>"
    for n in range(4)
)
STRICT = (
    "<meta http-equiv=Content-Security-Policy content=\"style-src 'self' 'nonce-a'\">"
)


MARKUP = (
    "document.body.innerHTML + [...document.styleSheets]"
    ".flatMap((sheet) => [...sheet.cssRules].map((rule) => rule.cssText)).join()"
)


def write_page(tmp_path: Path, body: str) -> None:
    (tmp_path / "pages/bed.svg").write_text(PICTURE)
    for name, wide, high in (("logo", "120", "300"), ("row", "800", "200")):
        other = PICTURE.replace("800", wide).replace("1200", high)
        (tmp_path / f"pages/{name}.svg").write_text(other)
    (tmp_path / "pages/wide.woff").write_bytes(b64decode(WIDE_LETTERS))
    write_site(tmp_path, f"{HEADER}<main><h1>Plots</h1>{body}</main>", "")


@contextmanager
def opened(
    tmp_path: Path, site: str, browser: ModuleType
) -> Generator[tuple[Callable[..., str], Callable[[], list[dict[str, object]]]]]:
    from ui_late import late_findings

    with shared_session(browser) as session:
        tool, folder = browser.ensure_tool(), browser.output_folder(tmp_path)

        def run(*command: str) -> str:
            return browser.require(browser.run_tool(tool, folder, session, *command))

        run("set", "viewport", "390", "900")
        run("open", f"{site}/plots.html")
        run("eval", "document.fonts.ready.then(() => '')")
        yield run, lambda: late_findings(tool, folder, session)
        run("close")


@pytest.mark.parametrize(
    ("body", "expected"),
    [
        (BARE, ["late-image"]),
        (picture("width=800 height=1200 style='width:100%;height:auto'"), []),
        (picture("style='width:100%;aspect-ratio:2/3'"), []),
        (picture("style='width:100%;height:300px'"), []),
        (ICONS.format("height:40px"), []),
        (ICONS.format("height:100%"), ["late-image"]),
        (LOGO, []),
        (SOURCED, []),
        (f"{PADDED}{AFTER}", []),
        (picture("width=0 height=0 style='width:100%;height:auto'"), ["late-image"]),
        (f"<div style='height:1400px'></div>{BARE}", []),
        (lettered("swap"), ["late-font"]),
        (lettered("optional"), []),
        (f"{MOVING}{BARE}", []),
        (AFTER, []),
    ],
    ids=[
        "picture-with-no-space",
        "picture-with-width-and-height",
        "picture-with-a-ratio",
        "picture-with-a-fixed-height",
        "icons-with-only-a-height",
        "icons-with-a-height-of-no-row",
        "logo-with-a-height-in-a-box-that-fits-it",
        "picture-whose-source-has-width-and-height",
        "pictures-with-padding",
        "picture-with-a-width-and-height-of-0",
        "picture-below-the-first-screen",
        "font-that-swaps",
        "font-that-is-optional",
        "page-that-moves-by-itself",
        "no-picture-and-no-font",
    ],
)
def test_content_that_moves_when_a_picture_or_a_font_comes_late_is_a_finding(
    tmp_path: Path, site: str, browser: ModuleType, body: str, expected: list[str]
) -> None:
    write_page(tmp_path, body)
    with opened(tmp_path, site, browser) as (run, found):
        before = run("eval", MARKUP)
        assert [item["rule"] for item in found()] == expected
        if body != f"{MOVING}{BARE}":
            assert run("eval", MARKUP) == before


TALL = "width:100%;height:100%;object-fit:cover"


@pytest.mark.parametrize(
    ("body", "expected"),
    [
        (
            "<div style='display:grid;grid-template-columns:1fr 1fr'>"
            f"<img src='/row.svg' alt='The bed' style='{TALL}'>"
            f"<div style='height:450px'>{WORDS}</div></div>{AFTER}",
            [],
        ),
        (
            "<div style='display:grid'>"
            f"<img src='/bed.svg' alt='The bed' style='{TALL}'></div>{AFTER}",
            ["late-image"],
        ),
    ],
    ids=["beside-taller-text", "alone-in-its-row"],
)
def test_a_wide_picture_that_fills_a_grid_row_is_judged_by_the_real_move(
    tmp_path: Path, site: str, browser: ModuleType, body: str, expected: list[str]
) -> None:
    write_page(tmp_path, body)
    with opened(tmp_path, site, browser) as (run, found):
        run("set", "viewport", "1280", "900")
        assert [item["rule"] for item in found()] == expected


def test_a_capture_reports_a_late_picture_with_its_move_and_the_part_that_moved(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    write_page(tmp_path, BARE)
    for items in capture_findings(tmp_path, site, browser).values():
        (item,) = [item for item in items if item["rule"] == "late-image"]
        assert float(str(item["cls"])) > 0.1
        assert (item["at"], item["moved"]) == ("page", "ul 1")


@pytest.mark.parametrize("rule", ["late-image", "late-font"])
def test_an_old_late_arrival_is_not_new_to_the_comparison(rule: str) -> None:
    old = {"rule": rule, "at": "page", "cls": 0.31, "moved": "ul 1"}
    head = {"findings": [{**old, "cls": 0.28}]}
    assert compare_findings(head, {"findings": [old]})[0] == []
    assert compare_findings(head, {"findings": []})[0] == head["findings"]


def test_a_late_picture_is_found_when_the_page_forbids_style_attributes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    write_page(tmp_path, BARE)
    page = tmp_path / "pages/plots.html"
    page.write_text(page.read_text().replace("<title>", f"{STRICT}<title>", 1))
    with opened(tmp_path, site, browser) as (run, found):
        run(
            "eval",
            "document.querySelector('img').style.cssText = 'width:100%;height:auto';"
            "document.querySelector('ul').style.cssText = 'height:360px'",
        )
        assert [item["rule"] for item in found()] == ["late-image"]


def test_a_style_that_the_page_forbids_stays_off_after_the_check(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    write_page(
        tmp_path, picture("width=200 height=150 style='width:50px;height:700px'")
    )
    page = tmp_path / "pages/plots.html"
    page.write_text(page.read_text().replace("<title>", f"{STRICT}<title>", 1))
    size = "document.querySelector('img').getBoundingClientRect().height"
    with opened(tmp_path, site, browser) as (run, found):
        before = run("eval", size)
        found()
        assert run("eval", size) == before


def test_a_page_that_moves_on_during_the_check_gives_no_finding(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    write_page(tmp_path, BARE)
    with opened(tmp_path, site, browser) as (run, found):
        run(
            "eval",
            "document.querySelector('img').onload = () => location.assign('/plots.html?next')",
        )
        assert found() == []


def test_a_font_that_never_comes_back_ends_the_check_in_time(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    write_page(tmp_path, BARE + lettered("swap"))
    with opened(tmp_path, site, browser) as (run, found):
        run(
            "eval",
            "Object.defineProperty(document.fonts, 'ready', {value: new Promise(() => {})})",
        )
        run("eval", "HTMLImageElement.prototype.decode = () => new Promise(() => {})")
        started = monotonic()
        assert found() == []
        assert monotonic() - started < 20
