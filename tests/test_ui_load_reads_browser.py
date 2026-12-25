"""HE-UI loading states in a capture: the reads that stay true from one take to the next."""

import json
import subprocess
import threading
from pathlib import Path
from types import ModuleType

import pytest
from test_browser import Site, session
from test_ui_loading_browser import BONES, FILL, HEADER, MAIN, ROWS, write_site
from ui_measure import LIMITS

PLOTS = HEADER + MAIN.replace("BODY", ROWS)
BOOTED = (
    "<script>if (sessionStorage.getItem('booted'))"
    " document.querySelector('header').style.display = 'none';</script>"
)
BOOT = (
    "sessionStorage.setItem('booted', '1');"
    " document.querySelector('header').style.display = '';"
)


def capture_records(
    tmp_path: Path, browser: ModuleType, url: str, name: str
) -> list[dict[str, object]]:
    """The record of each width after one capture in the session `name`."""
    browser.browser_command(
        tmp_path, ["capture", url, "--session", name, "--name", "plots"]
    )
    folder = tmp_path / ".hard-eng/browser"
    return [
        json.loads((folder / f"plots-{width}.json").read_text())
        for width in browser.WIDTHS
    ]


def rules(records: list[dict[str, object]], rule: str) -> list[object]:
    found: list[object] = []
    for record in records:
        items = record["findings"]
        assert isinstance(items, list)
        found += [item["at"] for item in items if item["rule"] == rule]
    return found


def test_a_session_that_already_opened_the_page_gives_no_frame_after_code(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    write_site(tmp_path, PLOTS + BOOTED, BOOT)
    name, url = session(), f"{site}/plots.html"
    tool, folder = browser.ensure_tool(), browser.output_folder(tmp_path)
    browser.require(browser.run_tool(tool, folder, name, "open", url))
    browser.require(browser.run_tool(tool, folder, name, "wait", "--load", "load"))
    records = capture_records(tmp_path, browser, url, name)
    assert rules(records, "frame-after-code") == []


def first_reply_without(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path, part: str
) -> None:
    """The test server leaves `part` out of its first reply for the page, as a server that is not ready does."""
    serve, asked = Site.do_GET, [0]

    def answer(handler: Site) -> None:
        if handler.path == "/plots.html":
            asked[0] += 1
            if asked[0] == 1:
                page = (tmp_path / "pages/plots.html").read_text()
                handler.reply(200, page.replace(part, ""))
                return
        serve(handler)

    monkeypatch.setattr(Site, "do_GET", answer)


@pytest.mark.parametrize(
    ("body", "expected"),
    [(PLOTS, []), (MAIN.replace("BODY", ROWS), ["header 1", "nav 1"])],
    ids=["missing-once", "missing-each-time"],
)
def test_a_frame_part_counts_as_after_code_only_when_a_second_blocked_read_misses_it(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    body: str,
    expected: list[str],
) -> None:
    monkeypatch.setattr(browser, "WIDTHS", (1280,))
    added = (
        ""
        if not expected
        else f"document.body.insertAdjacentHTML('afterbegin', '{HEADER}');"
    )
    write_site(tmp_path, body, added + FILL)
    if not expected:
        first_reply_without(monkeypatch, tmp_path, HEADER)
    records = capture_records(tmp_path, browser, f"{site}/plots.html", session())
    assert rules(records, "frame-after-code") == expected


def test_a_server_slow_only_on_its_first_data_reply_gives_no_fetch_waterfall(
    tmp_path: Path, site: str, browser: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    serve, asked = Site.do_GET, [0]

    def answer(handler: Site) -> None:
        if handler.path.startswith("/rows.json"):
            asked[0] += 1
            if asked[0] == 1:
                threading.Event().wait(2)
        serve(handler)

    monkeypatch.setattr(Site, "do_GET", answer)
    # The slow reply takes most of the shipped wait, and a busy machine takes the rest.
    monkeypatch.setitem(LIMITS, "settle_ms", 60_000)
    chain = (
        "const get = (step) => fetch(`/rows.json?step=${step}`).then((reply) => reply.json());"
        " get(1).then((rows) => Promise.all([get(2), get(3)])).then(() => get(4))"
        ".then((rows) => { document.getElementById('rows').innerHTML ="
        " rows.map((row) => `<p>${row}</p>`).join(''); });"
    )
    write_site(tmp_path, HEADER + MAIN.replace("BODY", BONES), chain)
    records = capture_records(tmp_path, browser, f"{site}/plots.html", session())
    assert asked[0] > 1
    assert not any(record.get("settle_limit") for record in records)
    assert rules(records, "fetch-waterfall") == []


def rows_script(then: str) -> str:
    return (
        "const get = (name) => fetch(`/rows.json?${name}`).then((reply) => reply.json());"
        " const show = (rows) => { document.getElementById('rows').innerHTML ="
        " rows.map((row) => `<p>${row}</p>`).join(''); }; " + then
    )


@pytest.mark.parametrize(
    ("script", "later"),
    [
        (rows_script("get('sign-in').then(() => get('rows')).then(show);"), 1),
        (
            rows_script("Promise.all([get('a'), get('b')]).then(([a]) => show(a));"),
            None,
        ),
    ],
    ids=["chain", "side-by-side"],
)
def test_a_page_that_asks_for_data_only_after_a_reply_says_so_in_its_record(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    script: str,
    later: int | None,
) -> None:
    monkeypatch.setattr(browser, "WIDTHS", (1280,))
    write_site(tmp_path, HEADER + MAIN.replace("BODY", BONES), script)
    [record] = capture_records(tmp_path, browser, f"{site}/plots.html", session())
    assert record.get("later_loading_not_judged") == later
    assert ("after an earlier reply" in capsys.readouterr().err) is (later is not None)


def shapes(width: int, height: int, box: str) -> str:
    return (
        f"<svg width={width} height={height}>"
        f"<rect width={box} height=20 fill='#e5e5e5'></rect>"
        f"<rect y={height // 2 + 4} width={box} height=20 fill='#e5e5e5'></rect></svg>"
    )


SHOW_ROWS = (
    "fetch('/rows.json').then((reply) => reply.json()).then((rows) => {"
    " document.getElementById('rows').innerHTML ="
    " rows.map((row) => `<p>${row}</p>`).join(''); }, () => {});"
)
ICON_NOTICE = shapes(24, 24, "24") + "<p>No plots yet</p>"


@pytest.mark.parametrize(
    ("body", "expected"),
    [(shapes(200, 50, "200"), ["page"]), (ICON_NOTICE, [])],
    ids=["skeleton", "icon-in-empty-notice"],
)
def test_svg_skeleton_shapes_are_a_loading_view_and_an_icon_is_not(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    body: str,
    expected: list[str],
) -> None:
    monkeypatch.setattr(browser, "WIDTHS", (1280,))
    write_site(tmp_path, HEADER + MAIN.replace("BODY", body), SHOW_ROWS)
    records = capture_records(tmp_path, browser, f"{site}/plots.html", session())
    assert rules(records, "failure-not-shown") == expected


def test_a_session_that_the_person_opened_keeps_its_state_and_the_record_says_so(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    monkeypatch.setattr(browser, "WIDTHS", (1280,))
    compact = (
        "if (document.cookie.includes('layout=compact'))"
        " document.querySelector('main').insertAdjacentHTML('beforeend',"
        " '<button aria-label=Reload style=\"min-width:0;min-height:0;width:20px;"
        "height:20px\"></button>'); "
    )
    write_site(tmp_path, PLOTS, compact + FILL)
    name, url = session(), f"{site}/plots.html"
    tool, folder = browser.ensure_tool(), browser.output_folder(tmp_path)
    for step in (
        ("open", url),
        ("wait", "--load", "load"),
        ("eval", "document.cookie = 'layout=compact'"),
    ):
        browser.require(browser.run_tool(tool, folder, name, *step))
    [record] = capture_records(tmp_path, browser, url, name)
    assert rules([record], "tap-size") == ["Reload"]
    assert record.get("session_in_use") is True
    assert "already open" in capsys.readouterr().err
    [record] = capture_records(tmp_path, browser, url, session())
    assert rules([record], "tap-size") == []
    assert "session_in_use" not in record


@pytest.mark.parametrize(
    ("body", "once", "expected"),
    [
        (PLOTS, True, []),
        (MAIN.replace("BODY", ROWS), True, ["header 1", "nav 1"]),
        (MAIN.replace("BODY", ROWS), False, ["page"]),
    ],
    ids=["blank-once", "blank-once-then-no-header", "blank-each-time"],
)
def test_a_page_counts_as_blank_before_code_only_when_a_second_blocked_read_is_blank(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    body: str,
    once: bool,
    expected: list[str],
) -> None:
    monkeypatch.setattr(browser, "WIDTHS", (1280,))
    header = "" if body == PLOTS else HEADER
    drawn = f"document.body.insertAdjacentHTML('afterbegin', '{header}');"
    if once:
        write_site(tmp_path, body, (drawn if header else "") + FILL)
        first_reply_without(monkeypatch, tmp_path, body)
    else:
        whole = f"document.body.insertAdjacentHTML('afterbegin', {json.dumps(HEADER + body)});"
        write_site(tmp_path, "", whole + FILL)
    records = capture_records(tmp_path, browser, f"{site}/plots.html", session())
    found = rules(records, "blank-before-code") + rules(records, "frame-after-code")
    assert found == expected


def test_a_request_that_differs_only_by_a_timestamp_is_no_later_request() -> None:
    from ui_held_view import loading_view, read_held

    def key(stamp: str) -> str:
        return json.dumps(["same", "POST", f"http://x/rows?t={stamp}", f"at={stamp}"])

    none: list[str] = []
    early = [json.dumps(["same", "GET", "http://x/a", None]), 1, 5]
    held_page = (0, none, none, [[key("1700000000001"), 1, 0]])
    loaded = (none, none, [early, [key("1700000009999"), 9, 12]])
    replies = iter([json.dumps(held_page), json.dumps("Plots"), json.dumps(loaded)])

    def step(*arguments: str, text: str = "") -> str:
        return next(replies)

    held = loading_view(step, read_held(step, False), False)
    assert held.later == 0


def opened(browser: ModuleType, root: Path, name: str, *steps: tuple[str, ...]) -> None:
    """Steps that a person took in the session `name` before the capture."""
    tool, folder = browser.ensure_tool(), browser.output_folder(root)
    for step in steps:
        browser.require(browser.run_tool(tool, folder, name, *step))


def seen(browser: ModuleType, root: Path, name: str, script: str) -> str:
    tool, folder = browser.ensure_tool(), browser.output_folder(root)
    return browser.require(browser.run_tool(tool, folder, name, "eval", script)).strip()


def person(url: str) -> list[tuple[str, ...]]:
    """A normal check at one width, which leaves the page's script in the browser."""
    return [("set", "viewport", "1280", "900"), ("open", url)] + [
        ("wait", "--load", "load")
    ]


@pytest.mark.parametrize(
    ("body", "expected"),
    [(PLOTS, []), (MAIN.replace("BODY", ROWS), ["header 1", "nav 1"])],
    ids=["whole-page", "header-after-code"],
)
def test_a_used_session_with_a_kept_script_is_read_with_scripts_blocked(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    body: str,
    expected: list[str],
) -> None:
    monkeypatch.setattr(browser, "WIDTHS", (1280,))
    added = (
        f"document.body.insertAdjacentHTML('afterbegin', '{HEADER}');"
        if expected
        else ""
    )
    write_site(tmp_path, body, added + FILL)
    name, url = session(), f"{site}/plots.html"
    opened(browser, tmp_path, name, *person(url))
    [record] = capture_records(tmp_path, browser, url, name)
    assert rules([record], "frame-after-code") == expected
    assert "capture again" not in capsys.readouterr().err


WORKER = (
    "self.addEventListener('fetch', (event) => { if (event.request.url.endsWith('/app.js'))"
    " event.respondWith(new Response('', { headers: { 'Content-Type': 'text/javascript' } })); });"
)
REGISTER = "<script>navigator.serviceWorker.register('/worker.js');</script>"


@pytest.mark.parametrize("by_person", [True, False], ids=["person", "capture"])
def test_a_script_that_no_block_stops_is_refused_and_keeps_the_persons_session_open(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    by_person: bool,
) -> None:
    monkeypatch.setattr(browser, "WIDTHS", (390, 1280))
    write_site(tmp_path, PLOTS + REGISTER, FILL)
    (tmp_path / "pages/worker.js").write_text(WORKER)
    name, url = session(), f"{site}/plots.html"
    if by_person:
        opened(
            browser,
            tmp_path,
            name,
            *person(url),
            ("eval", "navigator.serviceWorker.ready.then(() => 1)"),
            ("eval", "document.cookie = 'sid=7741'"),
        )
    code = browser.browser_command(
        tmp_path, ["capture", url, "--session", name, "--name", "plots"]
    )
    error = capsys.readouterr().err
    assert code == 1
    assert "new --session name" in error
    assert (f"{name} was already open" in error) is by_person
    listed = subprocess.run(
        [browser.ensure_tool(), "session", "list"],
        env=browser.checkout_space(browser.output_folder(tmp_path), name),
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    assert (name in listed) is by_person
    if by_person:
        assert "sid=7741" in seen(browser, tmp_path, name, "document.cookie")
        opened(browser, tmp_path, name, ("close",))


@pytest.mark.parametrize("same", [False, True], ids=["other-options", "same-state"])
def test_the_screen_and_record_say_kept_only_when_a_state_file_kept_the_session(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    same: bool,
) -> None:
    monkeypatch.setattr(browser, "WIDTHS", (1280,))
    write_site(tmp_path, PLOTS, FILL)
    state = tmp_path / "state.json"
    state.write_text(json.dumps({"cookies": [], "origins": []}))
    name, url = session(), f"{site}/plots.html"
    start = ("--state", str(state), "open", url) if same else ("open", url)
    opened(
        browser,
        tmp_path,
        name,
        start,
        ("wait", "--load", "load"),
        ("eval", "document.cookie = 'layout=compact'"),
    )
    browser.browser_command(
        tmp_path,
        ["capture", url, "--session", name, "--name", "plots", "--state", str(state)],
    )
    error = capsys.readouterr().err
    record = json.loads((tmp_path / ".hard-eng/browser/plots-1280.json").read_text())
    assert ("kept its cookies" in error) is same
    assert ("started its browser again" in error) is not same
    assert record.get("session_in_use", False) is same


SMALL_BUTTON = (
    '<button aria-label=Reload style="min-width:0;min-height:0;width:20px;'
    'height:20px"></button>'
)
DIALOG = (
    "<button id=open style='min-width:48px;min-height:48px'>Open</button>"
    "<div id=slot></div><script>"
    "document.getElementById('open').onclick = () => {"
    " document.getElementById('slot').textContent = 'Details of the plots'; };"
    " if (CONDITION) document.querySelector('main').insertAdjacentHTML('beforeend',"
    f" '{SMALL_BUTTON}');</script>"
)


@pytest.mark.parametrize(
    ("condition", "expected"),
    [("document.cookie.includes('layout=compact')", []), ("true", ["Reload"])],
    ids=["only-in-the-used-session", "in-every-session"],
)
def test_each_width_of_a_page_with_a_click_step_starts_from_a_new_session(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    condition: str,
    expected: list[str],
) -> None:
    write_site(tmp_path, PLOTS + DIALOG.replace("CONDITION", condition), FILL)
    name, url = session(), f"{site}/plots.html"
    opened(
        browser,
        tmp_path,
        name,
        ("open", url),
        ("eval", "document.cookie = 'layout=compact'"),
    )
    states = tmp_path / "states.json"
    states.write_text(
        json.dumps([{"name": "plots", "url": url, "steps": [["click", "#open"]]}])
    )
    browser.browser_command(
        tmp_path, ["capture", "--states", str(states), "--session", name]
    )
    folder = tmp_path / ".hard-eng/browser"
    records = [
        json.loads((folder / f"plots-{width}.json").read_text())
        for width in browser.WIDTHS
    ]
    assert rules(records, "tap-size") == expected * len(browser.WIDTHS)


@pytest.mark.parametrize("status", [302, 401], ids=["sign-in-page", "refused"])
def test_a_second_blocked_read_of_another_page_keeps_the_first_finding(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    status: int,
) -> None:
    monkeypatch.setattr(browser, "WIDTHS", (1280,))
    whole = f"document.body.insertAdjacentHTML('afterbegin', {json.dumps(PLOTS)});"
    write_site(tmp_path, "", whole + FILL)
    serve = Site.do_GET

    def signed_in_only(handler: Site) -> None:
        cookie = handler.headers.get("Cookie", "")
        if handler.path != "/plots.html" or "sid=7741" in cookie:
            serve(handler)
        elif status == 302:
            handler.reply(302, "", ("Location", "/login"))
        else:
            handler.reply(401, "<header><nav><p>Please sign in</p></nav></header>")

    monkeypatch.setattr(Site, "do_GET", signed_in_only)
    name, url = session(), f"{site}/plots.html"
    opened(
        browser,
        tmp_path,
        name,
        ("open", f"{site}/rows.json"),
        ("eval", "document.cookie = 'sid=7741'"),
    )
    [record] = capture_records(tmp_path, browser, url, name)
    assert rules([record], "blank-before-code") == ["page"]
