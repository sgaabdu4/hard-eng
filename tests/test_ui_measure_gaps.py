"""Field text under 16 px on a phone, a fold-away header that opens only from its small button, and scroll ranges that cannot come into view, each with a failing page and a near miss, at every captured width."""

import json
from collections import Counter
from pathlib import Path
from types import ModuleType

import pytest
from ui_capture import WIDTHS, capture

ROWS = "".join(
    f"<li style='height:60px;margin:0;border-bottom:1px solid #d1d5db'>Row {n}</li>"
    for n in range(1, 13)
)


def page(tmp_path: Path, body: str) -> None:
    (tmp_path / "pages/gap.html").write_text(
        "<!doctype html><html lang=en><title>Gap</title>"
        "<style>body{margin:0;font:16px/1.5 sans-serif}main{padding:24px}"
        "ul{list-style:none;margin:0;padding:0}</style>"
        f"<body><main>{body}</main></body>"
    )


def rules(
    tmp_path: Path, site: str, browser: ModuleType, body: str
) -> dict[int, Counter[str]]:
    page(tmp_path, body)
    return capture(browser, tmp_path, site, "gap")


def counts(
    tmp_path: Path, site: str, browser: ModuleType, body: str, rule: str
) -> list[int]:
    found = rules(tmp_path, site, browser, body)
    return [found[width][rule] for width in WIDTHS]


PHONE_ONLY = [1, 0, 0]
NONE = [0, 0, 0]
FIELDS = {
    "a-14-px-text-field": (
        "<input aria-label=Name style='font-size:14px'>",
        PHONE_ONLY,
        14.0,
    ),
    "a-14-px-select": (
        "<select aria-label=Size style='font-size:14px'><option>Small</option></select>",
        PHONE_ONLY,
        14.0,
    ),
    "a-14-px-text-area": (
        "<textarea aria-label=Note style='font-size:14px'></textarea>",
        PHONE_ONLY,
        14.0,
    ),
    "a-15.99-px-text-field": (
        "<input aria-label=Name style='font-size:15.99px'>",
        PHONE_ONLY,
        15.99,
    ),
    "a-15.9975-px-text-field": (
        "<input aria-label=Name style='font-size:15.9975px'>",
        PHONE_ONLY,
        15.9975,
    ),
    "a-16-px-text-field": (
        "<input aria-label=Name style='font-size:16px'>",
        NONE,
        None,
    ),
    "a-small-checkbox": (
        "<label><input type=checkbox style='font-size:12px'> Agree</label>",
        NONE,
        None,
    ),
}


@pytest.mark.parametrize(("body", "expected", "size"), FIELDS.values(), ids=FIELDS)
def test_field_text_under_16_px_fails_on_a_phone(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    body: str,
    expected: list[int],
    size: float | None,
) -> None:
    assert counts(tmp_path, site, browser, body, "field-text") == expected
    if size is not None:
        record = json.loads((tmp_path / ".hard-eng/browser/gap-390.json").read_text())
        [finding] = [
            item for item in record["findings"] if item["rule"] == "field-text"
        ]
        assert finding["px"] == pytest.approx(size, abs=1e-4)
        assert finding["px"] < 16


TOGGLE = (
    "<script>for (const b of document.querySelectorAll('button[aria-expanded]')) "
    "b.addEventListener('click', (e) => { e.stopPropagation(); "
    "const open = b.getAttribute('aria-expanded') === 'true'; "
    "b.setAttribute('aria-expanded', String(!open)); "
    "b.closest('section').querySelector('.body').hidden = open; });</script>"
)
TITLE_TOGGLE = (
    "<script>for (const h of document.querySelectorAll('.head')) "
    "h.addEventListener('click', () => h.querySelector('button').click());</script>"
)
BODY = "<div class=body><p>Three items need a second look.</p></div>"
CHEVRON = "<button aria-expanded=true aria-label=Collapse>v</button>"
HEAD_CSS = "<style>.head{display:flex;justify-content:space-between;align-items:center;padding:8px 0}h2{margin:0}</style>"
FOLDS = {
    "a-header-that-opens-only-from-its-chevron": (
        f"{HEAD_CSS}<section><div class=head><h2>Needs checking</h2>{CHEVRON}</div>{BODY}</section>{TOGGLE}",
        [1, 1, 1],
    ),
    "a-nested-chevron-only-header-inside-an-open-fold-away": (
        (
            f"{HEAD_CSS}<section><div class='head outer'><h2>Settings</h2>{CHEVRON}</div>"
            f"<div class=body><section><div class=head><h3>Alerts</h3>{CHEVRON}</div>{BODY}</section></div></section>"
            f"{TOGGLE}<script>document.querySelector('.outer').addEventListener('click', () => "
            "document.querySelector('.outer button').click());</script>"
        ),
        [1, 1, 1],
    ),
    "a-remounted-nested-chevron-only-header-inside-an-open-fold-away": (
        (
            f"{HEAD_CSS}<section><div class='head outer'><h2>Settings</h2>{CHEVRON}</div>"
            "<div class=host></div></section><script>"
            "const host = document.querySelector('.host'), btn = document.querySelector('.outer button');"
            f"const mount = () => {{ host.innerHTML = `<div class=body><section><div class=head><h3>Alerts</h3>{CHEVRON}</div>{BODY}</section></div>`;"
            "const inner = host.querySelector('button[aria-expanded]');"
            "inner.addEventListener('click', (e) => { e.stopPropagation(); const open = inner.getAttribute('aria-expanded') === 'true';"
            "inner.setAttribute('aria-expanded', String(!open)); inner.closest('section').querySelector('.body').hidden = open; }); };"
            "mount(); btn.addEventListener('click', (e) => { e.stopPropagation(); const open = btn.getAttribute('aria-expanded') === 'true';"
            "btn.setAttribute('aria-expanded', String(!open)); if (open) host.innerHTML = ''; else mount(); });"
            "document.querySelector('.outer').addEventListener('click', () => btn.click());</script>"
        ),
        [1, 1, 1],
    ),
    "a-whole-header-button": (
        (
            f"{HEAD_CSS}<section><button class=head aria-expanded=true style='width:100%'>"
            f"<span>Needs checking</span><span aria-hidden=true>v</span></button>{BODY}</section>{TOGGLE}"
        ),
        NONE,
    ),
    "a-header-whose-title-also-toggles": (
        f"{HEAD_CSS}<section><div class=head><h2>Needs checking</h2>{CHEVRON}</div>{BODY}</section>{TOGGLE}{TITLE_TOGGLE}",
        NONE,
    ),
    "a-title-inside-a-link": (
        f"{HEAD_CSS}<section><div class=head><a href='#more'><h2>Needs checking</h2></a>{CHEVRON}</div>{BODY}</section>{TOGGLE}",
        NONE,
    ),
    "a-tree-row-expander": (
        f"{HEAD_CSS}<ul role=tree><li role=treeitem aria-expanded=true><div class=head><span>Reports</span>{CHEVRON}</div></li></ul>",
        NONE,
    ),
    "a-top-bar-menu-toggle": (
        (
            f"{HEAD_CSS}<header class=head><span>Dashboard</span>"
            "<button aria-expanded=false aria-controls=menu aria-label=Menu>=</button></header>"
            "<nav id=menu hidden><a href='#home'>Home</a></nav>"
            "<script>const m = document.querySelector('[aria-controls=menu]'); m.addEventListener('click', () => { "
            "const open = m.getAttribute('aria-expanded') === 'true'; m.setAttribute('aria-expanded', String(!open)); "
            "document.getElementById('menu').hidden = open; });</script>"
        ),
        NONE,
    ),
    "a-sort-label-beside-a-dropdown": (
        (
            f"{HEAD_CSS}<div class=head style='position:relative'><span>Sort by</span>"
            "<button class=sort aria-expanded=false>Newest</button>"
            "<ul class=pop hidden style='position:absolute;top:40px;right:0'><li>Oldest</li></ul></div>"
            f"<ul class=items>{ROWS}</ul>"
            "<script>const s = document.querySelector('.sort'); s.addEventListener('click', () => { "
            "const open = s.getAttribute('aria-expanded') === 'true'; s.setAttribute('aria-expanded', String(!open)); "
            "document.querySelector('.pop').hidden = open; });</script>"
        ),
        NONE,
    ),
    "a-sort-label-beside-a-linked-dropdown": (
        (
            f"{HEAD_CSS}<div class=head style='position:relative'><span>Sort by</span>"
            "<button class=sort aria-expanded=false aria-controls=pop>Newest</button>"
            "<ul id=pop hidden style='position:absolute;top:40px;right:0'><li>Oldest</li></ul></div>"
            f"<ul class=items>{ROWS}</ul>"
            "<script>const s = document.querySelector('.sort'); s.addEventListener('click', () => { "
            "const open = s.getAttribute('aria-expanded') === 'true'; s.setAttribute('aria-expanded', String(!open)); "
            "document.getElementById('pop').hidden = open; });</script>"
        ),
        NONE,
    ),
    "a-title-under-a-stretched-header-button": (
        (
            f"{HEAD_CSS}<style>.stretch::after{{content:'';position:absolute;inset:0}}</style>"
            "<section><div class=head style='position:relative'><h2>Needs checking</h2>"
            f"<button class=stretch aria-expanded=true aria-label=Collapse>v</button></div>{BODY}</section>{TOGGLE}"
        ),
        NONE,
    ),
}
FOLD_MESSAGE = "a fold-away header opens only from its small button; make the whole header the button"
ADDRESS_TITLE = (
    f"{HEAD_CSS}<section><div class=head><h2>Needs checking</h2>{CHEVRON}</div>{BODY}</section>{TOGGLE}"
    "<script>document.querySelector('h2').addEventListener('click', () => { location.hash = 'picked'; });</script>"
)


@pytest.mark.parametrize(("body", "expected"), FOLDS.values(), ids=FOLDS)
def test_a_fold_away_header_must_open_from_its_title(
    tmp_path: Path, site: str, browser: ModuleType, body: str, expected: list[int]
) -> None:
    assert counts(tmp_path, site, browser, body, "fold-header") == expected


def test_a_title_that_changes_the_address_keeps_the_captured_route(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    assert counts(tmp_path, site, browser, ADDRESS_TITLE, "fold-header") == NONE
    folder = tmp_path / ".hard-eng/browser"
    assert [
        json.loads((folder / f"gap-{width}.json").read_text())["route"]
        for width in WIDTHS
    ] == ["/gap.html"] * len(WIDTHS)


def test_a_fold_header_finding_says_to_make_the_whole_header_the_button(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body, _ = FOLDS["a-header-that-opens-only-from-its-chevron"]
    counts(tmp_path, site, browser, body, "fold-header")
    record = json.loads((tmp_path / ".hard-eng/browser/gap-390.json").read_text())
    [finding] = [item for item in record["findings"] if item["rule"] == "fold-header"]
    assert (finding["at"], finding["why"]) == ("Needs checking", FOLD_MESSAGE)


ACCORDION = (
    HEAD_CSS
    + "".join(
        f"<section><div class=head><h2>{title}</h2><button aria-expanded={start} aria-label=Toggle>v</button></div>"
        f"<div class=body{'' if start == 'true' else ' hidden'}><p>Three items need a second look.</p></div></section>"
        for title, start in (("Open", "true"), ("Closed", "false"))
    )
    + "<script>const all = [...document.querySelectorAll('button[aria-expanded]')]; "
    "for (const b of all) b.addEventListener('click', () => { const opening = b.getAttribute('aria-expanded') !== 'true'; "
    "for (const o of all) { const on = o === b && opening; o.setAttribute('aria-expanded', String(on)); "
    "o.closest('section').querySelector('.body').hidden = !on; } });</script>"
)
HEADER_ACCORDION = ACCORDION.replace(
    "<div class=head><h2>Open</h2><button aria-expanded=true aria-label=Toggle>v</button></div>",
    "<button class=head aria-expanded=true style='width:100%'><span>Open</span></button>",
)
BUTTON_TITLE = (
    f"{HEAD_CSS}<section><div class=head><h2>Needs checking "
    "<button style='width:300px' onclick=\"document.title = 'clicked'\">Delete</button></h2>"
    f"{CHEVRON}</div>{BODY}</section>{TOGGLE}"
)
LABEL_TITLE = (
    f"{HEAD_CSS}<section><div class=head><h2>Needs checking "
    "<label style='display:inline-block;width:300px'><input type=checkbox "
    "onclick=\"document.title = 'clicked'\"> Auto-save</label></h2>"
    f"{CHEVRON}</div>{BODY}</section>{TOGGLE}"
)
OPEN_ONLY_TITLE = (
    f"{HEAD_CSS}<section><div class=head><h2>Needs checking</h2>"
    "<button aria-expanded=false aria-label=Expand>v</button></div>"
    f"<div class=body hidden><p>Three items need a second look.</p></div></section>{TOGGLE}"
    "<script>let taps = 0; document.querySelector('h2').addEventListener('click', () => {"
    "document.title = String(++taps); const b = document.querySelector('button[aria-expanded]');"
    "if (b.getAttribute('aria-expanded') === 'false') b.click(); });</script>"
)
DIALOG = (
    FOLDS["a-header-that-opens-only-from-its-chevron"][0]
    + "<dialog id=ask style='width:100vw;height:100vh;max-width:none;max-height:none;margin:0;padding:0'>"
    + "<button style='width:100%;height:100%' onclick=\"document.title = 'clicked'\">Delete</button></dialog>"
    + "<script>document.getElementById('ask').showModal();</script>"
)
STATES = "[...document.querySelectorAll('button[aria-expanded]')].map((b) => b.getAttribute('aria-expanded')).join()"


def after_probe(
    tmp_path: Path, site: str, browser: ModuleType, body: str, expression: str
) -> object:
    import ui_fold
    from ui_capture import shared_session

    page(tmp_path, body)
    with shared_session(browser) as session:
        tool, folder = browser.ensure_tool(), browser.output_folder(tmp_path)
        browser.require(
            browser.run_tool(tool, folder, session, "open", f"{site}/gap.html")
        )
        ui_fold.fold_findings(tool, folder, session)
        value = browser.require(
            browser.run_tool(tool, folder, session, "eval", expression)
        )
        browser.run_tool(tool, folder, session, "close")
    return json.loads(value)


@pytest.mark.parametrize(
    ("body", "start"),
    [
        (FOLDS["a-header-that-opens-only-from-its-chevron"][0], "true"),
        (FOLDS["a-header-whose-title-also-toggles"][0], "true"),
        (ACCORDION, "true,false"),
        (HEADER_ACCORDION, "true,false"),
    ],
    ids=[
        "chevron-only",
        "title-also-toggles",
        "single-open-accordion",
        "accordion-with-a-whole-header-button",
    ],
)
def test_the_probe_leaves_each_toggle_at_its_start_value(
    tmp_path: Path, site: str, browser: ModuleType, body: str, start: str
) -> None:
    assert after_probe(tmp_path, site, browser, body, STATES) == start


def test_a_working_title_is_tapped_once_and_restored_through_its_toggle(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    assert (
        after_probe(
            tmp_path,
            site,
            browser,
            OPEN_ONLY_TITLE,
            f"document.title + ':' + ({STATES})",
        )
        == "1:false"
    )


@pytest.mark.parametrize(
    "body",
    [DIALOG, BUTTON_TITLE, LABEL_TITLE],
    ids=[
        "a-dialog-over-the-title",
        "a-button-in-the-title",
        "a-checkbox-label-in-the-title",
    ],
)
def test_the_probe_taps_nothing_that_covers_the_title(
    tmp_path: Path, site: str, browser: ModuleType, body: str
) -> None:
    assert after_probe(tmp_path, site, browser, body, "document.title") == "Gap"


@pytest.mark.parametrize(
    "name", ["a-whole-header-button", "a-top-bar-menu-toggle", "a-tree-row-expander"]
)
def test_a_page_with_no_fold_candidate_runs_no_probe(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    name: str,
) -> None:
    import ui_fold

    probed: list[str] = []

    def probe(*_: object) -> list[object]:
        probed.append("probe")
        return []

    monkeypatch.setattr(ui_fold, "fold_findings", probe)
    rules(tmp_path, site, browser, FOLDS[name][0])
    assert probed == []


EVERY = [1, 1, 1]
LIST = f"<ul style='height:300px;overflow-y:auto'>{ROWS}</ul>"
CARDS = (
    "<div style='display:flex;overflow-x:auto;width:340px'>"
    + "<span style='flex:none;width:300px'>Card</span>" * 8
    + "</div>"
)
LONG = (
    "Every invoice that the client has not paid within thirty days moves to the overdue list. "
    * 4
)
SCROLLS = {
    "a-vertical-scroll-area-inside-a-vertical-one": (
        f"<div style='height:400px;overflow-y:auto'><section style='height:300px'>Summary</section>{LIST}</div>",
        "nested-scroll",
        EVERY,
    ),
    "a-sideways-scroll-area-inside-a-vertical-one": (
        "<div style='height:400px;overflow-y:auto'><section style='height:300px'>Summary</section>"
        "<div style='display:flex;overflow-x:auto'>"
        + "<span style='flex:none;width:300px'>Card</span>" * 8
        + "</div></div>",
        "nested-scroll",
        NONE,
    ),
    "a-scroll-area-that-the-window-cuts": (
        (
            "<div style='position:fixed;inset:0;overflow:hidden'><section style='height:700px'>Summary</section>"
            f"<ul style='height:600px;overflow-y:auto'>{ROWS}</ul></div>"
        ),
        "cut-scroll-area",
        EVERY,
    ),
    "a-scroll-area-that-fits-the-window": (
        (
            "<div style='position:fixed;inset:0;overflow:hidden'><section style='height:600px'>Summary</section>"
            f"<ul style='height:150px;overflow-y:auto'>{ROWS}</ul></div>"
        ),
        "cut-scroll-area",
        NONE,
    ),
    "a-scroll-area-below-the-fold-of-a-scrolling-page": (
        f"<section style='height:700px'>Summary</section><ul style='height:600px;overflow-y:auto'>{ROWS}</ul>",
        "cut-scroll-area",
        NONE,
    ),
    "a-scroll-area-below-the-fold-when-the-root-scrolls": (
        (
            "<style>html{overflow-y:scroll}body{overflow:hidden}</style>"
            f"<section style='height:700px'>Summary</section><ul style='height:600px;overflow-y:auto'>{ROWS}</ul>"
        ),
        "cut-scroll-area",
        NONE,
    ),
    "a-cut-scroll-area-with-root-x-clipped-and-body-hidden": (
        (
            "<style>html{overflow-x:clip}body{overflow:hidden}</style>"
            "<section style='height:950px;overflow:auto'><p style='height:1100px'>Recent activity</p></section>"
        ),
        "cut-scroll-area",
        EVERY,
    ),
    "a-menu-list-that-scrolls-inside-a-scrolling-pane": (
        (
            "<div style='height:400px;overflow-y:auto'><section style='height:600px'>Summary</section>"
            f"<ul role=listbox style='position:absolute;top:40px;height:200px;overflow-y:auto'>{ROWS}</ul></div>"
        ),
        "nested-scroll",
        NONE,
    ),
    "a-sideways-scroll-area-inside-a-sideways-one": (
        f"<div style='overflow-x:auto'><div style='width:2000px'>{CARDS}</div></div>",
        "nested-scroll",
        EVERY,
    ),
    "a-box-that-clips-its-rows": (
        f"<ul style='height:120px;overflow:hidden'>{ROWS}</ul>",
        "clipped-box",
        EVERY,
    ),
    "a-one-line-ellipsis": (
        f"<p style='width:200px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis'>{LONG}</p>",
        "clipped-box",
        NONE,
    ),
    "a-line-clamped-text": (
        f"<p style='display:-webkit-box;-webkit-line-clamp:2;-webkit-box-orient:vertical;overflow:hidden'>{LONG}</p>",
        "clipped-box",
        NONE,
    ),
    "a-closed-fold-panel": (
        f"<div style='height:0;overflow:hidden'><ul>{ROWS}</ul></div>",
        "clipped-box",
        NONE,
    ),
    "a-card-with-a-decorative-shape": (
        (
            "<div style='position:relative;height:200px;overflow:hidden'><p>Plan</p>"
            "<div aria-hidden=true style='position:absolute;top:120px;width:200px;height:300px;background:#eef'></div></div>"
        ),
        "clipped-box",
        NONE,
    ),
    "a-box-with-a-show-more-control": (
        (
            f"<div><div style='max-height:120px;overflow:hidden'><ul>{ROWS}</ul></div>"
            "<button aria-expanded=false>Show more</button></div>"
        ),
        "clipped-box",
        NONE,
    ),
}


@pytest.mark.parametrize(("body", "rule", "expected"), SCROLLS.values(), ids=SCROLLS)
def test_a_scroll_range_must_be_able_to_come_into_view(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    body: str,
    rule: str,
    expected: list[int],
) -> None:
    assert counts(tmp_path, site, browser, body, rule) == expected


def scroll_finding(
    tmp_path: Path, site: str, browser: ModuleType, name: str
) -> dict[str, object]:
    body, rule, _ = SCROLLS[name]
    counts(tmp_path, site, browser, body, rule)
    record = json.loads((tmp_path / ".hard-eng/browser/gap-1280.json").read_text())
    [finding] = [item for item in record["findings"] if item["rule"] == rule]
    return finding


def test_a_cut_scroll_area_names_the_box_the_hidden_height_and_the_window(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    finding = scroll_finding(
        tmp_path, site, browser, "a-scroll-area-that-the-window-cuts"
    )
    assert str(finding["at"]).startswith("Row 1")
    assert finding["hidden"] == 400
    assert finding["viewport"] == [1280, 900]


@pytest.mark.parametrize(
    ("name", "fields"),
    [
        (
            "a-vertical-scroll-area-inside-a-vertical-one",
            {"at": "Row 1", "outer": "Summary", "axis": "y"},
        ),
        (
            "a-sideways-scroll-area-inside-a-sideways-one",
            {"at": "Card", "outer": "Card", "axis": "x"},
        ),
        ("a-box-that-clips-its-rows", {"at": "Row 1", "hidden": 612}),
    ],
)
def test_a_scroll_finding_names_the_boxes_and_the_window(
    tmp_path: Path, site: str, browser: ModuleType, name: str, fields: dict[str, object]
) -> None:
    finding = scroll_finding(tmp_path, site, browser, name)
    shown = {
        key: str(finding[key])[: len(value)] if isinstance(value, str) else finding[key]
        for key, value in fields.items()
    }
    assert (shown, finding["viewport"]) == (fields, [1280, 900])


EMPTY_PANEL = (
    "<style>main{min-height:800px}h2{font-size:20px;font-weight:600;margin:0}"
    "button{min-height:48px;padding:0 16px;font:inherit;font-weight:600;color:#fff;"
    "background:#1d4ed8;border:0;border-radius:8px}"
    "button:active{opacity:.8}.hint{font-size:15px;color:#374151;margin:8px 0 16px}</style>"
    "<section><h2>Invoices</h2><p class=hint>No invoices yet. Create one to bill a client.</p>"
    "<button>Create invoice</button></section>"
)


def test_an_empty_panel_that_passes_measure_is_the_pattern_look_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    import look
    from look_facts import measured_text
    from ui_measure import LIMITS

    found = rules(tmp_path, site, browser, EMPTY_PANEL)
    assert {width: sorted(found[width].elements()) for width in WIDTHS} == {
        width: [] for width in WIDTHS
    }
    record = json.loads((tmp_path / ".hard-eng/browser/gap-1280.json").read_text())
    values = measured_text(record["measured"])
    assert "empty area:" in values
    prompt = look.prompt_for(["image-1.png"], values={"image-1.png": values})
    assert (
        f"one line of at most {LIMITS['secondary_words']} words that says the next step"
        in prompt
    )
    assert "fails States" not in prompt
