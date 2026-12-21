"""Faults of the measure that real pages hit: low contrast, text in a filled box, a pale tonal button, control text under a bottom bar that a scroll clears and rounded controls that draw no edge."""

from pathlib import Path
from types import ModuleType

import pytest
from measure_pages import found, measure_page_text
from test_ui_faults_browser import PAIR, PICTURE, TOUCH_CSS, hits
from ui_capture import WIDTHS, capture
from view_pages import bar_page

BUTTON = "min-height:44px;min-width:44px;font-size:16px;border:0"
OVERLAY = "<div style='position:absolute;inset:0;pointer-events:none'></div>"


def count_at_each_width(
    tmp_path: Path, site: str, browser: ModuleType, body: str, rule: str
) -> list[int]:
    (tmp_path / "pages/page.html").write_text(
        "<!doctype html><html lang=en><title>Page</title>"
        f"<style>body{{margin:0;font:16px sans-serif}}</style><body>{body}</body>"
    )
    found = capture(browser, tmp_path, site, "page")
    return [found[width][rule] for width in WIDTHS]


def overlaid(text: str) -> str:
    return f"<div style='position:relative'>{text}{OVERLAY}</div>"


CONTRAST = {
    "small-red": (
        "<p style='font-size:14px;color:#ef4444;margin:0'>Overdue rent</p>",
        1,
    ),
    "button-text": (
        f"<button style='{BUTTON};color:#ef4444;background:#fff'>Remove unit</button>",
        1,
    ),
    "large-at-24": ("<p style='font-size:24px;color:#ef4444;margin:0'>Overdue</p>", 0),
    "large-bold-at-18.66": (
        "<p style='font-size:18.66px;font-weight:700;color:#ef4444;margin:0'>Overdue</p>",
        0,
    ),
    "bold-just-under-large": (
        "<p style='font-size:18.5px;font-weight:700;color:#ef4444;margin:0'>Overdue</p>",
        1,
    ),
    "regular-at-18.66": (
        "<p style='font-size:18.66px;font-weight:400;color:#ef4444;margin:0'>Overdue</p>",
        1,
    ),
    "enough": ("<p style='font-size:14px;color:#6b6b6b;margin:0'>Paid in full</p>", 0),
    "overlaid-small-red": (
        overlaid("<p style='font-size:14px;color:#ef4444;margin:0'>Overdue rent</p>"),
        1,
    ),
    "overlaid-large": (
        overlaid("<p style='font-size:24px;color:#ef4444;margin:0'>Overdue</p>"),
        0,
    ),
    "overlaid-enough": (
        overlaid("<p style='font-size:14px;color:#6b6b6b;margin:0'>Paid in full</p>"),
        0,
    ),
    "dark-backdrop-sibling": (
        (
            "<div style='position:relative;height:60px'>"
            "<div style='position:absolute;inset:0;background:#000'></div>"
            "<p style='position:relative;margin:0;font-size:14px;color:#fff'>Overdue rent</p></div>"
        ),
        0,
    ),
    "dark-backdrop-without-pointer-events": (
        (
            "<div style='position:relative;height:60px'>"
            "<div style='position:absolute;inset:0;background:#000;pointer-events:none'></div>"
            "<p style='position:relative;margin:0;font-size:14px;color:#fff'>Overdue rent</p></div>"
        ),
        0,
    ),
    "aria-hidden-dark-backdrop": (
        (
            "<div style='position:relative;height:60px'>"
            "<div aria-hidden='true' style='position:absolute;inset:0;background:#000'></div>"
            "<p style='position:relative;margin:0;font-size:14px;color:#fff'>Overdue rent</p></div>"
        ),
        0,
    ),
    "disabled-button": (
        f"<button disabled style='{BUTTON};color:#ef4444;background:#fff'>Remove unit</button>",
        0,
    ),
    "dark-section-with-an-empty-pseudo-mark": (
        (
            "<style>.mark::before{content:'';position:absolute;top:0;right:0;width:40px;height:40px;background:#9cc}</style>"
            "<section class=mark style='position:relative;background:#123;color:#111;padding:16px'>"
            "<h2 style='margin:0;color:#f4f4f4'>Shared tools</h2></section>"
        ),
        0,
    ),
    "pseudo-text-under-the-floor": (
        "<style>.tag::before{content:'New'}</style><p class=tag style='margin:0;color:#bbb;background:#fff'></p>",
        1,
    ),
}


CONTRAST_PAGES = {
    **{name: row for name, row in CONTRAST.items() if row[1]},
    "every-passing-case-on-one-page": (
        "".join(body for body, count in CONTRAST.values() if not count),
        0,
    ),
}


@pytest.mark.parametrize(("body", "count"), CONTRAST_PAGES.values(), ids=CONTRAST_PAGES)
def test_text_under_the_contrast_floor_gives_one_finding(
    tmp_path: Path, site: str, browser: ModuleType, body: str, count: int
) -> None:
    assert count_at_each_width(tmp_path, site, browser, body, "contrast") == [
        count
    ] * len(WIDTHS)


NOTICE = "background:#fef3c7;color:#111;padding:12px;font-size:14px;margin:0"
META = "font-size:14px;color:#55565c;margin:0"
PILL = "display:inline-block;background:#e6f4ea;color:#0b5d1e;border-radius:12px;padding:2px 10px;font-size:14px"
BORDERED_PILL = "display:inline-block;border:1px solid #767676;border-radius:12px;padding:2px 10px;font-size:14px;color:#55565c"
HEADING = "<h1 style='font-size:24px'>Rentals</h1>"
NOTICES = {
    "long-line": (
        f"<main>{HEADING}<div style='{NOTICE}'>{' '.join(['word'] * 24)}</div></main>",
        1,
    ),
    "two-short-lines": (
        (
            f"<main>{HEADING}"
            f"<div style='{NOTICE}'>Rent is due on the first day of each month</div>"
            f"<div style='{NOTICE}'>Late fees start on the fifth day of the month</div></main>"
        ),
        1,
    ),
    "status-pill": (
        f"<main>{HEADING}<p style='{META}'>Lease signed last spring</p><span style='{PILL}'>Paid</span></main>",
        0,
    ),
    "pill-with-an-inner-span": (
        f"<main>{HEADING}<p style='{META}'>Lease signed last spring</p><span style='{PILL}'><span>Paid</span></span></main>",
        0,
    ),
    "bordered-pill": (
        f"<main>{HEADING}<p style='{META}'>Lease signed last spring</p><span style='{BORDERED_PILL}'>Step two</span></main>",
        0,
    ),
}


@pytest.mark.parametrize(("body", "count"), NOTICES.values(), ids=NOTICES)
def test_text_in_a_filled_box_counts_as_a_line_but_a_pill_does_not(
    tmp_path: Path, site: str, browser: ModuleType, body: str, count: int
) -> None:
    assert count_at_each_width(tmp_path, site, browser, body, "extra-text") == [
        count
    ] * len(WIDTHS)


def pair(second: str) -> str:
    return (
        f"<div><button style='{BUTTON};color:#fff;background:#2563eb'>Save</button>"
        f"<button style='{BUTTON};{second}'>Preview</button></div>"
    )


TONAL = {
    "pale-blue": (pair("color:#1e3a8a;background:#dbeafe"), 1),
    "pale-indigo": (pair("color:#312e81;background:#e0e7ff"), 1),
    "pale-sage": (pair("color:#14532d;background:#e6efe9"), 1),
    "outline": (
        pair("color:#1e3a8a;background:transparent;border:1px solid #1e3a8a"),
        0,
    ),
    "plain": (pair("color:#1e3a8a;background:transparent"), 0),
    "grey": (pair("color:#111;background:#f3f4f6"), 0),
    "faint-alpha-fill": (pair("color:#1e3a8a;background:rgb(219 234 254 / 20%)"), 0),
    "over-a-gradient": (
        f"<div style='background-image:linear-gradient(#fff,#f3f4f6)'>{pair('color:#111;background:#fff')}</div>",
        0,
    ),
    "in-a-card-over-a-gradient": (
        (
            "<div style='background-image:linear-gradient(#fff,#f3f4f6)'>"
            f"<div style='background:#fff'>{pair('color:#1e3a8a;background:#dbeafe')}</div></div>"
        ),
        1,
    ),
    "dimmed-card-over-a-gradient": (
        (
            "<div style='background-image:linear-gradient(#fff,#f3f4f6)'>"
            f"<div style='background:#fff;opacity:.5'>{pair('color:#1e3a8a;background:#dbeafe')}</div></div>"
        ),
        0,
    ),
    "card-inside-a-dimmed-wrapper": (
        (
            "<div style='background-image:linear-gradient(#fff,#f3f4f6)'>"
            "<div style='opacity:.5'>"
            f"<div style='background:#fff'>{pair('color:#1e3a8a;background:#dbeafe')}</div></div></div>"
        ),
        0,
    ),
    "card-in-a-slightly-dimmed-wrapper": (
        (
            "<div style='background:#fff'><div style='opacity:.9'>"
            f"<div style='background:#fff'>{pair('color:#1e3a8a;background:#dbeafe')}</div></div></div>"
        ),
        1,
    ),
    "pale-fill-with-its-own-opacity": (
        pair("color:#1e3a8a;background:#dbeafe;opacity:.5"),
        0,
    ),
    "barely-there": (pair("color:#1e3a8a;background:#f5f9ff"), 0),
}


@pytest.mark.parametrize(("body", "count"), TONAL.values(), ids=TONAL)
def test_a_pale_tonal_button_beside_a_filled_one_competes_but_a_plain_one_does_not(
    tmp_path: Path, site: str, browser: ModuleType, body: str, count: int
) -> None:
    assert count_at_each_width(tmp_path, site, browser, body, "competing-buttons") == [
        count
    ] * len(WIDTHS)


SAGE = "color:#14532d;background:#e6efe9"
FILLED = f"<button style='{BUTTON};color:#fff;background:#2d6a4f'>Save</button>"
SAGE_BUTTON = f"<button style='{BUTTON};{SAGE}'>Preview</button>"


def deeper(second: str, wrapper: str = "", attrs: str = "") -> str:
    return (
        f"<div>{FILLED}<div{wrapper}>"
        f"<button{attrs} style='{BUTTON};{second}'>Preview</button></div></div>"
    )


def card(title: str, button: str) -> str:
    return f"<div style='padding:8px'><p style='margin:0'>{title}</p>{button}</div>"


WRAPPED = {
    "sage-one-wrapper-deeper": (deeper(SAGE), 1),
    "sage-two-wrappers-deeper": (
        f"<div>{FILLED}<div><div><button style='{BUTTON};{SAGE}'>Preview</button></div></div></div>",
        1,
    ),
    "sage-in-a-white-pill-on-a-grey-toolbar": (
        (
            f"<div style='background:#f3f4f6'>{FILLED}"
            f"<div style='background:#fff;border-radius:8px'>{SAGE_BUTTON}</div></div>"
        ),
        1,
    ),
    "both-wrapped": (
        (
            f"<div><div>{FILLED}</div><div>"
            f"<button style='{BUTTON};{SAGE}'>Preview</button></div></div>"
        ),
        1,
    ),
    "outline": (
        deeper("color:#14532d;background:transparent;border:1px solid #14532d"),
        0,
    ),
    "plain": (deeper("color:#14532d;background:transparent"), 0),
    "grey": (deeper("color:#111;background:#f3f4f6"), 0),
    "faded": (deeper(f"{SAGE};opacity:.5"), 0),
    "disabled": (deeper(SAGE, attrs=" disabled"), 0),
    "inside-an-aria-disabled-wrapper": (
        deeper(SAGE, " aria-disabled='true'"),
        0,
    ),
    "inside-a-disabled-fieldset": (
        f"<fieldset disabled style='border:0;margin:0;padding:0'>{deeper(SAGE)}</fieldset>",
        0,
    ),
    "faint-alpha-fill": (deeper("color:#14532d;background:rgb(230 239 233 / 20%)"), 0),
    "different-cards": (
        f"<div>{card('Basic', FILLED)}{card('Plus', f'<div>{SAGE_BUTTON}</div>')}</div>",
        0,
    ),
    "different-rows": (
        (
            f"<div><div style='display:flex'><span>Unit 4</span>{FILLED}</div>"
            f"<div style='display:flex'><span>Unit 5</span><div>"
            f"<button style='{BUTTON};{SAGE}'>Preview</button></div></div></div>"
        ),
        0,
    ),
}


@pytest.mark.parametrize(("body", "count"), WRAPPED.values(), ids=WRAPPED)
def test_a_pale_tonal_button_one_wrapper_deeper_competes_but_a_near_miss_does_not(
    tmp_path: Path, site: str, browser: ModuleType, body: str, count: int
) -> None:
    assert count_at_each_width(tmp_path, site, browser, body, "competing-buttons") == [
        count
    ] * len(WIDTHS)


@pytest.mark.parametrize(
    "control",
    [
        "<a href=/x>Filters</a>",
        "<div role=tab tabindex=0>Filters</div>",
        "<button><span>Filters</span></button>",
    ],
    ids=["link", "tab", "nested-button-label"],
)
def test_scrolling_can_clear_control_text_under_a_bottom_bar(
    tmp_path: Path, site: str, browser: ModuleType, control: str
) -> None:
    counts = []
    for height in (2000, 900):
        page = bar_page(856, height=height).replace("<p>Recent activity</p>", control)
        record = measure_page_text(tmp_path, site, browser, page, name=f"h{height}")
        counts.append(len(found(record, "covered-text")))
    assert counts == [0, 1]


@pytest.mark.parametrize(
    ("css", "count"),
    [("", 0), (".g{background:#eee}", 1)],
    ids=["transparent", "filled"],
)
def test_stacked_rounded_controls_touch_only_when_they_draw_an_edge(
    tmp_path: Path, site: str, browser: ModuleType, css: str, count: int
) -> None:
    found = hits(tmp_path, site, browser, "touching-blocks", PAIR, TOUCH_CSS + css)
    assert len(found) == count


PLAIN = ".k{appearance:none;background-color:transparent;border:0}"
TIGHT = PLAIN + ".k{padding:0;min-height:0}"
EDGES = {
    "file": ("<input type=file class=k>", ""),
    "file-plain": ("<input type=file class=k>", PLAIN),
    "image": (f'<input type=image class=k alt=Go src="{PICTURE}">', ""),
    "image-plain": (f'<input type=image class=k alt=Go src="{PICTURE}">', PLAIN),
    "bottom-border": ("<input class='k bb' value=Go>", ""),
    "bottom-border-plain": ("<input class='k bb' value=Go>", PLAIN),
    "text-plain": ("<input class=k value=Go>", PLAIN),
    "date-plain": ("<input type=date class=k>", PLAIN),
    "color-plain": ("<input type=color class=k>", PLAIN),
    "range-plain": ("<input type=range class=k>", PLAIN),
    "select-plain": ("<select class=k><option>Go</option></select>", PLAIN),
    "textarea-plain": ("<textarea class=k>Go</textarea>", PLAIN),
    "submit-plain": ("<input type=submit class=k value=Go>", PLAIN),
    "icon-url-plain": (
        "<button class='k ico'>Go</button>",
        PLAIN + ".k{padding-top:16px}",
    ),
    "role-button-plain": ("<div role=button tabindex=0 class=k>Go</div>", PLAIN),
    "role-link-plain": ("<div role=link tabindex=0 class=k>Go</div>", PLAIN),
    "before-icon-plain": ("<button class='k ic' aria-label=Go></button>", TIGHT),
    "input-role-button-plain": ("<input role=button class=k value=Go>", TIGHT),
    "block-label-plain": ("<button class=k><span class=lb>Go</span></button>", TIGHT),
    "hidden-label-beside-icon-plain": (
        "<button class='k ic hl'><span class=sr>Go</span></button>",
        TIGHT,
    ),
    "picture-in-a-boxless-link": (
        f'<section><a href=/x style=display:contents><img class=k src="{PICTURE}"></a></section>',
        "",
    ),
}


@pytest.mark.parametrize(("control", "css"), EDGES.values(), ids=EDGES)
def test_a_field_or_a_drawn_button_under_a_filled_block_still_touches(
    tmp_path: Path, site: str, browser: ModuleType, control: str, css: str
) -> None:
    shapes = (
        f'.ico{{width:24px;height:24px;background:url("{PICTURE}")}}.bb{{border:0;border-bottom:1px solid #333;background:none}}'
        ".ic::before{content:'';display:block;width:24px;height:24px;background:#333}"
        ".lb{display:block;padding-top:2px}.hl{position:relative}"
        ".sr{position:absolute;top:8px;left:0;width:1px;height:1px;overflow:hidden;clip-path:inset(50%)}"
    )
    body = f"<div class=fill>Plan</div>{control}"
    found = hits(
        tmp_path, site, browser, "touching-blocks", body, TOUCH_CSS + shapes + css
    )
    assert len(found) == 1


PAINT = ".bar{background:none}.paint{position:absolute;top:-24px;inset-inline:0;height:84px;background:#fff;pointer-events:none}"
STRETCHED = (
    ".s{position:relative;display:block}.s::after{content:'';position:absolute;inset:0}"
)
LAYER = ".card{position:absolute;top:846px;inset-inline:0;height:40px;background:#fff}.card div{height:100%}"
COVERS: dict[str, tuple[int, str, str, list[str]]] = {
    "click-through-paint": (900, PAINT, "<a href=/x>Filters</a>", ["Menu"]),
    "hit-is-an-enclosing-link": (
        2000,
        STRETCHED,
        "<a href=/x class=s><span>Filters</span></a>",
        [],
    ),
    "hit-is-the-text": (2000, "", "<a href=/x>Filters</a>", []),
    "unpainted-hit-in-a-painted-layer": (
        2000,
        LAYER,
        "<a href=/x>Filters</a><div class=card><div></div></div>",
        ["DIV"],
    ),
}


@pytest.mark.parametrize(
    ("height", "css", "control", "covers"), COVERS.values(), ids=COVERS
)
def test_one_rule_decides_whether_control_text_under_a_bar_is_covered(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    height: int,
    css: str,
    control: str,
    covers: list[str],
) -> None:
    page = bar_page(856, height=height, style=css).replace(
        "<p>Recent activity</p>", control
    )
    page = page.replace("<span>Menu", "<div class=paint></div><span>Menu")
    record = measure_page_text(tmp_path, site, browser, page)
    assert [item["by"] for item in found(record, "covered-text")] == covers


@pytest.mark.parametrize(
    ("css", "count"),
    [(f'.k{{background:url("{PICTURE}")}}', 1), ("", 0)],
    ids=["picture", "unpainted"],
)
def test_a_picture_background_is_a_drawn_edge_of_a_button_with_inset_text(
    tmp_path: Path, site: str, browser: ModuleType, css: str, count: int
) -> None:
    body = "<div class=fill>Plan</div><button class=k>Go</button>"
    style = TOUCH_CSS + PLAIN + ".k{padding-top:16px}" + css
    assert len(hits(tmp_path, site, browser, "touching-blocks", body, style)) == count


CARD = LAYER.replace(";background:#fff", "")
PAINTS = {
    "fill": ".card{background:#fff}",
    "picture": f'.card{{background:url("{PICTURE}") center/cover}}',
    "picture-over-transparent": f'.card{{background:transparent url("{PICTURE}") center/cover}}',
    "unpainted": "",
    "invisible-picture": f'.card{{background:url("{PICTURE}") center/cover;opacity:0}}',
    "small-picture-at-the-right": f'.card{{background:url("{PICTURE}") right center / 24px no-repeat}}',
    "cover-picture-no-repeat": f'.card{{background:url("{PICTURE}") center/cover no-repeat}}',
    "contain-picture-no-repeat": f'.card{{background:url("{PICTURE}") center/contain no-repeat}}',
}
UNCOVERED = (
    "unpainted",
    "invisible-picture",
    "small-picture-at-the-right",
    "contain-picture-no-repeat",
)
TARGETS = {
    "link": "<a href=/x>Filters</a>",
    "button": "<button>Filters</button>",
    "text": "<p>Filters</p>",
}


@pytest.mark.parametrize("target", TARGETS)
@pytest.mark.parametrize("paint", PAINTS)
def test_a_picture_covers_text_like_a_fill(
    tmp_path: Path, site: str, browser: ModuleType, paint: str, target: str
) -> None:
    layer = TARGETS[target] + "<div class=card><div></div></div>"
    page = bar_page(856, height=2000, style=CARD + PAINTS[paint])
    page = page.replace("<p>Recent activity</p>", layer)
    record = measure_page_text(tmp_path, site, browser, page)
    covers: list[str] = [] if paint in UNCOVERED else ["DIV"]
    assert [item["by"] for item in found(record, "covered-text")] == covers


MOVES = [
    (side, shift) for side in ("top", "bottom", "left", "right") for shift in (-1, 0, 1)
]


@pytest.mark.parametrize("wrap", [False, True], ids=["bare", "wrapped"])
@pytest.mark.parametrize(("side", "shift"), MOVES, ids=[f"{s}{n:+d}" for s, n in MOVES])
def test_a_moved_label_keeps_the_edge_of_its_button(
    tmp_path: Path, site: str, browser: ModuleType, side: str, shift: int, wrap: bool
) -> None:
    button = "<button class=k><span class=lb>Go</span></button>"
    middle = f"<div>{button}</div>" if wrap else button
    body = f"<div class=fill>Plan</div>{middle}<div class=fill>Note</div>"
    label = f".lb{{display:block;padding-top:2px;position:relative;{side}:{shift}px}}"
    found = hits(
        tmp_path, site, browser, "touching-blocks", body, TOUCH_CSS + TIGHT + label
    )
    assert len(found) == 2
