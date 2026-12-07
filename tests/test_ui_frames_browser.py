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
from test_browser import session, stay_quiet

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


def chain_step(step: int) -> str:
    """A script that loads the next step after it, and adds the total at the last step."""
    if step < SCRIPT_CHAIN:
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

    def do_GET(self) -> None:
        if self.path == "/hold":
            self.released.wait(120)
        if self.path == "/slow":
            self.released.wait(1.5)
        step = self.path.removeprefix("/step").removesuffix(".js")
        if step.isdigit():
            self.released.wait(0.3)
        body = {
            "/form.html": FAULTS.replace("HOLD", "fetch('/hold')"),
            "/slow": "Order total ready",
        }.get(self.path, chain_step(int(step)) if step.isdigit() else "")
        try:
            self.send_response(200 if body else 204)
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
        "iframe{display:block;width:320px;height:160px;border:0}"
        "</style><body><main><h1>Checkout</h1><p>Pay for your order below.</p>"
        f"<iframe title='Card form' src='{frame_url}'></iframe></main>"
        f"<script>{script}</script></body></html>"
    )


def findings(record: dict[str, object]) -> list[dict[str, object]]:
    return cast(list[dict[str, object]], record["findings"])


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


def test_capture_waits_for_scripts_the_page_loads_after_load(
    tmp_path: Path, site: str, browser: ModuleType, provider: str
) -> None:
    chain = (
        "addEventListener('load', () => document.head.append(Object.assign("
        f"document.createElement('script'), {{ src: '{provider}/step1.js' }})));"
    )
    (tmp_path / "pages/blank.html").write_text("<!doctype html><title>B</title>")
    page = host_page("/blank.html", chain).replace("<iframe", "<iframe hidden")
    assert capture(tmp_path, site, browser, page, "#total") == 0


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
