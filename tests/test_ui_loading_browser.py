"""HE-UI loading states in a capture: the page before its code runs and the page with its data requests held keep the static frame."""

import json
import sys
from pathlib import Path
from types import ModuleType, SimpleNamespace

import pytest
from test_browser import session
from ui_capture import PRESS_STYLE, findings_code

NEW_RULES = {
    "blank-before-code",
    "blank-state",
    "frame-after-code",
    "frame-moved",
}
STYLE = (
    "body{margin:0;font:16px/1.5 system-ui,sans-serif;color:#1d1d1f;background:#fff}"
    "header{display:flex;align-items:flex-start;gap:16px;min-height:80px;box-sizing:border-box;"
    "padding:16px 24px;border-bottom:1px solid #ccc}main{padding:24px}"
    "h1{font-size:28px;margin:0 0 16px}p{margin:0 0 12px}"
    "button{min-height:44px;min-width:120px;font-size:16px}"
    ".bone{height:20px;margin:0 0 12px;background:#e5e5e5}"
    f"{PRESS_STYLE}"
)
HEADER = "<header><nav><p>Garden planner</p></nav></header>"
MAIN = "<main><h1>Plots</h1><div id=rows>BODY</div></main>"
BONES = "<div class=bone></div>" * 3
ROWS = "<p>North bed has tomatoes</p><p>South bed has beans</p><p>East bed has kale</p>"
FILL = (
    "fetch('/rows.json').then((reply) => reply.json()).then((rows) => {"
    " document.getElementById('rows').innerHTML = rows.map((row) => `<p>${row}</p>`).join(''); });"
)
SHOWN = FILL.replace(
    "join(''); });",
    "join('') || '<p>No plots yet</p>'; },"
    " () => { document.getElementById('rows').innerHTML = '<p>Plots could not load</p>'; });",
)


def page(body: str, script: str = "") -> str:
    module = "<script type=module src=/app.js></script>" if script else ""
    return (
        f"<!doctype html><html lang=en><title>Plots</title><style>{STYLE}</style>"
        f"<body>{body}{module}</body></html>"
    )


def write_site(tmp_path: Path, body: str, script: str) -> None:
    pages = tmp_path / "pages"
    (pages / "plots.html").write_text(page(body, script))
    (pages / "app.js").write_text(script)
    (pages / "rows.json").write_text(
        json.dumps(
            ["North bed has tomatoes", "South bed has beans", "East bed has kale"]
        )
    )


def capture_findings(
    tmp_path: Path, site: str, browser: ModuleType
) -> dict[int, list[dict[str, object]]]:
    """The findings of one capture at each of its widths."""
    code = browser.browser_command(
        tmp_path,
        ["capture", f"{site}/plots.html", "--session", session(), "--name", "plots"],
    )
    folder = tmp_path / ".hard-eng/browser"
    assert code == findings_code(folder, "plots")
    return {
        width: json.loads((folder / f"plots-{width}.json").read_text())["findings"]
        for width in browser.WIDTHS
    }


def new_items(found: list[dict[str, object]]) -> list[tuple[object, object]]:
    return sorted(
        (item["rule"], item["at"])
        for item in found
        if item.get("state", "loading") == "loading"
        and (item["rule"] in NEW_RULES or "state" in item)
    )


def state_items(found: list[dict[str, object]]) -> list[tuple[object, object, object]]:
    return sorted(
        (item["state"], item["rule"], item["at"])
        for item in found
        if item.get("state") in ("empty", "error")
    )


APP_SHELL = (
    "document.getElementById('root').innerHTML = "
    f"'{HEADER}{MAIN.replace('BODY', ROWS)}';"
)


@pytest.mark.parametrize(
    ("body", "script", "expected"),
    [
        ("<div id=root></div>", APP_SHELL, [("blank-before-code", "page")]),
        (
            MAIN.replace("BODY", BONES),
            f"document.body.insertAdjacentHTML('afterbegin', '{HEADER}'); {SHOWN}",
            [("frame-after-code", "header 1"), ("frame-after-code", "nav 1")],
        ),
        (HEADER + MAIN.replace("BODY", BONES), SHOWN, []),
        (HEADER + MAIN.replace("BODY", ROWS), "", []),
        (
            (
                "<div id=root></div><script>document.getElementById('root').innerHTML = "
                f"'{HEADER}{MAIN.replace('BODY', BONES)}';</script>"
            ),
            SHOWN,
            [],
        ),
    ],
    ids=[
        "empty-mount-node",
        "header-from-code",
        "prerendered-shell",
        "server-markup",
        "inline-role-picker",
    ],
)
def test_page_before_its_code_shows_the_frame(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    body: str,
    script: str,
    expected: list[tuple[str, str]],
) -> None:
    write_site(tmp_path, body, script)
    found = capture_findings(tmp_path, site, browser)
    assert {width: new_items(items) for width, items in found.items()} == {
        width: expected for width in browser.WIDTHS
    }


@pytest.mark.parametrize(
    ("script", "expected"),
    [
        (
            "const header = document.querySelector('header'); header.style.display = 'none'; "
            + SHOWN.replace(
                "then((rows) => {", "then((rows) => { header.style.display = '';"
            ),
            [
                ("frame-moved", "h1 1"),
                ("frame-moved", "header 1"),
                ("frame-moved", "nav 1"),
            ],
        ),
        (
            SHOWN.replace(
                "then((rows) => {",
                "then((rows) => { document.querySelector('header').insertAdjacentHTML("
                "'beforeend', '<p style=\"height:96px\">Signed in as the head gardener</p>');",
            ),
            [("frame-moved", "h1 1"), ("frame-moved", "header 1")],
        ),
        (
            SHOWN.replace(
                "then((rows) => {",
                "then((rows) => { document.querySelector('header').insertAdjacentHTML("
                "'beforeend', '<button>Add plot</button>');",
            ),
            [("frame-after-code", "button 1"), ("frame-moved", "button 1")],
        ),
        (
            "document.getElementById('rows').insertAdjacentHTML('beforeend',"
            " '<p style=\"font-size:10px\">Rows arrive soon</p>'); " + SHOWN,
            [("text-size", "Rows arrive soon")],
        ),
        (
            "document.getElementById('rows').insertAdjacentHTML('beforeend',"
            " '<p style=\"font-size:10px\">Rows arrive soon</p>'); "
            + SHOWN.replace(
                "then((rows) => {",
                "then((rows) => { history.replaceState(null, '', '/plots/all');",
            ),
            [("text-size", "Rows arrive soon")],
        ),
        (SHOWN, []),
        (
            SHOWN.replace(
                "`<p>${row}</p>`",
                "`<article><header><p>${row}</p><button>Edit bed</button></header></article>`",
            ),
            [],
        ),
        (
            SHOWN.replace(
                "`<p>${row}</p>`",
                "`<div class=card><header><p>${row}</p><button>Edit bed</button></header></div>`",
            ),
            [],
        ),
    ],
    ids=[
        "header-hidden-while-loading",
        "header-grows-on-data",
        "action-appears-in-header-row",
        "fault-only-while-loading",
        "path-changes-after-data",
        "steady-frame",
        "card-headers-arrive-with-data",
        "plain-card-headers-arrive-with-data",
    ],
)
def test_held_requests_keep_the_frame_in_place(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    script: str,
    expected: list[tuple[str, str]],
) -> None:
    write_site(tmp_path, HEADER + MAIN.replace("BODY", BONES), script)
    found = capture_findings(tmp_path, site, browser)[1280]
    assert new_items(found) == expected
    assert [item for item in found if (item["rule"], item["at"]) not in expected] == []


def test_a_page_blank_while_its_requests_are_held_fails(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    write_site(
        tmp_path,
        "<div id=rows><p>Plots from the last visit</p></div>",
        "document.getElementById('rows').innerHTML = ''; " + FILL,
    )
    found = capture_findings(tmp_path, site, browser)[1280]
    assert new_items(found) == [("blank-state", "page")]
    assert state_items(found) == [
        ("empty", "blank-state", "page"),
        ("error", "blank-state", "page"),
    ]


def test_each_state_only_finding_counts_once_for_each_copy() -> None:
    from ui_load_frames import state_only

    small: dict[str, object] = {"rule": "tap-size", "at": "Details"}
    assert state_only("empty", [small, small, small], [small]) == [
        {**small, "state": "empty"},
        {**small, "state": "empty"},
    ]


SMALL = '<p style="font-size:10px">{}</p>'
NOTICE = "<p>{}</p>"
SHOW = "document.getElementById('rows').innerHTML = "
LIST_PAGE = (
    "const show = (rows) => { "
    + SHOW
    + "rows.length ? rows.map((row) => `<p>${row}</p>`).join('')"
    " : 'EMPTY'; };"
)
FETCH_ROWS = "fetch('/rows.json').then((reply) => reply.json()).then((data) => show(PICK), () => { FAILED });"
XHR_ROWS = (
    "const request = new XMLHttpRequest(); request.open('GET', '/rows.json');"
    " request.responseType = 'json'; request.onload = () => show(request.response.garden.rows);"
    " request.onerror = () => { FAILED }; request.send();"
)


def state_script(load: str, pick: str, empty: str, failed: str) -> str:
    return LIST_PAGE.replace("EMPTY", empty) + load.replace("PICK", pick).replace(
        "FAILED", failed
    )


@pytest.mark.parametrize(
    ("reply", "script", "expected"),
    [
        (
            ["North bed"],
            state_script(
                FETCH_ROWS,
                "data",
                SMALL.format("No plots yet"),
                SHOW + "'Plots failed';",
            ),
            [("empty", "text-size", "No plots yet")],
        ),
        (
            {"rows": ["North bed"], "total": 1},
            state_script(
                FETCH_ROWS,
                "data.rows",
                NOTICE.format("No plots yet"),
                SHOW + f"'{SMALL.format('Plots failed to load')}';",
            ),
            [("error", "text-size", "Plots failed to load")],
        ),
        (
            {"garden": {"rows": ["North bed"]}},
            state_script(
                XHR_ROWS,
                "",
                SMALL.format("No plots yet"),
                SHOW + f"'{NOTICE.format('Plots failed to load')}';",
            ),
            [("empty", "text-size", "No plots yet")],
        ),
        (
            ["North bed"],
            state_script(
                FETCH_ROWS,
                "data",
                NOTICE.format("No plots yet"),
                "document.body.innerHTML = '';",
            ),
            [("error", "blank-state", "page")],
        ),
        (
            ["North bed"],
            state_script(
                FETCH_ROWS,
                "data",
                NOTICE.format("No plots yet"),
                "location.replace('/signin.html');",
            ),
            [],
        ),
        (
            {"rows": ["North bed"]},
            state_script(
                FETCH_ROWS,
                "data.rows",
                NOTICE.format("No plots yet"),
                SHOW + f"'{NOTICE.format('Plots failed to load')}';",
            ),
            [],
        ),
        (
            ["North bed"],
            LIST_PAGE.replace("EMPTY", NOTICE.format("No plots yet"))
            + " const load = (left) => fetch('/rows.json').then((reply) => reply.json())"
            ".then((data) => show(data), () => { if (left) { setTimeout(() => load(left - 1), 1000);"
            " return; } "
            + SHOW
            + f"'{SMALL.format('Plots failed to load')}'; }}); load(2);",
            [("error", "text-size", "Plots failed to load")],
        ),
        (
            ["North bed"],
            LIST_PAGE.replace("EMPTY", NOTICE.format("No plots yet"))
            + " if (!location.hash) history.replaceState(null, '', '#/plots'); "
            + FETCH_ROWS.replace("PICK", "data").replace(
                "FAILED",
                "location.hash = '#/signin'; document.querySelector('main').innerHTML = '"
                + SMALL.format("Use your garden account")
                + "';",
            ),
            [],
        ),
        (
            ["North bed"],
            LIST_PAGE.replace("EMPTY", SMALL.format("No plots yet"))
            + " fetch('data:application/x-ndjson,' + encodeURIComponent(JSON.stringify({ rows: ['North bed'] })))"
            ".then((reply) => reply.json()).then((data) => show(data.rows));",
            [],
        ),
        (
            ["North bed"],
            state_script(
                FETCH_ROWS,
                "data",
                NOTICE.format("No plots yet"),
                SHOW
                + '\'<section><div style="display:flex;justify-content:space-between;align-items:center">'
                + '<h2>Troubleshooting</h2><button aria-expanded="true" aria-label="Collapse">v</button></div>'
                + '<div class="body"><p>Check your connection.</p></div></section>\';'
                + " const b = document.querySelector('#rows button[aria-expanded]');"
                + " b.addEventListener('click', (e) => { e.stopPropagation();"
                + " const open = b.getAttribute('aria-expanded') === 'true';"
                + " b.setAttribute('aria-expanded', String(!open));"
                + " b.closest('section').querySelector('.body').hidden = open; });",
            ),
            [("error", "fold-header", "Troubleshooting")],
        ),
    ],
    ids=[
        "fault-only-when-empty",
        "fault-only-on-error",
        "nested-list-by-xhr",
        "blank-on-error",
        "error-sends-to-sign-in",
        "steady-notices",
        "error-after-retries",
        "hash-route-moves-to-sign-in",
        "stream-reply-left-alone",
        "fold-only-on-error",
    ],
)
def test_empty_and_error_states_pass_the_same_measure_rules(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    reply: object,
    script: str,
    expected: list[tuple[str, str, str]],
) -> None:
    write_site(tmp_path, HEADER + MAIN.replace("BODY", BONES), script)
    (tmp_path / "pages/rows.json").write_text(json.dumps(reply))
    (tmp_path / "pages/signin.html").write_text(
        page(f"<main><h1>Sign in</h1>{SMALL.format('Use your garden account')}</main>")
    )
    found = capture_findings(tmp_path, site, browser)
    assert {width: state_items(items) for width, items in found.items()} == {
        width: expected for width in browser.WIDTHS
    }
    record = json.loads((tmp_path / ".hard-eng/browser/plots-1280.json").read_text())
    assert record.get("states_not_reached", []) == (
        ["error"] if "signin" in script else []
    )


def test_the_loaded_page_has_its_own_open_after_the_held_page(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    write_site(
        tmp_path,
        HEADER + MAIN.replace("BODY", BONES),
        FILL.replace(
            "fetch('/rows.json')",
            "fetch('/rows.json', { signal: AbortSignal.timeout(1000) })",
        ).replace(
            "join(''); });",
            "join(''); }, () => { document.getElementById('rows').innerHTML = '"
            + SMALL.format("Rows timed out")
            + "'; });",
        ),
    )
    found = capture_findings(tmp_path, site, browser)
    assert {
        width: [item for item in items if "state" not in item]
        for width, items in found.items()
    } == {width: [] for width in browser.WIDTHS}


def test_a_new_state_finding_is_not_matched_by_the_same_finding_of_another_state() -> (
    None
):
    from ui_proof import unrecorded

    before = {"findings": [{"rule": "tap-size", "at": "Try again", "state": "empty"}]}
    after = {"findings": [{"rule": "tap-size", "at": "Try again", "state": "error"}]}
    assert unrecorded(after, before) == after["findings"]


def test_an_existing_state_finding_keeps_its_position_after_a_rename() -> None:
    from ui_load_frames import state_only
    from ui_proof import unrecorded

    old: dict[str, object] = {
        "rule": "nested-card",
        "at": "Video",
        "element_path": "main > section",
    }
    renamed: dict[str, object] = {**old, "at": "Full video"}
    proof: dict[str, object] = {
        "replay": {"url": "http://x/videos", "steps": [], "opening": "plain-batch"}
    }
    before = {**proof, "findings": [old, *state_only("error", [old], [old])]}
    after = {**proof, "findings": [old, *state_only("error", [renamed], [old])]}
    assert unrecorded(after, before) == []


SIGN_IN_PAGE = "location.replace(location.href.replace('plots.html', 'signin.html'));"
KEEP_SIGN_IN = (
    "if (!localStorage.getItem('seen')) { localStorage.setItem('seen', '1');"
    " localStorage.setItem('token', 'garden'); }"
)


@pytest.mark.parametrize(
    ("script", "loading", "states", "missed"),
    [
        (
            "document.getElementById('rows').insertAdjacentHTML('beforeend', '"
            + SMALL.format("Rows arrive soon")
            + "'); "
            + state_script(
                FETCH_ROWS,
                "data",
                SMALL.format("No plots yet"),
                SIGN_IN_PAGE.replace(
                    "location.href.replace(",
                    "location.href.replace('127.0.0.1', 'localhost').replace(",
                ),
            ),
            [("text-size", "Rows arrive soon")],
            [("empty", "text-size", "No plots yet")],
            {width: ["error"] for width in (390, 768, 1280)},
        ),
        (
            KEEP_SIGN_IN
            + "if (!localStorage.getItem('token')) { "
            + SIGN_IN_PAGE
            + " } else { "
            + state_script(
                FETCH_ROWS,
                "data",
                NOTICE.format("No plots yet"),
                "localStorage.removeItem('token'); "
                + SHOW
                + f"'{NOTICE.format('Plots failed to load')}';",
            )
            + " }",
            [],
            [],
            {390: ["empty"], 768: ["error", "empty"], 1280: ["error", "empty"]},
        ),
        (
            LIST_PAGE.replace("EMPTY", SMALL.format("No plots yet"))
            + "const kept = localStorage.getItem('rows'); if (kept) show(JSON.parse(kept));"
            " fetch('/rows.json').then((reply) => reply.json()).then((data) => {"
            " localStorage.setItem('rows', JSON.stringify(data)); show(data); }, () => {});",
            [],
            [("empty", "text-size", "No plots yet")],
            {390: [], 768: [], 1280: []},
        ),
    ],
    ids=["error-moves-to-another-origin", "error-signs-out", "app-keeps-its-list"],
)
def test_state_opens_leave_the_held_and_loaded_pages_alone(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    script: str,
    loading: list[tuple[str, str]],
    states: list[tuple[str, str, str]],
    missed: dict[int, list[str]],
) -> None:
    write_site(tmp_path, HEADER + MAIN.replace("BODY", BONES), script)
    (tmp_path / "pages/signin.html").write_text(
        page(f"<main><h1>Sign in</h1>{SMALL.format('Use your garden account')}</main>")
    )
    found = capture_findings(tmp_path, site, browser)
    records = {
        width: json.loads(
            (tmp_path / f".hard-eng/browser/plots-{width}.json").read_text()
        )
        for width in browser.WIDTHS
    }
    assert {width: new_items(items) for width, items in found.items()} == {
        width: loading for width in browser.WIDTHS
    }
    assert {width: state_items(items) for width, items in found.items()} == {
        width: states for width in browser.WIDTHS
    }
    assert {
        width: record.get("states_not_reached", []) for width, record in records.items()
    } == missed


@pytest.mark.parametrize("stops", [False, True], ids=["after", "during"])
def test_a_state_page_that_moves_while_it_is_measured_is_not_reached(
    stops: bool,
) -> None:
    from ui_held_view import PAGE_TEXT, TEXT_AND_REQUESTS, Held
    from ui_load_frames import MODE, state_pages

    plots, sign_in = "http://127.0.0.1/plots.html", "http://localhost/signin.html"
    moved = [False]

    def step(*arguments: str, text: str = "") -> str:
        if arguments[0] == "open":
            moved[0] = False
        if arguments[:2] == ("eval", "--stdin"):
            return json.dumps(json.dumps([200, False, plots, False]))
        if arguments[:2] == ("eval", MODE):
            return json.dumps("empty")
        if arguments[:2] == ("eval", TEXT_AND_REQUESTS):
            return json.dumps(["Plots failed to load", 1, False])
        if arguments[:2] == ("eval", PAGE_TEXT):
            return json.dumps("Plots failed to load")
        if arguments[0] == "eval" and "location" in arguments[-1]:
            return json.dumps(sign_in if moved[0] else plots)
        return ""

    def measure() -> tuple[list[dict[str, object]], bool]:
        moved[0] = True
        if stops:
            raise ValueError("eval failed: the page navigated during the script")
        return [{"rule": "text-size", "at": "Use your garden account"}], False

    held = Held("Rows arrive soon", 0, [], [], True)
    places = {390: (Path("plots-390.json"), plots, held)}
    assert state_pages(step, measure, plots, places, list, (), None) == {
        390: {"320 px": None, "error": None, "empty": None}
    }


@pytest.mark.parametrize(
    ("requests", "last_wait"),
    [(1, True), (0, False)],
    ids=["moves-on-the-last-wait", "makes-no-request"],
)
def test_the_retry_wait_keeps_a_late_state_and_skips_a_page_with_no_request(
    requests: int, last_wait: bool
) -> None:
    from ui_held_view import TEXT_AND_REQUESTS, VIEW, Held
    from ui_load_frames import RETRY_WAITS, past_held

    opened, held = (False, "http://x/plots"), Held("Rows arrive soon", 0, [], [], True)
    calls = {"text": 0, "wait": 0}

    def step(*arguments: str, text: str = "") -> str:
        if arguments[:2] == ("eval", "--stdin"):
            return json.dumps(json.dumps([200, False, opened[1], False]))
        if arguments[:2] == ("eval", TEXT_AND_REQUESTS):
            calls["text"] += 1
            late = last_wait and calls["text"] > RETRY_WAITS
            text_now = "Plots failed to load" if late else held.text
            return json.dumps([text_now, requests, False])
        if arguments[:2] == ("eval", VIEW):
            return json.dumps([0, []])
        if arguments[:2] == ("wait", "1000"):
            calls["wait"] += 1
        return ""

    assert past_held(step, opened, held) == opened
    assert calls["wait"] == (RETRY_WAITS if last_wait else 0)


def test_a_static_page_that_only_prefetches_reaches_its_states(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    write_site(
        tmp_path,
        HEADER + MAIN.replace("BODY", ROWS),
        "fetch('/rows.json', { headers: { 'Next-Router-Prefetch': '1' } });",
    )
    capture_findings(tmp_path, site, browser)
    assert {
        width: json.loads(
            (tmp_path / f".hard-eng/browser/plots-{width}.json").read_text()
        ).get("states_not_reached", [])
        for width in browser.WIDTHS
    } == {width: [] for width in browser.WIDTHS}


def test_a_script_file_that_ran_past_the_block_stops_the_capture(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    import ui_load_frames

    def reply(*_: object, **__: object) -> str:
        return ""

    def kept(*_: object) -> dict[str, object]:
        return {"blank": False, "parts": {}, "ran": True}

    monkeypatch.setattr(ui_load_frames, "page_frame", kept)
    with pytest.raises(ValueError, match="close session kept and capture again"):
        ui_load_frames.frames_before_code(
            reply, "http://127.0.0.1:1/", None, "kept", False
        )


def test_new_findings_fail_the_capture_record(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    from look_records import measure_verdict
    from ui_measure import FINDING_RULES

    write_site(tmp_path, "<div id=root></div>", APP_SHELL)
    capture_findings(tmp_path, site, browser)
    record = json.loads((tmp_path / ".hard-eng/browser/plots-1280.json").read_text())
    verdict, text = measure_verdict(
        tmp_path, str(record["commit"]), [str(record["sha256"])]
    )
    assert verdict == "Fail"
    assert "blank-before-code" in text
    assert {FINDING_RULES[rule] for rule in NEW_RULES} == {"States"}


def _stub_eval(script: str, events: list[str], mode: list[str]) -> str:
    import ui_held_view

    if "sessionStorage.setItem" in script:
        mode[0] = "empty" if "empty" in script else "hold"
        return ""
    if script == ui_held_view.TEXT_AND_REQUESTS:
        return json.dumps(["Notice", 1])
    views: dict[str, list[object]] = {
        ui_held_view.HELD: [0, [], [], []],
        ui_held_view.LOADED: [[], [], []],
    }
    if script in views:
        return json.dumps(views[script])
    if (
        "foldCandidates()" in script
        and "data-he-ring" not in script
        and "root_px" not in script
    ):
        events.append("standalone-fold-eval")
        return json.dumps(json.dumps({"folds": True}))
    if "root_px" in script:
        events.append("measure-folds" if "foldCandidates()" in script else "measure")
        return json.dumps(json.dumps({"found": [], "measured": {}, "folds": True}))
    drawn = json.dumps({"missing": [], "boxes": [], "folds": True})
    replies = (
        ("const before = ((shown)", json.dumps(["Plots", drawn, "Plots"])),
        ("data-he-ring", drawn),
        ("const NAMES", json.dumps({"blank": False, "parts": {}, "ran": False})),
        ("page.responseStatus", json.dumps([200, False, "http://x/", False])),
        ("__heMode", mode[0]),
        ("innerText", "Plots"),
        ("innerHeight", json.dumps(["/", 900, 0, "http://x/"])),
        ("location.origin", "http://x/"),
    )
    answer = next(
        (reply for mark, reply in replies if mark in script),
        json.dumps({"found": [], "measured": {}, "folds": True}),
    )
    return json.dumps(answer)


def test_held_open_does_not_tap_or_run_extra_fold_eval(
    tmp_path: Path, browser: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    import argparse
    import subprocess

    import ui_fold

    events: list[str] = []
    mode = ["hold"]

    def fake_tool(
        _tool: str,
        folder: Path,
        _session: str,
        *arguments: str,
        text: str | None = None,
    ) -> subprocess.CompletedProcess[str]:
        if arguments[:1] == ("screenshot",):
            events.append("screenshot")
            (folder / arguments[-1]).write_bytes(b"\x89PNG" + b"\x00" * 24)
            return subprocess.CompletedProcess(arguments, 0, "", "")
        if arguments == ("eval", browser.DOCUMENT_STATE):
            return subprocess.CompletedProcess(arguments, 0, '["text/html", true]', "")
        if arguments[:2] == ("eval", browser.FRAME_CHECK):
            return subprocess.CompletedProcess(arguments, 0, "0", "")
        if arguments[:1] == ("a11y",):
            return subprocess.CompletedProcess(
                arguments, 0, '{"data": {"violations": []}}', ""
            )
        reply = (
            _stub_eval(text or arguments[-1], events, mode)
            if arguments[:1] == ("eval",)
            else ""
        )
        return subprocess.CompletedProcess(arguments, 0, reply, "")

    def fake_probe(*_: object) -> list[dict[str, object]]:
        events.append("probe")
        return []

    monkeypatch.setattr(browser, "WIDTHS", (1280,))
    monkeypatch.setattr(browser, "run_tool", fake_tool)
    monkeypatch.setattr(ui_fold, "fold_findings", fake_probe)

    def no_late(*_: object) -> list[dict[str, object]]:
        return []

    late = SimpleNamespace(late_findings=no_late)
    monkeypatch.setitem(sys.modules, "ui_late", late)
    args = argparse.Namespace(
        url="http://x/", session="s", state="", ring=[], name="p", steps=[]
    )
    args.reused = False
    browser.capture_all("agent-browser", tmp_path, args)
    assert "standalone-fold-eval" not in events
    assert events == [
        "measure",
        "measure",
        "screenshot",
        "probe",
        "measure-folds",
        "measure-folds",
        "probe",
        "measure-folds",
        "probe",
    ]


def test_wait_only_states_capture_checks_loading_states_and_runs_wait(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    script = (
        f"{APP_SHELL}"
        "setTimeout(() => document.getElementById('rows')"
        ".insertAdjacentHTML('beforeend', '<p id=late>Ready</p>'), 700);"
    )
    write_site(tmp_path, "<div id=root></div>", script)
    states = tmp_path / "states.json"
    states.write_text(
        json.dumps(
            [
                {
                    "name": "orders",
                    "url": f"{site}/plots.html",
                    "steps": [["wait", "#late"]],
                }
            ]
        )
    )
    code = browser.browser_command(
        tmp_path,
        [
            "capture",
            "--states",
            str(states),
            "--session",
            session(),
            "--ring",
            "#late",
        ],
    )
    folder = tmp_path / ".hard-eng/browser"
    assert code == 1
    for width in browser.WIDTHS:
        found = json.loads((folder / f"orders-{width}.json").read_text())["findings"]
        assert ("blank-before-code", "page") in new_items(found)


def test_click_steps_dispatch_directly_to_capture_stepped_page(
    tmp_path: Path, browser: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    import argparse

    import browser_states

    seen: list[int] = []

    def stepped(_tool: str, _root: Path, _args: object, width: int) -> Path:
        seen.append(width)
        return tmp_path / f"s-{width}.png"

    def fail_capture_page(*_: object) -> tuple[Path, str, str]:
        raise AssertionError("click steps must not dispatch through capture_page")

    monkeypatch.setattr(browser, "capture_page", fail_capture_page)
    monkeypatch.setattr(browser_states, "capture_stepped_page", stepped)
    args = argparse.Namespace(
        url="http://x/",
        session="s",
        state="",
        ring=[],
        name="p",
        steps=[["click", "#open"]],
    )
    assert browser.capture_all("agent-browser", tmp_path, args) == [
        tmp_path / f"s-{width}.png" for width in browser.WIDTHS
    ]
    assert seen == list(browser.WIDTHS)


def test_wait_only_states_capture_uses_fresh_session_and_reloads_state_per_width(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    script = (
        "const ok = document.cookie.includes('role=admin') && !sessionStorage.getItem('seen');"
        "sessionStorage.setItem('seen', '1');"
        "if (ok) document.getElementById('rows').insertAdjacentHTML('beforeend', '<p id=welcome>Welcome</p>');"
    )
    write_site(tmp_path, HEADER + MAIN.replace("BODY", ROWS), script)
    state_file = tmp_path / "admin.json"
    state_file.write_text(
        json.dumps(
            {
                "cookies": [
                    {
                        "name": "role",
                        "value": "admin",
                        "domain": "127.0.0.1",
                        "path": "/",
                        "expires": -1,
                        "httpOnly": False,
                        "secure": False,
                        "sameSite": "Lax",
                    }
                ],
                "origins": [],
            }
        )
    )
    states = tmp_path / "states.json"
    states.write_text(
        json.dumps(
            [
                {
                    "name": "first",
                    "url": f"{site}/plots.html",
                    "steps": [["wait", "#welcome"]],
                }
            ]
        )
    )
    code = browser.browser_command(
        tmp_path,
        [
            "capture",
            "--states",
            str(states),
            "--state",
            str(state_file),
            "--session",
            session(),
            "--ring",
            "#welcome",
        ],
    )
    folder = tmp_path / ".hard-eng/browser"
    assert code == findings_code(folder, "first")
    assert sorted(p.name for p in folder.glob("first-*.png")) == [
        "first-1280.png",
        "first-390.png",
        "first-768.png",
    ]


def test_wait_only_states_capture_waits_on_debounced_states_and_records_unreached(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    monkeypatch.setattr(browser, "WIDTHS", (1280,))
    debounced = (
        "setTimeout(() => fetch('/rows.json').then((r) => r.json()).then((rows) => {"
        "document.getElementById('rows').innerHTML = rows.length"
        " ? rows.map((row) => `<p>${row}</p>`).join('') + '<p id=search-complete>Done</p>'"
        f" : {SMALL.format('No plots match')!r} + '<p id=search-complete>Done</p>';"
        "}).catch(() => {"
        f"document.getElementById('rows').innerHTML = {SMALL.format('Could not load plots')!r} + '<p id=search-complete>Done</p>';"
        "}), 800);"
    )
    write_site(tmp_path, HEADER + MAIN.replace("BODY", BONES), debounced)
    states = tmp_path / "states.json"
    states.write_text(
        json.dumps(
            [
                {
                    "name": "search",
                    "url": f"{site}/plots.html",
                    "steps": [["wait", "#search-complete"]],
                }
            ]
        )
    )
    code = browser.browser_command(
        tmp_path, ["capture", "--states", str(states), "--session", session()]
    )
    folder = tmp_path / ".hard-eng/browser"
    assert code == 1
    found = json.loads((folder / "search-1280.json").read_text())["findings"]
    assert ("error", "text-size", "Could not load plots") in state_items(found)
    assert ("empty", "text-size", "No plots match") in state_items(found)

    unreached = (
        "setTimeout(() => fetch('/rows.json').then((r) => r.json()).then((rows) => {"
        "document.getElementById('rows').innerHTML = rows.length"
        " ? rows.map((row) => `<p>${row}</p>`).join('') + '<p id=only-loaded>Done</p>'"
        " : '<p>No plots match</p><p id=only-loaded>Done</p>';"
        "}).catch(() => {"
        "document.getElementById('rows').innerHTML = '<p>Could not load plots</p>';"
        "}), 700);"
    )
    write_site(tmp_path, HEADER + MAIN.replace("BODY", BONES), unreached)
    states.write_text(
        json.dumps(
            [
                {
                    "name": "miss",
                    "url": f"{site}/plots.html",
                    "steps": [["wait", "#only-loaded"]],
                }
            ]
        )
    )
    code = browser.browser_command(
        tmp_path, ["capture", "--states", str(states), "--session", session()]
    )
    record = json.loads((folder / "miss-1280.json").read_text())
    assert code == (1 if record["findings"] else 0)
    assert "error" in record.get("states_not_reached", [])
    assert "empty" not in record.get("states_not_reached", [])
    assert "never reached its wait step" in capsys.readouterr().err
