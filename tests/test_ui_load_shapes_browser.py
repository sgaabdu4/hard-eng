"""HE-UI what a page shows while its data requests are held: a busy region that paints nothing."""

import json
from collections.abc import Callable
from pathlib import Path
from types import ModuleType

import pytest
from test_browser import SOURCE, session
from test_ui_loading_browser import BONES, HEADER, page, write_site
from ui_capture import capture

RULE = "empty-busy"
READY = (
    "const rows = document.getElementById('rows');"
    " const show = (text) => { rows.removeAttribute('aria-busy'); rows.innerHTML = `<p>${text}</p>`; };"
    " fetch('/rows.json').then((reply) => reply.json()).then((data) => {"
    " show(data.join(', ') || 'No plots yet'); }, () => show('Plots could not load'));"
)
EMPTY = "<section id=rows aria-busy=true style='min-height:100svh'></section>"


def main(body: str) -> str:
    """The page around `body`; bare text stays the only thing in the page."""
    if body == BARE:
        return body
    return f"{HEADER}<main><h1>Plots</h1>{body}</main>"


def empty_regions(
    tmp_path: Path, site: str, browser: ModuleType, body: str, script: str
) -> dict[int, list[str]]:
    """The busy regions that one capture reports at each width."""
    write_site(tmp_path, main(body), script)
    capture(browser, tmp_path, site, "plots")
    folder = tmp_path / ".hard-eng/browser"
    return {
        width: [
            item["at"]
            for item in json.loads((folder / f"plots-{width}.json").read_text())[
                "findings"
            ]
            if item["rule"] == RULE
        ]
        for width in browser.WIDTHS
    }


SHAPE = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='16' height='16'%3E%3Crect width='16' height='16'/%3E%3C/svg%3E"
PART_STYLE = f"""<style>
.icon::before{{content:'\\2605'}}
.dot::before{{content:'';padding:8px;background:#999}}
.drawing::before{{content:url("{SHAPE}")}}
.mark{{position:absolute;width:0;height:0}}
.mark::before{{content:'';position:absolute;width:20px;height:20px;background:#555}}
.wedge::before{{content:'';position:absolute;width:0;height:0;border:8px solid #555}}
.clear::after{{content:'';display:table}}
@keyframes hide{{from,to{{opacity:0}}}}
.blink{{height:20px;background:#555;animation:hide 1s infinite}}
</style>"""
BARE = "Plots are on the way"
ON_BODY = "document.body.setAttribute('aria-busy', 'true');" + READY.replace(
    "document.getElementById('rows')", "document.body"
)
CLOSED = (
    "<template shadowrootmode=closed>"
    "<div style='height:40px;background:#ddd'></div><slot></slot></template>"
)
PIXEL = "width:1px;height:1px;background:#fefefe"
OTHER_PAINT = (
    "<div style='height:20px;outline:2px solid #555'></div>",
    "<div style='height:12px;border:4px solid transparent;border-image:linear-gradient(#555,#555) 1'></div>",
    "<div style='height:20px;backdrop-filter:blur(4px)'></div>",
    "<ul><li></li></ul>",
    "<p style='color:transparent;text-shadow:0 0 4px #555'>Plots</p>",
    "<p style='color:transparent;-webkit-text-fill-color:#555'>Plots</p>",
    "<p style='color:transparent;-webkit-text-stroke:1px #555'>Plots</p>",
    "<div style='height:0'>Plots</div>",
    "<div style='height:1px;background:#555'></div>",
    "<div style='width:0;height:0;box-shadow:0 0 0 8px #555'></div>",
    f'<i style="display:block;width:20px;height:20px;content:url(&quot;{SHAPE}&quot;)"></i>',
    "<audio controls></audio>",
    "<div class=blink></div>",
    "<i class=mark></i>",
    "<i class=wedge></i>",
    "<span style='background:#555'></span>",
)
KNOWN_EMPTY = (
    "<div hidden class=icon></div>",
    "<div class=clear></div>",
    "<div hidden><span style='display:contents'>Plots</span></div>",
    "<div style='height:20px;outline:2px solid transparent'></div>",
    "<div style='height:0;background:#555'></div>",
)


def busy(inside: str) -> str:
    return EMPTY.replace("></section>", f">{inside}</section>")


def regions(parts: tuple[str, ...]) -> str:
    """A busy region around each part, with the region that the data fills below them."""
    each = (
        f"<div aria-busy=true style='min-height:24px'>{part}</div>" for part in parts
    )
    return f"{PART_STYLE}{''.join(each)}<div id=rows></div>"


BUSY_PAGES: dict[str, tuple[str, str, list[str]]] = {
    "nothing-inside": (EMPTY, READY, ["section 1"]),
    "only-text-that-no-one-sees": (
        busy(
            "<p style='position:absolute;width:1px;height:1px;overflow:hidden;"
            "clip-path:inset(50%)'>Plots are on the way</p>"
            "<p style='color:transparent'>Plots</p>"
        ),
        READY,
        ["section 1"],
    ),
    "painted-skeleton-inside": (busy(BONES), READY, []),
    "is-the-skeleton": ("<div id=rows class=bone aria-busy=true></div>", READY, []),
    "ring-sheen-drawing-words-and-no-height": (
        (
            "<style>.ring{width:24px;height:24px;border:2px solid #555;border-radius:50%}"
            ".sheen{position:relative;height:40px}"
            ".sheen::after{content:'';position:absolute;inset:0;background:#ddd}</style>"
            "<div id=rows aria-busy=true><div class=ring></div></div>"
            "<div aria-busy=true class=sheen></div>"
            "<div aria-busy=true><svg width=24 height=24><circle cx=12 cy=12 r=9 /></svg></div>"
            "<div aria-busy=true>Plots are on the way</div>"
            "<div aria-busy=true></div>"
        ),
        READY,
        [],
    ),
    "no-data-request": (EMPTY, "", []),
    "below-the-first-screen": (
        f"<div style='height:1200px'></div>{EMPTY}",
        READY,
        [],
    ),
    "before-text-icon": (f"{PART_STYLE}{busy('<i class=icon></i>')}", READY, []),
    "before-inline-bg": (f"{PART_STYLE}{busy('<i class=dot></i>')}", READY, []),
    "before-url": (f"{PART_STYLE}{busy('<i class=drawing></i>')}", READY, []),
    "busy-display-contents": (
        busy("<span style='display:contents'>Plots are on the way</span>"),
        READY,
        [],
    ),
    "body-aria-busy": (BARE, ON_BODY, []),
    "body-with-nothing-yet": (
        BARE,
        (
            "document.body.textContent = '';"
            f" document.body.style.cssText = 'min-height:90vh;background:none'; {ON_BODY}"
        ),
        ["body 1"],
    ),
    "shadow-busy": (
        busy(
            "<template shadowrootmode=open>"
            "<div style='height:40px;background:#ddd'></div><slot></slot></template>"
        ),
        READY,
        [],
    ),
    "closed-shadow-busy": (busy(CLOSED), READY, []),
    "one-pale-pixel-in-a-closed-root": (
        busy(CLOSED.replace("height:40px;background:#ddd", PIXEL)),
        READY,
        [],
    ),
    "other-paint": (regions(OTHER_PAINT), READY, ["div 3", "div 16"]),
    "parts-that-are-known-to-be-empty": (
        regions(KNOWN_EMPTY),
        READY,
        [f"div {place}" for place in range(1, len(KNOWN_EMPTY) + 1)],
    ),
}


@pytest.mark.parametrize(
    ("body", "script", "expected"), BUSY_PAGES.values(), ids=BUSY_PAGES
)
def test_a_busy_region_that_paints_nothing_is_a_finding(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    body: str,
    script: str,
    expected: list[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    import ui_load_frames

    monkeypatch.setattr(ui_load_frames, "WATCH", (0.2, 2), raising=False)
    assert empty_regions(tmp_path, site, browser, body, script) == {
        width: expected for width in browser.WIDTHS
    }


def test_a_late_button_and_a_changed_title_beside_an_empty_region_are_no_finding(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    capsys: pytest.CaptureFixture[str],
) -> None:
    script = READY.replace(
        "const show = (text) => {",
        "const show = (text) => {"
        " document.getElementById('act').innerHTML = '<button>Add plot</button>';"
        " document.querySelector('h1').textContent = 'Three plots';",
    )
    body = f"<div id=act></div>{EMPTY}"
    assert empty_regions(tmp_path, site, browser, body, script) == {
        width: ["section 1"] for width in browser.WIDTHS
    }
    said = capsys.readouterr().err + "".join(
        (tmp_path / f".hard-eng/browser/plots-{width}.json").read_text()
        for width in browser.WIDTHS
    )
    assert "empty-busy x1" in said
    for gone in ("late-control", "changed-heading", "load_rules_not_judged"):
        assert gone not in said


def held_part(inside: str = "", style: str = "height:120px") -> str:
    return f"<section id=rows aria-busy=true style='{style}'>{inside}</section>"


def in_root(mode: str, inside: str) -> str:
    return f"<div><template shadowrootmode={mode}>{inside}</template></div>"


def in_box(style: str, inside: str) -> str:
    return f"<div style='{style}'>{inside}</div>"


FAR = "<div style='height:3000px'></div>"
FOCUSED = "<button autofocus style='position:absolute;top:900px'>Go</button>"
SCROLLED = "<script>addEventListener('load', () => scrollTo(0, 500))</script>"
TURNING = (
    "<style>@keyframes turn{to{rotate:1turn}}"
    ".turn{width:20px;height:9px;background:#555;animation:turn 1s linear infinite}</style>"
    "<div class=turn></div>"
)
LOW = "position:absolute;left:0;right:0;top:870px"
SCROLL_BOX = "position:absolute;left:0;right:0;top:100px;height:500px;overflow:auto"
PADDED = "padding:40px 0"
CUT_REGIONS = {
    "scrolled-out-of-its-box": in_box(
        "height:100px;overflow:auto", f"<div style='height:400px'></div>{held_part()}"
    ),
    "closed-drawer": in_box("height:0;overflow:hidden", held_part()),
    "closed-drawer-clip": in_box("height:0;overflow:clip", held_part()),
    "next-card-of-a-carousel": in_box(
        "width:200px;overflow:hidden",
        in_box(
            "display:flex;width:400px",
            "<div style='width:200px;flex:none'>One</div>"
            + held_part(style="width:200px;height:120px;flex:none"),
        ),
    ),
    "closed-drawer-with-a-closed-root": in_box(
        "height:0;overflow:hidden", held_part(CLOSED)
    ),
    "clip-path-around-it": in_box("clip-path:inset(50%)", held_part()),
    "own-clip-path": held_part(style="height:120px;clip-path:inset(50%)"),
    "own-clip": held_part(
        style="height:120px;width:200px;position:absolute;clip:rect(0,0,0,0)"
    ),
    "contain-paint": in_box("height:0;contain:paint", held_part()),
}
QUIET_REGIONS = {
    "clipped-words-in-words": held_part(
        "<span style='position:absolute;width:1px;height:1px;overflow:hidden;"
        "clip:rect(0,0,0,0)'><span>Loading plots</span></span>"
    ),
    "clipped-words": held_part(
        "<p style='position:absolute;clip:rect(0,0,0,0)'>Loading plots</p>"
    ),
    "closed-box-of-words": held_part(
        in_box("height:0;overflow:hidden", "<p>Hidden placeholder</p>")
    ),
    "words-in-a-closed-dialog-and-popover": held_part(
        "<dialog>Loading</dialog><div popover>Loading</div>"
    ),
    "words-off-the-screen": held_part(
        "<p style='position:absolute;left:-9999px'>Loading plots</p>"
    ),
}
MOVED_REGIONS = {
    "focus-scrolls-its-skeleton-shows-on-the-whole-page": held_part(
        CLOSED, "height:1200px"
    )
    + FOCUSED
    + FAR,
    "script-scrolls-its-skeleton-shows-on-the-whole-page": held_part(
        CLOSED, "height:1200px"
    )
    + FAR
    + SCROLLED,
    "focus-scrolls-the-empty-region-above-the-screen": held_part() + FOCUSED + FAR,
    "script-scrolls-the-empty-region-above-the-screen": held_part() + FAR + SCROLLED,
}
EDGE_REGIONS = {
    "skeleton-below-the-screen": in_box(LOW, held_part(BONES, PADDED)),
    "words-below-the-screen": in_box(LOW, held_part("<p>On the way</p>", PADDED)),
    "skeleton-below-its-scroll-box": in_box(
        SCROLL_BOX, f"<div style='height:470px'></div>{held_part(BONES, PADDED)}"
    ),
    "under-a-panel": "<div style='position:fixed;inset:0;z-index:9;background:#fff'>Menu</div>"
    + held_part(),
    "no-box-of-its-own": held_part(style="display:contents"),
    "a-part-turns-beside-it": TURNING + held_part(),
    "words-in-an-open-popover": held_part("<div popover=manual id=top>Loading</div>")
    + "<script>document.getElementById('top').showPopover()</script>",
    "words-in-an-open-dialog": held_part("<dialog id=top>Loading</dialog>")
    + "<script>document.getElementById('top').showModal()</script>",
    "words-in-an-open-popover-that-sets-its-visibility": held_part(
        "<div popover=manual id=top style='visibility:visible'>Loading</div>"
    )
    + "<script>document.getElementById('top').showPopover()</script>",
    "words-in-an-open-dialog-in-an-open-root": held_part(
        in_root("open", "<dialog>Loading</dialog>")
    )
    + "<script>document.querySelector('#rows > *').shadowRoot"
    ".querySelector('dialog').showModal()</script>",
}
TWO_THAT_FADE = (
    "<style>section{transition:opacity .4s,background .4s}</style>"
    f"{held_part()}<section aria-busy=true class=two><i></i></section>"
    "<style>.two{height:90px}</style>"
)
FLASH = "<div class=flash></div>"


def flashing(share: int, part: str = ".flash") -> str:
    """A rule that shows a bar for `share` percent of each two seconds."""
    return (
        f"<style>@keyframes flash{{0%{{opacity:0}}45%{{opacity:1}}{45 + share}%{{opacity:0}}}}"
        f"{part}{{content:'';display:block;height:60px;background:#ddd;"
        "animation:flash 2s steps(1) infinite}</style>"
    )


LISTED = {
    "shows-for-a-tenth": held_part(flashing(10) + FLASH),
    "shows-for-a-twentieth": held_part(flashing(5) + FLASH),
    "in-an-open-root": held_part(in_root("open", flashing(10) + FLASH)),
    "in-an-open-root-of-an-open-root": held_part(
        in_root("open", in_root("open", flashing(10) + FLASH))
    ),
    "on-a-pseudo-element": held_part(
        flashing(10, ".before::before") + "<div class=before></div>"
    ),
    "on-the-region": flashing(10, "section") + held_part(),
    "made-by-a-script": held_part("<div id=bar style='height:60px'></div>")
    + "<script>document.getElementById('bar').animate("
    "[{background:'#fff'},{background:'#ddd'}],{duration:2000,iterations:Infinity})</script>",
    "draws-nothing-at-any-time": held_part(
        "<style>@keyframes hide{from,to{opacity:0}}</style>"
        "<div style='height:20px;background:#555;animation:hide 1s infinite'></div>"
    ),
}
STILL = {
    "nothing-inside": held_part(),
    "a-hidden-part-moves-beside-it": flashing(10)
    + "<div class=flash style='visibility:hidden'></div>"
    + held_part(),
    "a-paused-part-that-draws-nothing": held_part(
        flashing(10) + "<div class=flash style='animation-play-state:paused'></div>"
    ),
}
PICTURE_PAGES: dict[str, tuple[str, list[str]]] = {
    **{
        name: (body, [])
        for name, body in (CUT_REGIONS | MOVED_REGIONS | EDGE_REGIONS).items()
    },
    **{name: (body, ["section 1"]) for name, body in QUIET_REGIONS.items()},
    "two-that-fade": (TWO_THAT_FADE, ["section 1", "section 2"]),
}


def write_pages(tmp_path: Path, pages: dict[str, str]) -> None:
    write_site(tmp_path, "", "")
    for name, body in pages.items():
        code = f"<script type=module>{READY}</script>"
        (tmp_path / f"pages/{name}.html").write_text(page(main(body) + code))


def held_findings(step: Callable[..., str], url: str, width: int) -> list[object]:
    import ui_load_frames as load

    held = load.held_page(step, list, url, width, "", False, None, print)[1]
    return [item["at"] for item in load.empty_busy(held)]


@pytest.mark.parametrize("width", [390, 768, 1280])
def test_the_pictures_decide_what_a_region_shows(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    width: int,
) -> None:
    import ui_load_frames as load

    monkeypatch.setattr(load, "WATCH", (0.2, 2), raising=False)
    step, _, _ = load.tool_steps(browser.ensure_tool(), tmp_path, session())
    write_pages(tmp_path, {name: body for name, (body, _) in PICTURE_PAGES.items()})
    try:
        step("open", f"{site}/plots.html")
        found = {
            name: held_findings(step, f"{site}/{name}.html", width)
            for name in PICTURE_PAGES
        }
    finally:
        step("close")
    assert found == {name: expected for name, (_, expected) in PICTURE_PAGES.items()}


def test_a_region_with_a_running_animation_takes_no_picture(
    tmp_path: Path, site: str, browser: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    import ui_load_frames as load

    monkeypatch.setattr(load, "WATCH", (0, 1))
    tool_step, _, _ = load.tool_steps(browser.ensure_tool(), tmp_path, session())
    calls: list[str] = []

    def step(*arguments: str, text: str | None = None) -> str:
        calls.append(arguments[0])
        return tool_step(*arguments, text=text)

    unseen = {"in-a-closed-root": held_part(in_root("closed", flashing(10) + FLASH))}
    pages = LISTED | STILL | unseen
    write_pages(tmp_path, pages)
    judged: dict[str, object] = {}
    pictures: dict[str, int] = {}
    empty: dict[str, object] = {}
    try:
        step("open", f"{site}/plots.html")
        for name in pages:
            calls.clear()
            url = f"{site}/{name}.html"
            held = load.held_page(step, list, url, 390, "", False, None, print)[1]
            judged[name], empty[name] = held["busy"], held["empty"]
            pictures[name] = calls.count("screenshot")
    finally:
        step("close")
    assert {name for name, busy in judged.items() if busy} == set(STILL | unseen)
    assert {name: pictures[name] for name in LISTED} == dict.fromkeys(LISTED, 0)
    assert all(empty[name] == ["section 1"] for name in STILL)


def test_a_skeleton_that_hides_for_a_while_is_no_empty_region(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    from ui_load_frames import tool_steps

    step, _, _ = tool_steps(browser.ensure_tool(), tmp_path, session())
    pulse = (
        "<style>@keyframes pulse{0%,60%{opacity:0}80%{opacity:1}}"
        ".pulse{height:60px;background:#ddd;animation:pulse 2s infinite}</style>"
        "<div class=pulse></div>"
    )
    root = f"<template shadowrootmode=closed>{pulse}</template>"
    blink = (
        "<div id=bar style='height:60px;background:#ddd'></div>"
        "<script>const bar = document.getElementById('bar').style;"
        "setInterval(() => { bar.opacity = bar.opacity === '0' ? '1' : '0'; }, 500)</script>"
    )
    pages = {"open": pulse, "closed": root, "script": blink}
    write_pages(tmp_path, {name: held_part(inside) for name, inside in pages.items()})
    try:
        step("open", f"{site}/plots.html")
        for name in pages:
            assert held_findings(step, f"{site}/{name}.html", 390) == [], name
    finally:
        step("close")


STYLES = "JSON.stringify([...document.querySelectorAll('section')].map((el) => el.getAttribute('style')))"


def test_each_region_keeps_its_style_also_when_a_picture_fails(
    tmp_path: Path, site: str, browser: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    import ui_load_frames as load

    monkeypatch.setattr(load, "WATCH", (0, 1), raising=False)
    tool_step, _, _ = load.tool_steps(browser.ensure_tool(), tmp_path, session())
    left = [0]

    def step(*arguments: str, text: str | None = None) -> str:
        if arguments[0] == "screenshot":
            left[0] -= 1
            if left[0] == 0:
                raise ValueError("agent-browser failed")
        return tool_step(*arguments, text=text)

    write_pages(tmp_path, {"two": TWO_THAT_FADE})
    ends: list[str] = []
    try:
        step("open", f"{site}/plots.html")
        for fails_at in range(1, 13):
            left[0] = fails_at
            try:
                held_findings(step, f"{site}/two.html", 390)
                ends.append("found")
            except ValueError as error:
                ends.append(str(error))
            assert json.loads(json.loads(tool_step("eval", STYLES))) == [
                "height:120px",
                None,
            ], fails_at
    finally:
        tool_step("close")
    assert ends == ["agent-browser failed"] * 12


@pytest.mark.parametrize("leaves_at", [1, 2, 4])
def test_a_page_that_moves_on_during_the_proof_gives_no_finding(
    tmp_path: Path, site: str, browser: ModuleType, leaves_at: int
) -> None:
    import ui_load_frames as load

    tool_step, _, _ = load.tool_steps(browser.ensure_tool(), tmp_path, session())
    taken = [0]

    def step(*arguments: str, text: str | None = None) -> str:
        if arguments[0] == "screenshot":
            taken[0] += 1
            if taken[0] == leaves_at:
                tool_step("open", f"{site}/plots.html")
        return tool_step(*arguments, text=text)

    write_pages(tmp_path, {"two": TWO_THAT_FADE})
    try:
        tool_step("open", f"{site}/plots.html")
        assert held_findings(step, f"{site}/two.html", 390) == []
    finally:
        tool_step("close")
    assert taken[0] >= leaves_at


HELD_PAGE = b"page"


def faked(
    pictures: list[bytes | None],
    calls: list[str],
    folders: set[Path],
    *,
    stays: bool = True,
) -> Callable[..., str]:
    """A step whose screenshots are `pictures` in order; None stands for a failure."""

    def step(*arguments: str, text: str | None = None) -> str:
        del text
        calls.append(arguments[0])
        if arguments[0] != "screenshot":
            return json.dumps(stays)
        folders.add(Path(arguments[-1]).parent)
        data = pictures[calls.count("screenshot") - 1]
        if data is None:
            raise ValueError("agent-browser failed")
        Path(arguments[-1]).write_bytes(data)
        return ""

    return step


MARKED = [HELD_PAGE, b"mark", HELD_PAGE, HELD_PAGE, b"corner"]


@pytest.mark.parametrize(
    ("pictures", "stays", "found"),
    [
        ([*MARKED, *[HELD_PAGE] * 3], True, ["section 1"]),
        ([HELD_PAGE, HELD_PAGE], True, []),
        ([*MARKED[:2], b"hidden"], True, []),
        ([*MARKED[:4], HELD_PAGE], True, []),
        ([*MARKED, b"pagf"], True, []),
        ([*MARKED, HELD_PAGE, b"moved"], True, []),
        ([*MARKED, HELD_PAGE, HELD_PAGE, b"moved"], True, []),
        ([HELD_PAGE, b"mark"], False, []),
        *[([*([*MARKED, *[HELD_PAGE] * 3][:at]), None], True, None) for at in range(8)],
    ],
    ids=[
        "all-four-hold",
        "not-in-view",
        "shown-on-the-screen",
        "cut-off",
        "one-part-differs",
        "screen-moved",
        "whole-page-moved",
        "region-left-the-page",
        *[f"picture-{at}-fails" for at in range(1, 9)],
    ],
)
def test_a_finding_needs_each_picture_and_no_picture_stays(
    monkeypatch: pytest.MonkeyPatch,
    pictures: list[bytes | None],
    stays: bool,
    found: list[str] | None,
) -> None:
    import ui_load_frames as load

    monkeypatch.setattr(load, "WATCH", (0, 1))
    calls: list[str] = []
    folders: set[Path] = set()
    step = faked(pictures, calls, folders, stays=stays)
    held: dict[str, object] = {"holds": True, "busy": ["section 1"]}
    if found is None:
        with pytest.raises(ValueError, match="agent-browser failed"):
            load.proven_empty(step, held)
    else:
        assert load.proven_empty(step, held) == found
    assert calls.count("screenshot") == len(pictures)
    assert calls.count("eval") % 2 == 0
    assert folders
    assert not any(folder.exists() for folder in folders)


def test_a_page_that_moves_while_it_is_watched_gives_no_finding(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    import ui_load_frames as load

    seconds, pictures = load.WATCH
    monkeypatch.setattr(load, "monotonic", lambda: calls.count("screenshot") / 20)
    held: dict[str, object] = {"holds": True, "busy": ["section 1"]}
    still: list[bytes | None] = [*MARKED, *[HELD_PAGE] * 90]
    calls: list[str] = []
    assert load.proven_empty(faked(still, calls, set()), held) == ["section 1"]
    taken = calls.count("screenshot")
    assert taken - len(MARKED) >= max(pictures, seconds * 20)
    still[taken - 1] = b"moved"
    calls.clear()
    assert load.proven_empty(faked(still, calls, set()), held) == []
    monkeypatch.setattr(load, "monotonic", lambda: calls.count("screenshot") * 9)
    calls.clear()
    still[taken - 1] = HELD_PAGE
    assert load.proven_empty(faked(still, calls, set()), held) == ["section 1"]
    assert calls.count("screenshot") - len(MARKED) >= pictures


@pytest.mark.parametrize(
    "held",
    [{"holds": True, "busy": []}, {"holds": False, "busy": ["section 1"]}, {}],
    ids=["no-region", "no-data-request", "no-facts"],
)
def test_a_page_with_no_busy_region_takes_no_picture(held: dict[str, object]) -> None:
    from ui_load_frames import proven_empty

    calls: list[str] = []
    assert proven_empty(faked([], calls, set()), held) == []
    assert calls == []


DELETED = (
    "seen",
    "inFirst",
    "readable",
    "edged",
    "drawsPart",
    "drawnBox",
    "isMedia",
    "filled",
    "climb",
    "UNKNOWN",
    "unknown",
    "moving",
    "inked",
)


def test_no_page_script_judges_what_a_region_shows() -> None:
    from ui_load_frames import frame_script

    said = frame_script()
    assert [name for name in DELETED if f"const {name} " in said] == []
    assert "innerHeight" not in said


def test_the_rule_is_a_states_rule_that_the_guide_names() -> None:
    from ui_measure import FINDING_RULES

    guide = (SOURCE / ".agents/skills/e2e/references/browser.md").read_text()
    assert FINDING_RULES[RULE] == "States"
    assert f"\n- `{RULE}`: " in guide
    assert "changed-heading" not in FINDING_RULES
    assert "changed-heading" not in guide
