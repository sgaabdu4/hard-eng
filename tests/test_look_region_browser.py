"""Real captures: the record says whether its picture holds each element where it was measured, and `look` uses that to leave an old item on an unchanged part."""

import json
import os
from pathlib import Path
from types import ModuleType

import pytest
from test_browser import plain_step, session
from test_look import install_agent, look_project, next_head, run_look
from test_look_ends import branch_off, not_counted
from test_look_findings_cover import answer

STYLE = "<style>body{margin:0;font:16px sans-serif}p{margin:0;padding:20px}</style>"
PATH = os.environ["PATH"]


def shot(
    root: Path,
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    name: str,
    body: str,
    scroll: int = 0,
) -> Path:
    """A measured capture of this page, named `name`."""
    (tmp_path / "pages/orders.html").write_text(
        f"<!doctype html><html lang=en><title>Orders</title>{STYLE}<body>{body}</body>"
    )
    held = session()
    plain_step(root, held, "set", "viewport", "1280", "900")
    plain_step(root, held, "open", f"{site}/orders.html")
    try:
        if scroll:
            plain_step(root, held, "eval", f"window.scrollTo(0, {scroll})")
        code = browser.browser_command(
            root, ["measure", "--session", held, "--name", name]
        )
        assert code == 0
    finally:
        plain_step(root, held, "close")
    return root / f".hard-eng/browser/{name}-1280.png"


@pytest.mark.parametrize(
    ("body", "scroll", "unmoved"),
    [
        ("<p>Alpha order</p><p>Mail bob@example.com</p><p>Beta order</p>", 0, True),
        ("<p>Alpha order</p><p style='height:1500px'>Beta order</p>", 300, False),
        (
            "<div><span>bob@example.com</span> <button>Open order</button></div>",
            0,
            False,
        ),
        ("<div><button>bob.longer.name@example.com</button></div>", 0, False),
    ],
    ids=[
        "a still page",
        "a scrolled page",
        "hidden data moves a button",
        "hidden data resizes a button",
    ],
)
def test_a_capture_says_whether_its_picture_holds_each_element_where_measured(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    body: str,
    scroll: int,
    unmoved: bool,
) -> None:
    image = shot(tmp_path, tmp_path, site, browser, "state", body, scroll)
    record = json.loads(image.with_suffix(".json").read_text())
    assert record.get("unmoved", False) is unmoved


def orders(late: str) -> str:
    return (
        "<main><h1>Orders</h1><p>Alpha order is ready</p>"
        f"<p style='margin-top:300px{late}'>Beta order is late</p></main>"
    )


def test_look_skips_an_old_item_on_the_unchanged_part_of_a_real_page(
    tmp_path: Path, site: str, browser: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    project = look_project(tmp_path, monkeypatch)
    fakes = os.environ["PATH"]
    monkeypatch.setenv("PATH", PATH)
    branch_off(project)
    shot(project, tmp_path, site, browser, "before", orders(""))
    next_head(project)
    image = shot(project, tmp_path, site, browser, "after", orders(";color:#a00000"))
    monkeypatch.setenv("PATH", fakes)
    old = "image-1.png: Alpha order is ready [judgement] looks off"
    new = "image-1.png: Beta order is late [judgement] looks off"
    install_agent(tmp_path, "claude", 1, answer(1, f"{old}; {new}"))
    record = run_look(project, "claude", [image])
    assert [(entry["item"], entry["reason"]) for entry in not_counted(record)] == [
        (old, "same on the base")
    ]


def panel(label: str) -> str:
    return (
        "<main><h1>Orders</h1><p>Alpha order is ready</p></main>"
        "<div role=dialog aria-modal=true aria-label=Filters style='position:fixed;"
        "top:0;right:0;bottom:0;width:360px;background:#fff'><h2>Filters</h2>"
        f"<p style='margin-top:200px'>{label}</p></div>"
    )


def rows(late: str) -> str:
    return (
        "<main style='padding-bottom:200px'><h1>Orders</h1><p style='margin-top:760px'>"
        "<button style='height:48px;width:200px'>Alpha order is ready</button></p>"
        "<p style='margin-top:600px"
        f"{late}'>Beta order is late</p></main>"
        "<nav style='position:fixed;left:0;right:0;bottom:0;height:120px;"
        "background:#eee'>Menu</nav>"
    )


def long_page(sentence: str) -> str:
    return (
        "<main><h1>Orders</h1><p>Alpha order is ready</p>"
        f"<p style='margin-top:1500px'>Beta order is late</p>{sentence}"
        "<p style='height:1400px'>Gamma note</p></main>"
    )


@pytest.mark.parametrize(
    ("before", "after", "said", "skipped", "covered"),
    [
        (
            panel("Show open orders"),
            panel("Show late orders"),
            ["Filters", "Show late orders", "Alpha order is ready"],
            ["Filters"],
            None,
        ),
        (rows(""), rows(";color:#a00000"), ["Alpha order is ready"], None, "Menu"),
        (
            long_page("<p>One sentence that goes away.</p>"),
            long_page(""),
            ["Orders", "Alpha order is ready", "Gamma note"],
            ["Orders", "Alpha order is ready"],
            "",
        ),
    ],
    ids=[
        "a modal panel over the page",
        "a fixed bar over an old row",
        "a sentence removed far below",
    ],
)
def test_look_judges_an_element_of_a_real_page_by_its_recorded_box(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    before: str,
    after: str,
    said: list[str],
    skipped: list[str] | None,
    covered: str | None,
) -> None:
    """The capture records no box for the page behind a modal panel, so its items count. A fixed bar that the base has too does not stop the compare, and neither does another page height."""
    project = look_project(tmp_path, monkeypatch)
    fakes = os.environ["PATH"]
    monkeypatch.setenv("PATH", PATH)
    branch_off(project)
    shot(project, tmp_path, site, browser, "before", before)
    next_head(project)
    image = shot(project, tmp_path, site, browser, "after", after)
    view = json.loads(image.with_suffix(".json").read_text())["measured"]["view"]
    covers = {row[0]: row[7] for row in view["items"]}
    assert covers.get("Alpha order is ready") == covered
    monkeypatch.setenv("PATH", fakes)
    items = [f"image-1.png: {name} [judgement] looks off" for name in said]
    install_agent(tmp_path, "claude", 1, answer(1, "; ".join(items)))
    looked = run_look(project, "claude", [image])
    assert [(entry["item"], entry["reason"]) for entry in not_counted(looked)] == [
        (f"image-1.png: {name} [judgement] looks off", "same on the base")
        for name in skipped or said
    ]
