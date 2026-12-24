"""HE-UI one page state: the picture and the measure of one capture record come from the same state of the page."""

import json
import time
from pathlib import Path
from types import ModuleType

import pytest
import ui_load_frames
from test_browser import Site, plain_step, session
from test_ui_loading_browser import HEADER, write_site

SPIN = (
    "<style>@keyframes slide{to{transform:translateX(80px)}}"
    ".bar{width:200px;height:8px;background:#888;animation:slide 1s linear infinite}</style>"
)
BAR = f"{SPIN}<div class=bar></div>"
LOADING = f"<div id=view><p>Loading plots</p>{BAR}</div>"
FAILED = '<p style="color:#ccc">Plots could not load</p>'
MASKED = "window.hardEngMasked"
AFTER_SCRIPT = (
    "const real = JSON.stringify; JSON.stringify = (value, ...rest) => {"
    " if (value && value.measured) { JSON.stringify = real; setTimeout(() => { CHANGE }, 0); }"
    " return real(value, ...rest); };"
)
ONCE = (
    "const wait = setInterval(() => { if (!SIGN) return; clearInterval(wait);"
    " CHANGE }, 0);"
)
NEW_VIEW = f"view.innerHTML = {json.dumps(FAILED)};"
NEW_WORDS = (
    "const words = view.querySelector('p'); words.textContent = 'Plots could not load';"
    " words.style.color = '#ccc';"
)
CLOCK = "setInterval(() => { view.textContent = new Date().toISOString().slice(11, 23); }, 30);"
SLIDES = "".join(
    f"<p class=slide>Bed {name}</p>" for name in ("north", "south", "east")
)
CAROUSEL = (
    f"view.innerHTML = '{SLIDES}'; let shown = 0; setInterval(() => {{ shown += 1;"
    " view.querySelectorAll('.slide').forEach((slide, at) => {"
    " slide.style.display = at === shown % 3 ? '' : 'none'; }); }, 30);"
)
TICKER = (
    "view.innerHTML = '<ul></ul>'; let item = 0; const list = view.firstChild;"
    " const add = () => list.insertAdjacentHTML('beforeend', `<li>Frost warning ${'!'.repeat(1 + item++ % 7)}</li>`);"
    " add(); add(); setInterval(() => { add(); list.firstChild.remove(); }, 30);"
)


def measured(
    tmp_path: Path, site: str, browser: ModuleType, body: str, script: str
) -> tuple[int, list[dict[str, object]] | None]:
    """`browser measure` of the open page: its exit code and the findings of its record, None when it kept none."""
    write_site(tmp_path, f"{HEADER}<main><h1>Plots</h1>{body}</main>", script)
    name = session()
    plain_step(tmp_path, name, "open", f"{site}/plots.html")
    try:
        code = browser.browser_command(
            tmp_path, ["measure", "--session", name, "--name", "plots"]
        )
    finally:
        plain_step(tmp_path, name, "close")
    records = list((tmp_path / ".hard-eng/browser").glob("plots-*.json"))
    images = list((tmp_path / ".hard-eng/browser").glob("plots-*.png"))
    assert len(records) == len(images)
    return code, json.loads(records[0].read_text())["findings"] if records else None


@pytest.mark.parametrize(
    ("sign", "change"),
    [
        (MASKED, NEW_VIEW),
        (None, NEW_VIEW),
        (MASKED, NEW_WORDS),
    ],
    ids=["after-the-measure", "inside-the-measure", "words-alone"],
)
def test_a_page_that_changes_between_the_measure_and_the_picture_is_taken_again(
    tmp_path: Path, site: str, browser: ModuleType, sign: str | None, change: str
) -> None:
    once = AFTER_SCRIPT if sign is None else ONCE.replace("SIGN", sign)
    script = once.replace("CHANGE", change)
    code, found = measured(tmp_path, site, browser, LOADING, script)
    assert code == 0
    assert found is not None
    rules = {item["rule"] for item in found}
    assert "contrast" in rules
    if change == NEW_VIEW:
        assert "motion-limits" not in rules


CARDS = "".join(
    f"<article><h2>Bed {n}</h2><p>Soil is moist and ready.</p></article>"
    for n in range(120)
)
FIXED = '<div style="position:fixed;bottom:0;left:0;right:0;height:300px;background:#eee">Season notes</div>'
LARGE = f"{CARDS}{FIXED}<div id=view></div>"
ROLES = (
    "let take = 0; setInterval(() => view.setAttribute('role', `step-${take++}`), 10);"
)


def each_take(busy: str, done: str) -> str:
    """`view` shows `done` once the measure has read the page and `busy` once the page is hidden for the picture, in every take."""
    return (
        f"view.innerHTML = {json.dumps(busy)}; const real = JSON.stringify;"
        " JSON.stringify = (value, ...rest) => {"
        f" if (value && value.measured) view.innerHTML = {json.dumps(done)};"
        f" else if (value && value.boxes) view.innerHTML = {json.dumps(busy)};"
        " return real(value, ...rest); };"
    )


SPINNER = each_take(f"{SPIN}<div class=bar></div>", "")
BUSY_LOOP = each_take(f"<p>Loading plots</p>{BAR}", CARDS)


def record(tmp_path: Path) -> dict[str, object]:
    (path,) = (tmp_path / ".hard-eng/browser").glob("plots-*.json")
    return json.loads(path.read_text())


@pytest.mark.parametrize("script", [ROLES, SPINNER], ids=["elements", "spinner"])
def test_a_large_page_that_keeps_moving_keeps_a_marked_record(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    capsys: pytest.CaptureFixture[str],
    script: str,
) -> None:
    code, found = measured(tmp_path, site, browser, LARGE, script)
    assert (code, found is not None) == (0, True)
    assert record(tmp_path)["page_changed"] is True
    assert "unmoved" not in record(tmp_path)
    assert "page_changed" in capsys.readouterr().err


def test_a_page_in_its_loading_view_at_every_measure_keeps_no_record(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    capsys: pytest.CaptureFixture[str],
) -> None:
    assert measured(tmp_path, site, browser, LOADING, BUSY_LOOP) == (1, None)
    assert "loading view" in capsys.readouterr().err


WORDS = (
    "let tick = 0; setInterval(() => { document.querySelector('.live').textContent ="
    " `Reading ${tick++ % 9}`; }, 50);"
)
GROWS = (
    "setTimeout(() => document.querySelector('h1').insertAdjacentHTML('afterend',"
    " '<div style=\"height:400px\">Frost notice</div>'), 700);"
)


@pytest.mark.parametrize(
    ("script", "shifted"),
    [(WORDS, False), (WORDS + GROWS, True)],
    ids=["words-alone", "a-real-shift"],
)
def test_a_later_take_adds_no_layout_shift(
    tmp_path: Path, site: str, browser: ModuleType, script: str, shifted: bool
) -> None:
    body = "<p class=live>Reading 0</p>" + "<p>Soil is moist.</p>" * 60 + FIXED
    if shifted:
        script = (
            f"{script} const wait = Date.now() + 900; while (Date.now() < wait) {{}}"
        )
    code, found = measured(tmp_path, site, browser, body, script)
    assert code == 0
    assert found is not None
    assert ("layout-shift" in {item["rule"] for item in found}) is shifted


BOX = (
    '<div style="width:200px;height:120px;background:linear-gradient(#ddd,#bbb)"></div>'
)
PULSE = (
    "<style>@keyframes pulse{to{opacity:.3}}.dot{width:12px;height:12px;background:#2a2;"
    "animation:pulse 1s linear infinite}</style><div class=dot></div>"
)
TWICE = "fetch('/rows.json'); fetch('/rows.json');"
POLL = "fetch('/rows.json'); setInterval(() => fetch('/rows.json'), 3000);"


@pytest.mark.parametrize(
    ("mark", "script"),
    [(BOX, TWICE), (PULSE, TWICE), (PULSE, POLL)],
    ids=["box-sent-twice", "dot-sent-twice", "dot-polling"],
)
def test_a_finished_page_that_sends_a_request_again_keeps_its_record(
    tmp_path: Path, site: str, browser: ModuleType, mark: str, script: str
) -> None:
    write_site(tmp_path, f"{HEADER}<main><h1>Plots</h1>{CARDS}{mark}</main>", script)
    browser.browser_command(
        tmp_path,
        ["capture", f"{site}/plots.html", "--session", session(), "--name", "plots"],
    )
    assert kept(tmp_path) == [
        "plots-1280.json",
        "plots-390.json",
        "plots-768.json",
    ]


@pytest.mark.parametrize(
    "script", [CLOCK, CAROUSEL, TICKER], ids=["clock", "carousel", "ticker"]
)
def test_ordinary_movement_keeps_its_record(
    tmp_path: Path, site: str, browser: ModuleType, script: str
) -> None:
    code, found = measured(tmp_path, site, browser, "<div id=view></div>", script)
    assert code == 0
    assert found is not None


NEW_TEXT = (
    "fetch('/rows.json').then((reply) => reply.json()).then((rows) => {"
    " view.querySelector('p').textContent = rows.join(', '); });"
)


def captured(tmp_path: Path, site: str, browser: ModuleType, script: str) -> int:
    write_site(tmp_path, f"{HEADER}<main><h1>Plots</h1>{LOADING}</main>", script)
    return browser.browser_command(
        tmp_path,
        ["capture", f"{site}/plots.html", "--session", session(), "--name", "plots"],
    )


def kept(tmp_path: Path) -> list[str]:
    return sorted(
        path.name for path in (tmp_path / ".hard-eng/browser").glob("plots-*.json")
    )


def test_a_loaded_page_that_still_shows_the_held_loading_view_keeps_no_record(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    served = Site.do_GET

    def unanswered(handler: Site) -> None:
        if handler.path.startswith("/never"):
            time.sleep(60)
            return
        served(handler)

    monkeypatch.setattr(Site, "do_GET", unanswered)
    assert captured(tmp_path, site, browser, "fetch('/never.json');") == 1
    assert "still shows the loading view" in capsys.readouterr().err
    assert kept(tmp_path) == []


@pytest.mark.parametrize(
    "box",
    [
        '<div style="width:200px;height:120px;background:linear-gradient(#246,#8ac)"></div>',
        "<progress value=60 max=100 aria-label='Season goal'></progress>",
    ],
    ids=["picture-box", "goal-bar"],
)
def test_a_finished_page_with_a_live_channel_keeps_its_record(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    box: str,
) -> None:
    served = Site.do_GET

    def polled(handler: Site) -> None:
        if handler.path.startswith("/live"):
            time.sleep(60)
            return
        served(handler)

    def no_states(*_: object) -> dict[int, dict[str, object]]:
        return {768: {}}

    monkeypatch.setattr(Site, "do_GET", polled)
    monkeypatch.setattr(browser, "WIDTHS", (768,))
    monkeypatch.setattr(ui_load_frames, "state_pages", no_states)
    body = f"{HEADER}<main><h1>About us</h1><p>We grow beans.</p>{box}</main>"
    write_site(tmp_path, body, "fetch('/live');")
    address = f"{site}/plots.html"
    browser.browser_command(
        tmp_path, ["capture", address, "--session", session(), "--name", "plots"]
    )
    assert kept(tmp_path) == ["plots-768.json"]
    assert "while a data request is open" in capsys.readouterr().out


@pytest.mark.parametrize(
    "script",
    [
        "",
        NEW_TEXT,
    ],
    ids=["no-data-request", "new-text-under-the-same-bar"],
)
def test_a_loaded_page_that_only_looks_like_the_held_page_keeps_its_record(
    tmp_path: Path, site: str, browser: ModuleType, script: str
) -> None:
    captured(tmp_path, site, browser, script)
    assert kept(tmp_path) == [
        "plots-1280.json",
        "plots-390.json",
        "plots-768.json",
    ]
