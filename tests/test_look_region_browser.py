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


def left_out(
    tmp_path: Path, project: Path, image: Path, items: list[str]
) -> list[tuple[object, object]]:
    """Each item that `look` did not count when the reviewer says these, with its reason."""
    install_agent(tmp_path, "claude", 1, answer(1, "; ".join(items)))
    looked = run_look(project, "claude", [image])
    return [(entry["item"], entry["reason"]) for entry in not_counted(looked)]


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
    assert left_out(tmp_path, project, image, [old, new]) == [(old, "same on the base")]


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
    """A block behind a modal panel that reaches under it counts. A fixed bar that the base has too does not stop the compare, and neither does another page height."""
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
    assert left_out(tmp_path, project, image, items) == [
        (f"image-1.png: {name} [judgement] looks off", "same on the base")
        for name in skipped or said
    ]


PANEL = "position:fixed;top:0;right:0;bottom:0;width:360px;background:#fff"
HELD = "<h2>Filters</h2><input placeholder='Delta note'>"
MODALS = {
    "a modal panel": (
        f"<div role=dialog aria-modal=true aria-label=Filters style='{PANEL}'>"
        f"{HELD}</div>"
    ),
    "a dialog element": (
        f"<dialog style='{PANEL};left:auto;height:100%;max-height:100%;margin:0;"
        f"padding:0;border:0'>{HELD}</dialog>"
        "<script>document.querySelector('dialog').showModal()</script>"
    ),
}


def under(modal: str, late: str) -> str:
    return (
        "<main><p style='width:300px'>Alpha order is ready</p>"
        "<p style='width:300px'>Mail bob@example.com</p>"
        f"<p style='width:300px;margin-top:300px{late}'>Beta order is late</p>"
        f"<p style='margin-top:100px'>Gamma order waits</p>"
        f"<p style='width:300px'>Delta note</p></main>{modal}"
    )


@pytest.mark.parametrize("modal", MODALS.values(), ids=MODALS)
def test_look_compares_the_page_behind_a_real_dialog(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    modal: str,
) -> None:
    """The boxes behind the dialog are in the record for the compare only: no measured value, finding or reviewer fact holds them."""
    from look_facts import key_text, measured_text

    project = look_project(tmp_path, monkeypatch)
    fakes = os.environ["PATH"]
    monkeypatch.setenv("PATH", PATH)
    branch_off(project)
    shot(project, tmp_path, site, browser, "before", under(modal, ""))
    next_head(project)
    after = under(modal, ";color:#a00000")
    image = shot(project, tmp_path, site, browser, "after", after)
    written = image.with_suffix(".json").read_text()
    record = json.loads(written)
    measured = record["measured"]
    view = measured["view"]
    assert [row[0] for row in view["items"]] == ["Filters", "INPUT"]
    assert {"Filters", "Delta note"} <= set(view["dialogNames"])
    assert {"Alpha order is ready", "Beta order is late"} <= {
        row[0] for row in view["behind"]
    }
    assert view["dialog"] == [[920, 0, 360, 900]]
    assert "bob@example.com" not in written
    elsewhere = {key: value for key, value in measured.items() if key != "view"}
    facts = measured_text(measured) + key_text(measured)
    assert "order" not in facts + json.dumps([elsewhere, record["findings"]])
    monkeypatch.setenv("PATH", fakes)
    said = ["Alpha order is ready", "Beta order is late", "Gamma order waits"]
    said.append("Delta note")
    items = [f"image-1.png: {name} [judgement] looks off" for name in said]
    assert left_out(tmp_path, project, image, items) == [(items[0], "same on the base")]


def modal_of(body: str, style: str = PANEL) -> str:
    return (
        "<div role=dialog aria-modal=true aria-label=Filters "
        f"style='{style}'><h2>Filters</h2>{body}</div>"
    )


def shadowed(tag: str, mode: str, colour: str) -> str:
    return (
        f"<{tag} id=held></{tag}><script>held.attachShadow({{mode:'{mode}'}})"
        ".innerHTML=\"<button style='height:60px;width:200px;"
        f"background:{colour}'>Delta note</button>\"</script>"
    )


def framed(colour: str) -> str:
    page = f"<body style='background:{colour}'>Delta note"
    return f'<iframe style="width:300px;height:100px" srcdoc="{page}"></iframe>'


def beside(tag: str, colour: str) -> str:
    """An element whose content is not read, next to the one that changes."""
    changed = f"<div style='height:60px;background:{colour}'></div>"
    return f"<{tag} style='width:10px;height:10px'></{tag}>{changed}"


def drawing(colour: str) -> str:
    return (
        "<svg width=300 height=100 aria-hidden=true>"
        f"<text x=10 y=60 font-size=20 fill='{colour}'>Delta note</text></svg>"
    )


def titled(colour: str) -> str:
    return (
        "<button style='width:60px;height:60px'><svg width=30 height=30>"
        f"<title>Delta note</title><rect width=30 height=30 fill='{colour}'/>"
        "</svg></button>"
    )


def filled(colour: str, value: str = "Delta note") -> str:
    return (
        f"<input id=field style='height:60px;background:{colour}'>"
        f"<script>field.value='{value}'</script>"
    )


def two_modals(colour: str) -> str:
    """The name is on the first open modal; the last one does not hold it."""
    field = f"<input placeholder='Delta note' style='height:60px;background:{colour}'>"
    centre = "position:fixed;left:400px;top:300px;width:400px;height:300px"
    return modal_of(field) + modal_of("", centre)


def drawn_by_style(colour: str, content: str) -> str:
    return (
        f"<style>#held::before{{content:{content}}}</style>"
        f"<button id=held data-say='Delta note' style='height:60px;background:{colour}'></button>"
    )


def joined(colour: str, style: str, text: str) -> str:
    """The name shows only when the drawn parts and the text are read as one."""
    return (
        f"<style>{style}</style><button id=held style='height:60px;"
        f"background:{colour}'>{text}</button>"
    )


def marked(colour: str, style: str) -> str:
    return (
        f"<style>#held{style}</style><ul style='background:{colour}'>"
        "<li id=held>note</li></ul>"
    )


def taken(colour: str, parts: str, name: str = "#part") -> str:
    return (
        f"<svg width=0 height=0><defs>{parts}</defs></svg>"
        f"<svg width=200 height=60 style='background:{colour}'><use href='{name}'/></svg>"
    )


def reused(colour: str) -> str:
    return (
        "<svg width=0 height=0><defs><text id=part y=20>Delta note</text></defs></svg>"
        f"<svg width=200 height=60 style='background:{colour}'><use href='#part'/></svg>"
    )


BEFORE, AFTER = "#ffffff", "#ff8800"
# `HUE` stands for the colour that the change gives the element on the dialog.
UNSEEN = {
    "SVG text": modal_of(drawing("HUE")),
    "an SVG title": modal_of(titled("HUE")),
    "a custom element with an open root": modal_of(shadowed("x-held", "open", "HUE")),
    "a custom element with a closed root": modal_of(
        shadowed("x-held", "closed", "HUE")
    ),
    "a plain element with an open root": modal_of(shadowed("div", "open", "HUE")),
    "a text of a style sheet": modal_of(drawn_by_style("HUE", '"Delta note"')),
    "an attribute that a style sheet draws": modal_of(
        drawn_by_style("HUE", "attr(data-say)")
    ),
    "a reused SVG part": modal_of(reused("HUE")),
    "a drawn part before the text": modal_of(
        joined("HUE", "#held::before{content:'Delta '}", "note")
    ),
    "a drawn part after the text": modal_of(
        joined("HUE", "#held::after{content:' note'}", "Delta")
    ),
    "two drawn parts": modal_of(
        joined("HUE", "#held::before{content:'Delta '}#held::after{content:'note'}", "")
    ),
    "a drawn part of an inner element": modal_of(
        joined("HUE", "#held i::before{content:'Delta '}", "<i></i>note")
    ),
    "a hidden hyphen": modal_of(joined("HUE", "", "Del&shy;ta note")),
    "a counter": modal_of(joined("HUE", "#held::before{content:counter(a)}", "x")),
    "a drawn text with a spoken form": modal_of(
        joined("HUE", "#held::before{content:'\\2605' / 'Delta note'}", "")
    ),
    "a list mark": modal_of(marked("HUE", "::marker{content:'Delta '}")),
    "a list style": modal_of(marked("HUE", "{list-style-type:'Delta '}")),
    "an option label": modal_of(
        "<select style='height:60px;background:HUE'><option label='Delta note'>"
        "</select>"
    ),
    "a part that reuses a part": modal_of(
        taken("HUE", "<text id=low y=20>Delta note</text><use id=part href='#low'/>")
    ),
    "a reused part of two texts": modal_of(
        taken("HUE", "<g id=part><text y=20>Delta</text><text x=50>note</text></g>")
    ),
    "a reused part with a title": modal_of(
        taken("HUE", "<g id=part><title>x</title><text y=20>Delta note</text></g>")
    ),
    "a reused part with a coded name": modal_of(
        taken("HUE", "<text id='t é' y=20>Delta note</text>", "#t%20%C3%A9")
    ),
    "a frame": modal_of(framed("HUE")),
    "an object": modal_of(beside("object", "HUE")),
    "an embed": modal_of(beside("embed", "HUE")),
    "a first modal of two": two_modals("HUE"),
    "a filled text field": modal_of(filled("HUE")),
    "a filled textarea": modal_of(
        "<textarea style='height:60px;background:HUE'>Delta note</textarea>"
    ),
}


def changed_dialog(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    before: str,
    after: str,
) -> tuple[list[tuple[object, object]], str]:
    """What `look` does not count of an item named `Delta note`, which the page behind also has, and the head record."""
    project = look_project(tmp_path, monkeypatch)
    fakes = os.environ["PATH"]
    monkeypatch.setenv("PATH", PATH)
    branch_off(project)
    page = "<main><p style='width:300px'>Delta note</p></main>"
    shot(project, tmp_path, site, browser, "before", page + before)
    next_head(project)
    image = shot(project, tmp_path, site, browser, "after", page + after)
    monkeypatch.setenv("PATH", fakes)
    items = ["image-1.png: Delta note [judgement] looks off"]
    return left_out(tmp_path, project, image, items), image.with_suffix(
        ".json"
    ).read_text()


# The names of each dialog with one of these could be read, so the record holds the page behind.
READ = (
    "SVG text",
    "a text of a style sheet",
    "an attribute that a style sheet draws",
    "a reused SVG part",
    "an SVG title",
    "a first modal of two",
)
READ += ("a filled text field", "a filled textarea")
READ += ("a drawn part before the text", "a drawn part after the text")
READ += ("two drawn parts", "a drawn part of an inner element", "a hidden hyphen")
READ += ("an option label", "a part that reuses a part", "a reused part of two texts")
READ += ("a reused part with a title",)


@pytest.mark.parametrize("case", UNSEEN)
def test_a_changed_dialog_element_is_not_judged_by_one_of_its_name_behind(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    case: str,
) -> None:
    dialog = UNSEEN[case]
    skipped, written = changed_dialog(
        tmp_path,
        site,
        browser,
        monkeypatch,
        dialog.replace("HUE", BEFORE),
        dialog.replace("HUE", AFTER),
    )
    assert skipped == []
    assert ("behind" in json.loads(written)["measured"]["view"]) is (case in READ)


def test_the_record_does_not_hold_the_value_of_a_text_field_on_a_dialog(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """A value that nothing behind has leaves the item behind not counted."""
    dialog = modal_of(
        filled("#ffffff", "Typed secret words")
        + "<textarea id=memo></textarea><script>memo.value='Private memo words'</script>"
    )
    after = dialog + "<i style='position:absolute;left:0;top:700px'>z</i>"
    skipped, written = changed_dialog(
        tmp_path, site, browser, monkeypatch, dialog, after
    )
    assert [reason for _, reason in skipped] == ["same on the base"]
    assert "Typed secret" not in written
    assert "Private memo" not in written
