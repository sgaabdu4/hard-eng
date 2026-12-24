"""Motion rules of `browser measure`, and the share of empty space on the first screen."""

import json
import re
from pathlib import Path
from types import ModuleType
from typing import cast

import pytest
from measure_pages import SCALE, found, measure_html
from test_browser import plain_step, session
from ui_scale import design_scale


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
        ("A", "reduced-motion"),
        ("B", "endless"),
        ("B", "reduced-motion"),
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


RISE = "@keyframes rise{from{opacity:0}to{opacity:1}}.rise{animation:rise {ms} ease-out}.pair{animation:rise 200ms ease-out,rise 900ms ease-out}"


def test_a_finite_animation_over_500ms_is_found_unless_a_status_wrapper_holds_it(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = (
        "<div class=rise>Slow rise</div><div class=pair>Second step slow</div>"
        "<div role=status><div class=rise>Quiet rise</div></div>"
        "<div role=progressbar aria-valuenow=40 aria-label=Upload><div class=rise>Bar rise</div></div>"
    )
    items = motion(tmp_path, site, browser, body, RISE.replace("{ms}", "800ms"))
    assert sorted((item["at"], item["why"], item["ms"]) for item in items) == [
        ("Second step slow", "duration", 900),
        ("Slow rise", "duration", 800),
    ]


def test_a_short_finite_animation_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = "<div class=rise>Quick rise</div>"
    assert motion(tmp_path, site, browser, body, RISE.replace("{ms}", "300ms")) == []


NUDGE = (
    "@keyframes nudge{from{transform:translateX({a}px)}to{transform:translateX({b}px)}}"
    ".box{width:200px;height:60px;border:1px solid #888;margin:0 0 16px}"
    ".moved{animation:nudge 2s steps(1,end) {more}}"
)
NUDGED = "<div class=box>First box</div><div class='box moved'>Second box</div>"


@pytest.mark.parametrize(
    ("a", "b", "more", "edges", "why"),
    [
        (8, 0, "", [], "duration"),
        (0, 8, "forwards", [[24, 32], [25, 33]], "duration"),
        (8, 0, "infinite", [[24, 32], [25, 33]], "endless reduced-motion"),
    ],
    ids=["ends-in-place", "ends-off", "endless"],
)
def test_the_measure_waits_for_a_finite_animation_and_not_for_an_endless_one(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    a: int,
    b: int,
    more: str,
    edges: list[list[int]],
    why: str,
) -> None:
    css = NUDGE.replace("{a}", str(a)).replace("{b}", str(b)).replace("{more}", more)
    record = measure_html(tmp_path, site, browser, NUDGED, css)
    assert [item["edges"] for item in found(record, "near-edge")] == edges
    assert [item["why"] for item in found(record, "motion-limits")] == why.split()


STAGGER = (
    "".join(f"<div class=box>Entry {n}</div>" for n in range(1, 9))
    + "<script>document.querySelectorAll('.box').forEach((el, i) => setTimeout(() => "
    "el.animate([{transform: 'translateX(8px)'}, {transform: 'none'}], "
    "{duration: 700, easing: 'steps(1, end)'}), i * 300));</script>"
)


def test_the_measure_waits_for_entries_that_start_after_the_first_one(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    css = ".box{width:200px;height:40px;border:1px solid #888;margin:0 0 8px}"
    runs = [
        found(
            measure_html(tmp_path, site, browser, STAGGER, css, name=f"s{n}"),
            "near-edge",
        )
        for n in range(5)
    ]
    assert runs == [[]] * 5


def test_a_keyframe_animation_of_a_layout_property_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = (
        "<div class=bar>Growing bar</div><div class=wide>Adopted bar</div>"
        "<div role=status class=toast>Status toast</div>"
        "<details open><summary>More</summary><div class=body>Details</div></details>"
        "<div role=progressbar aria-valuenow=40 aria-label=Upload class=track><div class=fill></div></div>"
        "<progress class=native value=40 max=100></progress>"
        "<progress class=shift value=40 max=100></progress>"
        "<style media='(max-width: 10px)'>@keyframes grow{from{opacity:0}}</style>"
        "<script>const sheet = new CSSStyleSheet(); sheet.replaceSync('@keyframes wide{from{width:0}to{width:100px}}');"
        "document.adoptedStyleSheets = [sheet];</script>"
    )
    css = (
        "@keyframes grow{from{width:0}to{width:200px}}.bar{animation:grow 200ms ease-out}"
        ".wide{animation:wide 200ms ease-out}"
        "@keyframes slide{from{margin-top:20px}}.toast{animation:slide 200ms ease-out}"
        "@keyframes open{from{height:0}to{height:40px}}.body{animation:open 200ms ease-out}"
        "@keyframes fill{from{width:0}to{width:40%}}"
        ".track{width:200px;height:8px;background:#ccc}.fill{height:8px;background:#36c;animation:fill 300ms linear}"
        ".native{width:200px;animation:fill 300ms linear}"
        ".shift{width:200px;transition:width .3s ease-out}"
    )
    items = motion(tmp_path, site, browser, body, css)
    assert sorted((str(item["at"]), str(item["why"])) for item in items) == [
        ("Adopted bar", "width"),
        ("Growing bar", "width"),
        ("Status toast", "margin-top"),
        ("progress", "width"),
    ]


def test_a_cross_origin_stylesheet_width_animation_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    (tmp_path / "pages" / "side.css").write_text(
        "@keyframes side{from{width:80px}to{width:200px}}"
        ".side{animation:side 200ms ease-out forwards}"
    )
    origin = site.replace("127.0.0.1", "localhost")
    body = f"<link rel=stylesheet href='{origin}/side.css'><aside class=side>Sidebar</aside>"
    css = "@keyframes side{from{opacity:0}to{opacity:1}}"
    items = motion(tmp_path, site, browser, body, css)
    assert [(str(item["at"]), str(item["why"])) for item in items] == [
        ("Sidebar", "width")
    ]


OVERLAYS = (
    "<div popover=manual id=p1>Plain popover</div><div popover=manual id=p2 class=soft>Fading popover</div>"
    "<div role=menu class=menu>Plain menu</div><div role=alert class=toast>Saved alert</div>"
    "<div role=menu class=menu style='top:340px;transform:translateX(10px)'>Placed menu</div>"
    "<div role=menu class=menu style=top:380px>Snapping menu<div class=sub style=display:none></div></div>"
    "<div role=tooltip class=menu style='top:420px;animation:gone .2s'>Renamed tip</div>"
    "<div role=menu class=menu style=top:460px>Veiled menu<div class=sub style=opacity:0>Closed submenu</div></div>"
    "<div role=menu class=menu style=top:500px>Clipped menu<div class=sub style=clip-path:inset(100%)>Clipped submenu</div></div>"
    "<div role=menu class=menu style=top:540px>Wrapped menu<div style=clip-path:inset(100%)><div class=sub>Wrapped submenu</div></div></div>"
    "<div role=menu class=menu style=top:580px>Folded menu<div style=max-height:0;overflow:hidden><div class=sub>Folded submenu</div></div></div>"
    "<div role=menu class=menu style='top:620px;height:40px;overflow:auto'>Scrolled menu<div style=height:200px></div><div class=sub>Far submenu</div></div>"
    "<div role=menu class=menu style='top:680px;width:120px;height:40px;overflow:auto'>Flyout menu<div class=sub style='position:absolute;left:100%;top:0'>Flyout submenu</div></div>"
    "<div role=menu class=menu style='top:740px;width:120px;height:40px;overflow:auto;transform:scale(.8)'>Scaled flyout<div class=sub style='position:absolute;left:100%;top:0'>Scaled submenu</div></div>"
    "<div role=menu class=menu style=top:800px>Fixed clip menu<div style=clip-path:inset(100%)><div class=sub style='position:fixed;top:20px;left:20px'>Clipped fixed</div></div></div>"
    "<div style='position:relative;height:0;overflow:hidden;border:1px solid #888'><div role=menu class=menu style=top:0>Hidden menu</div></div>"
    "<div style='height:40px;overflow:auto;translate:0'><div role=menu style='position:fixed;top:200px'>Translated hidden</div></div>"
    "<div style='height:40px;overflow:auto'><div role=tooltip style='position:fixed;top:200px;left:420px'><div class=sub>Escaped tooltip</div></div></div>"
    "<div popover=manual id=p4 class=soft><div role=menu>Inner menu<div role=menu class=menu style=top:40px>Nested submenu</div></div></div>"
    "<div role=status>Saved<div popover=manual id=p3>Banner popover</div></div>"
    "<div style='position:fixed;top:20px;left:20px;width:200px;height:120px;clip-path:polygon(0 0,100% 0,100% 90%,90% 100%,0 100%)'><div role=tooltip style='position:fixed;top:40px;left:40px'>Cut-corner tooltip</div><div role=tooltip style='position:fixed;top:200px;left:40px'>Outside cut-corner</div></div>"
    "<div style='position:fixed;top:20px;left:260px;width:160px;height:60px;clip-path:inset(-32px)'><div role=tooltip style='position:fixed;top:92px;left:270px'>Inset-expanded tooltip</div></div>"
    "<div style='position:fixed;top:20px;left:440px;width:120px;height:60px;clip-path:inset(0 -16px)'><div role=tooltip style='position:fixed;top:92px;left:450px'>Inset-bottom tooltip</div><div role=tooltip style='position:fixed;top:30px;left:566px'>Inset-side tooltip</div></div>"
    "<div style='position:fixed;top:100px;left:440px;width:160px;height:120px;transform:scale(.5);transform-origin:0 0;clip-path:inset(40px -16px 0)'><div role=tooltip style='position:fixed;top:44px;left:10px;height:30px'>Scaled-inset tooltip</div></div>"
    "<aside style='height:40px;overflow:auto;content-visibility:auto;contain-intrinsic-size:auto 40px'><div role=menu class=menu style=top:0>Sidebar menu<div style='position:fixed;top:200px'><div class=sub>Clipped flyout</div></div></div></aside>"
    "<details style='position:fixed;top:420px;left:500px;animation:fadein .2s ease-out'><summary id=detBtn aria-label=Actions></summary><div role=menu class=menu style=top:20px>Details menu</div></details>"
    "<div style='position:fixed;top:360px;left:640px;animation:fadein .2s ease-out'><main><canvas width=80 height=40></canvas><div role=menu class=menu style=top:10px>Canvas menu</div></main></div>"
    "<main style='position:fixed;top:160px;left:640px;animation:fadein .2s ease-out'><div id=main-host></div></main>"
    "<div style='position:fixed;top:460px;left:640px;animation:fadein .2s ease-out'><button type=button>Fixed Bar</button><div id=fixbar-host></div></div>"
    "<div style='position:relative;margin-left:900px;animation:fadein .2s ease-out'><div><button id=barBtn>Bar</button><div id=bar-host></div></div></div>"
    "<script>p1.showPopover();p2.showPopover();p3.showPopover();p4.showPopover();"
    "barBtn.onclick=()=>{detBtn.click();"
    "document.getElementById('main-host').innerHTML='<div role=menu class=menu style=top:10px>Main actions</div>';"
    "document.getElementById('fixbar-host').innerHTML='<div role=menu class=menu style=top:20px>Fixed toolbar actions</div>';"
    "document.getElementById('bar-host').innerHTML='<div role=menu class=menu style=top:30px>Toolbar actions</div>';};</script>"
)
OVERLAY_CSS = (
    "[popover]{inset:auto;margin:0}#p1{top:200px;left:20px}#p2{top:200px;left:300px}#p3{top:200px;left:560px}#p4{top:200px;left:760px}"
    "@keyframes fadein{from{opacity:0}to{opacity:1}}"
    ".soft{transition:opacity .2s ease-out,display .2s allow-discrete}@starting-style{.soft:popover-open{opacity:0}}"
    ".sub{transition:opacity .2s ease-out}"
    ".menu{position:absolute;top:300px;left:20px;background:#fff;border:1px solid #888}"
    ".toast{position:fixed;bottom:20px;left:20px}"
)


def test_an_overlay_that_appears_with_no_motion_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    record = measure_html(
        tmp_path,
        site,
        browser,
        OVERLAYS,
        OVERLAY_CSS,
        steps=[("wait", "300"), ("click", "#barBtn")],
    )
    assert sorted(str(item["at"]) for item in found(record, "enter-motion")) == [
        "Banner popover",
        "Canvas menu",
        "Clipped menu",
        "Cut-corner tooltip",
        "Details menu",
        "Fixed clip menu",
        "Fixed toolbar actions",
        "Flyout menu",
        "Folded menu",
        "Inset-expanded tooltip",
        "Inset-side tooltip",
        "Main actions",
        "Placed menu",
        "Plain menu",
        "Plain popover",
        "Renamed tip",
        "Scaled flyout",
        "Scaled-inset tooltip",
        "Scrolled menu",
        "Sidebar menu",
        "Snapping menu",
        "Toolbar actions",
        "Veiled menu",
        "Wrapped menu",
    ]
    reduced = measure_html(
        tmp_path,
        site,
        browser,
        OVERLAYS,
        OVERLAY_CSS,
        name="calm",
        steps=[("set", "media", "reduced-motion")],
    )
    assert found(reduced, "enter-motion") == []


GROUP = "approved-motion:\n  animations:\n    section-rise: 1400ms\n    hero-drift: 26s endless\n    grow: 2s\n    swell: 2s\n  transitions:\n    scale: 1.6s\n    opacity: 1600ms\n---\n# Design"
APPROVED = SCALE.replace("---\n# Design", GROUP)
MOVES = "@keyframes section-rise{from{opacity:0}}@keyframes hero-drift{to{transform:scale(1.1)}}@keyframes grow{from{width:0}}@keyframes swell{from{font-size:8px}}"
CALM = "@media (prefers-reduced-motion:reduce){*{animation:none!important}}"
RISE_DRIFT_ZOOM = "<p style='animation:section-rise 1400ms'>Rise</p><p style='animation:hero-drift 26s infinite'>Drift</p><p style='transition:scale 1600ms'>Zoom</p>"
THRICE = "<p style='animation:hero-drift 26s 3'>Thrice</p>"
PAST_LIMIT = "<p style='animation:section-rise 1401ms'>Late</p><p style='animation:section-rise 1400ms 2'>Twice</p><p style='animation:section-rise 1s infinite'>Loop</p><p style='animation:hero-drift 26001ms infinite'>Slow</p><p style='animation:other 501ms'>Other</p><p style='transition:scale 1601ms,rotate 501ms'>Zoom</p>"
NEVER = "<p style='transition:all 300ms'>Any</p><p style='animation:grow 2s'>Grow</p><p style='animation:swell 2s'>Swell</p><div role=status style='transition:opacity 1600ms ease-in'>Sheet</div>"
PLAIN = "Rise duration 1400 -, Drift endless - -, Zoom duration 1600 -"
LATE = "Late duration 1401 1400, Twice duration 2800 1400, Loop endless - 1400, Slow duration 26001 26000, Other duration 501 -, Zoom duration 1601 1600, Zoom duration 501 -"
STILL = "Rise reduced-motion 1400 -, Drift reduced-motion 26000 -"
KEPT = "Any all 300 -, Grow width 2000 -, Grow duration 2000 -, Swell duration 2000 -, Sheet ease-in 1600 -"


def told(record: dict[str, object]) -> str:
    return ", ".join(
        f"{item['at']} {item['why']} {item.get('ms', '-')} {item.get('limit_ms', '-')}"
        for item in found(record, "motion-limits")
    )


@pytest.mark.parametrize(
    "case",
    [
        pytest.param((SCALE, RISE_DRIFT_ZOOM, PLAIN), id="no-group-as-before"),
        pytest.param((APPROVED, RISE_DRIFT_ZOOM, ""), id="declared-passes"),
        pytest.param((APPROVED, THRICE, ""), id="endless-may-also-end"),
        pytest.param((APPROVED, PAST_LIMIT, LATE), id="past-its-limit"),
        pytest.param((APPROVED, NEVER, KEPT), id="never-allowed"),
    ],
)
def test_movement_is_judged_against_its_declaration(
    tmp_path: Path, site: str, browser: ModuleType, case: tuple[str, str, str]
) -> None:
    design, body, findings = case
    page = measure_html(tmp_path, site, browser, body, MOVES + CALM, design=design)
    assert told(page) == findings


@pytest.mark.parametrize(
    ("group", "at"),
    [
        ("transitions: {all: 1s}", ".transitions.all:"),
        ("transitions: {max-width: 1s}", ".transitions.max-width:"),
        ("transitions: {vertical-align: 1s}", ".transitions.vertical-align:"),
        ("transitions:\n    *: 1s", " is not readable"),
        ("transitions: {scale: 2s endless}", ".transitions.scale:"),
        ("animations: {'hero-*': 1s}", ".animations.hero-*:"),
        ("animations: {on: 1s}", ".animations.True:"),
        ("animations: {rise: 1400}", ".animations.rise:"),
        ("animations: {rise: 2s forever}", ".animations.rise:"),
        ("animation: {rise: 1s}", " holds only"),
        ("", " holds only"),
    ],
)
def test_an_unclear_declaration_is_an_error(
    tmp_path: Path, group: str, at: str
) -> None:
    (tmp_path / "DESIGN.md").write_text(f"---\napproved-motion:\n  {group}\n---\n")
    with pytest.raises(ValueError, match=re.escape(f"approved-motion{at}")):
        design_scale(tmp_path)


def test_a_declared_animation_that_runs_under_reduced_motion_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = (tmp_path, site, browser, RISE_DRIFT_ZOOM)
    beaten = MOVES + "@media (prefers-reduced-motion:reduce){p{animation:none}}"
    for css, guards in ((beaten, 0), (MOVES, 1)):
        record = measure_html(*page, css, design=APPROVED)
        assert told(record) == STILL
        assert len(found(record, "motion-guard")) == guards
    calm = [("set", "media", "dark", "reduced-motion")]
    record = measure_html(*page, beaten, design=APPROVED, steps=calm)
    assert told(record) == PLAIN
    media = "@media (prefers-reduced-motion:reduce)"
    for rule, finding in (
        ("animation:section-rise 1400ms 200ms both", "Swap reduced-motion 1400 -"),
        ("animation-play-state:paused", ""),
    ):
        css = f"{MOVES}p{{animation:hero-drift 26s infinite}}{media}{{p{{{rule}}}}}"
        swap = measure_html(*page[:3], "<p>Swap</p>", css, design=APPROVED)
        assert told(swap) == finding


def test_the_reduced_motion_check_leaves_no_layout_shift(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    css = f"{MOVES}.s{{display:flex;overflow:hidden;animation:hero-drift 26s infinite}}.s b{{flex:0 0 400px;height:160px}}@media (prefers-reduced-motion:reduce){{.s{{animation:none;flex-wrap:wrap}}}}"
    body = f"<div class=s>{'<b>Item</b>' * 6}</div><h2>Below</h2><p>Text</p>"
    page = f"<!doctype html><html lang=en><title>T</title><style>{css}</style><body><main>{body}</main></body>"
    (tmp_path / "pages/strip.html").write_text(page)
    (tmp_path / "DESIGN.md").write_text(APPROVED)
    tab = session()
    plain_step(tmp_path, tab, "open", f"{site}/strip.html")
    try:
        for name in ("first", "second"):
            command = ["measure", "--session", tab, "--name", name]
            assert browser.browser_command(tmp_path, command) == 0
            (file,) = (tmp_path / ".hard-eng/browser").glob(f"{name}-*.json")
            assert found(json.loads(file.read_text()), "layout-shift") == []
    finally:
        plain_step(tmp_path, tab, "close")


KEPT_MOVING = (
    "<div class='box drift'>Drifts</div><div class='box turn'>Turns</div>"
    "<div class='box drift stopped'>Stopped</div><div class='box drift faded'>Faded</div>"
    "<div class='box slide'>Redefined</div><div class='box drift killed'>Killed</div>"
    "<div class='box drift paused'>Paused</div><div class='box glow'>Glows</div>"
    "<div class='box brief'>Brief</div>"
    "<div role=status><div class='box turn'>Waiting</div></div>"
)
KEPT_MOVING_CSS = (
    "@keyframes drift{to{translate:40px 0}}@keyframes turn{to{transform:rotate(1turn)}}"
    "@keyframes slide{to{transform:translateX(40px)}}@keyframes fade{to{opacity:.4}}"
    "@keyframes glow{to{opacity:.4}}"
    ".box{width:200px;height:24px;margin:0 0 8px;background:#eee}"
    ".drift{animation:drift 400ms 60 alternate}.turn{animation:turn 1s linear infinite}"
    ".slide{animation:slide 400ms 60 alternate}.glow{animation:glow 400ms 60 alternate}"
    ".brief{animation:slide 300ms}"
    "@media (prefers-reduced-motion:reduce){"
    "@keyframes slide{to{opacity:.4}}"
    ".stopped{animation:none}.faded{animation-name:fade}"
    ".killed{animation-duration:.01ms;animation-iteration-count:1}"
    ".paused{animation-play-state:paused}}"
)


def test_an_undeclared_animation_that_keeps_moving_under_reduced_motion_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    items = motion(tmp_path, site, browser, KEPT_MOVING, KEPT_MOVING_CSS)
    assert sorted((str(item["at"]), str(item["why"])) for item in items) == [
        ("Drifts", "reduced-motion"),
        ("Turns", "endless"),
        ("Turns", "reduced-motion"),
    ]


def test_an_animation_that_a_media_listener_stops_is_no_reduced_motion_finding(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = (
        "<div id=m class='box turn'>Turns</div><script>"
        "const q=matchMedia('(prefers-reduced-motion: reduce)');"
        "q.addEventListener('change',()=>{m.style.animation=q.matches?'none':''})"
        "</script>"
    )
    items = motion(tmp_path, site, browser, body, KEPT_MOVING_CSS)
    assert [(item["at"], item["why"]) for item in items] == [("Turns", "endless")]


LOOP = (
    "<div id=m class=box>Looped</div><script>let x=0;const step=()=>{x=(x+1)%40;"
    "m.style.transform=`translateX(${x}px)`;requestAnimationFrame(step)};step()</script>"
)


@pytest.mark.parametrize(
    ("body", "unchecked"),
    [
        (LOOP, True),
        (
            (
                "<div id=m class=box>Animated</div><script>m.animate([{transform:'none'},"
                "{transform:'translateX(40px)'}],{duration:400,iterations:Infinity})</script>"
            ),
            True,
        ),
        (
            (
                "<div class=box style='transform:translateX(8px)'>Placed</div>"
                "<div id=m class=box>Entered</div><script>m.animate([{transform:'translateY(8px)'},"
                "{transform:'none'}],{duration:200})</script>"
            ),
            False,
        ),
        (f"<div role=status>{LOOP}</div>", False),
        (
            (
                "<div class=box style='animation:turn 1s linear infinite'>Styled</div>"
                "<style>@keyframes turn{to{transform:rotate(1turn)}}</style>"
            ),
            False,
        ),
    ],
    ids=["frame-loop", "web-animation", "still-transforms", "status-loop", "css-only"],
)
def test_motion_that_script_drives_is_reported_as_not_checked(
    tmp_path: Path, site: str, browser: ModuleType, body: str, unchecked: bool
) -> None:
    from look_facts import measured_text
    from look_records import measure_verdict

    record = measure_html(tmp_path, site, browser, body, ".box{width:100px}")
    measured = cast(dict[str, object], record["measured"])
    assert ("motion by script: not checked" in measured_text(measured)) is unchecked
    verdict = measure_verdict(tmp_path, str(record["commit"]), [str(record["sha256"])])
    assert ("motion by script not checked" in verdict[1]) is (
        unchecked and not record["findings"]
    ), verdict


PULSES = (
    "<div class=box aria-hidden=true><div class='bar skeleton-row'></div></div>"
    "<span class='box bar' data-slot=skeleton></span>"
    "<p class='box bar animate-pulse'></p>"
    "<section class='box bar loadingshimmer'></section>"
    "<i class='animate-pulse dot'></i>"
    "<div class='box animate-pulse'>Live</div>"
    "<div class='box glow'>Spinner</div>"
    "<div role=status><em class='box bar skeleton-row'></em></div>"
)
PULSES_CSS = (
    "@keyframes pulse{50%{opacity:.4}}.box{display:block;width:200px;margin:0 0 8px}.bar{height:16px;background:#ddd}"
    ".skeleton-row,[data-slot=skeleton],.animate-pulse,.loadingshimmer,.glow{animation:pulse 2s infinite}"
    ".dot{display:block;width:8px;height:8px;border-radius:4px;background:#c00}"
    "@media (prefers-reduced-motion:reduce){.unused{color:red}}"
)


def test_an_endless_finding_on_a_skeleton_names_it_and_gives_the_fix(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    items = motion(tmp_path, site, browser, PULSES, PULSES_CSS)
    fix = "a skeleton: put it inside the loading region that has role=status"
    assert sorted(
        (str(item["at"]), str(item["why"]), item.get("fix")) for item in items
    ) == [
        ("Live", "endless", None),
        ("Spinner", "endless", None),
        ("div", "endless", fix),
        ("i", "endless", None),
        ("p", "endless", fix),
        ("section", "endless", fix),
        ("span", "endless", fix),
    ]
