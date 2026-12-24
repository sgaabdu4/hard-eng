"""HE-UI loading states with wait steps: a too-long wait is not reached, and the setup open leaves no first-visit mark on the app's origin, also after a redirect; a static page whose only requests are link checks is judged in every state."""

import json
import threading
from collections.abc import Callable
from pathlib import Path
from types import ModuleType

import pytest
from test_browser import Site
from test_ui_loading_browser import (
    BONES,
    FETCH_ROWS,
    HEADER,
    LIST_PAGE,
    MAIN,
    NOTICE,
    SHOW,
    SMALL,
    state_items,
    state_script,
    write_site,
)
from ui_capture import shared_session

FIRST_VISIT = (
    "<script>if (!sessionStorage.getItem('seen')) {"
    "sessionStorage.setItem('seen', '1');"
    "document.querySelector('header').insertAdjacentHTML("
    "'beforeend', '<h1 id=welcome>Welcome</h1>');}</script>"
)


def test_a_numeric_wait_longer_than_the_state_limit_is_unreached() -> None:
    import ui_load_frames

    sent: list[tuple[str, ...]] = []

    def step(*arguments: str, text: str = "") -> str:
        sent.append(arguments)
        return ""

    opened = (False, "http://x/plots")
    assert ui_load_frames._wait_ready(step, opened, [["wait", "16000"]]) is None
    assert sent == []


def capture_record(
    tmp_path: Path, browser: ModuleType, arguments: list[str], name: str
) -> dict[str, object]:
    """The 1280 record of a one-width capture in the worker's shared browser, after its exit code matches its findings."""
    with shared_session(browser) as shared:
        code = browser.browser_command(
            tmp_path, ["capture", *arguments, "--session", shared]
        )
    record = json.loads((tmp_path / f".hard-eng/browser/{name}-1280.json").read_text())
    assert code == (1 if record["findings"] else 0)
    return record


def capture_states(
    tmp_path: Path, url: str, browser: ModuleType, name: str, wait: str
) -> dict[str, object]:
    states = tmp_path / "states.json"
    states.write_text(
        json.dumps([{"name": name, "url": url, "steps": [["wait", wait]]}])
    )
    return capture_record(tmp_path, browser, ["--states", str(states)], name)


def capture_plots(
    tmp_path: Path,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    page: tuple[str, str, str],
) -> tuple[list[tuple[object, object, object]], dict[str, object]]:
    """Every finding as (state, rule, place) and the record of a page at `site` with `body` and `script`, at 1280 only."""
    site, body, script = page
    monkeypatch.setattr(browser, "WIDTHS", (1280,))
    write_site(tmp_path, body, script)
    record = capture_record(
        tmp_path, browser, [f"{site}/plots.html", "--name", "plots"], "plots"
    )
    findings = record["findings"]
    assert isinstance(findings, list)
    return sorted((f.get("state", ""), f["rule"], f["at"]) for f in findings), record


@pytest.mark.parametrize("path", ["/plots.html", "/go"], ids=["direct", "redirect"])
def test_wait_only_states_leave_no_first_visit_mark_and_count_a_reached_wait_as_reached(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    path: str,
) -> None:
    monkeypatch.setattr(browser, "WIDTHS", (1280,))
    rows = state_script(
        FETCH_ROWS,
        "data",
        NOTICE.format("No plots yet"),
        FAILED_NOTICE + " document.querySelector('main h1').style.color = '#ccc';",
    )
    write_site(tmp_path, HEADER + FIRST_VISIT + MAIN.replace("BODY", BONES), rows)
    target = site.replace("127.0.0.1", "localhost") + "/plots.html"
    serve = Site.do_GET

    def redirect(handler: Site) -> None:
        if handler.path != "/go":
            serve(handler)
            return
        handler.send_response(302)
        handler.send_header("Location", target)
        handler.end_headers()

    monkeypatch.setattr(Site, "do_GET", redirect)
    record = capture_states(tmp_path, f"{site}{path}", browser, "first", "#welcome")
    findings = record["findings"]
    assert isinstance(findings, list)
    assert [f for f in findings if f["rule"] == "frame-moved"] == []
    assert state_items(findings) == [("error", "contrast", "main > h1")]
    assert "states_not_reached" not in record


PLOTS = HEADER + MAIN.replace("BODY", BONES)
ICON = (
    '<button aria-label="{}"'
    ' style="min-width:0;min-height:0;width:20px;height:20px"></button>'
)
FAILED_NOTICE = SHOW + "'Plots failed to load';"
BAR = (
    '<div id=bar role=progressbar aria-label="Plots on the way"'
    ' style="height:8px;width:10%;background:#ccc"></div>'
)
GROW = (
    "setInterval(() => { const bar = document.getElementById('bar');"
    " if (bar) bar.style.width = `${(parseFloat(bar.style.width) % 90) + 1}%`; }, 100); "
)
GOAL = '<progress value=60 max=100 aria-label="Watering goal"></progress>'
DRAWN_BAR = '<div style="height:8px;width:120px;margin:4px 0;background:#2a6"></div>'
BARS = (
    "fetch('/rows.json').then((reply) => reply.json()).then((rows) => { "
    + SHOW
    + "rows.map(() => '"
    + DRAWN_BAR
    + "').join('') || '"
    + NOTICE.format("No plots yet")
    + "'; }, () => {});"
)
LOADING_BAR = (
    '<div role=progressbar aria-label="Plots on the way"'
    ' style="width:120px;height:8px;background:#ccc"></div>'
)
SHADOW_BAR = (
    "customElements.define('plot-bar', class extends HTMLElement { connectedCallback() {"
    " if (!this.shadowRoot) this.attachShadow({ mode: 'open' }).innerHTML = '"
    + LOADING_BAR
    + "'; } }); "
)
SPIN = (
    "<style>@keyframes pulse{to{opacity:.4}}"
    "@media (prefers-reduced-motion:reduce){.spin{animation:none}}</style>"
    '<div class=spin style="width:24px;height:24px;margin:24px 0;background:#ccc;'
    'animation:pulse 1s linear infinite alternate"></div>'
)
SVG_BAR = (
    '<svg role=progressbar aria-label="{}" width=24 height=24>'
    '<circle cx=12 cy=12 r=10 fill="{}"></circle></svg>'
)
CLEAR_BOX = '<div style="min-height:120px"></div>'
SWATCH = (
    '<span style="display:inline-block;width:12px;height:12px;'
    'margin:0 24px;background:#2a6"></span>'
)
BADGE_NOTICE = (
    '<div style="width:80px;margin:24px">'
    + SWATCH
    + '<svg width=24 height=24><path d="M2 2h20v20H2z"></path></svg></div>'
    + NOTICE.format("No plots yet")
)
SHADOW_CHART = (
    "customElements.define('plot-chart', class extends HTMLElement { connectedCallback() {"
    " this.style.cssText = 'display:block;margin:24px;padding:8px;background:#eee';"
    " if (!this.shadowRoot) this.attachShadow({ mode: 'open' }).innerHTML ="
    " '<div id=box style=\"width:240px;height:120px;background:#e5e5e5\"></div>'; } });"
    " const chart = () => document.querySelector('plot-chart');"
    " const box = () => chart().shadowRoot.getElementById('box');"
    " const put = (text) => { chart().style.background = 'none';"
    " box().style.background = 'none'; box().textContent = text; };"
    " fetch('/rows.json').then((reply) => reply.json())"
    ".then((rows) => put(rows.join(', ')), () => put('Could not load plots'));"
)
ROWS_OR_KEEP = (
    "fetch('/rows.json').then((reply) => reply.json()).then((rows) => { if (rows.length) "
    + SHOW
    + "rows.map((row) => `<p>${row}</p>`).join(''); }, () => { "
    + FAILED_NOTICE
    + " });"
)
NAMED_BAR = (
    "<div role=progressbar class=bar aria-labelledby={}"
    ' style="width:120px;height:8px;margin:24px 0;background:#ccc"></div>'
)
REPLACE_WAIT = (
    "const put = (html) => { const box = document.createElement('div');"
    " box.innerHTML = html; document.getElementById('wait').replaceWith(...box.children); };"
    " fetch('/rows.json').then((reply) => reply.json()).then((rows) =>"
    f" put(rows.length ? '{DRAWN_BAR}{DRAWN_BAR}' : '{NOTICE.format('No plots yet')}'),"
    f" () => put('{ICON.format('Try again')}'));"
)
HIDE_SPIN = (
    "const show = (rows) => { const spin = document.querySelector('.spin');"
    " if (rows.length) spin.remove(); else spin.style.visibility = 'hidden'; "
)


type Judge = Callable[[str, str, list[tuple[str, str, str]]], None]


@pytest.fixture
def judged(
    tmp_path: Path, site: str, browser: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> Judge:
    """Check that a page's state findings are the expected ones and no state is left unreached."""

    def judge(body: str, script: str, expected: list[tuple[str, str, str]]) -> None:
        found, record = capture_plots(
            tmp_path, browser, monkeypatch, (site, body.replace("BODY", ""), script)
        )
        assert found == expected
        assert "states_not_reached" not in record

    return judge


@pytest.mark.parametrize(
    ("body", "script", "fault"),
    [
        (
            PLOTS,
            state_script(FETCH_ROWS, "data", NOTICE.format("No plots yet"), ""),
            ("error", "failure-not-shown", "page"),
        ),
        (
            HEADER + MAIN.replace("BODY", BAR),
            GROW + state_script(FETCH_ROWS, "data", BAR, FAILED_NOTICE),
            ("empty", "empty-not-shown", "page"),
        ),
    ],
    ids=["failure-keeps-the-held-view", "empty-keeps-a-growing-progress-bar"],
)
def test_a_state_that_keeps_the_held_text_is_judged_not_left_unreached(
    judged: Judge, body: str, script: str, fault: tuple[str, str, str]
) -> None:
    judged(body, script, [fault])


@pytest.mark.parametrize(
    ("body", "script", "expected"),
    [
        (
            PLOTS,
            state_script(
                FETCH_ROWS,
                "data",
                NOTICE.format("No plots yet"),
                SHOW + f"'{ICON.format('Try again')}';",
            ),
            [("error", "tap-size", "Try again")],
        ),
        (
            PLOTS,
            state_script(
                FETCH_ROWS, "data", ICON.format("Clear filters"), FAILED_NOTICE
            ),
            [("empty", "tap-size", "Clear filters")],
        ),
        (
            PLOTS,
            state_script(FETCH_ROWS, "data", BONES, FAILED_NOTICE),
            [],
        ),
        (
            HEADER + MAIN.replace("<div id=rows>", "<div id=rows aria-busy=true>"),
            state_script(FETCH_ROWS, "data", "", FAILED_NOTICE).replace(
                "const show = (rows) => { ",
                "const show = (rows) => {"
                " document.getElementById('rows').removeAttribute('aria-busy'); ",
            ),
            [],
        ),
        (
            PLOTS.replace("</nav>", GOAL + "</nav>"),
            state_script(
                FETCH_ROWS, "data", ICON.format("Clear filters"), FAILED_NOTICE
            ),
            [("empty", "tap-size", "Clear filters")],
        ),
        (
            PLOTS.replace("</nav>", GOAL + "</nav>").replace(
                BONES,
                '<div aria-busy=true style="width:40px;height:40px;background:#ccc"></div>',
            ),
            BARS,
            [("error", "failure-not-shown", "page")],
        ),
        (
            MAIN.replace("<h1>Plots</h1>", "").replace("BODY", LOADING_BAR),
            BARS,
            [("error", "failure-not-shown", "page")],
        ),
        (
            PLOTS.replace("</main>", SPIN + "</main>"),
            state_script(
                FETCH_ROWS,
                "data",
                ICON.format("Clear filters"),
                "document.querySelector('.spin').remove(); " + FAILED_NOTICE,
            ).replace("const show = (rows) => { ", HIDE_SPIN),
            [
                ("empty", "tap-size", "Clear filters"),
                ("loading", "motion-limits", "div"),
            ],
        ),
        (
            HEADER + MAIN.replace("BODY", "<plot-bar></plot-bar>"),
            SHADOW_BAR + BARS,
            [("error", "failure-not-shown", "page")],
        ),
        (
            HEADER
            + "<main><h1>Plots</h1><div style=position:relative>"
            + LOADING_BAR.replace("Plots on the way", "Watering goal")
            + "</div><div id=rows style=position:relative>"
            + LOADING_BAR
            + "</div></main>",
            BARS,
            [("error", "failure-not-shown", "page")],
        ),
        (
            HEADER
            + "<main><h1>Plots</h1><div id=rows><div aria-busy=true"
            + ' style="width:40px;height:40px;background:#ccc"></div></div>'
            + GOAL
            + "</main>",
            BARS.replace(
                "() => {});", "() => { " + SHOW + f"'{ICON.format('Try again')}'; }});"
            ),
            [("error", "action-row-gap", "div"), ("error", "tap-size", "Try again")],
        ),
        (
            HEADER.replace("</nav>", SVG_BAR.format("Watering goal", "#2a6") + "</nav>")
            + MAIN.replace("BODY", SVG_BAR.format("Plots on the way", "#ccc")),
            BARS,
            [("error", "failure-not-shown", "page")],
        ),
        (
            HEADER + MAIN.replace("BODY", ""),
            "document.body.setAttribute('aria-busy', 'true'); "
            + BARS.replace(
                "then((rows) => { ",
                "then((rows) => { document.body.removeAttribute('aria-busy'); ",
            ),
            [("error", "failure-not-shown", "page")],
        ),
        (
            HEADER
            + "<main><h1>Plots</h1><div aria-busy=true id=wait"
            + ' style="width:40px;height:40px;background:#ccc"></div>'
            + GOAL
            + "</main>",
            REPLACE_WAIT,
            [("error", "tap-size", "Try again")],
        ),
        (
            HEADER
            + "<main><h2 id=goal-name>Watering goal</h2><h2 id=chart-name>Plots</h2>"
            + "<div id=rows>"
            + NAMED_BAR.format("chart-name")
            + "</div>"
            + NAMED_BAR.format("goal-name")
            + "</main>",
            BARS,
            [("error", "failure-not-shown", "page")],
        ),
        (
            HEADER
            + "<main><h1>Plots</h1><div aria-busy=true id=wait"
            + ' style="width:40px;height:40px;background:#ccc"></div>'
            + GOAL.replace("<progress", "<progress id=goal class=pending")
            + "</main>",
            "document.getElementById('goal').className = 'pending'; "
            + REPLACE_WAIT.replace(
                "put(rows.length",
                "(document.getElementById('goal').className = 'ready', put)(rows.length",
            ),
            [("error", "tap-size", "Try again")],
        ),
        (
            HEADER + MAIN.replace("BODY", ""),
            state_script(FETCH_ROWS, "data", "", FAILED_NOTICE),
            [],
        ),
        (HEADER + MAIN.replace("BODY", CLEAR_BOX), BARS, []),
        (HEADER + MAIN.replace("BODY", BADGE_NOTICE), ROWS_OR_KEEP, []),
        (HEADER + MAIN.replace("BODY", "<plot-chart></plot-chart>"), SHADOW_CHART, []),
    ],
    ids=[
        "failure-shows-an-icon-only-retry",
        "empty-list-keeps-the-held-text",
        "empty-keeps-the-skeleton",
        "empty-clears-its-only-busy-mark",
        "empty-list-under-an-always-shown-meter",
        "failure-keeps-a-chart-spinner-under-a-shared-meter",
        "failure-keeps-the-only-mark-on-a-page-with-no-text",
        "empty-hides-a-spinner-that-keeps-turning",
        "failure-keeps-a-bar-inside-a-shadow-root",
        "failure-keeps-a-chart-bar-placed-like-the-goal-bar-in-its-card",
        "failure-shows-a-retry-above-a-goal-meter-that-moved",
        "failure-keeps-an-svg-bar-beside-an-svg-goal-bar",
        "failure-keeps-the-whole-page-busy",
        "failure-shows-a-retry-where-the-chart-adds-siblings-before-the-meter",
        "failure-keeps-a-chart-bar-named-by-its-heading",
        "failure-shows-a-retry-beside-a-meter-whose-class-changes-on-load",
        "empty-with-the-held-text-and-no-loading-view",
        "failure-keeps-a-clear-box-that-only-held-space-for-the-chart",
        "empty-keeps-a-first-view-notice-with-a-painted-icon-in-a-badge",
        "failure-shows-its-message-in-place-of-a-placeholder-in-a-shadow-root",
    ],
)
def test_a_page_with_the_held_text_is_judged_by_its_loading_view(
    judged: Judge, body: str, script: str, expected: list[tuple[str, str, str]]
) -> None:
    judged(body, script, expected)


def test_an_unknown_loaded_page_keeps_the_text_wait_and_never_faults() -> None:
    from ui_held_view import (
        PAGE_TEXT,
        TEXT_AND_REQUESTS,
        Held,
        loading_view,
        not_shown,
        still_held,
    )

    replies = {PAGE_TEXT: "Plots", TEXT_AND_REQUESTS: ["Plots", 1, False]}

    def step(*arguments: str, text: str = "") -> str:
        return json.dumps(replies.get(arguments[1], [[], [], []]))

    opened = (False, "http://x/plots")
    held = loading_view(step, Held("Plots", 0, ["goal"], [], True), True)
    assert still_held(step, opened, held)
    assert not_shown(step, "error", held, opened, opened[1]) is None


BACKOFF = (
    LIST_PAGE.replace("EMPTY", NOTICE.format("No plots yet"))
    + " const load = (gaps) => fetch('/rows.json').then((reply) => reply.json())"
    ".then((data) => show(data), () => { if (gaps.length) {"
    " setTimeout(() => load(gaps.slice(1)), gaps[0]); return; } "
    + SHOW
    + f"'{SMALL.format('Plots failed to load')}'; }}); load([1000, 2000, 4000]);"
)


@pytest.mark.parametrize("slow", [False, True], ids=["prompt", "slow-loaded-open"])
def test_an_app_that_retries_with_backoff_reaches_its_error_state(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    slow: bool,
) -> None:
    if slow:
        slow_rows(monkeypatch, 4, lambda asked: asked == 1)
    found, record = capture_plots(
        tmp_path, browser, monkeypatch, (site, PLOTS, BACKOFF)
    )
    assert [item for item in found if item[0] == "error"] == [
        ("error", "text-size", "Plots failed to load")
    ]
    assert "states_not_reached" not in record


def test_a_failure_that_changes_its_view_under_a_polling_widget_is_measured(
    tmp_path: Path, site: str, browser: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    found, record = capture_plots(
        tmp_path,
        browser,
        monkeypatch,
        (
            site,
            PLOTS,
            state_script(
                FETCH_ROWS,
                "data",
                NOTICE.format("No plots yet"),
                SHOW + f"'{ICON.format('Try again')}';",
            )
            + " setInterval(() => fetch('/rows.json').catch(() => null), 2000);",
        ),
    )
    assert found == [("error", "tap-size", "Try again")]
    assert "states_not_reached" not in record


def slow_rows(
    monkeypatch: pytest.MonkeyPatch, delay: float, late: Callable[[int], bool]
) -> None:
    """The test server answers each rows request whose number `late` picks `delay` seconds late, as a slow data service does."""
    serve, asked = Site.do_GET, [0]

    def answer(handler: Site) -> None:
        if handler.path == "/rows.json":
            asked[0] += 1
            if late(asked[0]):
                threading.Event().wait(delay)
        serve(handler)

    monkeypatch.setattr(Site, "do_GET", answer)


@pytest.mark.parametrize(
    ("empty", "expected"),
    [
        (SMALL.format("No plots yet"), [("empty", "text-size", "No plots yet")]),
        (BONES, []),
    ],
    ids=[
        "then-shows-its-notice",
        "then-keeps-the-skeleton",
    ],
)
def test_an_empty_reply_pending_past_the_quiet_time_is_judged_after_it_lands(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    empty: str,
    expected: list[tuple[str, str, str]],
) -> None:
    slow_rows(monkeypatch, 8, lambda asked: asked > 1)
    found, record = capture_plots(
        tmp_path,
        browser,
        monkeypatch,
        (site, PLOTS, state_script(FETCH_ROWS, "data", empty, FAILED_NOTICE)),
    )
    assert found == expected
    assert "states_not_reached" not in record


def test_a_held_page_whose_requests_never_stop_ends_at_the_retry_limit(
    tmp_path: Path, site: str, browser: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    found, record = capture_plots(
        tmp_path,
        browser,
        monkeypatch,
        (
            site,
            PLOTS,
            (
                "let timer; const poll = () => fetch('/rows.json')"
                ".then((reply) => reply.json()).then((rows) => { if (rows.length) {"
                " clearInterval(timer); document.getElementById('rows').innerHTML ="
                " rows.map((row) => `<p>${row}</p>`).join(''); } }, () => null);"
                " poll(); timer = setInterval(poll, 1000);"
            ),
        ),
    )
    assert found == []
    assert record["states_not_reached"] == ["error", "empty"]


ROOT = "document.getElementById('root')"
SHELL_BODY = (
    f"{HEADER}<main id=root data-early-shell><h1>Plots</h1>"
    f"{SMALL.format('Garden plots open soon')}</main>"
)
SHELL_SCRIPT = (
    f"const show = (html) => {{ {ROOT}.innerHTML = '<h1>Plots</h1>' + html;"
    f" {ROOT}.removeAttribute('data-early-shell'); }};"
    " fetch('/rows.json').then((reply) => reply.json()).then((rows) =>"
    " show(rows.length ? rows.map((row) => `<p>${row}</p>`).join('')"
    f" : '{NOTICE.format('No plots yet')}'),"
    f" () => show('{SMALL.format('Plots failed to load')}'));"
)


def test_an_early_shell_is_judged_as_loading_and_its_error_text_is_measured(
    tmp_path: Path, site: str, browser: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    found, record = capture_plots(
        tmp_path, browser, monkeypatch, (site, SHELL_BODY, SHELL_SCRIPT)
    )
    assert found == [
        ("error", "text-size", "Plots failed to load"),
        ("loading", "text-size", "Garden plots open soon"),
    ]
    assert "states_not_reached" not in record


def test_the_held_state_faults_belong_to_the_states_owner() -> None:
    from ui_measure import FINDING_RULES

    assert {
        rule: FINDING_RULES.get(rule)
        for rule in ("failure-not-shown", "empty-not-shown")
    } == {"failure-not-shown": "States", "empty-not-shown": "States"}


LINK_CHECKS = (
    "Promise.all(['/rows.json?bed=north', '/rows.json'].map((url) => "
    "fetch(url, { method: 'HEAD' })));"
)


def test_a_static_page_whose_only_requests_are_link_checks_is_judged_in_every_state(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setattr(browser, "WIDTHS", (1280,))
    body = "<p>North bed has tomatoes</p><a href='/rows.json?bed=north'>North bed</a>"
    write_site(tmp_path, HEADER + MAIN.replace("BODY", body), LINK_CHECKS)
    record = capture_record(
        tmp_path, browser, [f"{site}/plots.html", "--name", "plots"], "plots"
    )
    assert record.get("states_not_reached", []) == []


def test_a_wait_selector_that_the_loading_page_shows_does_not_count_as_reached(
    tmp_path: Path, site: str, browser: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(browser, "WIDTHS", (1280,))
    write_site(
        tmp_path,
        PLOTS,
        state_script(FETCH_ROWS, "data", NOTICE.format("No plots yet"), ""),
    )
    record = capture_states(tmp_path, f"{site}/plots.html", browser, "rows", "#rows")
    findings = record["findings"]
    assert isinstance(findings, list)
    assert [f["rule"] for f in findings if f.get("state") == "error"] == [
        "failure-not-shown"
    ]


LONG_GAP = (
    LIST_PAGE.replace("EMPTY", NOTICE.format("No plots yet"))
    + " const load = (gaps) => fetch(`/rows.json?t=${Date.now()}`)"
    ".then((reply) => reply.json()).then((data) => show(data), () => {"
    " if (gaps.length) setTimeout(() => load(gaps.slice(1)), gaps[0]); });"
    " load([1000, 30000]);"
)


def test_a_failed_page_that_retried_is_not_judged_on_quiet_alone(
    tmp_path: Path, site: str, browser: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    found, record = capture_plots(
        tmp_path, browser, monkeypatch, (site, PLOTS, LONG_GAP)
    )
    assert [item for item in found if item[0] == "error"] == []
    assert record["states_not_reached"] == ["error"]


TWICE_KEPT = (
    "const get = (query) => fetch(`/rows.json${query}`).then((reply) => reply.json());"
    " get(FIRST).catch(() => {}); get(SECOND).then((rows) => { if (rows.length) "
    + SHOW
    + "rows.map((row) => `<p>${row}</p>`).join(''); }, () => {});"
)
RANGES = ("'?from=1700000000000'", "'?from=1690000000000'")


@pytest.mark.parametrize(
    ("queries", "state", "found_rule"),
    [
        (("''", "''"), "empty", "empty-not-shown"),
        (RANGES, "error", "failure-not-shown"),
    ],
    ids=["empty-asked-twice", "two-time-ranges"],
)
def test_only_the_same_address_twice_on_a_failed_page_counts_as_a_retry(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    queries: tuple[str, str],
    state: str,
    found_rule: str,
) -> None:
    script = TWICE_KEPT.replace("FIRST", queries[0]).replace("SECOND", queries[1])
    body = HEADER + MAIN.replace("BODY", LOADING_BAR)
    found, record = capture_plots(tmp_path, browser, monkeypatch, (site, body, script))
    assert (state, found_rule, "page") in found
    missed = record.get("states_not_reached", [])
    assert isinstance(missed, list)
    assert state not in missed


STATUS_DOT = (
    '<span data-mark class=pending style="display:block;width:12px;height:12px;'
    'background:#2a6"></span>'
)
WIDE = "display:block;width:200px;height:80px;border:0;background:#ccc"


@pytest.mark.parametrize(
    ("mark", "change"),
    [
        (STATUS_DOT, "el.className = 'ready'"),
        (
            f'<button data-mark aria-label="Sync" style="{WIDE}"></button>',
            "el.ariaLabel = 'Synced'",
        ),
        (
            f'<input data-mark class=pending aria-label="Amount" style="{WIDE}">',
            "el.className = 'ready'",
        ),
        (
            f'<a data-mark href="#" aria-label="Map" style="{WIDE}"></a>',
            "el.ariaLabel = 'Open map'",
        ),
        (
            f'<img data-mark class=pending alt="" src="data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7" style="{WIDE}">',
            "el.className = 'ready'",
        ),
    ],
    ids=["status-dot", "icon-button", "input", "link", "image"],
)
def test_a_painted_control_or_small_mark_is_no_skeleton(
    judged: Judge, mark: str, change: str
) -> None:
    script = (
        "fetch('/rows.json').then((reply) => reply.json()).then((rows) => {"
        f" const el = document.querySelector('[data-mark]'); {change}; "
        + SHOW
        + "rows.map((row) => `<p>${row}</p>`).join('') || '"
        + NOTICE.format("No plots yet")
        + "'; }, () => {});"
    )
    judged(HEADER + MAIN.replace("BODY", "") + mark, script, [])
