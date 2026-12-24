"""The capture tests share one browser per worker, and no case sees the cookies, storage, service workers or cached pages of the case before it."""

import json
import subprocess
from pathlib import Path
from types import ModuleType

import pytest
from conftest import pytest_sessionfinish
from test_browser import page
from ui_capture import CLEAR_PATH, WIDTHS, capture, shared_session
from ui_measure import LIMITS

READ_STATE = (
    "JSON.stringify([document.cookie, localStorage.length, sessionStorage.length])"
)


def test_a_second_capture_reuses_the_browser_and_sees_no_cookie_or_storage_of_the_first(
    browser: ModuleType, tmp_path: Path, site: str
) -> None:
    page(
        tmp_path,
        "seed.html",
        "<script>document.cookie = 'leak=1; path=/'; localStorage.setItem('leak', '1');"
        " sessionStorage.setItem('leak', '1')</script><p>Seed</p>",
    )
    page(tmp_path, "check.html", "<p>Check</p>")
    capture(browser, tmp_path, site, "seed")
    with shared_session(browser) as shared:
        tool, folder = browser.ensure_tool(), browser.output_folder(tmp_path)
        listed = browser.run_tool(tool, folder, shared, "session", "list")
        assert shared in listed.stdout
        for step in (("open", f"{site}/check.html"), ("wait", "--load", "load")):
            browser.require(browser.run_tool(tool, folder, shared, *step))
        state = browser.require(
            browser.run_tool(tool, folder, shared, "eval", READ_STATE)
        )
    assert json.loads(json.loads(state)) == ["", 0, 0]


LEFT = {
    "cookie": ("document.cookie = 'leak=1; path=/'", "document.cookie"),
    "local storage": ("localStorage.setItem('leak', '1')", "localStorage.length"),
    "session storage": (
        "sessionStorage.setItem('leak', '1')",
        "sessionStorage.length",
    ),
    "IndexedDB": (
        (
            "await new Promise((done) => { const q = indexedDB.open('leak');"
            " q.onupgradeneeded = () => q.result.createObjectStore('s');"
            " q.onsuccess = () => { const t = q.result.transaction('s', 'readwrite');"
            " t.objectStore('s').put(1, 'k'); t.oncomplete = () => { q.result.close(); done(); }; }; })"
        ),
        "(await indexedDB.databases()).length",
    ),
    "service worker": (
        "await navigator.serviceWorker.register('/sw.js')",
        "(await navigator.serviceWorker.getRegistrations()).length",
    ),
    "Cache Storage": (
        "await (await caches.open('leak')).put('/x', new Response('1'))",
        "(await caches.keys()).length",
    ),
    "HTTP cache": (
        "await fetch('/cached')",
        (
            "await fetch('/cached', {cache: 'only-if-cached', mode: 'same-origin'})"
            ".then((reply) => reply.status === 200 ? 1 : 0, () => 0)"
        ),
    ),
}


def page_eval(browser: ModuleType, tmp_path: Path, shared: str, body: str) -> object:
    tool, folder = browser.ensure_tool(), browser.output_folder(tmp_path)
    script = f"(async () => JSON.stringify(await (async () => {{ {body} }})()))()"
    reply = browser.require(browser.run_tool(tool, folder, shared, "eval", script))
    return json.loads(json.loads(reply))


@pytest.mark.parametrize("kind", list(LEFT))
def test_the_next_case_sees_no_state_that_the_case_before_it_left(
    browser: ModuleType, tmp_path: Path, site: str, kind: str
) -> None:
    seed, read = LEFT[kind]
    page(tmp_path, "seed.html", "<p>Seed</p>")
    page(tmp_path, "check.html", "<p>Check</p>")
    (tmp_path / "pages/sw.js").write_text("self.addEventListener('fetch', () => {});\n")
    with shared_session(browser) as shared:
        tool, folder = browser.ensure_tool(), browser.output_folder(tmp_path)
        for url in (f"{site}/seed.html", f"{site}/check.html"):
            browser.require(browser.run_tool(tool, folder, shared, "open", url))
            browser.require(
                browser.run_tool(tool, folder, shared, "wait", "--load", "load")
            )
            if url.endswith("seed.html"):
                page_eval(browser, tmp_path, shared, f"{seed}; return 1")
                assert page_eval(browser, tmp_path, shared, f"return {read}") not in (
                    "",
                    0,
                )
                browser.run_tool(tool, folder, shared, "close")
        assert page_eval(browser, tmp_path, shared, f"return {read}") in ("", 0)


def shared_open(browser: ModuleType, tmp_path: Path) -> bool:
    with shared_session(browser) as shared:
        tool, folder = browser.ensure_tool(), browser.output_folder(tmp_path)
        listed = browser.run_tool(tool, folder, shared, "session", "list")
    return shared in listed.stdout


def test_the_end_of_the_test_session_closes_the_worker_browser(
    browser: ModuleType, tmp_path: Path, site: str
) -> None:
    page(tmp_path, "plain.html", "<p>Plain</p>")
    capture(browser, tmp_path, site, "plain")
    pytest_sessionfinish()
    assert not shared_open(browser, tmp_path)


def test_a_failed_clear_closes_the_shared_browser(
    browser: ModuleType, tmp_path: Path, site: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    run = browser.run_tool

    def refuse_clear(
        tool: str, folder: Path, name: str, *arguments: str, text: str | None = None
    ) -> subprocess.CompletedProcess[str]:
        if arguments[-1:] and arguments[-1].endswith(CLEAR_PATH):
            return subprocess.CompletedProcess(list(arguments), 1, "", "refused")
        return run(tool, folder, name, *arguments, text=text)

    page(tmp_path, "plain.html", "<p>Plain</p>")
    monkeypatch.setattr(browser, "run_tool", refuse_clear)
    capture(browser, tmp_path, site, "plain")
    monkeypatch.setattr(browser, "run_tool", run)
    assert not shared_open(browser, tmp_path)


def test_a_page_that_breaks_after_its_load_still_gets_the_full_quiet_time(
    browser: ModuleType, tmp_path: Path, site: str
) -> None:
    wide = "document.body.insertAdjacentHTML('beforeend', '<div style=\"width:3000px\">Wide</div>')"
    page(
        tmp_path,
        "late.html",
        f"<p>Late</p><script>setTimeout(() => {{ {wide} }}, 400)</script>",
    )
    found = capture(browser, tmp_path, site, "late")
    assert all(found[width] for width in WIDTHS)


@pytest.mark.parametrize(
    ("text", "waits"),
    [
        ("<style>p{background:image-set('a.png' 1x)}</style><p>One</p>", True),
        ("<marquee>One</marquee>", True),
        ('<table background="a.png"><tr><td>One</td></tr></table>', True),
        ("<style>p{background:#fff}</style><p>One</p>", False),
    ],
)
def test_the_helper_knows_each_page_form_that_can_change(
    browser: ModuleType,
    tmp_path: Path,
    site: str,
    monkeypatch: pytest.MonkeyPatch,
    text: str,
    waits: bool,
) -> None:
    waited: list[bool] = []
    run = browser.browser_command

    def seen(root: Path, words: list[str]) -> int:
        waited.append(bool(LIMITS["action_quiet_ms"]))
        return run(root, words)

    monkeypatch.setattr(browser, "browser_command", seen)
    page(tmp_path, "form.html", text)
    capture(browser, tmp_path, site, "form")
    assert waited == [waits]
    assert LIMITS["action_quiet_ms"]
