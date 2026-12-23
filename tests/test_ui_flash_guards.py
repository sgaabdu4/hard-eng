"""Screen-flash checks of the browser measure run: a blank main area, a redrawn frame, a page-level loading state, a missing press style and an old session."""

import json
from pathlib import Path
from types import ModuleType

import pytest
from test_browser import plain_step, session
from test_ui_audit_guards import (
    measured,
    open_board,
    settled,
    until,
)
from ui_capture import PRESS_STYLE, measure_refusal
from ui_measure import LIMITS


def test_a_session_opened_with_the_old_hold_script_is_refused(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    old = tmp_path / "old-hold.js"
    old.write_text(
        "(() => { Object.defineProperty(window, '__heHold', { value: 150 }); "
        "Object.defineProperty(window, '__heRequests', { value: [] }); })()"
    )
    code, error = measure_refusal(
        tmp_path, site, browser, monkeypatch, capsys, str(old)
    )
    assert code == 1
    assert "close session" in error


ROWS = "".join(f"<p>Unit {n}B rent paid on time</p>" for n in range(12))
SPA_STYLE = (
    "body{margin:0;padding:32px 16px 0;font:16px sans-serif}"
    "header{position:fixed;top:0;left:16px}"
    "button{min-height:44px;min-width:120px;font-size:16px}"
    f"{PRESS_STYLE}"
)


def spa(tmp_path: Path, name: str, script: str, body: str = "", head: str = "") -> None:
    (tmp_path / f"pages/{name}.html").write_text(
        f"<!doctype html><html lang=en><title>Flash</title><style>{SPA_STYLE}</style>"
        f"<body>{head}<button id=go>Go</button>{body}"
        f"<main id=app><h1 style='font-size:24px;font-weight:700'>Board</h1>"
        f"{ROWS}</main>"
        f"<script>const app = document.getElementById('app'); {script}</script></body>"
    )


def flashes(
    tmp_path: Path, site: str, browser: ModuleType, name: str, *ids: str
) -> list[tuple[object, object]]:
    """Open the page, press each button once after the page is quiet and its script has set `window.done` to the press count, then read the measure findings."""
    page = session()
    open_board(tmp_path, site, page, name)
    try:
        settled(tmp_path, page)
        for count, button in enumerate(ids or ("go",), 1):
            plain_step(tmp_path, page, "click", f"#{button}")
            until(tmp_path, page, f"window.done === {count}")
        return measured(tmp_path, browser, page)
    finally:
        plain_step(tmp_path, page, "close")


def test_an_action_that_empties_main_for_two_frames_is_a_blank_main(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    spa(
        tmp_path,
        "blank",
        "document.getElementById('go').onclick = () => { app.textContent = ''; "
        "setTimeout(() => { app.textContent = 'Next page'; window.done = 1; }, 300); };",
    )
    assert flashes(tmp_path, site, browser, "blank") == [("blank-main", "main")]


def test_an_action_that_keeps_the_old_screen_until_the_next_is_ready_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    spa(
        tmp_path,
        "kept",
        "document.getElementById('go').onclick = () => setTimeout(() => "
        "{ app.innerHTML = '<p>Next page with rows</p>'; window.done = 1; }, 300);",
    )
    assert flashes(tmp_path, site, browser, "kept") == []


def test_a_replaced_main_that_is_already_full_is_not_blank(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    spa(
        tmp_path,
        "replaced",
        "document.getElementById('go').onclick = () => { const next = document.createElement('main'); "
        "next.id = 'app'; next.textContent = 'Next page with rows'; app.replaceWith(next); "
        "setTimeout(() => { window.done = 1; }, 300); };",
    )
    assert flashes(tmp_path, site, browser, "replaced") == []


def test_a_blank_main_finding_fails_the_measure_record(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    from look_records import measure_verdict

    spa(
        tmp_path,
        "blank-record",
        "document.getElementById('go').onclick = () => { app.textContent = ''; "
        "setTimeout(() => { app.textContent = 'Next page'; window.done = 1; }, 300); };",
    )
    flashes(tmp_path, site, browser, "blank-record")
    record = json.loads((tmp_path / ".hard-eng/browser/state-768.json").read_text())
    verdict, text = measure_verdict(
        tmp_path, str(record["commit"]), [str(record["sha256"])]
    )
    assert verdict == "Fail"
    assert "blank-main" in text


FULL_CANVAS = "position:fixed;inset:0;width:100vw;height:100vh"
CANVAS_PAGES = {
    "canvas-app": (FULL_CANVAS, "", "", True),
    "small-canvas": ("width:200px;height:100px", "", "", False),
    "canvas-under-text": (FULL_CANVAS, "<h1>Board</h1>", "", False),
    "canvas-then-text-on-one-path": (FULL_CANVAS, "", "<h1>Settings</h1>", False),
}


def canvas_page(canvas: str, kept: str, shown: str) -> str:
    """A Flutter web page: the scene canvas sits in an open shadow root of `flt-glass-pane`; the click removes the loading text and, a moment later, shows `shown`."""
    return (
        f"<!doctype html><html lang=en><title>Canvas</title><style>{SPA_STYLE}</style>"
        f"<body>{kept}<p id=splash>Loading the app</p><flutter-view><flt-glass-pane></flt-glass-pane></flutter-view>"
        "<button id=go aria-label=Next style='position:fixed;bottom:0;right:0'></button>"
        "<script>document.querySelector('flt-glass-pane').attachShadow({ mode: 'open' }).innerHTML = "
        f"'<canvas style=\"{canvas}\"></canvas>'; "
        "document.getElementById('go').onclick = () => { document.getElementById('splash').remove(); "
        f"setTimeout(() => document.body.insertAdjacentHTML('afterbegin', {json.dumps(shown)}), 150); "
        "setTimeout(() => { window.done = 1; }, 300); };</script></body>"
    )


@pytest.mark.parametrize("page", CANVAS_PAGES.values(), ids=CANVAS_PAGES)
def test_a_canvas_app_is_not_blank_and_its_frame_checks_are_not_checked(
    tmp_path: Path, site: str, browser: ModuleType, page: tuple[str, str, str, bool]
) -> None:
    from look_facts import measured_text
    from look_records import measure_verdict

    canvas, kept, shown, app = page
    (tmp_path / "pages/canvas.html").write_text(canvas_page(canvas, kept, shown))
    assert ("blank-main", "main") not in flashes(tmp_path, site, browser, "canvas")
    record = json.loads((tmp_path / ".hard-eng/browser/state-768.json").read_text())
    assert ("not checked: canvas app" in measured_text(record["measured"])) is app
    verdict = measure_verdict(tmp_path, str(record["commit"]), [str(record["sha256"])])
    assert ("not checked: canvas app" in verdict[1]) is app, verdict


HEADER = "<header><nav>Acme Rentals</nav></header>"


def test_a_header_redrawn_with_the_same_text_on_navigation_is_a_frame_remount(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    spa(
        tmp_path,
        "remount",
        "document.getElementById('go').onclick = () => { const old = document.querySelector('header'); "
        "const again = old.cloneNode(true); old.remove(); "
        "setTimeout(() => { document.body.prepend(again); window.done = 1; }, 150); };",
        head=HEADER,
    )
    assert flashes(tmp_path, site, browser, "remount") == [("frame-remount", "header")]


def test_a_header_swapped_in_the_same_frame_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    spa(
        tmp_path,
        "swapped",
        "document.getElementById('go').onclick = () => { const old = document.querySelector('header'); "
        "old.replaceWith(old.cloneNode(true)); setTimeout(() => { window.done = 1; }, 300); };",
        head=HEADER,
    )
    assert flashes(tmp_path, site, browser, "swapped") == []


LOADING = (
    '<div role=progressbar aria-label=Loading aria-busy=true style="width:24px;height:24px;background:#00b"></div>'
    "<p>Loading</p>"
)


def test_a_revisit_that_replaces_content_with_a_loading_state_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    spa(
        tmp_path,
        "revisit",
        "const show = (path, html) => { history.pushState({}, '', path); app.innerHTML = html; }; "
        "document.getElementById('go').onclick = () => { show('/other', '<p>Other page with rows</p>'); window.done = 1; }; "
        f"document.getElementById('back').onclick = () => {{ show('/revisit.html', '{LOADING}'); window.done = 2; }};",
        body="<button id=back>Back</button>",
    )
    assert flashes(tmp_path, site, browser, "revisit", "go", "back") == [
        ("page-loading", "/revisit.html")
    ]


def test_a_query_view_switch_back_to_a_loading_state_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    spa(
        tmp_path,
        "views",
        "const show = (path, html) => { history.pushState({}, '', path); app.innerHTML = html; }; "
        "document.getElementById('go').onclick = () => { show('/views.html?view=b', '<p>Other view with rows</p>'); window.done = 1; }; "
        f"document.getElementById('back').onclick = () => {{ show('/views.html?view=a', '{LOADING}'); window.done = 2; }};",
        body="<button id=back>Back</button>",
    )
    assert flashes(tmp_path, site, browser, "views", "go", "back") == [
        ("page-loading", "/views.html")
    ]


def test_an_action_that_keeps_the_path_and_shows_a_loading_state_is_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    spa(
        tmp_path,
        "same-path",
        f"document.getElementById('go').onclick = () => {{ app.innerHTML = '{LOADING}'; window.done = 1; }};",
    )
    assert flashes(tmp_path, site, browser, "same-path") == [
        ("page-loading", "/same-path.html")
    ]


def test_a_revisit_that_shows_cached_rows_and_refreshes_in_place_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    spa(
        tmp_path,
        "cached",
        "const home = app.innerHTML; const show = (path, html) => { history.pushState({}, '', path); app.innerHTML = html; }; "
        "document.getElementById('go').onclick = () => { show('/other', '<p>Other page with rows</p>'); window.done = 1; }; "
        "document.getElementById('back').onclick = () => { show('/cached.html', home + '<progress></progress>'); "
        "window.done = 2; };",
        body="<button id=back>Back</button>",
    )
    assert flashes(tmp_path, site, browser, "cached", "go", "back") == []


WRAP_ROWS = (
    "const rows = document.createElement('div'); rows.append(...app.childNodes); "
    "app.append(rows); "
)


def test_hidden_content_counts_neither_as_text_nor_toward_the_loading_share(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    spa(
        tmp_path,
        "hidden",
        WRAP_ROWS
        + "app.insertAdjacentHTML('beforeend', '<div hidden>' + 'x'.repeat(5000) + '</div>'); "
        "let n = 0; document.getElementById('go').onclick = () => { n++; "
        "if (n === 1) { rows.hidden = true; app.append(document.createComment('wake')); "
        "setTimeout(() => { rows.hidden = false; window.done = 1; }, 300); } "
        f"else {{ rows.hidden = true; app.insertAdjacentHTML('beforeend', '{LOADING}'); window.done = 2; }} }};",
    )
    assert flashes(tmp_path, site, browser, "hidden", "go", "go") == [
        ("blank-main", "main"),
        ("page-loading", "/hidden.html"),
    ]


def test_a_change_of_hidden_or_aria_busy_alone_wakes_the_frame_log(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    spa(
        tmp_path,
        "attrs",
        WRAP_ROWS
        + f"app.insertAdjacentHTML('beforeend', '<div id=sp hidden>{LOADING}</div>'); "
        "const sp = document.getElementById('sp'); let n = 0; "
        "document.getElementById('go').onclick = () => { n++; "
        "if (n === 1) { rows.hidden = true; setTimeout(() => { rows.hidden = false; window.done = 1; }, 300); } "
        "else { rows.hidden = true; sp.hidden = false; sp.setAttribute('aria-busy', 'true'); window.done = 2; } };",
    )
    assert flashes(tmp_path, site, browser, "attrs", "go", "go") == [
        ("blank-main", "main"),
        ("page-loading", "/attrs.html"),
    ]


def test_text_hidden_only_by_opacity_still_counts_as_text_and_is_no_blank_main(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    spa(
        tmp_path,
        "opacity",
        WRAP_ROWS
        + "let n = 0; document.getElementById('go').onclick = () => { n++; rows.style.opacity = '0'; "
        "if (n === 2) app.insertAdjacentHTML('beforeend', '<progress></progress>'); "
        "setTimeout(() => { rows.style.opacity = '1'; window.done = n; }, 300); };",
    )
    assert flashes(tmp_path, site, browser, "opacity", "go", "go") == []


def test_a_loading_state_that_is_already_below_the_share_before_the_action_is_not_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    spa(
        tmp_path,
        "early",
        "setTimeout(() => { app.innerHTML = '<p>Unit 0B rent paid on time</p>' "
        f"+ '{NAMED_BAR}'; }}, 50); "
        "document.getElementById('go').onclick = () => { "
        f"app.innerHTML = '{LOADING}' + '{NAMED_BAR}'; window.done = 1; }};",
    )
    assert flashes(tmp_path, site, browser, "early") == []


BAR = '<div role=progressbar aria-busy=true style="width:24px;height:24px;background:#00b"></div>'
NAMED_BAR = BAR.replace("role=progressbar", "role=progressbar aria-label=Refreshing")


def test_a_list_filtered_to_one_row_and_then_refreshed_in_place_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    spa(
        tmp_path,
        "refresh",
        "let n = 0; document.getElementById('go').onclick = () => { n++; "
        "if (n === 1) app.innerHTML = '<p>Unit 0B rent paid on time</p>'; "
        "else app.insertAdjacentHTML('beforeend', '<progress></progress>'); window.done = n; };",
    )
    assert flashes(tmp_path, site, browser, "refresh", "go", "go") == []


def test_a_one_frame_clear_before_a_spinner_does_not_reset_the_baseline(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    spa(
        tmp_path,
        "clear",
        "document.getElementById('go').onclick = () => { app.textContent = ''; "
        f"requestAnimationFrame(() => requestAnimationFrame(() => {{ app.innerHTML = '{LOADING}'; window.done = 1; }})); }};",
    )
    assert flashes(tmp_path, site, browser, "clear") == [
        ("page-loading", "/clear.html")
    ]


def test_a_busy_marker_from_before_the_click_does_not_hide_a_later_loading_state(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    spa(
        tmp_path,
        "route",
        f"const home = app.innerHTML; app.insertAdjacentHTML('beforeend', '{BAR}'); "
        "const show = (path, html) => { history.pushState({}, '', path); app.innerHTML = html; }; "
        "let n = 0; document.getElementById('go').onclick = () => { n++; "
        f"if (n === 1) app.innerHTML = '{LOADING}'; "
        f"else if (n === 2) app.innerHTML = home + '{BAR}'; "
        f"else if (n === 3) show('/other', '<p>Other page with rows</p>{BAR}'); "
        f"else show('/route.html', '{LOADING}'); window.done = n; }};",
    )
    assert flashes(tmp_path, site, browser, "route", "go", "go", "go", "go") == [
        ("page-loading", "/route.html"),
        ("page-loading", "/route.html"),
    ]


BONES = '<div style="height:20px;margin:8px 0;background:#e5e5e5"></div>' * 4


@pytest.mark.parametrize(
    ("name", "script", "presses", "expected"),
    [
        (
            "bones",
            (
                "const home = app.innerHTML; document.getElementById('go').onclick = () => { "
                f"app.innerHTML = '<h1>Board</h1>{BONES}'; "
                "setTimeout(() => { app.innerHTML = home; window.done = 1; }, 300); };"
            ),
            ("go",),
            [("page-loading", "/bones.html")],
        ),
        (
            "emptied",
            (
                "document.getElementById('go').onclick = () => { "
                "app.innerHTML = '<h1>Board</h1><p>No units match</p>'; window.done = 1; };"
            ),
            ("go",),
            [],
        ),
        (
            "filtered-back",
            (
                "const home = app.innerHTML; let n = 0; document.getElementById('go').onclick = () => { n++; "
                "app.innerHTML = n === 1 ? '<h1>Board</h1><p>Unit 0B rent paid on time</p>' : home; "
                "window.done = n; };"
            ),
            ("go", "go"),
            [],
        ),
        (
            "filter-then-refresh",
            (
                "const few = '<h1>Board</h1><p>Unit 0B rent paid on time</p><p>Unit 1B rent paid on time</p>'; "
                "let n = 0; document.getElementById('go').onclick = () => { n++; "
                "if (n === 1) { app.innerHTML = few; window.done = 1; } "
                f"else {{ app.innerHTML = '<h1>Board</h1>{BONES}'; "
                "setTimeout(() => { app.innerHTML = few; window.done = 2; }, 300); } };"
            ),
            ("go", "go"),
            [("page-loading", "/filter-then-refresh.html")],
        ),
    ],
    ids=["drop-and-recovery", "drop-alone", "action-between", "filter-then-refresh"],
)
def test_unmarked_placeholder_counts_by_text_drop_and_recovery(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    name: str,
    script: str,
    presses: tuple[str, ...],
    expected: list[tuple[str, str]],
) -> None:
    spa(tmp_path, name, script)
    assert flashes(tmp_path, site, browser, name, *presses) == expected


def test_no_finding_or_record_field_holds_an_address_from_a_bar_a_path_or_a_control(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    spa(
        tmp_path,
        "private",
        "let n = 0; document.getElementById('go').onclick = () => { n++; "
        "if (n === 1) { const old = document.querySelector('header'); const again = old.cloneNode(true); old.remove(); "
        "setTimeout(() => document.body.prepend(again), 150); } "
        "else if (n === 2) { history.pushState({}, '', '/people/jane@example.test'); "
        "app.innerHTML = '<p>Jane page with several rows of text</p>'.repeat(8); } "
        f"else app.innerHTML = '{LOADING}'; setTimeout(() => {{ window.done = n; }}, 300); }};",
        body="<button id=named>Mail jane@example.test</button>",
        head="<header><nav>jane@example.test</nav></header>",
    )
    page = tmp_path / "pages/private.html"
    page.write_text(page.read_text().replace(PRESS_STYLE, "a:active{opacity:.9}"))
    found = flashes(tmp_path, site, browser, "private", "go", "go", "go")
    assert sorted(map(str, found)) == sorted(
        map(
            str,
            [
                ("frame-remount", "header"),
                ("page-loading", "/people/[hidden]"),
                ("press-style", "Go"),
                ("press-style", "Mail [hidden]"),
            ],
        )
    )
    record = (tmp_path / ".hard-eng/browser/state-768.json").read_text().lower()
    assert "jane" not in record
    assert "example.test" not in record


def test_a_header_back_after_the_window_and_a_link_to_a_new_document_are_not_judged(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    gap = LIMITS["remount_window_ms"] + 300
    spa(
        tmp_path,
        "limits",
        "document.getElementById('go').onclick = () => { const old = document.querySelector('header'); "
        "const again = old.cloneNode(true); old.remove(); "
        f"setTimeout(() => {{ document.body.prepend(again); window.done = 1; }}, {gap}); }};",
        body="<a id=next href=dest.html style='display:inline-block;min-height:44px;min-width:60px'>Next</a>",
        head=HEADER,
    )
    spa(
        tmp_path,
        "dest",
        "app.textContent = ''; setTimeout(() => { app.textContent = 'Next page'; window.done = 2; }, 300);",
    )
    assert flashes(tmp_path, site, browser, "limits", "go", "next") == []


def test_both_rule_texts_state_the_one_document_and_the_remount_window_limits() -> None:
    from conftest import SOURCE

    for path in (
        ".agents/skills/he-plan/references/ux.md",
        ".agents/skills/e2e/references/browser.md",
    ):
        text = (SOURCE / path).read_text()
        assert "inside one document" in text, path
        assert f"{LIMITS['remount_window_ms'] // 1000} s" in text, path
        assert "hidden only by `opacity` counts as visible" in text, path
        assert "judged from its start" in text, path


PRESS_PAGE = (
    "<style>"
    "#t:active{transform:scale(.98)}#s:active{scale:.98}"
    ".nest{&:active{opacity:.8}}"
    "@layer base{#layer:active{background:#ccc}}"
    "@media (hover:hover){#hover:active{transform:scale(.9)}}"
    ".wrap{@media (hover:hover){&:active{transform:scale(.9)}}}"
    "@media (hover:none){#phone:active{transform:scale(.9)}}"
    "#ring:focus{outline:2px solid #00b}"
    "a.solid:active{filter:brightness(.9)}"
    "#part:active>span{opacity:.6}#inner span:active{opacity:.6}#pseudo:active::after{opacity:.6}"
    ":is(#listed:active > span,#listed:active > svg){opacity:.5}"
    ":where(#zero:active > span){opacity:.5}"
    ":is(#unlisted:hover > span,#unlisted > svg){opacity:.5}"
    "@media (min-width:3000px){#wide:active{transform:scale(.9)}}"
    "@media (max-width:3000px){#narrow:active{transform:scale(.9)}}"
    "@media (hover:none) and (min-width:3000px){#phonewide:active{transform:scale(.9)}}"
    "@media (hover:none) and (max-width:3000px){#phonenarrow:active{transform:scale(.9)}}"
    "</style>"
    "<style media='(min-width:3000px)'>#sheetwide:active{transform:scale(.9)}</style>"
    '<style>@import url("data:text/css,%23imp%3Aactive%7Btransform%3Ascale(.9)%7D") (min-width:3000px);</style>'
    '<style>@import url("data:text/css,%23impok%3Aactive%7Btransform%3Ascale(.9)%7D");</style>'
    "<button id=plain>Plain</button><button id=t>Transform</button><button id=s>Scale</button>"
    "<button id=nest class=nest>Nested</button><button id=layer>Layer</button>"
    "<button id=hover>Hover media</button><button id=wrap class=wrap>Nested hover</button>"
    "<button id=phone>Phone media</button><button id=ring>Focus ring</button>"
    "<button id=part><span>Part label</span></button>"
    "<button id=inner><span>Inner span</span></button><button id=pseudo>Pseudo part</button>"
    "<button id=listed><span>Listed part</span></button><button id=zero><span>Zero part</span></button>"
    "<button id=unlisted><span>Unlisted part</span></button>"
    "<button id=wide>Wide only</button><button id=narrow>Narrow ok</button>"
    "<button id=phonewide>Phone wide</button><button id=phonenarrow>Phone narrow</button>"
    "<button id=sheetwide>Sheet wide</button><button id=imp>Import wide</button>"
    "<button id=impok>Import ok</button>"
    "<button id=off disabled>Disabled</button><div role=button id=role>Role button</div>"
    "<a class=solid href='/x' style='display:inline-block;padding:12px;background:#124;color:#fff'>Solid link</a>"
    "<a class=loose href='/x' style='display:inline-block;padding:12px;background:#124;color:#fff'>Loose link</a>"
    "<a href='/x'>Text link</a>"
)


def test_press_style_reads_active_rules_as_a_phone_does(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    (tmp_path / "pages/press.html").write_text(
        "<!doctype html><html lang=en><title>Press</title>"
        "<style>body{margin:0;padding:0 16px;font:16px sans-serif}button,[role=button]{display:block;min-height:44px;min-width:120px}</style>"
        f"<body><main><h1 style='font-size:24px;font-weight:700'>Press</h1>{PRESS_PAGE}</main></body>"
    )
    name = session()
    open_board(tmp_path, site, name, "press")
    try:
        found = {
            at
            for rule, at in measured(tmp_path, browser, name)
            if rule == "press-style"
        }
    finally:
        plain_step(tmp_path, name, "close")
    assert found == {
        "Plain",
        "Hover media",
        "Nested hover",
        "Focus ring",
        "Role button",
        "Loose link",
        "Inner span",
        "Unlisted part",
        "Wide only",
        "Phone wide",
        "Sheet wide",
        "Import wide",
    }


def test_press_and_svg_have_one_stylesheet_rule_walk() -> None:
    from ui_flash import PRESS_STYLE_JS
    from ui_view_svg import SVG_PAINT_JS

    assert "sheet.cssRules" in PRESS_STYLE_JS
    assert ".cssRules" not in SVG_PAINT_JS


FLASHES = ("blank-main", "frame-remount", "page-loading")


def flash_only(found: list[tuple[object, object]]) -> list[tuple[object, object]]:
    return [item for item in found if item[0] in FLASHES]


SIDE = "<aside id=side><a href=#a>Units</a></aside>"
TABS = "<div role=tablist id=views><button role=tab>Open</button></div>"
REMOUNT = (
    "const part = document.querySelector('SELECTOR'); const home = part.parentElement; "
    "const next = part.nextSibling; document.getElementById('go').onclick = () => { "
    "part.remove(); setTimeout(() => { home.insertBefore(part, next); window.done = 1; }, 150); };"
)


@pytest.mark.parametrize(
    ("name", "selector", "head", "inside", "expected"),
    [
        ("side", "aside", SIDE, "", [("frame-remount", "aside#side")]),
        ("tabs", "[role=tablist]", "", TABS, [("frame-remount", "tablist#views")]),
        ("note", "aside", "", SIDE, []),
        ("sheet", "[role=tablist]", f"<div role=dialog>{TABS}</div>", "", []),
    ],
    ids=["side-bar", "tab-list", "aside-in-main", "tab-list-in-a-dialog"],
)
def test_a_side_bar_or_a_tab_list_that_goes_away_and_comes_back_is_a_frame_remount(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    name: str,
    selector: str,
    head: str,
    inside: str,
    expected: list[tuple[str, str]],
) -> None:
    script = f"app.insertAdjacentHTML('beforeend', '{inside}'); " if inside else ""
    spa(tmp_path, name, script + REMOUNT.replace("SELECTOR", selector), head=head)
    assert flash_only(flashes(tmp_path, site, browser, name)) == expected


def test_a_side_bar_closed_and_opened_again_by_two_presses_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    spa(
        tmp_path,
        "drawer",
        "const part = document.querySelector('aside'); let n = 0; "
        "document.getElementById('go').onclick = () => { n++; "
        "if (n === 1) part.remove(); else document.body.prepend(part); window.done = n; };",
        head=SIDE,
    )
    assert flash_only(flashes(tmp_path, site, browser, "drawer", "go", "go")) == []


BLOCK = "".join(
    f"<p>Notice {n}: the office is open on each week day</p>" for n in range(30)
)
ROWS_OF = (
    "Array.from({ length: 4 }, (_, n) => `<p>Lease ${n} ends in May</p>`).join('')"
)
SECTION = (
    f"const rows = {ROWS_OF}; const bones = '{BONES}'; "
    "app.insertAdjacentHTML('afterbegin', '<section><h2>Leases</h2><div id=list></div></section>'); "
    "const list = document.getElementById('list'); list.innerHTML = rows; "
    "let n = 0; document.getElementById('go').onclick = () => { n++; CHANGE };"
)
LATER = "setTimeout(() => { list.innerHTML = rows; window.done = n; }, 300);"


@pytest.mark.parametrize(
    ("name", "change", "expected"),
    [
        (
            "paged",
            f"list.innerHTML = bones; {LATER}",
            [("page-loading", "/paged.html")],
        ),
        (
            "kept-rows",
            "list.insertAdjacentHTML('afterbegin', '<progress></progress>'); " + LATER,
            [],
        ),
        ("emptied", "list.innerHTML = '<p>None</p>'; window.done = n;", []),
        (
            "later-change",
            "setTimeout(() => { list.innerHTML = bones; " + LATER + " }, 1500);",
            [],
        ),
        (
            "next-part",
            f"history.pushState({{}}, '', '/next-part/2'); list.innerHTML = bones; {LATER}",
            [],
        ),
    ],
)
def test_a_section_that_shows_a_placeholder_inside_a_long_main_is_a_page_loading(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    name: str,
    change: str,
    expected: list[tuple[str, str]],
) -> None:
    script = SECTION.replace("CHANGE", change).replace(
        "<div id=list></div>",
        "<div id=list></div><button onclick=\"document.getElementById(\\'go\\').click()\">Next</button>",
    )
    spa(
        tmp_path,
        name,
        script + f"app.insertAdjacentHTML('beforeend', '{BLOCK}');",
    )
    page = session()
    open_board(tmp_path, site, page, name)
    try:
        settled(tmp_path, page)
        plain_step(tmp_path, page, "click", "section button")
        until(tmp_path, page, "window.done === 1")
        assert flash_only(measured(tmp_path, browser, page)) == expected
    finally:
        plain_step(tmp_path, page, "close")


TAB_PAGE = (
    (
        "const rows = ROWS; const bones = 'BONES'; "
        "app.innerHTML = '<div role=tablist><button role=tab id=a aria-controls=pa aria-selected=true>Leases</button>"
        "<button role=tab id=b aria-controls=pb aria-selected=false>Repairs</button></div>"
        "<div id=slot><div role=tabpanel id=pa></div></div>BLOCK'; "
        "const slot = document.getElementById('slot'); slot.firstChild.innerHTML = rows; "
        "const made = (id) => { const p = document.createElement('div'); p.role = 'tabpanel'; p.id = id; p.innerHTML = rows; return p; }; "
        "const kept = { pa: slot.firstChild, pb: made('pb') }; "
        "let n = 0; const choose = (tab) => { n++; const id = tab.getAttribute('aria-controls'); "
        "for (const t of document.querySelectorAll('[role=tab]')) t.setAttribute('aria-selected', t === tab); CHANGE }; "
        "for (const t of document.querySelectorAll('[role=tab]')) t.onclick = () => choose(t);"
    )
    .replace("ROWS", ROWS_OF)
    .replace("BONES", BONES)
    .replace("BLOCK", BLOCK)
)
REMADE = "slot.replaceChildren(made(id)); window.done = n;"
MOVED = "slot.replaceChildren(kept[id]); window.done = n;"


@pytest.mark.parametrize(
    ("name", "change", "presses", "expected"),
    [
        (
            "bones-in-a-tab",
            (
                "slot.innerHTML = bones; "
                "setTimeout(() => { slot.replaceChildren(made(id)); window.done = n; }, 300);"
            ),
            ("b",),
            [("page-loading", "/bones-in-a-tab.html")],
        ),
        (
            "made-again",
            REMADE,
            ("b", "a"),
            [("frame-remount", "tabpanel#pa")],
        ),
        (
            "icon-in-a-tab",
            (
                "slot.innerHTML = '<svg width=24 height=24><circle cx=12 cy=12 r=9 /></svg>'; "
                "setTimeout(() => { slot.replaceChildren(made(id)); window.done = n; }, 300);"
            ),
            ("b",),
            [("page-loading", "/icon-in-a-tab.html")],
        ),
        ("first-visit", REMADE, ("b",), []),
        (
            "kept-hidden",
            (
                "if (!kept[id].isConnected) slot.append(kept[id]); "
                "for (const p of slot.children) p.hidden = p !== kept[id]; window.done = n;"
            ),
            ("b", "a"),
            [],
        ),
        (
            "one-panel",
            "slot.firstChild.id = id; slot.firstChild.innerHTML = rows; window.done = n;",
            ("b", "a"),
            [],
        ),
        ("kept-detached", MOVED, ("b", "a"), []),
        (
            "kept-detached-late",
            f"setTimeout(() => {{ {MOVED} }}, 200);",
            ("b", "a"),
            [],
        ),
        (
            "made-again-late",
            f"setTimeout(() => {{ {REMADE} }}, 200);",
            ("b", "a"),
            [("frame-remount", "tabpanel#pa")],
        ),
        (
            "fade-in",
            (
                "const p = made(id); p.style.opacity = 0; slot.replaceChildren(p); "
                "setTimeout(() => { p.style.opacity = 1; window.done = n; }, 300);"
            ),
            ("b",),
            [],
        ),
    ],
    ids=[
        "placeholder",
        "made-again",
        "icon-placeholder",
        "first-visit",
        "kept-hidden",
        "one-panel",
        "kept-detached",
        "kept-detached-late",
        "made-again-late",
        "fade-in",
    ],
)
def test_a_tab_panel_is_judged_on_its_own_and_kept_on_the_way_back(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    name: str,
    change: str,
    presses: tuple[str, ...],
    expected: list[tuple[str, str]],
) -> None:
    spa(tmp_path, name, TAB_PAGE.replace("CHANGE", change))
    assert flash_only(flashes(tmp_path, site, browser, name, *presses)) == expected


UNIT_TABS = "<div role=tablist id=views><button role=tab>Overview</button></div>"


@pytest.mark.parametrize(
    ("name", "wait"), [("next-unit", 0), ("next-unit-late", 100)], ids=["now", "late"]
)
def test_a_tab_list_of_another_path_is_no_frame_remount(
    tmp_path: Path, site: str, browser: ModuleType, name: str, wait: int
) -> None:
    spa(
        tmp_path,
        name,
        f"const list = '{UNIT_TABS}'; const home = app.innerHTML; "
        "app.insertAdjacentHTML('beforeend', list); "
        "document.getElementById('go').onclick = () => { history.pushState({}, '', '/unit/2'); "
        "setTimeout(() => { document.getElementById('views').remove(); "
        "setTimeout(() => { app.insertAdjacentHTML('beforeend', list); window.done = 1; }, 150); "
        f"}}, {wait}); }};",
    )
    assert flash_only(flashes(tmp_path, site, browser, name)) == []


FORM = (
    "<section><h2>Contact</h2><div id=form><p>We reply within two working days "
    "to each message that you send to the office of this building.</p></div>"
    "<button id=send>Send</button></section>"
)
ARTICLE = "<article><p>Lease of flat one ends in May of this year</p><button id=send>Dismiss</button></article>"
NEXT_ARTICLE = "<article><p>Lease of flat two ends in June of this year</p></article>"


@pytest.mark.parametrize(
    ("name", "inside", "change", "expected"),
    [
        (
            "sent",
            FORM,
            (
                "const f = document.getElementById('form'); const held = f.innerHTML; "
                "f.innerHTML = '<p>Message sent</p>'; "
                "setTimeout(() => { f.innerHTML = held; window.done = 1; }, 300);"
            ),
            [],
        ),
        (
            "sent-over-main",
            "<button id=send>Send</button>",
            (
                "const held = app.innerHTML; app.innerHTML = '<h1>Board</h1><p>Message sent</p>'; "
                "setTimeout(() => { app.innerHTML = held; window.done = 1; }, 300);"
            ),
            [],
        ),
        (
            "dismissed",
            f"<div id=list>{ARTICLE}</div>",
            (
                "const list = document.getElementById('list'); list.querySelector('article').remove(); "
                f"setTimeout(() => {{ list.innerHTML = '{NEXT_ARTICLE}'; window.done = 1; }}, 300);"
            ),
            [],
        ),
        (
            "spoken-loading",
            FORM,
            (
                "const f = document.getElementById('form'); const held = f.innerHTML; "
                f"f.innerHTML = '{BONES}<span>Loading</span>'; "
                "setTimeout(() => { f.innerHTML = held; window.done = 1; }, 300);"
            ),
            [("page-loading", "/spoken-loading.html")],
        ),
        (
            "article-bones",
            (
                "<article><p>Lease of flat one</p><div id=form><p>The rent is due on the first "
                "day of each month and is paid in full by bank transfer to the office.</p></div>"
                "<button id=send>Next</button></article>"
            ),
            (
                "const f = document.getElementById('form'); const held = f.innerHTML; "
                f"f.innerHTML = '{BONES}'; "
                "setTimeout(() => { f.innerHTML = held; window.done = 1; }, 300);"
            ),
            [("page-loading", "/article-bones.html")],
        ),
    ],
)
def test_a_drop_that_shows_new_words_or_removes_its_article_is_no_placeholder(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    name: str,
    inside: str,
    change: str,
    expected: list[tuple[str, str]],
) -> None:
    block = "" if name == "sent-over-main" else BLOCK
    spa(
        tmp_path,
        name,
        f"app.insertAdjacentHTML('beforeend', `{inside}{block}`); "
        f"document.getElementById('send').onclick = () => {{ {change} }};",
    )
    assert flash_only(flashes(tmp_path, site, browser, name, "send")) == expected


PATHS = (
    f"const rows = {ROWS_OF}; const bones = '{BONES}'; "
    "app.insertAdjacentHTML('beforeend', `<section><button id=x>B</button><button id=y>A</button>"
    f"<div id=list></div></section>{BLOCK}`); "
    "const list = document.getElementById('list'); list.innerHTML = rows; let n = 0; "
    "history.replaceState({}, '', '/p/a'); "
    "const show = (path) => { n++; history.pushState({}, '', path); list.innerHTML = bones; "
    "setTimeout(() => { list.innerHTML = rows; window.done = n; }, 300); }; "
    "document.getElementById('x').onclick = () => show('/p/b'); "
    "document.getElementById('y').onclick = () => show('/p/a');"
)


@pytest.mark.parametrize(
    ("name", "presses", "expected"),
    [
        ("first-part", ("x",), []),
        ("revisited-part", ("x", "y"), [("page-loading", "/p/a")]),
    ],
)
def test_a_section_placeholder_on_a_path_seen_before_is_a_page_loading(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    name: str,
    presses: tuple[str, ...],
    expected: list[tuple[str, str]],
) -> None:
    spa(tmp_path, name, PATHS)
    assert flash_only(flashes(tmp_path, site, browser, name, *presses)) == expected
