"""Base and head captures of one screen in the real browser: an element that the base shows whole or uncovered and the head cuts or covers fails, and nothing else does."""

from pathlib import Path
from types import ModuleType
from typing import cast

import pytest
from measure_pages import found, measure_html, measure_page_text, repro_page
from view_pages import chat

WINDOW = "at 1280 px in a 1280 x 900 window"


def worse(
    tmp_path: Path, site: str, browser: ModuleType, base: str, head: str
) -> tuple[list[str], dict[str, object]]:
    """The lines that compare the head page with the base page, and the head record."""
    from ui_regress import worse_lines

    before = measure_page_text(tmp_path, site, browser, base, name="base")
    after = measure_page_text(tmp_path, site, browser, head, name="head")
    return worse_lines(before, after), after


def keys(lines: list[str]) -> set[str]:
    return {line.split(" at ", 1)[0] for line in lines}


def test_a_taller_composer_that_cuts_the_image_and_its_buttons_fails(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    lines, head = worse(tmp_path, site, browser, chat(), chat(stacked=True, labels=3))
    assert head["findings"] == []
    assert {"IMG", "Save", "Share"} <= keys(lines)
    image = next(line for line in lines if line.startswith("IMG "))
    assert image.startswith(
        f"IMG {WINDOW}: whole at the base (box 264, 384, 240 x 160) and cut by the box "
    )
    assert image.endswith("at the head (box 264, 434, 240 x 160)")


def test_content_already_cut_at_the_base_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    taller = ".composer{padding-bottom:24px}"
    lines, _ = worse(tmp_path, site, browser, chat(), chat(style=taller))
    assert lines == []


def test_an_element_that_moves_but_stays_whole_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    left = ".top{justify-content:flex-start;gap:24px}"
    lines, head = worse(tmp_path, site, browser, chat(), chat(style=left))
    assert lines == []
    from ui_regress import view_of

    moved = view_of(head)
    assert moved is not None and moved.items["Export", 0][0][0] < 1072


def test_a_screen_with_no_change_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    lines, _ = worse(tmp_path, site, browser, chat(), chat())
    assert lines == []


def test_a_control_that_a_new_bar_covers_fails(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    lines, _ = worse(tmp_path, site, browser, chat(), chat(toast=True))
    assert lines == [
        f'Send {WINDOW}: uncovered at the base (box 264, 840, 992 x 44) and covered by "Saved" at the head (box 264, 840, 992 x 44)'
    ]


def test_a_centre_outside_the_view_is_not_called_covered(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    lines, head = worse(tmp_path, site, browser, chat(), chat(toast=True))
    items = cast(
        dict[str, list[list[object]]], cast(dict[str, object], head["measured"])["view"]
    )["items"]
    hidden = next(item for item in items if item[0] == "Note 12")
    assert hidden[6] != "" and hidden[7] is None
    assert "Note 12" not in keys(lines)


def test_a_button_pushed_below_the_window_fails_and_names_the_window(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    from ui_regress import worse_lines

    page = "<h1>Plan</h1><p>Pick one.</p><button type=button>Go</button>"
    css = "button{min-width:88px;min-height:44px}button:active{background:#e5e7eb}.tall{height:900px}"
    before = measure_html(tmp_path, site, browser, page, css, name="base")
    after = measure_html(
        tmp_path,
        site,
        browser,
        page.replace("<p>", "<div class=tall></div><p>"),
        css,
        name="head",
    )
    go = next(line for line in worse_lines(before, after) if line.startswith("Go "))
    assert " and cut by the window at the head " in go


def test_a_repeated_label_whose_count_changes_is_not_paired(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    from ui_regress import view_of, worse_lines

    before = measure_page_text(
        tmp_path, site, browser, chat(top_picture=True), name="base"
    )
    after = measure_page_text(
        tmp_path, site, browser, chat(stacked=True, labels=3), name="head"
    )
    old, new = view_of(before), view_of(after)
    assert old is not None and new is not None
    assert old.items["Save", 0][1] == "" and new.items["Save", 0][1] != ""
    assert (old.counts["Save"], new.counts["Save"]) == (2, 1)
    assert not {"IMG", "Save", "Share"} & keys(worse_lines(before, after))


def test_an_inline_chart_that_the_list_cuts_fails(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    lines, _ = worse(
        tmp_path,
        site,
        browser,
        chat(chart=True),
        chat(chart=True, stacked=True, labels=3),
    )
    assert "Trend" in keys(lines)


def test_a_fixed_button_inside_a_moved_clipping_panel_fails(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    from ui_regress import worse_lines

    page = (
        "<h1>Plan</h1><div class=panel style='height:{h}px'>"
        "<button type=button class=go>Go</button></div>"
    )
    css = (
        ".panel{position:relative;transform:translate(0);overflow:hidden;border:1px solid #9ca3af}"
        ".go{position:fixed;top:96px;left:16px;min-width:88px;min-height:44px}.go:active{background:#e5e7eb}"
    )
    before = measure_html(tmp_path, site, browser, page.format(h=200), css, name="base")
    after = measure_html(tmp_path, site, browser, page.format(h=120), css, name="head")
    go = next(line for line in worse_lines(before, after) if line.startswith("Go "))
    assert " and cut by the box " in go


def bar_page(
    row: int,
    *,
    height: int = 1400,
    edge: str = "bottom",
    position: str = "fixed",
    nested: bool = False,
    rows: str = "",
    style: str = "",
) -> str:
    body = (
        f"<main><div style='height:{row}px'></div>{rows}<p>Recent activity</p></main>"
        "<nav class=bar><span>Menu</span></nav>"
    )
    css = (
        f"main{{height:{height}px}}.bar{{position:{position};{edge}:0;"
        "inset-inline:0;height:60px;background:#fff;z-index:1;display:grid;place-items:center}"
    )
    if nested:
        body = f"<section class=list>{body}</section>"
        css += ".list{margin:100px 24px;height:400px;overflow:auto}"
    return repro_page(body, css + style)


@pytest.mark.parametrize(
    ("position", "nested", "row"),
    [("fixed", False, 856), ("sticky", False, 856), ("sticky", True, 356)],
    ids=["fixed", "sticky", "inner-sticky"],
)
def test_scrolling_can_clear_text_under_a_bottom_bar(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    position: str,
    nested: bool,
    row: int,
) -> None:
    page = bar_page(row, position=position, nested=nested)
    record = measure_page_text(tmp_path, site, browser, page)
    assert found(record, "covered-text") == []


def test_bottom_bar_still_covers_text_in_the_last_band(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    record = measure_page_text(tmp_path, site, browser, bar_page(872, height=920))
    assert [item["at"] for item in found(record, "covered-text")] == ["Recent activity"]


def test_top_bar_still_covers_the_first_text(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    from ui_regress import view_of

    record = measure_page_text(tmp_path, site, browser, bar_page(8, edge="top"))
    assert [item["at"] for item in found(record, "covered-text")] == ["Recent activity"]
    view = view_of(record)
    assert view is not None and not view.versioned_covers


def test_rows_moved_under_a_scroll_clearable_bottom_bar_pass(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    lines, _ = worse(
        tmp_path,
        site,
        browser,
        bar_page(800),
        bar_page(800, rows="<p style='height:64px'>Earlier activity</p>"),
    )
    assert lines == []


def test_inner_bottom_bar_still_covers_text_anchored_outside_the_scroll_box(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = repro_page(
        "<div class=frame><section class=list><main><p>Recent activity</p></main>"
        "<nav>Menu</nav></section></div>",
        ".frame{position:relative;margin-top:100px}.list{height:400px;overflow:auto}"
        "main{height:1400px}p{position:absolute;top:356px;left:24px}"
        "nav{position:sticky;bottom:0;height:60px;z-index:1;background:#fff}",
    )
    record = measure_page_text(tmp_path, site, browser, page)
    assert [item["at"] for item in found(record, "covered-text")] == ["Recent activity"]


@pytest.mark.parametrize(
    ("position", "style"),
    [
        (
            "fixed",
            "html{overflow:hidden}main{height:900px;overflow:auto}main::after{content:'';display:block;height:500px}",
        ),
        (
            "sticky",
            "html{overflow:hidden}main{height:900px;overflow:auto}main::after{content:'';display:block;height:500px}",
        ),
        ("sticky", "html{overflow:hidden}body{height:900px;overflow:auto}"),
        ("fixed", "p{position:sticky;top:64px}"),
        ("fixed", ".bar{width:240px;margin-inline:auto}"),
        ("fixed", "p{position:sticky;bottom:0}"),
        ("fixed", ".bar span{position:absolute;top:-2px;height:64px;inset-inline:0}"),
        ("fixed", ".bar{top:100%;bottom:auto;transform:translateY(-100%)}"),
        ("fixed", "html{scroll-snap-type:x mandatory}"),
        ("sticky", "body{display:flex;flex-direction:column}main,.bar{flex:none}"),
        (
            "sticky",
            "body{display:flex;flex-direction:column;gap:48px}main{height:854px}main,.bar{flex:none}",
        ),
        ("sticky", "main{transform:translateZ(0)}"),
        ("sticky", ".layout{display:contents}"),
        ("sticky", ".footer-layout{display:contents}"),
        ("sticky", "main{translate:8px 0}"),
        ("sticky", "main{translate:0 8px}"),
        ("sticky", "main{transform:translateY(8px)}"),
        ("sticky", "main{height:854px;margin-bottom:48px}"),
        ("fixed", "html{overflow-x:clip}body{height:900px;overflow-y:auto}"),
        ("sticky", ".footer-layout{display:contents;overflow:auto}"),
        (
            "sticky",
            "body{display:flex;flex-direction:column;height:1200px;gap:4%}main{height:854px}main,.bar{flex:none}",
        ),
        (
            "sticky",
            "body{display:flex;flex-direction:column}main,.bar{flex:none}.bar{order:1}.dom-first{}",
        ),
        ("fixed", "html{overflow-x:clip}body{overflow:hidden}"),
        ("fixed", ".delegated{}"),
        (
            "sticky",
            "html{height:1200px}body{display:flex;flex-direction:column;height:100%;gap:4%}main{height:854px}main,.bar{flex:none}",
        ),
        (
            "sticky",
            "body{display:flex;flex-direction:column;height:1200px}.flex-shell{flex:1;display:flex;flex-direction:column;gap:4%}main{height:854px}main,.bar{flex:none}",
        ),
    ],
    ids=[
        "inner-pane",
        "sticky-over-pane",
        "scrolling-body",
        "sticky-heading",
        "compact-nav",
        "bottom-sticky-label",
        "transparent-wrapper",
        "translated-bar",
        "horizontal-snap",
        "flex-column",
        "flex-gap",
        "identity-transform",
        "boxless-layout",
        "boxless-footer",
        "horizontal-translation",
        "vertical-translation",
        "vertical-transform",
        "positive-margin",
        "body-scroll-with-clipped-root-x",
        "boxless-overflow",
        "percentage-flex-gap",
        "footer-first-in-dom",
        "page-scroll-with-clipped-root-x",
        "delegated-click",
        "percentage-flex-height",
        "percentage-flex-child",
    ],
)
def test_scrolling_can_clear_text_beneath_the_bar_in_other_layouts(
    tmp_path: Path, site: str, browser: ModuleType, position: str, style: str
) -> None:
    page = bar_page(856, position=position, style=style)
    if ".layout" in style:
        page = page.replace("<main>", "<div class=layout><main>").replace(
            "</main>", "</main></div>"
        )
    if ".footer-layout" in style:
        page = page.replace("<nav", "<div class=footer-layout><nav").replace(
            "</nav>", "</nav></div>"
        )
    if ".dom-first" in style:
        page = page.replace("<main>", "<nav class=bar><span>Menu</span></nav><main>", 1)
        page = page.replace("</main><nav class=bar><span>Menu</span></nav>", "</main>")
    if ".delegated" in style:
        page = page.replace("<main>", "<main onclick='void 0'>")
    if ".flex-shell" in style:
        page = page.replace("<main>", "<div class=flex-shell><main>").replace(
            "</nav>", "</nav></div>"
        )
    record = measure_page_text(tmp_path, site, browser, page)
    assert found(record, "covered-text") == []


def test_an_open_tray_can_still_cover_text_above_the_bar_edge(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        872,
        height=960,
        style=".bar span{position:absolute;inset-inline:0;bottom:0;height:240px;background:#fff}",
    )
    record = measure_page_text(tmp_path, site, browser, page)
    assert [item["at"] for item in found(record, "covered-text")] == ["Recent activity"]


def test_a_fixed_bar_in_a_translated_panel_still_covers_text(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(856, style=".panel{translate:0 0;height:900px}")
    page = page.replace("<main>", "<div class=panel><main>").replace(
        "</nav>", "</nav></div>"
    )
    record = measure_page_text(tmp_path, site, browser, page)
    assert [item["at"] for item in found(record, "covered-text")] == ["Recent activity"]


def test_a_fixed_corner_button_still_covers_text(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        856,
        style=".bar{inset-inline:auto 0;width:48px}p{width:48px;margin-left:auto}",
    ).replace(
        "<nav class=bar><span>Menu</span></nav>", "<button class=bar>Help</button>"
    )
    record = measure_page_text(tmp_path, site, browser, page)
    assert [item["at"] for item in found(record, "covered-text")] == ["Recent activity"]


def test_the_cover_of_an_image_still_counts_for_comparison(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    before, after = (
        bar_page(y).replace(
            "<p>Recent activity</p>", "<svg aria-label=Chart width=80 height=24></svg>"
        )
        for y in (800, 856)
    )
    lines, _ = worse(tmp_path, site, browser, before, after)
    assert keys(lines) == {"Chart"}


@pytest.mark.parametrize(
    "kind", ["last-line", "snapped", "reverse", "scaled", "dialog"]
)
def test_permanent_bottom_covers_in_other_layouts(
    tmp_path: Path, site: str, browser: ModuleType, kind: str
) -> None:
    if kind == "last-line":
        page = bar_page(840, height=930).replace(
            "Recent activity", "Recent<br>activity"
        )
    elif kind == "snapped":
        page = bar_page(
            856,
            height=900,
            style="html{scroll-snap-type:y mandatory}main,section{scroll-snap-align:start}section{height:900px}",
        ).replace("</main>", "</main><section></section>")
    elif kind == "reverse":
        page = bar_page(
            1400,
            style="main{display:flex;flex-direction:column-reverse;height:900px;overflow:auto}main>*{flex:none}",
        ).replace(
            "<div style='height:1400px'></div><p>Recent activity</p>",
            "<p>Recent activity</p><div style='height:1400px'></div>",
        )
    elif kind == "scaled":
        page = bar_page(
            108,
            style="html{overflow:hidden}main{margin-top:800px;height:200px;overflow:auto;scale:1 .5;transform-origin:top left}",
        ).replace("</main>", "<div style='height:98px'></div></main>")
    else:
        page = bar_page(856).replace(
            "<span>Menu</span>", "<div role=dialog>Filters</div>"
        )
    record = measure_page_text(tmp_path, site, browser, page)
    assert len(found(record, "covered-text")) == 1


def test_scrolling_can_clear_fixed_text_anchored_in_a_moving_panel(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        856, style="main{translate:0 0}p{position:fixed;top:856px;inset-inline:0}"
    )
    record = measure_page_text(tmp_path, site, browser, page)
    assert found(record, "covered-text") == []


def test_scrolling_can_clear_the_text_exactly_to_the_bar_edge(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(856, height=940)
    record = measure_page_text(tmp_path, site, browser, page)
    assert found(record, "covered-text") == []


def test_the_view_still_reports_a_covered_button_with_a_text_label(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    before, after = (
        bar_page(y).replace(
            "<p>Recent activity</p>",
            "<button style='display:block;margin:auto;height:24px'>Save</button>",
        )
        for y in (800, 856)
    )
    lines, _ = worse(tmp_path, site, browser, before, after)
    assert keys(lines) == {"Save"}


@pytest.mark.parametrize("wrapper", ["div", "footer", "implicit-label"])
def test_a_transparent_positioning_wrapper_keeps_its_button_cover(
    tmp_path: Path, site: str, browser: ModuleType, wrapper: str
) -> None:
    page = bar_page(
        856,
        style=".bar{background:none;box-shadow:0 -1px 8px #333}.bar button{width:100%;height:60px}",
    )
    control = f"<{wrapper} class=bar><div><button>Checkout</button><button hidden>Mobile</button></div></{wrapper}>"
    if wrapper == "implicit-label":
        control = "<footer class=bar><label style='display:block;background:#fff;width:100%;height:60px;text-align:center'><input type=checkbox>Checkout</label></footer>"
    page = page.replace("<nav class=bar><span>Menu</span></nav>", control)
    record = measure_page_text(tmp_path, site, browser, page)
    assert [item["at"] for item in found(record, "covered-text")] == ["Recent activity"]


def test_scrolling_can_clear_text_past_a_raised_bar_action(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        820,
        style=".bar button{position:absolute;top:-24px;height:84px;width:80px;background:#fff}",
    ).replace(
        "<span>Menu</span>",
        "<button aria-label=Menu><svg width=60 height=64></svg></button>",
    )
    record = measure_page_text(tmp_path, site, browser, page)
    assert found(record, "covered-text") == []


def test_scrolling_can_clear_text_past_the_bar_surface(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        820,
        style=".bar span{position:absolute;top:-24px;inset-inline:0;height:84px;background:#fff}",
    )
    record = measure_page_text(tmp_path, site, browser, page)
    assert found(record, "covered-text") == []


def test_a_sticky_bar_that_releases_too_early_still_covers_the_text(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(830, height=850, position="sticky").replace(
        "</nav>", "</nav><div style='height:700px'></div>"
    )
    record = measure_page_text(tmp_path, site, browser, page)
    assert [item["at"] for item in found(record, "covered-text")] == ["Recent activity"]


def test_a_translated_sibling_does_not_increase_sticky_bar_travel(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        782, height=850, position="sticky", style="main{translate:0 48px}"
    ).replace("</nav>", "</nav><div style='height:700px'></div>")
    record = measure_page_text(tmp_path, site, browser, page)
    assert [item["at"] for item in found(record, "covered-text")] == ["Recent activity"]


def test_an_independent_body_scroll_does_not_clear_viewport_positioned_text(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        856,
        position="sticky",
        style="html{overflow:hidden}body{height:900px;overflow:auto}p{position:absolute;top:856px;inset-inline:0}",
    )
    record = measure_page_text(tmp_path, site, browser, page)
    assert [item["at"] for item in found(record, "covered-text")] == ["Recent activity"]


@pytest.mark.parametrize(
    "control",
    [
        "<details><summary>Filters</summary></details>",
        "<div role=tab tabindex=0>Filters</div>",
        "<div role=switch tabindex=0 aria-checked=false>Filters</div>",
        "<div role=textbox contenteditable>Filters</div>",
        "<div role=menuitem tabindex=0>Filters</div>",
        "<div role=option tabindex=0>Filters</div>",
        "<div role=spinbutton tabindex=0>Filters</div>",
        "<label><input type=checkbox style='position:absolute;clip-path:inset(100%);width:1px;height:1px'>Filters</label>",
    ],
    ids=[
        "disclosure",
        "tab",
        "switch",
        "editable",
        "menu-item",
        "listbox-option",
        "spinbutton",
        "implicit-label",
    ],
)
def test_a_covered_control_still_counts_for_comparison(
    tmp_path: Path, site: str, browser: ModuleType, control: str
) -> None:
    before, after = (
        bar_page(y).replace("<p>Recent activity</p>", control) for y in (800, 856)
    )
    lines, _ = worse(tmp_path, site, browser, before, after)
    assert keys(lines) == {"Filters"}


def test_the_bar_can_clear_text_without_clearing_empty_padding(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(844, height=930, style="p{padding-bottom:16px}")
    record = measure_page_text(tmp_path, site, browser, page)
    assert found(record, "covered-text") == []


def test_the_bar_can_clear_an_inline_marker_without_clearing_empty_padding(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        844, height=930, style='p{padding-bottom:16px}p::after{content:" *"}'
    )
    record = measure_page_text(tmp_path, site, browser, page)
    assert found(record, "covered-text") == []


@pytest.mark.parametrize("overflow", ["hidden", "auto"])
def test_the_bar_can_clear_the_visible_lines_of_clipped_text(
    tmp_path: Path, site: str, browser: ModuleType, overflow: str
) -> None:
    page = bar_page(
        844, height=960, style=f"p{{height:48px;overflow:{overflow};line-height:24px}}"
    ).replace("Recent activity", "Recent<br>activity<br>older<br>activity")
    record = measure_page_text(tmp_path, site, browser, page)
    assert found(record, "covered-text") == []


def test_the_bar_can_clear_text_with_a_clipped_descendant(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        844,
        height=960,
        style="p span{display:block;height:24px;overflow:hidden;line-height:24px}",
    ).replace("Recent activity", "Recent <span>activity<br>older<br>activity</span>")
    record = measure_page_text(tmp_path, site, browser, page)
    assert found(record, "covered-text") == []


def test_the_bar_can_clear_text_inside_a_clipping_wrapper(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        844,
        height=970,
        style=".excerpt{height:60px;overflow:hidden}p{line-height:24px}",
    ).replace(
        "<p>Recent activity</p>",
        "<div class=excerpt><p>Recent<br>activity<br>older<br>activity</p></div>",
    )
    assert found(measure_page_text(tmp_path, site, browser, page), "covered-text") == []


def test_text_can_scroll_inside_its_own_box(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        800,
        style="html{overflow:hidden}.pane{height:100px;overflow:auto}.pane::after{content:'';display:block;height:320px}",
    ).replace(
        "<p>Recent activity</p>",
        "<div class=pane><div style='height:56px'></div>Recent activity</div>",
    )
    assert found(measure_page_text(tmp_path, site, browser, page), "covered-text") == []


def test_a_scrollport_must_be_able_to_clear_the_whole_line(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        800,
        style="html{overflow:hidden}.pane{height:100px;overflow:auto;line-height:18px}",
    ).replace(
        "<p>Recent activity</p>",
        "<div class=pane><div style='height:92px'></div>Recent activity<div style='height:50px'></div></div>",
    )
    assert found(measure_page_text(tmp_path, site, browser, page), "covered-text")


def test_a_clipped_scrollport_needs_room_above_the_bar(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        800,
        style="html{overflow:hidden}.clip{height:70px;margin-top:30px;overflow:hidden}.pane{height:100px;overflow:auto;margin-top:-30px}.pane::after{content:'';display:block;height:240px}",
    ).replace(
        "<p>Recent activity</p>",
        "<div class=clip><div class=pane><div style='height:56px'></div><span>Recent activity</span></div></div>",
    )
    assert found(measure_page_text(tmp_path, site, browser, page), "covered-text")


def test_propagated_body_overflow_keeps_the_last_line_covered(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        886, height=960, style="body{height:100vh;overflow-x:hidden}p{line-height:18px}"
    )
    assert found(measure_page_text(tmp_path, site, browser, page), "covered-text")


@pytest.mark.parametrize(
    "style",
    [
        'p{position:relative}p::after{content:"More";position:absolute;top:100%;left:0;height:30px}',
        '.bar::before{content:"";position:absolute;top:-24px;inset-inline:0;height:24px;background:#fff}',
        '.bar span{position:absolute;inset:0}.bar span::before{content:"";position:absolute;top:-24px;inset-inline:0;height:24px;background:#fff}',
        '.bar span::before{content:"";position:absolute;top:-24px;inset-inline:0;height:24px;background:#fff}',
        '.bar::before{content:"";position:absolute;top:0;translate:0 -100%;inset-inline:0;height:24px;background:#fff}',
        '.bar::before{content:"";position:absolute;top:0;transform:translateY(-100%);inset-inline:0;height:24px;background:#fff}',
    ],
    ids=[
        "positioned-note",
        "raised-bar-paint",
        "raised-child-paint",
        "paint-on-static-child",
        "translated-paint",
        "transformed-paint",
    ],
)
def test_generated_content_can_keep_text_covered(
    tmp_path: Path, site: str, browser: ModuleType, style: str
) -> None:
    record = measure_page_text(
        tmp_path, site, browser, bar_page(856, height=940, style=style)
    )
    assert [item["at"] for item in found(record, "covered-text")] == ["Recent activity"]


@pytest.mark.parametrize(
    "style",
    [
        'p{position:relative;overflow:hidden}p::after{content:"More";position:absolute;top:100%;left:0;height:30px}',
        'p{position:relative;overflow:hidden;padding-bottom:30px}p::after{content:"More";position:absolute;top:100%;left:0;height:30px}',
        '.bar{overflow:hidden}.bar::before{content:"";position:absolute;top:-24px;inset-inline:0;height:24px;background:#fff}',
        '.bar::before{content:"";position:absolute;top:-24px;inset-inline:0;height:24px;background:#fff;opacity:0}',
        '.bar{clip-path:inset(0)}.bar::before{content:"";position:absolute;top:-24px;inset-inline:0;height:24px;background:#fff}',
        'p{width:600px}.bar::before{content:"";position:absolute;top:-24px;inset-inline:0;width:120px;margin-inline:auto;height:24px;background:#fff}',
        'p{position:relative;overflow-x:clip}p::after{content:"More";position:absolute;top:100%;left:100%;width:80px;height:30px}',
        '.bar::before{content:"";position:absolute;top:-24px;inset-inline:0;height:24px;background:#fff;clip-path:inset(24px 0 0)}',
        '.bar::before{content:"";position:absolute;top:-24px;inset-inline:0;height:24px;background:#fff;clip-path:circle(0px at center)}',
        'p{position:relative}p::after{content:"More";position:absolute;top:100%;left:0;width:80px;height:30px;clip-path:inset(100% 0 0)}',
    ],
    ids=[
        "clipped-note",
        "padded-clipped-note",
        "clipped-paint",
        "invisible-paint",
        "ancestor-clip",
        "centred-paint",
        "clipped-generated-label",
        "own-painted-clip",
        "collapsed-painted-clip",
        "own-note-clip",
    ],
)
def test_generated_content_without_visible_extension_does_not_keep_a_cover(
    tmp_path: Path, site: str, browser: ModuleType, style: str
) -> None:
    record = measure_page_text(
        tmp_path, site, browser, bar_page(856, height=940, style=style)
    )
    assert found(record, "covered-text") == []


@pytest.mark.parametrize("paint", ["behind-label", "outside-bar", "click-through"])
def test_raised_bar_paint_keeps_a_real_cover(
    tmp_path: Path, site: str, browser: ModuleType, paint: str
) -> None:
    if paint == "outside-bar":
        page = bar_page(
            820,
            height=900,
            style='.bar::before{content:"";position:absolute;top:-24px;inset-inline:0;height:24px;background:#fff}',
        )
    else:
        events = "none" if paint == "click-through" else "auto"
        page = bar_page(
            856,
            height=940,
            style=f".paint{{position:absolute;top:-24px;inset-inline:0;height:84px;background:#fff;pointer-events:{events}}}.bar span{{position:relative}}",
        ).replace("<span>Menu", "<div class=paint></div><span>Menu")
    record = measure_page_text(tmp_path, site, browser, page)
    assert [item["at"] for item in found(record, "covered-text")] == ["Recent activity"]


@pytest.mark.parametrize(
    "style",
    [
        ".bar{overflow:hidden}",
        ".paint{opacity:0}",
        ".paint{background:none;border-inline:4px solid #222}",
        ".paint{clip-path:inset(24px 0 0)}",
        ".paint{top:0;clip-path:inset(-24px 0 0)}",
    ],
)
def test_hidden_raised_child_paint_does_not_prevent_clearance(
    tmp_path: Path, site: str, browser: ModuleType, style: str
) -> None:
    page = bar_page(
        856,
        height=940,
        style=".paint{position:absolute;top:-24px;inset-inline:0;height:84px;background:#fff}"
        + style,
    ).replace("<span>Menu", "<div class=paint></div><span>Menu")
    record = measure_page_text(tmp_path, site, browser, page)
    labels = {item["at"] for item in found(record, "covered-text")}
    assert "Recent activity" not in labels


def test_a_horizontally_clipped_strip_does_not_keep_centred_text_covered(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        856,
        height=940,
        style=".wrap{position:absolute;left:0;top:-24px;width:120px;height:84px;overflow:hidden}.strip{width:1280px;height:84px;background:#fff}",
    ).replace("<span>Menu", "<div class=wrap><div class=strip></div></div><span>Menu")
    assert found(measure_page_text(tmp_path, site, browser, page), "covered-text") == []


def test_static_wrapper_does_not_clip_paint_positioned_against_the_bar(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        856,
        height=940,
        style=".wrap{overflow:hidden}.strip{position:absolute;top:-24px;inset-inline:0;height:84px;background:#fff}",
    ).replace("<span>Menu", "<div class=wrap><div class=strip></div></div><span>Menu")
    findings = found(measure_page_text(tmp_path, site, browser, page), "covered-text")
    assert "Recent activity" in {item["at"] for item in findings}


def test_scrolling_can_clear_a_painted_strip_that_meets_the_footer(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        820,
        style=".bar span{position:absolute;bottom:100%;inset-inline:0;height:24px;background:#fff}",
    )
    assert found(measure_page_text(tmp_path, site, browser, page), "covered-text") == []


def test_translucent_raised_paint_can_scroll_clear(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        820,
        style=".bar span{position:absolute;bottom:100%;inset-inline:0;height:24px;background:rgba(0,0,0,.95)}",
    )
    assert found(measure_page_text(tmp_path, site, browser, page), "covered-text") == []


def test_a_transparent_bar_can_cover_text_with_click_through_paint(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        856,
        height=900,
        style=".bar{background:none}.paint{position:absolute;top:-24px;inset-inline:0;height:84px;background:#fff;pointer-events:none}",
    ).replace("<span>Menu", "<div class=paint></div><span>Menu")
    findings = found(measure_page_text(tmp_path, site, browser, page), "covered-text")
    assert "Recent activity" in {item["at"] for item in findings}


def test_scrolling_can_clear_a_bar_with_a_backdrop_and_one_control(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        856,
        style=".bar{background:none}.backdrop{position:absolute;inset:0;background:#fff}.bar button{position:relative;width:100%;height:60px}",
    ).replace(
        "<span>Menu</span>", "<div class=backdrop></div><button>Checkout</button>"
    )
    record = measure_page_text(tmp_path, site, browser, page)
    labels = {item["at"] for item in found(record, "covered-text")}
    assert "Recent activity" not in labels


def test_a_small_badge_does_not_turn_a_standalone_button_into_a_bar(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        856,
        style=".bar{background:none}.badge{position:absolute;top:0;left:0;background:#fff}.bar button{width:100%;height:60px}",
    ).replace(
        "<span>Menu</span>", "<div class=badge>Secure</div><button>Checkout</button>"
    )
    assert [
        item["at"]
        for item in found(
            measure_page_text(tmp_path, site, browser, page), "covered-text"
        )
    ] == ["Recent activity"]


def test_a_raised_tray_can_clear_text_beside_a_compact_footer(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        820,
        style="p{width:360px}.bar{width:240px;margin-inline:auto}.bar span{position:absolute;left:-400px;top:-24px;width:960px;height:84px;background:#fff}",
    )
    assert found(measure_page_text(tmp_path, site, browser, page), "covered-text") == []


def test_the_same_translucent_fill_can_extend_a_bar_cover(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        856,
        height=940,
        style='.bar{background:rgba(0,0,0,.95)}.bar span::before{content:"";position:absolute;top:-24px;inset-inline:0;height:24px;background:rgba(0,0,0,.95)}',
    )
    assert [
        item["at"]
        for item in found(
            measure_page_text(tmp_path, site, browser, page), "covered-text"
        )
    ] == ["Recent activity"]


@pytest.mark.parametrize(
    "layout", ["distributed", "padded", "calculated-gap", "space-around"]
)
def test_sticky_bar_travel_uses_the_flex_content_box(
    tmp_path: Path, site: str, browser: ModuleType, layout: str
) -> None:
    flex = "body{height:1200px;display:flex;flex-direction:column}main,.bar{flex:none}"
    paint = '.bar::before{content:"";position:absolute;top:-24px;inset-inline:0;height:24px;background:#fff}'
    if layout == "distributed":
        page = bar_page(
            856,
            height=880,
            position="sticky",
            style=flex + paint + "body{justify-content:space-between}",
        )
    elif layout == "padded":
        page = bar_page(
            852,
            height=850,
            position="sticky",
            style=flex
            + paint
            + "body{box-sizing:border-box;padding-bottom:200px;gap:4%}",
        )
    elif layout == "space-around":
        page = bar_page(
            760,
            height=760,
            position="sticky",
            style=flex + paint + "body{justify-content:space-around}",
        )
    else:
        page = bar_page(
            856,
            height=880,
            position="sticky",
            style=flex + paint + "body{row-gap:calc(4% + 8px)}",
        )
    names = {
        item["at"]
        for item in found(
            measure_page_text(tmp_path, site, browser, page), "covered-text"
        )
    }
    assert ("Recent activity" in names) == (layout == "padded")


def test_text_uses_only_the_lines_inside_horizontal_clipping(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        844,
        height=930,
        style=".excerpt{width:650px;overflow-x:clip}p{width:1000px;text-align:right;line-height:24px;white-space:pre-line}",
    ).replace(
        "<p>Recent activity</p>",
        "<div class=excerpt><p>" + "Recent activity " * 10 + "\nLater</p></div>",
    )
    assert found(measure_page_text(tmp_path, site, browser, page), "covered-text") == []


def test_the_bar_can_clear_text_without_clearing_its_empty_decoration(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(844, height=930, style="p span{display:block;height:24px}").replace(
        "Recent activity</p>", "Recent activity<span></span></p>"
    )
    record = measure_page_text(tmp_path, site, browser, page)
    assert found(record, "covered-text") == []


def test_a_focusable_text_scroller_with_delegated_clicks_can_clear_its_text(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        800,
        style="html{overflow:hidden}.pane{height:100px;overflow:auto}.pane::after{content:'';display:block;height:320px}",
    ).replace(
        "<p>Recent activity</p>",
        "<div class=pane tabindex=0 onclick='void 0'><div style='height:56px'></div>Recent activity</div>",
    )
    assert found(measure_page_text(tmp_path, site, browser, page), "covered-text") == []


def test_a_hidden_sibling_does_not_limit_sticky_bar_travel(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(856, position="sticky").replace(
        "</main>", "</main><nav hidden>Desktop menu</nav>"
    )
    record = measure_page_text(tmp_path, site, browser, page)
    assert found(record, "covered-text") == []


def test_rendered_text_in_a_boxless_wrapper_stays_covered(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(840, height=930).replace(
        "Recent activity", "Recent<br><span style='display:contents'>activity</span>"
    )
    record = measure_page_text(tmp_path, site, browser, page)
    assert len(found(record, "covered-text")) == 1


def test_visible_generated_text_in_the_last_band_stays_covered(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        844, height=930, style='p::after{content:"More activity";display:block}'
    )
    record = measure_page_text(tmp_path, site, browser, page)
    assert [item["at"] for item in found(record, "covered-text")] == ["Recent activity"]
