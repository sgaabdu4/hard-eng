"""HE-UI loading states with wait steps: a too-long wait is not reached, and the setup open leaves no first-visit mark on the app's origin, also after a redirect; a static page whose only requests are link checks is judged in every state."""

import json
from pathlib import Path
from types import ModuleType

import pytest
from test_browser import Site, plain_step, session
from test_ui_loading_browser import (
    BONES,
    FETCH_ROWS,
    HEADER,
    MAIN,
    NOTICE,
    state_script,
    write_site,
)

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


def capture_states(
    tmp_path: Path, url: str, browser: ModuleType, name: str, wait: str
) -> dict[str, object]:
    states = tmp_path / "states.json"
    states.write_text(
        json.dumps([{"name": name, "url": url, "steps": [["wait", wait]]}])
    )
    code = browser.browser_command(
        tmp_path, ["capture", "--states", str(states), "--session", session()]
    )
    record = json.loads((tmp_path / f".hard-eng/browser/{name}-1280.json").read_text())
    assert code == (1 if record["findings"] else 0)
    return record


@pytest.mark.parametrize("path", ["/plots.html", "/go"], ids=["direct", "redirect"])
def test_wait_only_states_leave_no_first_visit_mark_and_keep_a_held_view_unreached(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    path: str,
) -> None:
    monkeypatch.setattr(browser, "WIDTHS", (1280,))
    rows = state_script(FETCH_ROWS, "data", NOTICE.format("No plots yet"), "")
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
    assert record.get("states_not_reached", []) == ["error"]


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
    code = browser.browser_command(
        tmp_path,
        ["capture", f"{site}/plots.html", "--session", session(), "--name", "plots"],
    )
    record = json.loads((tmp_path / ".hard-eng/browser/plots-1280.json").read_text())
    assert code == (1 if record["findings"] else 0)
    assert record.get("states_not_reached", []) == []


CAN_START_WORK = {
    "script": "<script type='application/json'>{}</script>",
    "frame": "<iframe srcdoc='<p>Inner</p>'></iframe>",
    "object": "<object></object>",
    "media": "<video></video>",
    "refresh": "<meta http-equiv='Refresh' content='900'>",
    "event-attribute": "<p onclick='go()'>Go</p>",
    "custom-element": "<my-part>Part</my-part>",
    "drawn-movement": "<svg><circle r=4><animate attributeName=r to=9 dur=9s /></circle></svg>",
    "css-movement": "<p style='animation:grow 9s 1s'>Grow</p>",
}


def test_only_a_page_that_cannot_start_work_skips_the_quiet_wait(
    tmp_path: Path, site: str, browser: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    from ui_measure import LIMITS
    from ui_requests import settle_script

    monkeypatch.setitem(LIMITS, "action_quiet_ms", 300)
    (tmp_path / "pages/still.html").write_text(
        "<!doctype html><title>S</title><style>@keyframes grow{to{height:9em}}</style><main></main>"
    )
    (tmp_path / "pages/dot.svg").write_text("<svg xmlns='http://www.w3.org/2000/svg'/>")
    pages = {"plain": "<p style='transition:all 1s'>Text</p>", **CAN_START_WORK}
    timed = f"""(async () => {{
const waits = {{}};
for (const [name, html] of Object.entries({json.dumps(pages)})) {{
  document.querySelector("main").innerHTML = html + "<img src='/dot.svg?" + name + "'>";
  await document.querySelector("img").decode().catch(() => null);
  const start = performance.now();
  await {settle_script()};
  waits[name] = performance.now() - start > 150;
}}
return waits;
}})()"""
    tab = session()
    plain_step(tmp_path, tab, "open", f"{site}/still.html")
    try:
        waits = json.loads(plain_step(tmp_path, tab, "eval", timed))
    finally:
        plain_step(tmp_path, tab, "close")
    assert waits == {name: name != "plain" for name in pages}
