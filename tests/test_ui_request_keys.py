"""A repeat of an earlier finished request adds no fetch wave; any other request chain still counts."""

import json
from collections.abc import Sequence
from pathlib import Path
from types import ModuleType

import pytest
from test_browser import plain_step, session
from test_ui_audit_guards import (
    LOAD_WAVE,
    board,
    finished,
    measured,
    open_board,
    press_button,
    press_clicks,
    settled,
    until,
)
from ui_load_frames import HOLD_ON
from ui_measure import LIMITS

POLLING = (
    "(async () => { const go = () => Promise.all([CALLS]); "
    "const polls = [0, 1, 2, 3, 4].map((i) => new Promise((r) => setTimeout(r, i * 300)).then(go)); "
    "for (const w of 'abc') await fetch('/step.json?' + w).then((r) => r.text()); "
    "await Promise.all(polls); window.done = true; })();"
)
NEW_BODY_CHAIN = (
    "(async () => { for (const call of [CALLS]) await call(); window.done = true; })();"
)
POST = "() => fetch('/session', { method: 'POST', body: BODY }).then((r) => r.text())"
XHR = (
    "() => new Promise((done) => { const q = new XMLHttpRequest(); q.open('POST', '/session'); "
    "q.onload = () => done(q.responseText); q.send(BODY); })"
)
FORM = "(() => { const f = new FormData(); f.append('a', '1'); return f; })()"
POLLS = [
    "() => fetch('/step.json?poll').then((r) => r.text())",
    POST.replace("BODY", "'poll=1'"),
    POST.replace("BODY", "new URLSearchParams({ q: 2 })"),
    XHR.replace("BODY", "'poll=3'"),
    XHR.replace("BODY", ""),
]
FETCH_CHAIN = [
    POST.replace("BODY", "'step=a'"),
    POST.replace("BODY", "'step=b'"),
    *[POST.replace("BODY", FORM)] * 2,
    *[POST.replace("BODY", "new Blob(['same'])")] * 2,
    *[
        "() => fetch(new Request('/session', { method: 'POST', body: 'same' })).then((r) => r.text())"
    ]
    * 2,
]
XHR_CHAIN_CALLS = [
    XHR.replace("BODY", "'step=a'"),
    XHR.replace("BODY", "'step=b'"),
    *[XHR.replace("BODY", FORM)] * 2,
]


@pytest.fixture
def slow_click(monkeypatch: pytest.MonkeyPatch) -> None:
    """A click on a loaded machine reaches the page long after its logged time; no test here is about the reaction limit."""
    monkeypatch.setitem(LIMITS, "action_reaction_ms", 600_000)


def run(
    tmp_path: Path, site: str, browser: ModuleType, script: str
) -> list[tuple[object, object]]:
    board(tmp_path, "keys", script)
    name = session()
    open_board(tmp_path, site, name, "keys")
    try:
        finished(tmp_path, name)
        return measured(tmp_path, browser, name)
    finally:
        plain_step(tmp_path, name, "close")


def waves(tmp_path: Path) -> object:
    record = json.loads((tmp_path / ".hard-eng/browser/state-768.json").read_text())
    return next(
        item["waves"]
        for item in record["findings"]
        if item["rule"] == "fetch-waterfall"
    )


def test_polls_that_repeat_after_the_load_add_no_wave(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    script = POLLING.replace("CALLS", ", ".join(f"({call})()" for call in POLLS))
    assert run(tmp_path, site, browser, script) == []


@pytest.mark.parametrize(
    ("calls", "count"), [(FETCH_CHAIN, 8), (XHR_CHAIN_CALLS, 4)], ids=["fetch", "xhr"]
)
def test_a_chain_to_one_address_with_a_new_body_each_time_still_counts_every_wave(
    tmp_path: Path, site: str, browser: ModuleType, calls: list[str], count: int
) -> None:
    script = NEW_BODY_CHAIN.replace("CALLS", ", ".join(calls))
    assert run(tmp_path, site, browser, script) == [("fetch-waterfall", "load")]
    assert waves(tmp_path) == count


BACKGROUND_POLL = (
    "window.polls = new Set(); window.tickStart = 0; window.tickDone = 0; "
    "setInterval(() => { window.tickStart += 1; window.polls.add(window.__heRequests.length); "
    "fetch('/step.json?poll').then((r) => r.text()).then(() => { window.tickDone += 1; }); }, 300);"
)


def pressed(tmp_path: Path, name: str, count: int) -> None:
    until(tmp_path, name, f"(window.pressed || 0) >= {count}")


def quiet_apart_from_the_poll(tmp_path: Path, name: str) -> None:
    quiet = LIMITS["action_quiet_ms"] + 100
    until(
        tmp_path,
        name,
        "(() => { const log = window.__heRequests.filter((e, i) => !window.polls.has(i)); "
        f"return log.length > 0 && log.every((e) => e.end > 0 && performance.now() - e.end >= {quiet}); }})()",
    )


@pytest.mark.usefixtures(slow_click.__name__)
def test_a_polling_page_still_measures_each_press_apart_from_the_load(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    buttons = "".join(press_button(name) for name in "abc")
    board(tmp_path, "background", LOAD_WAVE + BACKGROUND_POLL, buttons)
    name = session()
    open_board(tmp_path, site, name, "background")
    try:
        for count, button in enumerate("abc", 1):
            quiet_apart_from_the_poll(tmp_path, name)
            plain_step(tmp_path, name, "click", f"#{button}")
            pressed(tmp_path, name, count)
        assert measured(tmp_path, browser, name) == []
    finally:
        plain_step(tmp_path, name, "close")


TAB_LOAD = (
    "(async () => { for (const u of ['t1a', 't1b']) "
    "await fetch('/step.json?' + u).then((r) => r.text()); })();"
)


def tab_button(name: str, tab: str) -> str:
    script = (
        f"(async () => {{ for (const u of ['{tab}a', '{tab}b']) "
        "await fetch('/step.json?' + u).then((r) => r.text()); "
        "window.pressed = (window.pressed || 0) + 1; })()"
    )
    return press_button(name, script)


@pytest.mark.usefixtures(slow_click.__name__)
def test_a_tab_opened_again_after_another_tab_is_measured_as_its_own_step(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    buttons = tab_button("a", "t2") + tab_button("b", "t1")
    board(tmp_path, "tabs", TAB_LOAD, buttons)
    name = session()
    open_board(tmp_path, site, name, "tabs")
    try:
        press_clicks(tmp_path, name, "ab")
        assert measured(tmp_path, browser, name) == []
    finally:
        plain_step(tmp_path, name, "close")


CARRY_PRESS = (
    "(async () => { const from = window.tickStart; "
    "while (window.tickStart < from + 1) await new Promise((go) => setTimeout(go, 25)); "
    "while (window.tickDone < window.tickStart) await new Promise((go) => setTimeout(go, 25)); "
    "for (const u of ['c1', 'c2', 'c3']) await fetch('/step.json?' + u + Date.now()).then((r) => r.text()); "
    "window.pressed = (window.pressed || 0) + 1; })()"
)


@pytest.mark.usefixtures(slow_click.__name__)
def test_a_poll_that_carries_on_into_a_press_adds_no_wave_to_it(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    board(
        tmp_path,
        "carry",
        LOAD_WAVE + BACKGROUND_POLL,
        press_button("a", CARRY_PRESS),
    )
    name = session()
    open_board(tmp_path, site, name, "carry")
    try:
        quiet_apart_from_the_poll(tmp_path, name)
        plain_step(tmp_path, name, "click", "#a")
        pressed(tmp_path, name, 1)
        assert measured(tmp_path, browser, name) == []
    finally:
        plain_step(tmp_path, name, "close")


TWICE_AT_LOAD = (
    "Promise.all([0, 1].map(() => fetch('/step.json?dup').then((r) => r.text())));"
)
DUP_CHAIN = (
    "(async () => { for (const u of ['dup', 'x1', 'x2', 'x3']) "
    "await fetch('/step.json?' + u + Date.now()).then((r) => r.text()); "
    "window.pressed = (window.pressed || 0) + 1; })()"
)


@pytest.mark.usefixtures(slow_click.__name__)
def test_two_requests_at_once_for_one_address_are_no_poll(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    chain = DUP_CHAIN.replace(
        "'/step.json?' + u + Date.now()",
        "'/step.json?' + u + (u === 'dup' ? '' : Date.now())",
    )
    board(tmp_path, "dup", TWICE_AT_LOAD, press_button("a", chain))
    name = session()
    open_board(tmp_path, site, name, "dup")
    try:
        press_clicks(tmp_path, name, "a")
        assert measured(tmp_path, browser, name) == [("fetch-waterfall", "click 1")]
    finally:
        plain_step(tmp_path, name, "close")


SLOW_POLL = (
    "window.polls = new Set(); window.started = 0; window.ticks = 0; "
    "setInterval(() => { window.started += 1; window.polls.add(window.__heRequests.length); "
    "fetch('/step.json?poll').then((r) => r.text()).then(() => { window.ticks += 1; }); }, 1000);"
)


@pytest.mark.usefixtures(slow_click.__name__)
def test_a_slow_poll_does_not_keep_the_page_from_going_quiet(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    script = TAB_LOAD + SLOW_POLL
    board(tmp_path, "slow", script, press_button("a"))
    name = session()
    open_board(tmp_path, site, name, "slow")
    try:
        quiet_apart_from_the_poll(tmp_path, name)
        until(tmp_path, name, "window.started >= 1")
        plain_step(tmp_path, name, "click", "#a")
        pressed(tmp_path, name, 1)
        until(tmp_path, name, "window.ticks >= 3")
        assert measured(tmp_path, browser, name) == []
    finally:
        plain_step(tmp_path, name, "close")


THREE_WAVES = (
    "(async () => { for (const u of ['t1', 't2', 't3']) "
    "await fetch('/step.json?' + u).then((r) => r.text()); })();"
)
OPEN_LIVE = (
    "(async () => { await fetch('/step.json?live').then((r) => r.text()); "
    "setInterval(() => fetch('/step.json?live').then((r) => r.text()).then(() => { window.live = (window.live || 0) + 1; }), 1000); "
    "window.pressed = (window.pressed || 0) + 1; })()"
)


@pytest.mark.usefixtures(slow_click.__name__)
def test_a_click_that_opens_a_polling_view_is_measured_as_its_own_step(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    board(tmp_path, "live", THREE_WAVES, press_button("a", OPEN_LIVE))
    name = session()
    open_board(tmp_path, site, name, "live")
    try:
        settled(tmp_path, name)
        plain_step(tmp_path, name, "click", "#a")
        pressed(tmp_path, name, 1)
        until(tmp_path, name, "(window.live || 0) >= 2")
        assert measured(tmp_path, browser, name) == []
    finally:
        plain_step(tmp_path, name, "close")


FAULT: list[tuple[object, object]] = [("fetch-waterfall", "load")]
CLEAN: list[tuple[object, object]] = []
LINKS = ("/step.json?l=0", "/dir/", "/dir/?x=1", "/sub/?y=2", "/file.json?v=1", "#part")
FULL = (
    "['/step.json?l=0', '/dir/', '/dir/?x=1', '/sub/?y=2', '/file.json?v=1', "
    "location.href.split('#')[0]]"
)
SEARCHLESS = (
    "['/step.json', '/sub/', '/file.json', location.origin + location.pathname]"
)
ELSEWHERE = "[0, 1, 2, 3].map((i) => '/step.json?o=' + i)"
OTHER = "[0, 1, 2, 3].map((i) => 'OTHER/step.json?l=' + i)"
HEAD = "fetch(url, { method: 'HEAD' })"
XHR_HEAD = (
    "new Promise((done) => { const q = new XMLHttpRequest(); "
    "q.open('HEAD', url); q.onloadend = done; q.send(); })"
)
SEGMENT = (
    "await fetch('/step.json?seg=' + i, { headers: { 'Next-Router-Prefetch': '1' } })"
    ".then((r) => r.text()); "
)
LINK_CHECKS = {
    "framework check": (FULL, HEAD, SEGMENT, CLEAN),
    "searchless check": (SEARCHLESS, HEAD, SEGMENT, CLEAN),
    "own get": (FULL, "fetch(url)", "", FAULT),
    "searchless get": (SEARCHLESS, "fetch(url)", "", FAULT),
    "head elsewhere": (ELSEWHERE, HEAD, "", FAULT),
    "head with a header": (
        FULL,
        "fetch(url, { method: 'HEAD', headers: { 'X-Check': '1' } })",
        "",
        FAULT,
    ),
    "xhr head": (FULL, XHR_HEAD, "", FAULT),
    "other origin": (OTHER, HEAD, "", FAULT),
}


def links(hrefs: Sequence[str]) -> str:
    return "".join(f"<a href='{href}'>Link {i}</a> " for i, href in enumerate(hrefs))


@pytest.mark.parametrize(
    ("targets", "call", "follow", "findings"), LINK_CHECKS.values(), ids=LINK_CHECKS
)
def test_a_head_check_of_a_link_target_and_chains_of_the_pages_own_calls(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    targets: str,
    call: str,
    follow: str,
    findings: list[tuple[object, object]],
) -> None:
    other = site.replace("127.0.0.1", "localhost")
    hrefs = (
        [f"{other}/step.json?l={i}" for i in range(4)] if targets == OTHER else LINKS
    )
    script = (
        f"(async () => {{ const targets = {targets.replace('OTHER', other)}; "
        "for (let i = 0; i < targets.length; i++) { const url = targets[i]; "
        f"await {call}.then(() => 0, () => 0); {follow}}} window.done = true; }})();"
    )
    for folder in ("dir", "sub"):
        (tmp_path / "pages" / folder).mkdir()
    board(tmp_path, "links", script, links(hrefs))
    name = session()
    plain_step(tmp_path, name, "set", "viewport", "768", "900")
    plain_step(tmp_path, name, "open", f"{site}/links.html?tab=1")
    try:
        finished(tmp_path, name)
        found = measured(tmp_path, browser, name)
        assert [item for item in found if item[0] == "fetch-waterfall"] == findings
    finally:
        plain_step(tmp_path, name, "close")


def test_a_head_to_a_link_target_is_a_prefetch_before_any_reply(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    del browser
    script = "for (const u of ['?l=0', '?o=0', '']) fetch('/step.json' + u, { method: 'HEAD' });"
    board(tmp_path, "held", script, links(LINKS))
    name = session()
    open_board(tmp_path, site, name, "held")
    try:
        plain_step(tmp_path, name, "eval", HOLD_ON)
        plain_step(tmp_path, name, "open", f"{site}/held.html")
        until(
            tmp_path,
            name,
            "window.__heMode === 'hold' && window.__heRequests.length === 3",
        )
        read = "JSON.stringify(window.__heRequests.map((e) => [e.prefetch, e.end, e.held === true]))"
        marks = json.loads(json.loads(plain_step(tmp_path, name, "eval", read)))
        assert marks == [[True, 0, True], [False, 0, True], [True, 0, True]]
    finally:
        plain_step(tmp_path, name, "close")
