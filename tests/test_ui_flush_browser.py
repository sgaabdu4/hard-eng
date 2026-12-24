"""Text or a drawn button that touches a visible border or a pane divider, and a tab bar that lines up with nothing in the frame under it, each with the common layouts that touch or shift on purpose (#1309)."""

from pathlib import Path
from types import ModuleType

import pytest
from measure_pages import found, measure_html, measure_page_text

LINE = "1px solid #94a3b8"
FRAME = f"border:{LINE};width:600px"
BLUE = "border:0;background:#1d4ed8;color:#fff;font:inherit;padding:12px 16px"
CSS = "h2,p,ul{margin:0}ul{list-style:none;padding:0}button{font:inherit}"
TEXT = "<h2>Unit 4</h2><p>Rented since May</p>"
PAD = "padding:16px"


def frame(style: str, content: str, *, border: str = FRAME) -> str:
    return f"<div style='{border};{style}'>{content}</div>"


def split(
    left: str,
    right: str,
    right_content: str = TEXT,
    divider: str = f"border-right:{LINE}",
) -> str:
    return (
        f"<div style='display:flex;{FRAME}'>"
        f"<aside style='width:240px;box-sizing:border-box;{divider};{left}'><p>Unit 4</p><p>Unit 5</p><p>Unit 6</p></aside>"
        f"<section style='flex:1;{right}'>{right_content}</section></div>"
    )


def button(style: str = "", text: str = "Pay rent") -> str:
    return f"<button style='{BLUE};{style}'>{text}</button>"


def sides(
    tmp_path: Path, site: str, browser: ModuleType, body: str
) -> list[tuple[object, object]]:
    record = measure_html(tmp_path, site, browser, body, CSS)
    return [(item["side"], item["at"]) for item in found(record, "flush-content")]


ROWS = "".join(
    f"<li style='padding:12px 16px;border-bottom:{LINE}'>Unit {n}</li>"
    for n in range(4, 8)
)
TABLE_ROWS = "".join(
    f"<tr><td>Unit {n}</td><td>Paid in June</td></tr>" for n in range(4, 8)
)
PICTURE = "<svg width=600 height=120 role=img aria-label=Front><rect width=600 height=120 fill='#64748b'/></svg>"
FLUSH = {
    "text-at-both-sides-of-a-frame": (
        frame("width:max-content;padding:16px 0", TEXT),
        [("left", "Unit 4"), ("right", "Rented since May")],
    ),
    "text-2-px-from-the-frame": (
        frame("padding:16px 16px 16px 2px", TEXT),
        [("left", "Unit 4")],
    ),
    "a-tight-heading-at-the-top": (
        frame(
            "padding:0 16px 16px",
            "<h2 style='line-height:1.1'>Unit 4</h2><p>Rented since May</p>",
        ),
        [("top", "Unit 4")],
    ),
    "a-pane-without-padding-at-the-divider": (
        split("padding:0 16px", "padding:0"),
        [("left", "Unit 4"), ("top", "Unit 4")],
    ),
    "a-pane-without-padding-at-a-divider-of-its-own": (
        split("padding:0 16px", f"padding:0;border-left:{LINE}", divider=""),
        [("left", "Unit 4"), ("top", "Unit 4")],
    ),
    "a-pane-without-padding-at-a-divider-element": (
        split("padding:0 16px", "padding:0", divider="").replace(
            "<section", "<div style='width:1px;background:#94a3b8'></div><section"
        ),
        [("left", "Unit 4"), ("top", "Unit 4")],
    ),
    "a-filled-pane-without-padding-in-a-frame": (
        frame("background:#fff", f"<div style='background:#f1f5f9'>{TEXT}</div>"),
        [("left", "Unit 4"), ("top", "Unit 4")],
    ),
    "a-drawn-button-in-a-padded-pane": (
        split(
            PAD,
            "padding:16px 0",
            f"<div style='padding:0 16px'>{TEXT}</div><div style='margin:12px 0'>{button()}</div><p style='padding:0 16px'>Due on Monday</p>",
        ),
        [("left", "Pay rent")],
    ),
    "a-drawn-button-in-a-wrapper-with-no-box": (
        split(
            PAD,
            "padding:16px 0",
            f"<div style='display:contents'>{button()}</div><p style='padding:0 16px'>Due on Monday</p>",
        ),
        [("left", "Pay rent")],
    ),
    "a-drawn-button-at-the-far-side": (
        frame(
            "padding:16px 0",
            f"<div style='padding:0 16px'>{TEXT}</div><div style='display:flex;justify-content:flex-end;margin:12px 0'>{button()}</div><p style='padding:0 16px'>Due on Monday</p>",
        ),
        [("right", "Pay rent")],
    ),
    "a-drawn-button-beside-a-text-in-a-plain-row": (
        frame(
            "padding:16px 0",
            f"<div style='padding:0 16px'>{TEXT}</div><div style='display:flex;align-items:center;gap:12px;margin:12px 0'>{button()}<p>12 due</p></div><p style='padding:0 16px'>Due on Monday</p>",
        ),
        [("left", "Pay rent")],
    ),
    "a-drawn-button-after-a-title": (
        frame(
            "padding:16px 0",
            f"<div style='display:flex;align-items:center;justify-content:space-between'><p style='padding-left:16px'>Unit</p>{button()}</div><p style='padding:0 16px'>Due on Monday</p>",
        ),
        [("right", "Pay rent")],
    ),
}
NEAR = {
    "a-padded-frame": frame(PAD, TEXT + button()),
    "a-4-px-inset": frame("padding:4px", TEXT + button()),
    "two-padded-panes": split(PAD, PAD, TEXT + button()),
    "a-frame-with-no-visible-line": frame(
        "", TEXT, border="border:1px solid transparent;width:600px"
    ),
    "a-line-in-the-colour-of-the-page": frame(
        "", TEXT, border="border:1px solid #fff;width:600px"
    ),
    "rows-of-text-as-high-as-their-lines": frame("padding:0 16px", "<p>Unit 4</p>" * 4),
    "a-heading-in-a-tall-line": frame(
        "padding:0 16px 16px", "<h2 style='line-height:48px'>Unit 4</h2><p>Rented</p>"
    ),
    "a-line-on-the-other-side": frame(
        "", TEXT, border=f"border-right:{LINE};width:600px"
    ),
    "edge-to-edge-media": frame("", f"{PICTURE}<div style='{PAD}'>{TEXT}</div>"),
    "a-hairline-across-a-frame": frame(
        "",
        f"<div style='{PAD}'>{TEXT}</div><hr style='margin:0;border:0;border-top:{LINE}'><div style='{PAD}'>{TEXT}</div>",
    ),
    "edge-to-edge-rows": frame("", f"<ul>{ROWS}</ul>"),
    "edge-to-edge-row-buttons": frame(
        "",
        "".join(
            button("display:block;width:100%;text-align:left", f"Unit {n}")
            for n in range(4, 8)
        ),
    ),
    "row-buttons-beside-a-scroll-bar": split(
        "", PAD, divider=f"border-right:{LINE}"
    ).replace(
        "<p>Unit 4</p><p>Unit 5</p><p>Unit 6</p>",
        "<style>.list::-webkit-scrollbar{width:15px}</style><div class=list style='height:200px;overflow-y:scroll'>"
        + "".join(
            button("display:block;width:100%;text-align:left", f"Row {n}")
            for n in range(8)
        )
        + "</div>",
    ),
    "two-half-width-buttons-at-the-foot": frame(
        "",
        f"<div style='{PAD}'>{TEXT}</div><div style='display:flex'>{button('flex:1', 'Cancel')}{button('flex:1', 'Save')}</div>",
    ),
    "joined-buttons-in-the-middle": frame(
        "padding:16px 0",
        f"<div style='padding:0 16px'>{TEXT}</div><div style='display:flex'>{button('', 'Day')}{button('', 'Week')}</div><p style='padding:0 16px'>Due on Monday</p>",
    ),
    "a-close-button-in-the-corner": frame(
        "",
        f"<div style='display:flex;justify-content:space-between'><h2 style='padding:8px 16px'>Unit 4</h2>{button('', 'Close')}</div><div style='{PAD}'>{TEXT}</div>",
    ),
    "a-table-in-a-frame": frame(
        "", f"<table style='width:100%;border-collapse:collapse'>{TABLE_ROWS}</table>"
    ),
    "a-table-with-lines": f"<table style='border-collapse:collapse;border:{LINE};width:600px'>{TABLE_ROWS}</table>",
    "a-menu": f"<div role=menu style='{FRAME};width:200px'>"
    + "".join(
        f"<div role=menuitem style='line-height:44px'>Move {n}</div>" for n in range(3)
    )
    + "</div>",
    "a-badge-and-chips": f"<p><span style='display:inline-block;border:{LINE};border-radius:4px'>Paid in full this month</span> "
    f"<span style='border:{LINE}'>Late</span></p><div style='display:flex'><div style='border:{LINE}'>A chip with a long label</div></div>",
    "a-chip-in-a-padded-frame": frame(
        PAD, f"{TEXT}<span style='border:{LINE}'>Late</span>"
    ),
    "a-field-with-a-button-inside": f"<div style='display:flex;{FRAME};height:46px'><input aria-label=Unit style='border:0;flex:1;font:inherit'>{button()}</div>",
    "a-text-area": f"<textarea aria-label=Note style='{FRAME};height:120px;padding:0;font:inherit'>Rented since May</textarea>",
    "an-editor": f"<div contenteditable role=textbox aria-label=Note style='{FRAME};min-height:120px'>Rented since May</div>",
    "a-code-block": f"<pre style='{FRAME};min-height:80px;margin:0'>const unit = 4;\nconst rent = 900;</pre>",
    "a-row-of-cards-that-scrolls-sideways": frame(
        "overflow-x:auto",
        "<div style='display:flex'>"
        + "".join(
            f"<p style='flex:none;width:280px;line-height:80px'>Unit {n}</p>"
            for n in range(4)
        )
        + "</div>",
    ),
    "cut-text-with-padding": frame(
        PAD,
        f"<p style='overflow:hidden;text-overflow:ellipsis;white-space:nowrap'>{'Rented since May. ' * 20}</p><p>Unit 4</p>",
    ),
    "text-that-is-placed-over-a-picture": frame(
        "position:relative",
        f"{PICTURE}<span style='position:absolute;left:0;top:40px;background:#fff'>For rent</span>",
    ),
    "a-field-group-legend": f"<fieldset style='{FRAME};margin:0;padding:16px'><legend style='padding:0'>Contact details</legend><p>Unit 4</p><p>Unit 5</p></fieldset>",
    "a-quote": f"<blockquote style='margin:0;border-left:3px solid #94a3b8;padding-left:12px'>{TEXT}<p>Quiet street</p></blockquote>",
    "a-timeline": f"<ul style='border-left:{LINE};margin-left:8px'><li style='padding:12px 16px'>Signed in May</li><li style='padding:12px 16px'>Paid in June</li></ul>",
    "a-text-block-with-a-line-under-it": f"<div style='border-bottom:{LINE};padding-bottom:16px;width:600px'>{TEXT}</div>",
    "a-frame-that-has-scrolled": frame(
        "height:90px;overflow-y:auto;padding:16px",
        f"{'<p style=line-height:18px>Unit</p>' * 20}",
    )
    + "<script>document.querySelector('main>div').scrollTop = 34;</script>",
}
PLACEHOLDER = "background:#cbd5e1"
MEDIA = "<svg width=100% height=120><rect width=100% height=120 fill='#64748b'/></svg>"


def tiles(gap: int, content: str = "") -> str:
    one = (
        f"<a href=#p aria-label=Photo style='height:120px;{PLACEHOLDER}'>{content}</a>"
    )
    return frame(
        "",
        f"<div style='display:grid;grid-template-columns:1fr 1fr 1fr;gap:{gap}px'>{one * 9}</div>",
    )


def arrow(name: str) -> str:
    return button("", name)


def between(row: str) -> str:
    return frame(
        "", f"<div style='{PAD}'>{TEXT}</div>{row}<div style='{PAD}'>{TEXT}</div>"
    )


def side_nav(padding: str, corners: str) -> str:
    links = "".join(
        f"<a href=#{n} style='display:block;padding:12px;border-radius:{corners};background:#dbeafe'>{n}</a>"
        for n in ("Home", "Rent")
    )
    return split("", PAD, divider=f"border-right:{LINE};padding:{padding}").replace(
        "<p>Unit 4</p><p>Unit 5</p><p>Unit 6</p>", links
    )


def cells(padding: str, content: str) -> str:
    one = f"<div style='border:{LINE};height:100px;padding:{padding}'>{content}</div>"
    return f"<div style='display:grid;grid-template-columns:repeat(7,1fr)'>{one * 14}</div>"


NEAR |= {
    "thumbnail-links-at-the-edge-of-list-rows": frame(
        "",
        f"<div style='display:flex;gap:16px'><a href=#u aria-label=Photo style='display:block;width:120px;height:90px;{PLACEHOLDER}'><svg width=120 height=90></svg></a><p style='{PAD}'>Unit 4</p></div>"
        * 3,
    ),
    "photo-links-with-a-small-gap": tiles(2),
    "photo-links-with-a-wide-gap": tiles(8),
    "photo-buttons-filled-by-a-picture": between(
        "<div style='display:flex;gap:8px'>"
        + f"<button aria-label=Photo style='width:140px;height:120px;border:0;padding:0;{PLACEHOLDER}'>{MEDIA}</button>"
        * 4
        + "</div>"
    ),
    "the-active-item-of-a-side-nav-joined-to-the-divider": side_nav(
        "16px 0 16px 12px", "8px 0 0 8px"
    ),
    "carousel-arrows-beside-a-picture": between(
        f"<div style='display:flex;align-items:center'>{arrow('Back')}<img alt=Front style='flex:1;height:160px;{PLACEHOLDER}'>{arrow('Next')}</div>"
    ),
    "a-row-action-as-high-as-its-tinted-row": between(
        f"<div style='display:flex;background:#f1f5f9'><p style='flex:1;{PAD}'>Mail 1</p>{button('', 'Archive')}</div>"
    ),
    "a-table-made-of-roles": f"<div role=table style='{FRAME}'>"
    + f"<div role=row style='display:flex;border-bottom:{LINE}'><div role=cell style='flex:1;border-right:{LINE};height:70px'>Unit</div><div role=cell style='flex:1'>Paid</div></div>"
    * 3
    + "</div>",
    "a-vertical-label-in-a-strip": frame(
        "display:flex",
        f"<div style='writing-mode:vertical-rl;line-height:1.2;background:#dbeafe'>Week 14</div><div style='{PAD}'>{TEXT}{TEXT}</div>",
    ),
    "day-cells-with-a-2-px-inset": cells("2px", "14"),
    "an-event-button-over-most-of-a-day-cell": cells(
        "0",
        "<p style='padding:4px 8px'>14</p><button style='display:block;width:90%;background:#dbeafe;border:0'>Visit</button>",
    ),
}


@pytest.mark.parametrize(("body", "expected"), FLUSH.values(), ids=FLUSH)
def test_text_or_a_drawn_button_that_touches_a_visible_line_fails(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    body: str,
    expected: list[tuple[str, str]],
) -> None:
    assert sides(tmp_path, site, browser, body) == expected


@pytest.mark.parametrize("body", NEAR.values(), ids=NEAR)
def test_content_that_meets_a_line_on_purpose_passes(
    tmp_path: Path, site: str, browser: ModuleType, body: str
) -> None:
    assert sides(tmp_path, site, browser, body) == []


def tabs(bar: str = "", tab: str = "padding:12px 16px", after: str = "") -> str:
    one = f"<button role=tab style='border:0;background:none;{tab}'>"
    return f"<div role=tablist style='display:flex;margin-bottom:12px;{bar}'>{one}Open</button>{one}Closed</button></div>{after}"


CARD = frame(PAD, TEXT)
BARS = {
    "a-bar-that-is-moved-in": (tabs("margin-left:40px") + CARD, 1),
    "tabs-that-are-moved-in-inside-a-bar-with-no-paint": (
        tabs("padding-left:40px") + CARD,
        1,
    ),
    "a-frame-inside-a-tab-panel": (
        f"<div>{tabs('margin-left:40px')}<div role=tabpanel style='padding-top:8px'>{CARD}</div></div>",
        1,
    ),
    "a-bar-at-the-frame-edge": (tabs() + CARD, 0),
    "tab-text-at-the-frame-edge": (tabs("margin-left:-16px") + CARD, 0),
    "tab-text-at-the-content-edge": (
        tabs("margin-left:5px", "padding:12px") + CARD,
        0,
    ),
    "a-line-under-the-whole-bar": (
        tabs(f"padding-left:40px;border-bottom:{LINE}") + CARD,
        0,
    ),
    "tabs-in-the-middle": (
        f"<div style='width:602px'>{tabs('justify-content:center')}{CARD}</div>",
        0,
    ),
    "a-short-bar-in-the-middle": (
        f"<div style='width:602px'>{tabs('width:max-content;margin-inline:auto')}{CARD}</div>",
        0,
    ),
    "tabs-at-the-far-side": (
        f"<div style='width:602px'>{tabs('justify-content:flex-end')}{CARD}</div>",
        0,
    ),
    "tabs-after-a-title-in-one-row": (
        f"<div style='display:flex'><h2>Units</h2>{tabs()}</div>{CARD}",
        0,
    ),
    "folder-tabs-on-the-frame": (tabs("margin:0 0 0 40px") + CARD, 0),
    "text-between-the-bar-and-the-frame": (
        tabs("margin-left:40px", after="<p>Two units</p>") + CARD,
        0,
    ),
    "a-frame-in-the-middle-of-the-page": (
        tabs() + frame(f"{PAD};margin:auto", TEXT),
        0,
    ),
    "a-bar-inside-the-frame": (
        frame(PAD, tabs("margin-left:40px") + CARD.replace("600px", "auto")),
        1,
    ),
    "no-frame-under-the-bar": (tabs("margin-left:40px") + TEXT, 0),
}


def switch(wrapper: str = "", bar: str = "", tab: str = "padding:12px 16px") -> str:
    one = f"<button role=tab style='border:0;background:none;{tab}'>"
    return f"<div style='{wrapper}'><div role=tablist style='display:inline-flex;background:#e2e8f0;{bar}'>{one}Monthly</button>{one}Yearly</button></div></div>"


PRICES = (
    "<div style='display:grid;grid-template-columns:1fr 1fr 1fr;gap:24px;margin-top:16px'>"
    + f"<div style='border:{LINE};{PAD}'>{TEXT}</div>" * 3
    + "</div>"
)
WIDE = f"<div style='border:{LINE};{PAD};margin-top:16px'>{TEXT}</div>"
RIGHT_TO_LEFT = "background:none;margin-right:17px"
BARS |= {
    "a-wrapper-centres-the-bar-over-cards": (
        switch("display:flex;justify-content:center") + PRICES,
        0,
    ),
    "text-align-centres-the-bar-over-cards": (switch("text-align:center") + PRICES, 0),
    "a-column-centres-the-bar-over-cards": (
        f"<div style='display:flex;flex-direction:column;align-items:center'>{switch()}{PRICES.replace('display:grid', 'width:100%;display:grid')}</div>",
        0,
    ),
    "a-wrapper-puts-the-bar-at-the-far-side": (
        switch("display:flex;justify-content:flex-end") + PRICES,
        0,
    ),
    "a-left-bar-over-a-frame-that-a-wrapper-centres": (
        switch()
        + f"<div style='display:flex;justify-content:center;margin-top:16px'>{CARD}</div>",
        0,
    ),
    "right-to-left-tab-text-at-the-content-edge": (
        f"<div dir=rtl>{switch(bar=RIGHT_TO_LEFT, tab='padding:12px 0;margin-left:16px')}{WIDE}</div>",
        0,
    ),
    "a-right-to-left-bar-that-is-moved-in": (
        f"<div dir=rtl>{switch(bar='background:none;margin-right:60px')}{WIDE}</div>",
        1,
    ),
    "a-bar-that-is-moved-in-over-an-empty-spacer": (
        tabs("margin:0 0 0 40px") + "<div style='height:12px'></div>" + CARD,
        1,
    ),
}


@pytest.mark.parametrize(("body", "expected"), BARS.values(), ids=BARS)
def test_a_tab_bar_lines_up_with_the_frame_under_it_or_its_content(
    tmp_path: Path, site: str, browser: ModuleType, body: str, expected: int
) -> None:
    record = measure_html(tmp_path, site, browser, body, CSS)
    assert len(found(record, "tab-bar-edge")) == expected


def test_a_flush_finding_names_the_line_and_a_tab_bar_finding_names_the_frame(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    body = tabs("margin-left:40px") + split("padding:0 16px", "padding:0")
    record = measure_html(tmp_path, site, browser, body, CSS)
    [flush, _] = found(record, "flush-content")
    [bar] = found(record, "tab-bar-edge")
    assert (flush["at"], flush["border"], flush["gap"], flush["limit"]) == (
        "Unit 4",
        "Unit 4",
        0,
        2,
    )
    assert str(flush["selector"]).endswith("section:nth-child(2) > h2:nth-child(1)")
    assert str(flush["border_selector"]).endswith("aside:nth-child(1)")
    assert (bar["at"], bar["frame"], bar["limit"]) == ("Open", "Unit 4", 2)
    assert bar["bar_edges"] == [64, 80]
    assert bar["frame_edges"] == [24, 25, 41]


def test_panes_and_a_tab_bar_directly_in_the_page_body_are_judged(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    head = (
        "<!doctype html><html lang=en><title>Units</title>"
        "<style>body,p,h2{margin:0}body{font:16px/1.5 sans-serif}</style>"
    )
    panes = (
        f"{head}<style>body{{display:flex}}</style><body>"
        f"<aside style='width:240px;padding:16px;border-right:{LINE}'><p>Unit 4</p><p>Unit 5</p></aside>"
        "<main style='flex:1;padding:16px 0'><h2>Unit 4</h2><p>Rented since May</p></main></body>"
    )
    record = measure_page_text(tmp_path, site, browser, panes, width=1280, design=None)
    [flush] = found(record, "flush-content")
    assert (flush["side"], flush["at"]) == ("left", "Unit 4")
    bar = f"{head}<body>{tabs('margin-left:40px')}{CARD}</body>"
    record = measure_page_text(tmp_path, site, browser, bar, width=1280, design=None)
    assert len(found(record, "tab-bar-edge")) == 1
