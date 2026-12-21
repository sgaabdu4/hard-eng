"""Nine page faults that `browser measure` sees on the rendered page, each with a failing page and a near miss that passes."""

from pathlib import Path
from types import ModuleType

import pytest
from measure_pages import SCALE, found, measure_html, measure_page_text, repro_page

BLOCK = SCALE.replace("  xl: 24px\n", "  xl: 24px\n  block: 32px\n")
MEASURE = SCALE.replace("---\n# Design", "layout:\n  measure: 30\n---\n# Design")
LONG = "word " * 60
PICTURE = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='40' height='40'%3E%3Crect width='40' height='40' fill='%23ccc'/%3E%3C/svg%3E"
VIEW_BOX = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 10 10'%3E%3Crect width='10' height='10'/%3E%3C/svg%3E"


def hits(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    rule: str,
    body: str,
    css: str = "",
    design: str = SCALE,
) -> list[dict[str, object]]:
    return found(measure_html(tmp_path, site, browser, body, css, design=design), rule)


GROUP = "<p>First group line one.<br>First group line two.</p>"
HEADINGS = {
    "equal-gaps": (
        GROUP + "<h2 class=h>Section</h2><p>Section body.</p>",
        ".h{margin:16px 0}",
        1,
    ),
    "nearer-the-group-above": (
        GROUP + "<h2 class=h>Section</h2><p>Section body.</p>",
        ".h{margin:8px 0 24px}",
        1,
    ),
    "nearer-its-content": (
        GROUP + "<h2 class=h>Section</h2><p>Section body.</p>",
        ".h{margin:32px 0 8px}",
        0,
    ),
    "after-a-one-line-label": (
        "<p class=eye>New</p><h2 class=h>Section</h2><p>Section body.</p>",
        ".eye{font-size:12px}.h{margin:4px 0 16px}",
        0,
    ),
    "after-a-small-label-on-two-lines": (
        "<p class=eye>Label line one<br>label line two</p><h2 class=h>Section</h2><p>Section body.</p>",
        ".eye{font-size:12px}.h{margin:16px 0}",
        0,
    ),
    "after-a-small-label-in-two-spans": (
        "<p class=eye><span>Step</span> <span>two</span></p><h2 class=h>Section</h2><p>Section body.</p>",
        ".eye{font-size:12px}.h{margin:4px 0 16px}",
        0,
    ),
    "after-a-label-over-steps-with-small-badges": (
        "<p class=eye>Start here</p><h2 class=h>Setup</h2><div><p><b class=eye>1</b> Open the app</p></div>",
        ".eye{font-size:12px}.h{margin:16px 0 20px}",
        0,
    ),
    "after-a-group-that-opens-with-a-small-label": (
        "<div><p class=eye>Active</p><p>Renews on the first day.</p></div><h2 class=h>Section</h2><p>Section body.</p>",
        ".eye{font-size:12px}.h{margin:16px 0}",
        1,
    ),
    "first-of-its-block": (
        "<section><h2 class=h>Section</h2><p>Section body.</p></section>",
        ".h{margin:0 0 24px}",
        0,
    ),
    "followed-by-a-heading": (
        GROUP + "<h2 class=h>Title</h2><h3 class=s>Subtitle</h3><p>Body.</p>",
        ".h{margin:8px 0 24px}.s{margin:0 0 4px}",
        0,
    ),
}


@pytest.mark.parametrize("case", HEADINGS)
def test_a_heading_nearer_the_group_above_than_its_content(
    tmp_path: Path, site: str, browser: ModuleType, case: str
) -> None:
    body, css, count = HEADINGS[case]
    css = "h2,h3,p{margin:0}" + css
    assert len(hits(tmp_path, site, browser, "heading-gap", body, css)) == count


COVERS = {
    "a-painted-cover": (
        "<div class=w><p>Balance is shown here</p><div class=cover></div></div>",
        ".w{position:relative}.cover{position:absolute;inset:0;background:#fff}",
        1,
    ),
    "a-white-layer-over-a-white-card": (
        "<div class=card><p>Balance is shown here</p><div class=cover></div></div>",
        ".card{position:relative;background:#fff;border:1px solid #ccc}.cover{position:absolute;inset:0;background:#fff}",
        1,
    ),
    "a-white-layer-with-a-centred-word": (
        "<div class=card><p>Balance is shown here</p><div class=cover><span>Wait</span></div></div>",
        ".card{position:relative;background:#fff;border:1px solid #ccc}.cover{position:absolute;inset:0;background:#fff;display:flex;align-items:center;justify-content:center}",
        1,
    ),
    "a-label-that-takes-no-pointer": (
        "<div class=f><input id=e class=in><label for=e class=l>Email</label></div>",
        ".f{position:relative}.in{width:240px;height:48px;padding:20px 12px 4px}.l{position:absolute;left:12px;top:4px;font-size:12px;pointer-events:none}",
        0,
    ),
    "a-link-overlay-with-no-paint": (
        "<article class=c><h3>Plan</h3><p>Details text here</p><a href=#x class=s>Open plan</a></article>",
        ".c{position:relative;padding:16px}.s::after{content:'';position:absolute;inset:0}",
        0,
    ),
}


@pytest.mark.parametrize("case", COVERS)
def test_text_covered_by_another_element(
    tmp_path: Path, site: str, browser: ModuleType, case: str
) -> None:
    body, css, count = COVERS[case]
    assert len(hits(tmp_path, site, browser, "covered-text", body, css)) == count


HIDDEN = {
    "no-opacity": (
        "<h2>News</h2><p class=hide>Latest update text</p>",
        ".hide{opacity:0}",
        1,
    ),
    "hidden": (
        "<h2>News</h2><p class=hide>Latest update text</p>",
        ".hide{visibility:hidden}",
        1,
    ),
    "a-control": (
        "<label class=k><input type=checkbox class=box> Remember me</label>",
        ".box{opacity:0;position:absolute}",
        0,
    ),
    "a-panel-that-a-control-names": (
        "<button aria-expanded=false aria-controls=more>More</button><div id=more class=panel><p>Extra text</p></div>",
        ".panel{visibility:hidden}",
        0,
    ),
    "a-row-action-shown-on-hover": (
        "<ul><li class=row>Invoice 12 <span class=acts><button>Edit</button></span></li></ul>",
        ".acts{opacity:0}.row:hover .acts{opacity:1}",
        0,
    ),
    "a-slide-beside-the-shown-slide-in-a-track": (
        "<div class=track><div class=slide><p>Slide one text</p></div><div class='slide off'><p>Slide two text</p></div></div>",
        ".track{display:flex;overflow:hidden;width:300px}.slide{flex:none;width:300px}.off{opacity:0}",
        0,
    ),
    "a-slide-beside-a-shown-slide": (
        "<div class=slides><div class=slide><p>Slide one text</p></div><div class='slide off'><p>Slide two text</p></div></div>",
        ".slides{position:relative}.off{position:absolute;inset:0;opacity:0}",
        0,
    ),
    "below-the-first-screen": (
        "<div style='height:1200px'></div><p class=hide>Later text</p>",
        ".hide{opacity:0}",
        0,
    ),
}


@pytest.mark.parametrize("case", HIDDEN)
def test_content_stuck_hidden(
    tmp_path: Path, site: str, browser: ModuleType, case: str
) -> None:
    body, css, count = HIDDEN[case]
    assert len(hits(tmp_path, site, browser, "stuck-hidden", body, css)) == count


MENU = "<button aria-haspopup=menu aria-expanded=true>Actions</button><ul role=menu class=menu><li role=menuitem>Rename</li><li role=menuitem>Delete</li></ul>"
LIST = "".join(f"<li role=menuitem>Item {n}</li>" for n in range(12))
MENUS = {
    "cut-by-a-card": (
        f"<div class=card>{MENU}</div>",
        ".card{position:relative;overflow:hidden;height:80px;border:1px solid #ccc;padding:8px}.menu{position:absolute;top:52px;left:8px;margin:0;padding:8px;background:#fff;list-style:none;border:1px solid #ccc}",
        1,
    ),
    "cut-by-the-window": (
        MENU,
        ".menu{position:fixed;top:870px;left:24px;margin:0;padding:8px;background:#fff;list-style:none;border:1px solid #ccc}",
        1,
    ),
    "scrolling-inside-its-own-box": (
        f"<ul role=menu class=menu>{LIST}</ul>",
        ".menu{max-height:120px;overflow:auto;margin:0;padding:0;list-style:none;border:1px solid #ccc}",
        0,
    ),
}


@pytest.mark.parametrize("case", MENUS)
def test_a_clipped_menu(
    tmp_path: Path, site: str, browser: ModuleType, case: str
) -> None:
    body, css, count = MENUS[case]
    assert len(hits(tmp_path, site, browser, "clipped-menu", body, css)) == count


LINES = {
    "a-wide-paragraph": (f"<p>{LONG}</p>", SCALE, 1),
    "a-narrow-paragraph": (f"<p style='max-width:40ch'>{LONG}</p>", SCALE, 0),
    "a-paragraph-all-in-inline-tags": (f"<p><span>{LONG}</span></p>", SCALE, 1),
    "a-narrow-paragraph-all-in-inline-tags": (
        f"<p style='max-width:40ch'><span>{LONG}</span></p>",
        SCALE,
        0,
    ),
    "a-table-cell": (f"<table><tr><td>{LONG}</td></tr></table>", SCALE, 0),
    "over-the-design-measure": (f"<p style='max-width:40ch'>{LONG}</p>", MEASURE, 1),
    "two-columns-in-a-list-item": (
        f"<ul><li style='display:flex;gap:24px'>{'word ' * 9}<span>{'word ' * 9}</span></li></ul>",
        SCALE,
        0,
    ),
}


@pytest.mark.parametrize("case", LINES)
def test_a_line_too_long(
    tmp_path: Path, site: str, browser: ModuleType, case: str
) -> None:
    body, design, count = LINES[case]
    assert len(hits(tmp_path, site, browser, "long-line", body, design=design)) == count


@pytest.mark.parametrize(
    ("body", "count"),
    [
        ("<p class=e>Edge text here</p>", 1),
        ("<div class=band><p class=e>Band text here</p></div>", 0),
    ],
    ids=["touching-the-edge", "a-padded-band"],
)
def test_text_touching_the_page_edge(
    tmp_path: Path, site: str, browser: ModuleType, body: str, count: int
) -> None:
    css = "main{padding:0}.e{margin:0}.band{background:#eef;padding:16px}"
    assert len(hits(tmp_path, site, browser, "edge-text", body, css)) == count


@pytest.mark.parametrize(
    ("inner", "count"),
    [
        ("<div class=card><h3>Plan</h3><p>Pro plan</p></div>", 1),
        (
            f'<input aria-label=Name class=r><button class=r>Save</button><span class=r>New</span><img alt=Logo class=r src="{PICTURE}" width=40 height=40>',
            0,
        ),
        (
            "<div style='pointer-events:none'><div class=card><h3>Plan</h3><p>Pro plan</p></div></div>",
            0,
        ),
        (
            "<div class=card><span>Window title</span><div style='pointer-events:none'><h3>Plan</h3><p>Pro plan</p></div></div>",
            0,
        ),
    ],
    ids=[
        "a-card-in-a-card",
        "controls-a-chip-and-a-picture-in-a-card",
        "a-card-in-a-preview-that-takes-no-pointer",
        "a-window-frame-around-a-preview",
    ],
)
def test_a_card_inside_a_card(
    tmp_path: Path, site: str, browser: ModuleType, inner: str, count: int
) -> None:
    body = f"<section class=card><h2>Billing</h2>{inner}</section>"
    css = "h2,h3,p{margin:0}.card{border:1px solid #d0d0d0;border-radius:12px;padding:16px}.r{border:1px solid #d0d0d0;border-radius:8px;min-height:44px}"
    assert len(hits(tmp_path, site, browser, "nested-card", body, css)) == count


def new_card_findings(
    tmp_path: Path, site: str, browser: ModuleType, before: str, after: str
) -> list[object]:
    from ui_proof import unrecorded

    css = ".card{border:1px solid #d0d0d0;border-radius:12px;padding:16px}"
    first, last = (
        measure_html(
            tmp_path,
            site,
            browser,
            f"<section class=card><h2>Archive</h2>{body}</section>",
            css,
        )
        for body in (before, after)
    )
    assert found(first, "nested-card")
    assert found(last, "nested-card")
    return [
        item["at"] for item in unrecorded(last, first) if item["rule"] == "nested-card"
    ]


def fault_card(label: str) -> str:
    return f"<div class=card><h3>{label}</h3></div>"


def test_a_state_finding_on_a_different_route_stays_new(
    tmp_path: Path, site: str, browser: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    import json

    from test_browser import session
    from ui_proof import unrecorded

    monkeypatch.setattr(browser, "WIDTHS", (390,))
    css = ".card{border:1px solid #d0d0d0;border-radius:12px;padding:16px}"
    folder = tmp_path / "pages"
    snapshots = []
    for phase in ("retry", "offline"):
        body = (
            "<h1>Orders</h1>"
            "<script>fetch('/data.json').catch(()=>{"
            f"history.replaceState(null,'','?view={phase}');"
            "document.body.insertAdjacentHTML('beforeend',"
            "'<section class=card><h2>Orders</h2><div class=card><h3>Retry</h3></div></section>')"
            "});</script>"
        )
        (folder / "orders.html").write_text(repro_page(body, css))
        (folder / "data.json").write_text('{"orders":[1]}')
        browser.browser_command(
            tmp_path,
            ["capture", f"{site}/orders.html", "--name", phase, "--session", session()],
        )
        record = tmp_path / f".hard-eng/browser/{phase}-390.json"
        snapshots.append(json.loads(record.read_text()))
    base, head = snapshots
    findings = [item for item in head["findings"] if item["rule"] == "nested-card"]
    assert any(item["state"] == "error" for item in findings)
    assert any(
        item["state"] == "error"
        for item in unrecorded(head, base)
        if item["rule"] == "nested-card"
    )


@pytest.mark.parametrize("phase", ["loaded", "error"])
def test_a_structural_finding_keeps_the_route_at_measurement(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    phase: str,
) -> None:
    import json

    from test_browser import session

    axe = browser.axe_on_screen

    def change_route(tool: str, folder: Path, name: str) -> list[dict[str, object]]:
        browser.require(
            browser.run_tool(
                tool,
                folder,
                name,
                "eval",
                "if (location.search === '?view=measured') history.replaceState(null,'','?view=later')",
            )
        )
        return axe(tool, folder, name)

    monkeypatch.setattr(browser, "axe_on_screen", change_route)
    css = ".card{border:1px solid #d0d0d0;border-radius:12px;padding:16px}"
    card = "<section class=card><h2>Orders</h2><div class=card><h3>Retry</h3></div></section>"
    if phase == "loaded":
        record = measure_page_text(
            tmp_path, site, browser, repro_page(card, css), at="/t.html?view=measured"
        )
        assert record["route"] == "/t.html?view=later"
        expected = "/t.html?view=measured"
    else:
        monkeypatch.setattr(browser, "WIDTHS", (390,))
        body = (
            "<h1>Orders</h1><script>fetch('/data.json').catch(()=>{"
            "history.replaceState(null,'','?view=measured');"
            f"document.body.insertAdjacentHTML('beforeend',{json.dumps(card)})"
            "});</script>"
        )
        (tmp_path / "pages/orders.html").write_text(repro_page(body, css))
        (tmp_path / "pages/data.json").write_text('{"orders":[1]}')
        browser.browser_command(
            tmp_path,
            ["capture", f"{site}/orders.html", "--name", phase, "--session", session()],
        )
        record = json.loads((tmp_path / ".hard-eng/browser/error-390.json").read_text())
        expected = "/orders.html?view=measured"
    assert [
        item.get("state_route")
        for item in found(record, "nested-card")
        if item.get("state", "loaded") == phase
    ] == [expected]


def test_a_manual_wait_requires_replay_for_positional_proof(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    from ui_proof import unrecorded

    page = repro_page(
        "<section class=card><h2>Orders</h2><div id=results class=card><h3>Retry</h3></div></section>",
        ".card{border:1px solid #d0d0d0;border-radius:12px;padding:16px}",
    )
    base = measure_page_text(tmp_path, site, browser, page)
    head = measure_page_text(
        tmp_path, site, browser, page, steps=[("wait", "#results")]
    )
    assert head["navigation_steps"] == ["wait"]
    assert not head.get("steps")
    findings = found(head, "nested-card")
    assert findings
    assert all(item in unrecorded(head, base) for item in findings)


def test_a_label_rename_keeps_a_structural_finding_old(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    assert (
        new_card_findings(
            tmp_path, site, browser, fault_card("Video"), fault_card("Full video")
        )
        == []
    )


def test_a_new_nested_card_with_the_same_label_is_new(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    card = fault_card("Video")
    assert new_card_findings(tmp_path, site, browser, card, card + card) == ["Video"]


def test_a_rename_that_changes_the_heading_anchor_keeps_the_old_finding(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    first, last = (
        fault_card(label).replace("class=card", f"class=card id={anchor}")
        for label, anchor in (("Video", "video"), ("Full video", "full-video"))
    )
    assert new_card_findings(tmp_path, site, browser, first, last) == []


def test_swapping_labels_does_not_hide_a_new_structural_finding(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    before = fault_card("Video") + "<div><h3>Audio</h3></div>"
    after = "<div><h3>Audio</h3></div>" + fault_card("Video")
    assert new_card_findings(tmp_path, site, browser, before, after) == ["Video"]


@pytest.mark.parametrize(
    ("action", "same_label"),
    [
        ("click", False),
        ("click", True),
        ("hover", False),
        ("json-click", False),
        ("focus", False),
        ("eval", False),
    ],
)
def test_manual_interactions_do_not_match_findings_between_tabs(
    tmp_path: Path, site: str, browser: ModuleType, action: str, same_label: bool
) -> None:
    from ui_proof import unrecorded
    from ui_regress import _same_screen

    before_at, after_at = (
        ("Details", "Details") if same_label else ("Archived plans", "Current plans")
    )
    event = {"hover": "onmouseover", "focus": "onfocus"}.get(action, "onclick")
    body = (
        f"<button id=\"archive\" {event}=\"document.querySelector('h3').textContent='{before_at}'\">Archive</button>"
        f"<button id=\"current\" {event}=\"document.querySelector('h3').textContent='{after_at}'\">Current</button>"
        "<section class=card><h2>Plans</h2><div class=card><h3 id=title>Plans</h3></div></section>"
    )
    css = ".card{border:1px solid #d0d0d0;border-radius:12px;padding:16px}"
    base, head = (
        measure_html(
            tmp_path,
            site,
            browser,
            body,
            css,
            steps=[
                {
                    "json-click": ("--json", "click", tab),
                    "eval": ("eval", f"document.querySelector('{tab}').click()"),
                }.get(action, (action, tab))
            ],
        )
        for tab in ("#archive", "#current")
    )
    assert base["route"] == head["route"]
    if action == "hover":
        assert not base.get("steps") and not head.get("steps")
        for capture in (base, head):
            assert capture.get("pointer_held") is True
        assert _same_screen(
            base, {key: value for key, value in head.items() if key != "pointer_held"}
        )
    elif action in ("focus", "eval"):
        assert not base.get("steps") and not head.get("steps")
        assert base.get("navigation_steps") == head.get("navigation_steps") == [action]
    else:
        assert base["steps"] == head["steps"] == ["click"]
    assert [item["at"] for item in found(base, "nested-card")] == [before_at]
    assert [item["at"] for item in found(head, "nested-card")] == [after_at]
    assert [
        item["at"] for item in unrecorded(head, base) if item["rule"] == "nested-card"
    ] == [after_at]


def test_a_deep_link_can_prove_an_existing_structural_finding(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    from ui_proof import unrecorded

    css = ".card{border:1px solid #d0d0d0;border-radius:12px;padding:16px}"
    base, head = (
        measure_page_text(
            tmp_path,
            site,
            browser,
            repro_page(
                f'<div style="height:1200px"></div><section id=orders class=card><h2>Orders</h2>{fault_card(label)}</section>',
                css,
            ),
            at="/t.html#orders",
        )
        for label in ("Previous details", "New details")
    )
    assert found(base, "nested-card") and found(head, "nested-card")
    assert not found({"findings": unrecorded(head, base)}, "nested-card")


@pytest.mark.parametrize(
    "change", ["resize", "media", "initial-media", "script", "color-scheme"]
)
def test_an_adjusted_page_cannot_prove_a_direct_open_state(
    tmp_path: Path, site: str, browser: ModuleType, change: str
) -> None:
    import json

    from test_browser import plain_step, session
    from ui_proof import unrecorded

    css = ".card{border:1px solid #d0d0d0;border-radius:12px;padding:16px}"
    body = (
        '<section class="card"><h2>Orders</h2><div class="card"><h3>Current</h3></div></section>'
        '<script>const dark=matchMedia("(prefers-color-scheme: dark)");'
        'const archive=()=>document.querySelector("h3").textContent="Archived";'
        "if(innerWidth<500 || dark.matches || window.archivedOrders)archive();dark.addEventListener('change', archive);</script>"
    )
    (tmp_path / "pages" / "orders.html").write_text(repro_page(body, css))
    snapshots = []
    for name, start in (("before", "390"), ("after", "1280")):
        tab = session()
        try:
            plain_step(
                tmp_path,
                tab,
                "set",
                "viewport",
                start if change == "resize" else "1280",
                "900",
            )
            if change == "initial-media":
                plain_step(
                    tmp_path,
                    tab,
                    "set",
                    "media",
                    "dark" if name == "before" else "light",
                )
            opening = ["open", f"{site}/orders.html"]
            if change == "color-scheme":
                opening.extend(
                    ["--color-scheme", "dark" if name == "before" else "light"]
                )
            if change == "script" and name == "before":
                script = tmp_path / "archived.js"
                script.write_text("window.archivedOrders = true")
                opening.extend(["--init-script", str(script)])
            plain_step(tmp_path, tab, *opening)
            if start != "1280" and change in ("resize", "media"):
                adjustment = (
                    ("viewport", "1280", "900")
                    if change == "resize"
                    else ("media", "dark")
                )
                plain_step(tmp_path, tab, "set", *adjustment)
            assert (
                browser.browser_command(
                    tmp_path, ["measure", "--session", tab, "--name", name]
                )
                == 0
            )
        finally:
            plain_step(tmp_path, tab, "close")
        file = tmp_path / f".hard-eng/browser/{name}-1280.json"
        snapshots.append(json.loads(file.read_text()))
    base, head = snapshots
    assert [finding["at"] for finding in found(base, "nested-card")] == ["Archived"]
    assert [
        finding["at"]
        for finding in unrecorded(head, base)
        if finding["rule"] == "nested-card"
    ] == ["Current"]


@pytest.mark.parametrize(
    "opening",
    [
        "click",
        "tab",
        "direct",
        "private",
        "state",
        "anchor",
        "scroll",
        "reload",
        "eval",
        "reopen",
    ],
)
def test_a_manual_navigation_needs_replay_for_positional_proof(
    tmp_path: Path, site: str, browser: ModuleType, opening: str
) -> None:
    from ui_proof import unrecorded

    state = {
        "reopen": "const chosen=new URLSearchParams(location.search).get('tab');"
        "if(chosen)sessionStorage.setItem('tab',chosen);const tab=sessionStorage.getItem('tab');"
    }.get(opening, "const tab=new URLSearchParams(location.search).get('tab');")
    body = (
        "<style>.card{border:1px solid #ccc;border-radius:12px;padding:16px}</style>"
        f"<script>{state}"
        "if(tab){history.replaceState(null,'','/t.html');"
        "document.addEventListener('DOMContentLoaded',()=>{document.querySelector('h3').textContent=tab})}"
        "addEventListener('scroll',()=>{document.querySelector('h3').textContent='Current'})</script>"
        '<a id="archive" href="?tab=Archive">Archive</a><a id="current" href="?tab=Current">Current</a>'
        '<section class="card"><h2>Orders</h2><div class="card"><h3>Archive</h3></div></section>'
        '<div style="height:1200px"></div>'
    )
    query = "&token=example" if opening == "private" else ""
    if opening == "reload":
        body = body.replace("<h3>Archive</h3>", "<h3>Current</h3>")
    if opening == "state":
        from test_browser import plain_step, session

        (tmp_path / "pages/t.html").write_text(repro_page(body))
        state = tmp_path / "state.json"
        state.write_text('{"cookies": [], "origins": []}')
        name = session()
        try:
            plain_step(
                tmp_path,
                name,
                "--state",
                str(state),
                "open",
                f"{site}/t.html?tab=Archive",
            )
            assert (
                browser.browser_command(
                    tmp_path, ["measure", "--session", name, "--name", "after"]
                )
                == 0
            )
            import json

            record = json.loads(
                next((tmp_path / ".hard-eng/browser").glob("after-*.json")).read_text()
            )
            assert record["manual_start"] == "/t.html?tab=Archive"
        finally:
            plain_step(tmp_path, name, "close")
        return
    records = []
    for tab in ("Archive", "Current"):
        entry = (
            "/t.html?tab=Archive"
            if opening == "reload"
            else f"/t.html?tab={tab}{query}"
        )
        steps: list[tuple[str, ...]] = []
        if opening == "click":
            steps = [("click", f"#{tab.lower()}")]
        elif opening == "tab":
            steps = [("tab", "new", f"{site}{entry}")]
        elif opening == "anchor":
            steps = [("click", f"#{tab.lower()}"), ("open", f"{site}/t.html#results")]
        elif tab == "Current":
            steps.extend(
                {
                    "scroll": [("scroll", "down", "200")],
                    "eval": [("eval", "window.scrollTo(0,200)")],
                    "reload": [("reload",)],
                    "reopen": [("click", "#current"), ("open", f"{site}/t.html")],
                }.get(opening, [])
            )
        records.append(
            measure_page_text(
                tmp_path,
                site,
                browser,
                repro_page(body),
                at=entry if opening in ("direct", "private", "reload") else "",
                steps=steps,
            )
        )
    base, head = records
    assert (
        base["route"]
        == head["route"]
        == ("/t.html#results" if opening == "anchor" else "/t.html")
    )
    if opening == "private":
        assert "manual_start" not in base and "manual_start" not in head
    assert [item["at"] for item in found(base, "nested-card")] == ["Archive"]
    assert [
        item["at"] for item in unrecorded(head, base) if item["rule"] == "nested-card"
    ] == ["Current"]


IMAGES = {
    "a-failed-load": ("<img alt=Chart src='/missing.png' width=120 height=80>", 1),
    "an-empty-source": ("<img alt=Chart src='' width=120 height=80>", 1),
    "a-lazy-image-not-yet-loaded": (
        "<div style='height:20000px'></div><img alt=Later loading=lazy src='/later.png' width=120 height=80>",
        0,
    ),
    "an-svg-with-only-a-view-box": (f'<img alt=Icon src="{VIEW_BOX}">', 0),
    "a-missing-svg-file": (
        "<img alt=Export src='/icons/export.svg' width=24 height=24>",
        1,
    ),
}


@pytest.mark.parametrize("case", IMAGES)
def test_a_broken_image(
    tmp_path: Path, site: str, browser: ModuleType, case: str
) -> None:
    body, count = IMAGES[case]
    assert len(hits(tmp_path, site, browser, "broken-image", body)) == count


ROW = "<h1 class=t>Clients</h1><div class=acts><button class=b>Export</button></div><section class=card><div class=sk></div><div class=sk></div><div class=sk></div></section>"
ROW_CSS = "h1{margin:0}.acts{display:flex;justify-content:flex-end}.b{min-height:44px;padding:0 16px}.card{border:1px solid #ccc;border-radius:8px;padding:16px}.sk{height:16px;margin:8px 0;background:#eee;border-radius:4px}"
ROWS = {
    "the-owners-loading-list-page": (
        ".t{margin-bottom:12px}.acts{margin-bottom:4px}",
        SCALE,
        1,
    ),
    "nearer-its-heading": (".t{margin-bottom:8px}.acts{margin-bottom:24px}", SCALE, 0),
    "under-the-block-gap-token": (
        ".t{margin-bottom:8px}.acts{margin-bottom:24px}",
        BLOCK,
        1,
    ),
    "at-the-block-gap-token": (
        ".t{margin-bottom:8px}.acts{margin-bottom:32px}",
        BLOCK,
        0,
    ),
}


@pytest.mark.parametrize("case", ROWS)
def test_a_header_action_row(
    tmp_path: Path, site: str, browser: ModuleType, case: str
) -> None:
    css, design, count = ROWS[case]
    assert (
        len(hits(tmp_path, site, browser, "action-row-gap", ROW, ROW_CSS + css, design))
        == count
    )


HEADER = "<header class=top><h1 class=t>Clients</h1><div class=acts><button class=b>Export</button></div></header><section class=card><div class=sk></div></section>"
ROW_SHAPES = {
    "a-row-at-the-end-of-a-page-header": (
        HEADER,
        ".t{margin-bottom:12px}.top{margin-bottom:4px}",
        1,
    ),
    "a-page-header-row-nearer-its-heading": (
        HEADER,
        ".t{margin-bottom:8px}.top{margin-bottom:24px}",
        0,
    ),
    "a-search-field-with-its-help-text": (
        "<h1 class=t>Clients</h1><input aria-label=Search class=f><p class=help>Search by name.</p>",
        ".t{margin-bottom:12px}.f{display:block;height:44px;margin-bottom:4px}.help{margin:0}",
        0,
    ),
    "a-toolbar-with-a-search-field-and-an-action": (
        "<h1 class=t>Clients</h1><div class=acts><input aria-label=Search class=f><button class=b>Export</button></div><section class=card><div class=sk></div></section>",
        ".t{margin-bottom:12px}.acts{margin-bottom:4px}.f{height:44px}",
        1,
    ),
    "a-search-field-whose-action-is-hidden": (
        "<h1 class=t>Clients</h1><div class=acts><input aria-label=Search class=f><button class=b>Export</button></div><p class=help>Search by name.</p>",
        ".t{margin-bottom:12px}.acts{margin-bottom:4px}.f{display:block;height:44px}.b{display:none}.help{margin:0}",
        0,
    ),
}


@pytest.mark.parametrize("case", ROW_SHAPES)
def test_the_shape_of_a_header_action_row(
    tmp_path: Path, site: str, browser: ModuleType, case: str
) -> None:
    body, css, count = ROW_SHAPES[case]
    found = hits(tmp_path, site, browser, "action-row-gap", body, ROW_CSS + css)
    assert len(found) == count


HEAD = "<div class=head><h1>Clients</h1><div class=acts><button class=b>Export</button></div></div>"
SKELETON = "<ul class=list><li class=sk></li><li class=sk></li><li class=sk></li></ul>"
TOUCH_CSS = (
    "h1,h2,p,ul{margin:0}.head{display:flex;justify-content:space-between;align-items:flex-end}"
    ".b{min-height:44px;padding:0 16px}.list{list-style:none;padding:16px;border:1px solid #ccc;border-radius:8px}"
    ".sk{height:16px;margin:8px 0;background:#eee;border-radius:4px}"
    ".note{padding:12px 16px;background:#fdecea;border-radius:8px}"
    ".row{padding:12px 16px;border:1px solid #ccc}.band{background:#eef;padding:16px}.band2{background:#fee;padding:16px}"
    ".s1,.s2{display:block;min-height:44px;min-width:120px}.in{display:block;height:44px;width:240px}"
    ".g{display:block;width:100%;min-height:44px;padding:0 16px;background:transparent;border:0;text-align:left}"
    ".card{padding:16px;border:1px solid #ccc;border-radius:8px}.r{border-radius:4px}"
    ".fill{background:#eee;padding:8px}.k{display:block;margin:0}.bare{appearance:none;background:none;border:0}"
)
PAIR = "<div class=card><button class='g r'>Profile</button><button class='g r'>Billing</button></div>"
WIDGETS = "".join(
    f"<div class=fill>{kind}</div><input type={kind} class=k>"
    for kind in ("checkbox", "radio", "range")
)
TOUCHES = {
    "the-client-list-under-a-header-button": (HEAD + SKELETON, "", 1),
    "a-failed-notice-under-a-header-button": (
        HEAD + "<div role=alert class=note>Could not load clients</div>",
        "",
        1,
    ),
    "under-the-smallest-step": (HEAD + SKELETON, ".head{margin-bottom:2px}", 1),
    "at-the-smallest-step": (HEAD + SKELETON, ".head{margin-bottom:4px}", 0),
    "rows-of-one-list": (
        "<ul><li class=row>Invoice 1</li><li class=row>Invoice 2</li></ul>",
        "ul{list-style:none;padding:0}",
        0,
    ),
    "a-heading-and-its-text": ("<h2>Billing</h2><p>Pay by card or bank.</p>", "", 0),
    "two-full-width-bands": (
        "<section class=band><p>First band</p></section><section class=band2><p>Second band</p></section>",
        "main{padding:0}",
        0,
    ),
    "stacked-buttons-in-a-group": (
        "<div role=group aria-label=View><button class=s1>Day</button><button class=s2>Week</button></div>",
        "",
        0,
    ),
    "a-label-above-its-field": (
        "<label for=n>Name</label><input id=n class=in>",
        "",
        0,
    ),
    "a-band-under-a-box-with-only-a-top-rule": (
        "<section><div class=ruled><p>Try it with your team.</p></div></section><footer class=foot><p>Footer text</p></footer>",
        "main{padding:0}section{padding:0 20px}.ruled{border-top:1px solid #ccc;padding:96px 0}.foot{background:#222;color:#fff;padding:16px}",
        0,
    ),
    "a-window-title-bar-over-a-preview": (
        "<div class=frame><div class=bar>App window</div><div class=view><div style='pointer-events:none'><div class=note>Drawn app header</div></div></div></div>",
        ".frame{border:1px solid #ccc;border-radius:8px}.bar{padding:8px 16px;background:#eee;border-bottom:1px solid #ccc}",
        0,
    ),
    "a-heading-under-a-banner": (
        "<div class=note>Late banner</div><h2>Summary</h2>",
        "",
        0,
    ),
    "two-rounded-cards-of-one-class": (
        "<section class=c2><p>Billing</p></section><section class=c2><p>Shipping</p></section>",
        ".c2{border:1px solid #ccc;border-radius:8px;padding:16px}",
        1,
    ),
    "a-right-button-over-a-narrow-left-notice": (
        "<div class=end><button class=b>Export</button></div><div class=note style='width:160px'>Saved</div>",
        ".end{display:flex;justify-content:flex-end}",
        0,
    ),
    "a-chip-line-under-a-title": (
        "<div><p>Item one</p><p class=m><span class=note>Open</span></p></div>",
        ".m{display:flex}.note{padding:2px 8px}",
        0,
    ),
    "transparent-square-buttons": (PAIR.replace(" r'", "'"), "", 0),
    "transparent-rounded-buttons": (PAIR, "", 0),
    "rounded-buttons-grouped": (PAIR.replace("card", "card role=group"), "", 0),
    "transparent-rounded-buttons-listed": (
        "<ul class=card><li><button class='g r'>Profile</button><li><button class='g r'>Billing</button></ul>",
        "",
        0,
    ),
    "filled-rounded-buttons": (PAIR, ".g{background:#eee}", 1),
    "rounded-buttons-with-facing-borders": (PAIR, ".g{border-block:1px solid #ccc}", 1),
    "rounded-buttons-with-a-shadow": (PAIR, ".g{box-shadow:0 1px 2px #999}", 1),
    "a-filled-block-on-button-text": (
        "<div class=card><div class=fill>Plan</div><button class='g r'>Billing</button></div>",
        ".g{min-height:0}",
        1,
    ),
    "gradient-rounded-buttons": (PAIR, ".g{background:linear-gradient(#eee,#ddd)}", 1),
    "media-and-a-rule-under-filled-blocks": (
        f"<div class=fill>Plan</div><img class=k src='{PICTURE}'><div class=fill>Note</div><hr class=k>",
        "",
        3,
    ),
    "native-widgets-under-filled-blocks": (WIDGETS, "", 5),
    "widgets-without-native-look": (WIDGETS.replace("=k", "='k bare'"), "", 1),
}


@pytest.mark.parametrize("case", TOUCHES)
def test_a_block_that_touches_the_block_above(
    tmp_path: Path, site: str, browser: ModuleType, case: str
) -> None:
    body, css, count = TOUCHES[case]
    assert (
        len(hits(tmp_path, site, browser, "touching-blocks", body, TOUCH_CSS + css))
        == count
    )


def test_a_new_touching_neighbour_counts_as_a_new_finding(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    from ui_proof import unrecorded

    css = TOUCH_CSS + ".c2{border:1px solid #ccc;border-radius:8px;padding:16px}"
    base, head = (
        measure_html(tmp_path, site, browser, body, css)
        for body in (
            "<section class=c2>Billing</section><section class=c2 hidden>Invoice</section><section class=c2>Next</section>",
            "<section class=c2 hidden>Billing</section><section class=c2>Invoice</section><section class=c2>Continue</section>",
        )
    )
    assert base["route"] == head["route"]
    assert found(base, "touching-blocks")
    assert [
        item["at"]
        for item in unrecorded(head, base)
        if item["rule"] == "touching-blocks"
    ] == ["Continue"]


@pytest.mark.parametrize(("gap", "count"), [("0", 1), ("24px", 0)])
def test_a_page_with_no_spacing_scale_fails_only_a_touching_block(
    tmp_path: Path, site: str, browser: ModuleType, gap: str, count: int
) -> None:
    design = "---\nrounded:\n  sm: 4px\n---\n# Design\n"
    css = TOUCH_CSS + f".head{{margin-bottom:{gap}}}"
    found = hits(
        tmp_path, site, browser, "touching-blocks", HEAD + SKELETON, css, design
    )
    assert len(found) == count


@pytest.mark.parametrize(("gap", "count"), [("4px", 1), ("8px", 0)])
def test_an_em_spacing_scale_sets_the_smallest_step(
    tmp_path: Path, site: str, browser: ModuleType, gap: str, count: int
) -> None:
    design = (
        "---\nspacing:\n  xs: 0.5em\n  sm: 1em\n  md: 1.5em\n  lg: 2em\n---\n# Design\n"
    )
    css = TOUCH_CSS + f".head{{margin-bottom:{gap}}}"
    found = hits(
        tmp_path, site, browser, "touching-blocks", HEAD + SKELETON, css, design
    )
    assert len(found) == count
