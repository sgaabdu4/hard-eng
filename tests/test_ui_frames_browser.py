"""A cross-origin frame is one opaque box: `browser measure` judges its outer box only, and `browser capture` finishes while the frame holds a connection open."""

import json
import threading
from collections.abc import Generator
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from types import ModuleType
from typing import cast

import pytest
from measure_pages import SCALE, found, measure_page_text
from test_browser import plain_step, session, stay_quiet

STYLE = "body{margin:0;font:16px/1.5 system-ui,sans-serif;color:#1d1d1f;background:#fff}main{padding:24px}h1,p{margin:0 0 16px}"
FAULTS_CSS = (
    ".pale{color:#c8c8c8}.off{margin-left:4px}"
    "@keyframes grow{from{height:40px}to{height:120px}}"
    ".grow{background:#eee;animation:grow 1.5s ease-out infinite alternate}"
)
FAULTS = (
    f"<!doctype html><html lang=en><title>Card form</title><style>{STYLE}{FAULTS_CSS}</style>"
    "<body><main><p>Card number field</p><p class=off>Expiry date field</p>"
    "<p class=pale>Security code hint</p><div class=grow>Growing panel</div></main>"
    "<script>HOLD</script></body></html>"
)
SCRIPT_CHAIN = 5
RESIZE = (
    "const frame = document.querySelector('iframe');"
    "frame.style.setProperty('transition', 'height 1s ease-out', 'important');"
    "requestAnimationFrame(() => frame.style.setProperty('height', '200px', 'important'));"
)
CARD_LIBRARY = (
    "const make = (tag, style, props) => { const el = Object.assign(document.createElement(tag), props);"
    " el.setAttribute('style', style); return el; };"
    "const wrap = make('div', 'margin:-4px!important;padding:0!important;border:none!important;"
    "display:block!important;background:transparent!important;position:relative!important;"
    "transition:height .35s!important', { className: '__PrivateStripeElement' });"
    "const input = make('input', 'border:none!important;display:block!important;position:absolute!important;"
    "height:1px!important;top:-1px!important;left:0!important;margin:0!important;width:100%!important;"
    "opacity:0!important;pointer-events:none!important', { className: '__PrivateStripeElement-input' });"
    "input.setAttribute('aria-hidden', 'true');"
    "wrap.append(make('iframe', 'border:none!important;margin:0!important;padding:0!important;width:100%;"
    "display:block!important;height:44px;opacity:1;transition:height .35s ease,opacity .4s ease .1s',"
    " { title: 'Secure card input', src: 'FRAME_URL' }), input);"
    "document.getElementById('card').append(wrap);"
    "const hidden = make('iframe', 'border:none!important;width:1px!important;min-width:100%!important;"
    "display:block!important;visibility:hidden!important;position:fixed!important;height:1px!important',"
    " { src: 'FRAME_URL', tabIndex: -1 });"
    "hidden.setAttribute('aria-hidden', 'true'); document.body.append(hidden);"
)


def chain_step(step: int, last: int = SCRIPT_CHAIN) -> str:
    """A script that loads the next step after it, and adds the total at the last step."""
    if step < last:
        return (
            "document.head.append(Object.assign(document.createElement('script'),"
            f" {{ src: new URL('/step{step + 1}.js', document.currentScript.src).href }}));"
        )
    return (
        "document.querySelector('main').append(Object.assign("
        "document.createElement('p'), { id: 'total', textContent: 'Order total ready' }));"
    )


class Provider(BaseHTTPRequestHandler):
    released = threading.Event()
    chain = SCRIPT_CHAIN
    pause = 0.3

    def do_GET(self) -> None:
        if self.path == "/hold":
            self.released.wait(120)
        if self.path == "/slow":
            self.released.wait(1.5)
        step = self.path.removeprefix("/step").removesuffix(".js")
        if step.isdigit() or self.path == "/gone.js":
            self.released.wait(self.pause)
        body = {
            "/form.html": FAULTS.replace("HOLD", "fetch('/hold')"),
            "/slow": "Order total ready",
        }.get(self.path, chain_step(int(step), self.chain) if step.isdigit() else "")
        try:
            self.send_response(200 if body else 404 if self.path == "/gone.js" else 204)
            kind = "text/javascript" if step.isdigit() else "text/html"
            self.send_header("Content-Type", kind)
            self.send_header("Access-Control-Allow-Origin", "*")
            self.end_headers()
            self.wfile.write(body.encode())
        except (BrokenPipeError, ConnectionResetError):
            return


@pytest.fixture
def provider(monkeypatch: pytest.MonkeyPatch) -> Generator[str]:
    monkeypatch.setattr(Provider, "log_message", stay_quiet)
    Provider.released = threading.Event()
    server = ThreadingHTTPServer(("127.0.0.1", 0), Provider)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    yield f"http://127.0.0.1:{server.server_port}"
    Provider.released.set()
    server.shutdown()
    server.server_close()


def host_page(frame_url: str, script: str = RESIZE) -> str:
    return (
        f"<!doctype html><html lang=en><title>Checkout</title><style>{STYLE}"
        "iframe{display:block;width:100%;max-width:320px;height:160px;border:0}"
        "</style><body><main><h1>Checkout</h1><p>Pay for your order below.</p>"
        f"<iframe title='Card form' src='{frame_url}'></iframe></main>"
        f"<script>{script}</script></body></html>"
    )


def card_form(frame_url: str, mount: str = "", field: str = "") -> str:
    """A checkout page whose card library mounts a wrapper 4 px outside the project's mount div, with the frame and a hidden input in it, and two hidden frames at the page end."""
    return (
        f"<!doctype html><html lang=en><title>Checkout</title><style>{STYLE}"
        f".mount{{margin:0 0 16px;{mount}}}</style><body><main><h1>Checkout</h1>"
        f"<p>Pay for your order below.</p><p>Card details</p><div id=card class=mount></div>{field}"
        f"<p>Your card is charged once.</p></main><iframe hidden title='Payment controller' src='{frame_url}'></iframe>"
        f"<script>{CARD_LIBRARY.replace('FRAME_URL', frame_url)}</script></body></html>"
    )


def cross_site(provider: str) -> str:
    return f"{provider.replace('127.0.0.1', 'localhost')}/form.html"


def findings(record: dict[str, object]) -> list[dict[str, object]]:
    return cast(list[dict[str, object]], record["findings"])


def two_states(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    page: str,
    between: str = "",
    probe: str = "null",
    width: int = 1280,
) -> tuple[list[dict[str, object]], list[object]]:
    """Two measure records in one session, with the `between` script run after the first; the first one's capture leaves a holder in place of each frame. Also the JSON value of `probe` before each measure and after the second."""
    (tmp_path / "pages/checkout.html").write_text(page)
    (tmp_path / "DESIGN.md").write_text(SCALE)
    tab = session()
    plain_step(tmp_path, tab, "set", "viewport", str(width), "900")
    plain_step(tmp_path, tab, "open", f"{site}/checkout.html")
    seen = []
    try:
        for name in ("first", "second"):
            seen.append(plain_step(tmp_path, tab, "eval", f"JSON.stringify({probe})"))
            assert (
                browser.browser_command(
                    tmp_path, ["measure", "--session", tab, "--name", name]
                )
                == 0
            )
            if name == "first" and between:
                plain_step(tmp_path, tab, "eval", between)
        seen.append(plain_step(tmp_path, tab, "eval", f"JSON.stringify({probe})"))
    finally:
        plain_step(tmp_path, tab, "close")
    records = [
        json.loads((tmp_path / f".hard-eng/browser/{name}-{width}.json").read_text())
        for name in ("first", "second")
    ]
    return records, [json.loads(json.loads(value)) for value in seen]


def measure_twice(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    page: str,
    holders: int,
    width: int = 1280,
) -> list[list[dict[str, object]]]:
    """The findings of two measures in one session, with `holders` holders before the second."""
    count = "document.querySelectorAll('[data-hard-eng-frame]').length"
    records, seen = two_states(tmp_path, site, browser, page, probe=count, width=width)
    assert seen[:2] == [0, holders]
    return [findings(record) for record in records]


def rule_items(
    states: list[list[dict[str, object]]], rule: str
) -> list[list[dict[str, object]]]:
    return [[item for item in state if item["rule"] == rule] for state in states]


def test_measure_reports_nothing_from_a_cross_origin_frame_or_its_own_resize(
    tmp_path: Path, site: str, browser: ModuleType, provider: str
) -> None:
    record = measure_page_text(
        tmp_path, site, browser, host_page(f"{provider}/form.html")
    )
    assert findings(record) == []


def test_a_cross_origin_frame_is_still_judged_by_its_outer_box(
    tmp_path: Path, site: str, browser: ModuleType, provider: str
) -> None:
    page = host_page(f"{provider}/form.html").replace(
        "border:0}", "border:1px solid #8a8a8a;margin-left:4px}"
    )
    record = measure_page_text(tmp_path, site, browser, page)
    assert {str(item["rule"]) for item in findings(record)} == {"near-edge"}


def test_the_same_faults_on_the_projects_own_page_are_found(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    record = measure_page_text(tmp_path, site, browser, FAULTS.replace("HOLD", ""))
    rules = {str(item["rule"]) for item in findings(record)}
    assert {"near-edge", "contrast", "motion-limits"} <= rules


def test_a_same_origin_frame_keeps_its_resize_and_axe_findings(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    (tmp_path / "pages/own.html").write_text(
        f"<!doctype html><html lang=en><title>Own</title><style>{STYLE}{FAULTS_CSS}</style>"
        "<body><p class=pale>Own form hint</p></body></html>"
    )
    record = measure_page_text(tmp_path, site, browser, host_page("/own.html"))
    assert sorted(str(item.get("why")) for item in found(record, "motion-limits")) == [
        "duration",
        "height",
    ]
    assert [item["check"] for item in found(record, "contrast")] == ["color-contrast"]


@pytest.mark.parametrize("width", [390, 768, 1280])
def test_the_card_form_gives_no_frame_finding_in_either_page_state(
    tmp_path: Path, site: str, browser: ModuleType, provider: str, width: int
) -> None:
    page = card_form(cross_site(provider))
    assert measure_twice(tmp_path, site, browser, page, 3, width) == [[], []]


def test_a_project_transition_on_the_frame_mount_is_found(
    tmp_path: Path, site: str, browser: ModuleType, provider: str
) -> None:
    page = card_form(cross_site(provider), mount="transition:height .3s")
    mount = {"rule": "motion-limits", "at": "div", "why": "height", "ms": 300}
    states = measure_twice(tmp_path, site, browser, page, 3)
    assert rule_items(states, "motion-limits") == [[mount], [mount]]
    assert rule_items(states, "motion-guard") == [[{"rule": "motion-guard"}]] * 2


def test_a_frame_mount_off_the_text_edge_is_found(
    tmp_path: Path, site: str, browser: ModuleType, provider: str
) -> None:
    page = card_form(cross_site(provider), mount="margin-left:4px")
    edge = {
        "rule": "near-edge",
        "group": "box",
        "edges": [24, 28],
        "at": "div",
        "selector": "div",
        "with": "Your card is charged once.",
        "with_selector": "p",
        "limit": [2, 16],
    }
    assert measure_twice(tmp_path, site, browser, page, 3) == [[edge], [edge]]


def test_a_frame_holder_beside_project_text_leaves_its_parent_judged(
    tmp_path: Path, site: str, browser: ModuleType, provider: str
) -> None:
    field = (
        "<div style='transition:height .3s'>Billing card<iframe title='Billing card'"
        " style='display:block;border:0;width:320px;height:44px;transition:height .35s'"
        f" src='{cross_site(provider)}'></iframe></div>"
    )
    page = card_form(cross_site(provider), field=field)
    parent = {"rule": "motion-limits", "at": "Billing card", "why": "height", "ms": 300}
    states = measure_twice(tmp_path, site, browser, page, 4)
    assert rule_items(states, "motion-limits") == [[parent], [parent]]
    assert [sorted(str(item["rule"]) for item in state) for state in states] == [
        ["motion-guard", "motion-limits"]
    ] * 2


def test_a_same_origin_frame_in_the_same_wrapper_keeps_its_findings(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    (tmp_path / "pages/own.html").write_text(
        f"<!doctype html><html lang=en><title>Own</title><style>{STYLE}</style>"
        "<body><p>Own card form</p></body></html>"
    )
    states = measure_twice(tmp_path, site, browser, card_form("/own.html"), 0)
    assert [
        sorted(str(item["at"]) for item in state)
        for state in rule_items(states, "motion-limits")
    ] == [["div", "iframe"]] * 2


MARKS = "[...document.querySelectorAll('[data-hard-eng-frame]')].map((h) => h.dataset.hardEngFrame)"


def test_a_frame_that_comes_after_capture_and_points_to_another_site_is_a_frame_box(
    tmp_path: Path, site: str, browser: ModuleType, provider: str
) -> None:
    url = cross_site(provider)
    (tmp_path / "pages/own.html").write_text(
        "<!doctype html><title>Own</title><p>Own</p>"
    )
    page = (
        card_form(url)
        .replace(
            f"<script>{CARD_LIBRARY.replace('FRAME_URL', url)}</script>",
            f"<script>window.mountCard = () => {{ {CARD_LIBRARY.replace('FRAME_URL', url)} }};</script>",
        )
        .replace(
            "<p>Your card",
            "<div class=video><div style='transition:height .35s'><iframe id=tour title='Tour'"
            " style='display:block;width:320px;height:180px;border:0'></iframe></div></div><p>Your card",
        )
    )
    later = (
        f"window.mountCard(); document.getElementById('tour').src = '{url}';"
        " for (const [key, value] of [['src', '/own.html'], ['srcdoc', '<p>Note</p>']]) {"
        " const frame = Object.assign(document.createElement('iframe'), { title: 'Own', [key]: value });"
        " frame.setAttribute('style', 'display:block;width:320px;height:80px;border:0');"
        " document.querySelector('main').append(frame); }"
    )
    records, marks = two_states(tmp_path, site, browser, page, later, MARKS)
    assert marks[1:] == [["opaque", "opaque", "", "opaque", "opaque"]] * 2
    assert findings(records[1]) == []


def plain_page(body: str) -> str:
    return (
        f"<!doctype html><html lang=en><title>Menu</title><style>{STYLE}</style>"
        f"<body><main><h1>Menu</h1><p>Our dishes this week.</p>{body}</main></body></html>"
    )


def test_a_wrapper_around_an_embed_is_judged_before_and_after_capture(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    (tmp_path / "pages/menu.pdf").write_bytes(b"%PDF-1.4\n%%EOF\n")
    page = plain_page(
        "<div class=pdf><div class=inner style='margin-left:4px'><embed src='/menu.pdf'"
        " style='display:block;width:320px;height:160px;border:1px solid #8a8a8a'></div></div>"
    )
    states = measure_twice(tmp_path, site, browser, page, 1)
    edges = [
        [item["edges"] for item in state] for state in rule_items(states, "near-edge")
    ]
    assert edges == [[[24, 28]]] * 2


def test_an_untitled_frame_in_a_project_wrapper_keeps_its_frame_title_finding(
    tmp_path: Path, site: str, browser: ModuleType, provider: str
) -> None:
    page = plain_page(
        f"<div class=video><iframe src='{cross_site(provider)}'"
        " style='display:block;width:320px;height:180px;border:0'></iframe></div>"
    )
    first = measure_twice(tmp_path, site, browser, page, 1)[0]
    assert [item.get("check") for item in first] == ["frame-title"]


def test_project_text_beside_the_frame_group_keeps_its_contrast_finding(
    tmp_path: Path, site: str, browser: ModuleType, provider: str
) -> None:
    page = card_form(
        cross_site(provider), field="<p style='color:#c8c8c8'>Card help</p>"
    )
    states = measure_twice(tmp_path, site, browser, page, 3)
    assert [[item["rule"] for item in state] for state in states] == [["contrast"]] * 2
    assert states[0] == states[1]


def test_capture_shows_no_holder_for_a_frame_the_page_hides(
    tmp_path: Path, site: str, browser: ModuleType, provider: str
) -> None:
    url = cross_site(provider)
    page = card_form(url).replace(
        "</main>",
        f"</main><iframe width=0 height=0 style='border:0' title='Pixel' src='{url}'></iframe>",
    )
    (tmp_path / "pages/checkout.html").write_text(page)
    (tmp_path / "DESIGN.md").write_text(SCALE)
    tab = session()
    plain_step(tmp_path, tab, "open", f"{site}/checkout.html")
    try:
        assert (
            browser.browser_command(
                tmp_path, ["measure", "--session", tab, "--name", "t"]
            )
            == 0
        )
        shown = plain_step(
            tmp_path,
            tab,
            "eval",
            "JSON.stringify([...document.querySelectorAll('[data-hard-eng-frame]')].map((h) =>"
            " h.checkVisibility({ visibilityProperty: true }) && h.getBoundingClientRect().height > 0))",
        )
    finally:
        plain_step(tmp_path, tab, "close")
    assert json.loads(json.loads(shown)) == [True, False, False, False]


def test_text_beside_a_frame_keeps_its_name_and_facts_after_capture(
    tmp_path: Path, site: str, browser: ModuleType, provider: str
) -> None:
    page = plain_page(
        "<div style='font-size:10px'>Billing card<iframe title='Billing card'"
        f" style='display:block;border:0;width:320px;height:44px' src='{cross_site(provider)}'></iframe>Saved</div>"
    )
    records, _ = two_states(tmp_path, site, browser, page)
    small = {"rule": "text-size", "at": "Billing card\nSaved", "px": 10}
    assert [findings(record) for record in records] == [[small], [small]]
    assert records[0]["measured"] == records[1]["measured"]


MAP = (
    "<div class=map style='aspect-ratio:16/9'><div style='height:100%;transition:height .35s'>"
    "<iframe title='Map' src='URL' style='display:block;width:100%;height:100%;border:0'></iframe></div></div>"
)
CLOSED = {
    "details": (
        "<details><summary>Where it is</summary>MAP</details>",
        "document.querySelector('details').open = true",
    ),
    "dialog": (
        (
            "<style>dialog{transition:opacity .2s ease-out}@starting-style{dialog[open]{opacity:0}}"
            "@media (prefers-reduced-motion: reduce){dialog{transition:none}}</style><dialog>MAP</dialog>"
        ),
        "document.querySelector('dialog').show()",
    ),
    "tab panel": (
        "<div role=tabpanel hidden>MAP</div>",
        "document.querySelector('[role=tabpanel]').hidden = false",
    ),
}


@pytest.mark.parametrize("closed", sorted(CLOSED))
def test_a_frame_in_a_closed_part_shows_its_holder_when_a_later_step_opens_it(
    tmp_path: Path, site: str, browser: ModuleType, provider: str, closed: str
) -> None:
    body, opener = CLOSED[closed]
    video = "<iframe width=560 height=315 style='border:0' title='Video' src='URL'></iframe>"
    page = plain_page(
        body.replace("MAP", (MAP + video).replace("URL", cross_site(provider)))
    )
    sizes = (
        "[...document.querySelectorAll('[data-hard-eng-frame]')].map((h, i) => {"
        " const b = h.getBoundingClientRect(); return i ? [Math.round(b.width), Math.round(b.height)] : b.height > 1; })"
    )
    records, seen = two_states(tmp_path, site, browser, page, opener, sizes)
    assert seen[1:] == [[True, [560, 315]]] * 2
    assert findings(records[1]) == []


def test_a_holder_follows_how_the_page_hides_its_frame(
    tmp_path: Path, site: str, browser: ModuleType, provider: str
) -> None:
    url = cross_site(provider)
    shape = "display:block;width:320px;height:60px;border:0"
    page = plain_page(
        f"<iframe hidden title='A' src='{url}'></iframe>"
        f"<iframe width=0 height=0 style='border:0' title='B' src='{url}'></iframe>"
        f"<iframe style='visibility:hidden;{shape}' title='C' src='{url}'></iframe>"
        f"<iframe style='opacity:0;{shape}' title='D' src='{url}'></iframe><p id=after>After</p>"
    )
    probe = (
        "[[...document.querySelectorAll('[data-hard-eng-frame]')].map((h) => { const b = h.getBoundingClientRect();"
        " return [h.getClientRects().length > 0, Math.round(b.width), Math.round(b.height)]; }),"
        " document.getElementById('after').getBoundingClientRect().top]"
    )
    _, seen = two_states(tmp_path, site, browser, page, probe=probe)
    first, second = seen[:2]
    assert isinstance(first, list) and isinstance(second, list)
    holders = [[False, 0, 0], [True, 0, 0], [True, 320, 60], [True, 320, 60]]
    assert second == [holders, first[1]]


def capture(
    tmp_path: Path, site: str, browser: ModuleType, page: str, *rings: str
) -> int:
    (tmp_path / "pages/checkout.html").write_text(page)
    (tmp_path / "DESIGN.md").write_text(SCALE)
    ringed = [word for ring in rings for word in ("--ring", ring)]
    return browser.browser_command(
        tmp_path, ["capture", f"{site}/checkout.html", "--session", session(), *ringed]
    )


def test_capture_finishes_while_a_cross_origin_frame_holds_a_connection_open(
    tmp_path: Path, site: str, browser: ModuleType, provider: str
) -> None:
    assert capture(tmp_path, site, browser, host_page(f"{provider}/form.html")) == 0
    records = sorted((tmp_path / ".hard-eng/browser").glob("capture-*.json"))
    assert len(records) == 3
    for record in records:
        assert json.loads(record.read_text())["findings"] == []


def test_capture_of_the_card_form_gives_no_frame_finding(
    tmp_path: Path, site: str, browser: ModuleType, provider: str
) -> None:
    assert capture(tmp_path, site, browser, card_form(cross_site(provider))) == 0
    records = sorted((tmp_path / ".hard-eng/browser").glob("capture-*.json"))
    assert [findings(json.loads(record.read_text())) for record in records] == [[]] * 3


def test_capture_waits_for_content_the_page_fetches_after_load(
    tmp_path: Path, site: str, browser: ModuleType, provider: str
) -> None:
    late = (
        f"addEventListener('load', () => fetch('{provider}/slow').then((r) => r.text())"
        ".then((text) => document.querySelector('main').append("
        "Object.assign(document.createElement('p'), { id: 'total', textContent: text }))));"
    )
    (tmp_path / "pages/blank.html").write_text("<!doctype html><title>B</title>")
    page = host_page("/blank.html", late).replace("<iframe", "<iframe hidden")
    assert capture(tmp_path, site, browser, page, "#total") == 0


@pytest.mark.parametrize(
    ("steps", "pause", "late"),
    [(5, 0.3, ""), (3, 0.65, ""), (3, 0.65, "now"), (3, 0.65, "later")],
    ids=["fast", "slow", "src-after-insert", "src-in-a-later-step"],
)
def test_capture_waits_for_scripts_the_page_loads_after_load(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    provider: str,
    monkeypatch: pytest.MonkeyPatch,
    steps: int,
    pause: float,
    late: str,
) -> None:
    monkeypatch.setattr(Provider, "chain", steps)
    monkeypatch.setattr(Provider, "pause", pause)
    chain = (
        "addEventListener('load', () => document.head.append(Object.assign("
        f"document.createElement('script'), {{ src: '{provider}/step1.js' }})));"
    )
    if late:
        put = f"s.src = '{provider}/step1.js'"
        put = put if late == "now" else f"setTimeout(() => {{ {put}; }}, 50)"
        chain = (
            "addEventListener('load', () => { const s = document.createElement('script');"
            f" document.head.append(s); {put}; }});"
        )
    (tmp_path / "pages/blank.html").write_text("<!doctype html><title>B</title>")
    page = host_page("/blank.html", chain).replace("<iframe", "<iframe hidden")
    assert capture(tmp_path, site, browser, page, "#total") == 0


@pytest.mark.parametrize("path", ["gone.js", "hold"], ids=["failed", "outstanding"])
def test_a_script_holds_capture_until_it_fails_or_the_limit_ends(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    provider: str,
    monkeypatch: pytest.MonkeyPatch,
    path: str,
) -> None:
    monkeypatch.setattr(Provider, "chain", 3)
    monkeypatch.setattr(Provider, "pause", 0.65)
    late = (
        "addEventListener('load', () => document.head.append(Object.assign("
        f"document.createElement('script'), {{ src: '{provider}/{path}', onerror: () =>"
        " document.querySelector('main').append(Object.assign(document.createElement('p'),"
        " { id: 'failed', textContent: 'Coupon not loaded' })) }),"
        f" Object.assign(document.createElement('script'), {{ src: '{provider}/step1.js' }}),"
        " Object.assign(document.createElement('script'), { textContent: 'window.inline = 1' }),"
        f" Object.assign(document.createElement('script'), {{ type: 'application/json', src: '{provider}/hold' }}),"
        f" Object.assign(document.createElement('script'), {{ noModule: true, src: '{provider}/hold' }}),"
        f" Object.assign(document.createElement('div'), {{ innerHTML: '<script src={provider}/hold><\\/script>' }})));"
    )
    (tmp_path / "pages/blank.html").write_text(
        "<!doctype html><title>B</title><script>addEventListener('load', () => document.head.append("
        f"Object.assign(document.createElement('script'), {{ src: '{provider}/hold' }})));</script>"
    )
    page = host_page("/blank.html", late).replace("<iframe", "<iframe hidden")
    rings = ("#failed", "#total") if path == "gone.js" else ("main",)
    assert capture(tmp_path, site, browser, page, *rings) == 0
    records = sorted((tmp_path / ".hard-eng/browser").glob("capture-*.json"))
    limits = [
        json.loads(record.read_text()).get("settle_limit", False) for record in records
    ]
    assert limits == [path == "hold"] * 3


def test_capture_waits_while_the_layout_still_shifts_after_load(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    grow = (
        "addEventListener('load', () => { let n = 0; const main = document.querySelector('main');"
        " const tick = setInterval(() => { main.prepend(Object.assign("
        "document.createElement('p'), { textContent: 'Line ' + n }));"
        " if (++n === 6) { clearInterval(tick); main.append(Object.assign("
        "document.createElement('p'), { id: 'total', textContent: 'Order total ready' })); }"
        " }, 200); });"
    )
    (tmp_path / "pages/blank.html").write_text("<!doctype html><title>B</title>")
    page = host_page("/blank.html", grow).replace("<iframe", "<iframe hidden")
    assert capture(tmp_path, site, browser, page, "#total") == 0
