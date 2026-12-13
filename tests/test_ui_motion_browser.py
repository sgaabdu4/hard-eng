"""Motion rules of `browser measure`, and the share of empty space on the first screen."""

import json
from pathlib import Path
from types import ModuleType
from typing import cast

import pytest
from measure_pages import BASE, found, measure_html
from test_browser import plain_step, session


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
        (8, 0, "infinite", [[24, 32], [25, 33]], "endless"),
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
    assert [item["why"] for item in found(record, "motion-limits")] == [why]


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
    )
    items = motion(tmp_path, site, browser, body, css)
    assert sorted((str(item["at"]), str(item["why"])) for item in items) == [
        ("Adopted bar", "width"),
        ("Growing bar", "width"),
        ("Status toast", "margin-top"),
    ]


MOVING = (
    "@keyframes pulse{50%{transform:scale(1.1)}}@keyframes rise{from{translate:0 8px}}"
    ".badge,.calm,.night,.paused{display:inline-block}.badge,.calm,.paused{animation:pulse 2s ease-in-out infinite}"
    ".card{animation:rise 300ms ease-out}.spin{display:inline-block;animation:pulse 1s linear infinite}"
    "@media (prefers-color-scheme: dark){.night{animation:pulse 2s ease-in-out infinite}}"
    "@media (prefers-reduced-motion: reduce){.calm{animation:none}.paused{animation-play-state:paused}.unused{color:red}}"
)
MOVING_BODY = (
    "<span class=badge>Pulsing badge</span><span class=calm>Calm badge</span><span class=night>Night badge</span>"
    "<span class=paused>Paused badge</span><span class=badge style=visibility:hidden>Hidden badge</span>"
    "<div class=card>Rising card</div><div style=opacity:0><span class=badge>Faded slide badge</span></div>"
    "<iframe class=badge srcdoc=Frame></iframe>"
    "<div role=status><i class=spin aria-hidden=true>A</i><span>Loading</span></div>"
)


def test_an_element_that_still_moves_under_reduced_motion_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    (tmp_path / "pages" / "r.html").write_text(
        f"<!doctype html><html lang=en><title>T</title><style>{BASE}{MOVING}</style><body><main>{MOVING_BODY}</main></body>"
    )
    tab = session()
    plain_step(tmp_path, tab, "set", "viewport", "1280", "900")
    plain_step(tmp_path, tab, "open", f"{site}/r.html")
    try:
        plain_step(tmp_path, tab, "set", "media", "dark")
        assert (
            browser.browser_command(
                tmp_path, ["measure", "--session", tab, "--name", "r"]
            )
            == 0
        )
        scheme = plain_step(
            tmp_path,
            tab,
            "eval",
            "[matchMedia('(prefers-color-scheme: dark)').matches, matchMedia('(prefers-reduced-motion: reduce)').matches]",
        )
    finally:
        plain_step(tmp_path, tab, "close")
    record = json.loads((tmp_path / ".hard-eng/browser/r-1280.json").read_text())
    items = found(record, "motion-guard")
    assert sorted((item["at"], item["why"]) for item in items) == [
        ("Night badge", "reduced"),
        ("Pulsing badge", "reduced"),
        ("Rising card", "reduced"),
        ("iframe", "reduced"),
    ]
    assert json.loads(scheme) == [True, False]


OVERLAYS = (
    "<div popover=manual id=p1>Plain popover</div><div popover=manual id=p2 class=soft>Fading popover</div>"
    "<div role=menu class=menu>Plain menu</div><div role=alert class=toast>Saved alert</div>"
    "<div role=menu class=menu style='top:340px;transform:translateX(10px)'>Placed menu</div>"
    "<div role=menu class=menu style=top:380px>Snapping menu<div class=sub style=display:none></div></div>"
    "<div role=tooltip class=menu style='top:420px;animation:gone .2s'>Renamed tip</div>"
    "<div role=menu class=menu style=top:460px>Veiled menu<div class=sub style=opacity:0>Closed submenu</div></div>"
    "<script>p1.showPopover();p2.showPopover();</script>"
)
OVERLAY_CSS = (
    "[popover]{inset:auto;margin:0}#p1{top:200px;left:20px}#p2{top:200px;left:300px}"
    ".soft{transition:opacity .2s ease-out,display .2s allow-discrete}@starting-style{.soft:popover-open{opacity:0}}"
    ".sub{transition:opacity .2s ease-out}"
    ".menu{position:absolute;top:300px;left:20px;background:#fff;border:1px solid #888}"
    ".toast{position:fixed;bottom:20px;left:20px}"
)


def test_an_overlay_that_appears_with_no_motion_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    record = measure_html(tmp_path, site, browser, OVERLAYS, OVERLAY_CSS)
    assert sorted(str(item["at"]) for item in found(record, "enter-motion")) == [
        "Placed menu",
        "Plain menu",
        "Plain popover",
        "Renamed tip",
        "Snapping menu",
        "Veiled menu",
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


def test_a_layout_that_changes_under_reduced_motion_adds_no_shift(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    css = ".hero{height:400px;background:#eee}.below{height:600px;background:#ddd}@media (prefers-reduced-motion: reduce){.hero{height:40px}}"
    (tmp_path / "pages" / "h.html").write_text(
        f"<!doctype html><html lang=en><title>T</title><style>{BASE}{css}</style><body><main><div class=hero>Hero</div><div class=below>Text below the hero</div></main></body>"
    )
    tab = session()
    plain_step(tmp_path, tab, "set", "viewport", "1280", "900")
    plain_step(tmp_path, tab, "open", f"{site}/h.html")
    try:
        for name in ("h", "h2"):
            assert (
                browser.browser_command(
                    tmp_path, ["measure", "--session", tab, "--name", name]
                )
                == 0
            )
    finally:
        plain_step(tmp_path, tab, "close")
    for name in ("h", "h2"):
        record = json.loads(
            (tmp_path / f".hard-eng/browser/{name}-1280.json").read_text()
        )
        assert found(record, "layout-shift") == []
