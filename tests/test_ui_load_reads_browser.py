"""HE-UI loading states in a capture: the reads that stay true from one take to the next."""

import json
import threading
from pathlib import Path
from types import ModuleType

import pytest
from test_browser import Site, session
from test_ui_loading_browser import BONES, FILL, HEADER, MAIN, ROWS, write_site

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


def test_a_used_session_whose_kept_script_runs_past_the_block_is_refused_by_name(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    monkeypatch.setattr(browser, "WIDTHS", (1280,))
    write_site(tmp_path, PLOTS, FILL)
    name, url = session(), f"{site}/plots.html"
    tool, folder = browser.ensure_tool(), browser.output_folder(tmp_path)
    for step in (("set", "viewport", "1280", "900"), ("open", url)):
        browser.require(browser.run_tool(tool, folder, name, *step))
    browser.require(browser.run_tool(tool, folder, name, "wait", "--load", "load"))
    browser.browser_command(
        tmp_path, ["capture", url, "--session", name, "--name", "plots"]
    )
    assert f"close session {name} and capture again" in capsys.readouterr().err
    assert not (folder / "plots-1280.json").exists()
