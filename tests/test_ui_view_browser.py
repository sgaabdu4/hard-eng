"""Base and head captures of one screen in the real browser: an element that the base shows whole or uncovered and the head cuts or covers fails, and nothing else does."""

from pathlib import Path
from types import ModuleType
from typing import cast

import pytest
from measure_pages import found, measure_html, measure_page_text, repro_page
from view_pages import (
    BAR_LAYOUT_CASES,
    GENERATED_CLEAR_CASES,
    GENERATED_COVER_CASES,
    PERMANENT_PAINT_PAGES,
    RAISED_PAINT,
    RAISED_PAINT_CASES,
    STICKY_NOTICES,
    STICKY_TRAVEL_CASES,
    bar_page,
    chat,
    clipped_footer_host_page,
    generated_clear_page,
    inset_toolbar_under_footer,
    line_clearance_page,
    raised_paint_page,
)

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
    assert view is not None and view.items[("Recent activity", 0)][2] == "Menu"
    assert not view.versioned_covers


@pytest.mark.parametrize("long", [False, True])
def test_each_line_can_clear_the_paint_in_its_column(
    tmp_path: Path, site: str, browser: ModuleType, long: bool
) -> None:
    page = line_clearance_page(long)
    assert found(measure_page_text(tmp_path, site, browser, page), "covered-text") == []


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
    ("layout", "case"), BAR_LAYOUT_CASES.items(), ids=list(BAR_LAYOUT_CASES)
)
def test_scrolling_can_clear_text_beneath_the_bar_in_other_layouts(
    tmp_path: Path, site: str, browser: ModuleType, layout: str, case: tuple[str, str]
) -> None:
    position, style = case
    page = bar_page(856, position=position, style=style)
    if ".layout" in style:
        page = page.replace("<main>", "<div class=layout><main>").replace(
            "</main>", "</main></div>"
        )
    if ".footer-layout" in style:
        page = page.replace("<nav", "<div class=footer-layout><nav").replace(
            "</nav>", "</nav></div>"
        )
    if layout == "footer-first-in-dom":
        page = page.replace("<main>", "<nav class=bar><span>Menu</span></nav><main>", 1)
        page = page.replace("</main><nav class=bar><span>Menu</span></nav>", "</main>")
    if layout == "delegated-click":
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
    "kind",
    ["last-line", "snapped", "reverse", "scaled", "dialog", *PERMANENT_PAINT_PAGES],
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
    elif kind in PERMANENT_PAINT_PAGES:
        page = PERMANENT_PAINT_PAGES[kind]
    else:
        page = bar_page(856).replace(
            "<span>Menu</span>", "<div role=dialog>Filters</div>"
        )
    record = measure_page_text(tmp_path, site, browser, page)
    assert len(found(record, "covered-text")) == 1
    if kind in ("grid-paint-only", "sticky-with-suggestions-scrolling-in-the-pane"):
        assert found(record, "covered-text")[0]["at"] == "Recent activity"
        from ui_regress import view_of

        view = view_of(record)
        assert view and view.items[("Recent activity", 0)][2]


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


@pytest.mark.parametrize(
    "wrapper", ["div", "footer", "implicit-label", "explicit-label", "checkout-link"]
)
def test_a_transparent_positioning_wrapper_keeps_its_button_cover(
    tmp_path: Path, site: str, browser: ModuleType, wrapper: str
) -> None:
    from ui_regress import view_of

    page = bar_page(
        856,
        style="p{text-align:center}.bar{background:none;box-shadow:0 -1px 8px #333}.bar button{width:100%;height:60px}",
    )
    control = f"<{wrapper} class=bar><div><button>Checkout</button><button hidden>Mobile</button></div></{wrapper}>"
    if wrapper == "implicit-label":
        control = "<footer class=bar><label style='display:block;background:#fff;width:100%;height:60px;text-align:center'><input type=checkbox>Checkout</label></footer>"
    if wrapper == "explicit-label":
        control = "<footer class=bar><input id=checkout type=checkbox style='position:absolute;left:10px'><label for=checkout style='display:block;background:#fff;width:100%;height:60px;text-align:center'>Checkout</label></footer>"
    if wrapper == "checkout-link":
        control = "<a href='/checkout'><span class=bar style='background:#fff'>Checkout</span></a>"
    page = page.replace("<nav class=bar><span>Menu</span></nav>", control)
    record = measure_page_text(tmp_path, site, browser, page)
    assert [item["at"] for item in found(record, "covered-text")] == ["Recent activity"]
    facts = view_of(record)
    assert facts and ("Recent activity", 0) in facts.versioned_covers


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
    page = bar_page(835, height=850, position="sticky").replace(
        "</nav>", "</nav><div style='height:700px'></div>"
    )
    record = measure_page_text(tmp_path, site, browser, page)
    assert [item["at"] for item in found(record, "covered-text")] == ["Recent activity"]


def test_a_translated_sibling_does_not_increase_sticky_bar_travel(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        787, height=850, position="sticky", style="main{translate:0 48px}"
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
        '<div role="switch checkbox" tabindex=0 aria-checked=false>Filters</div>',
        "<div role=textbox contenteditable>Filters</div>",
        "<div role=menuitem tabindex=0>Filters</div>",
        "<div role=option tabindex=0>Filters</div>",
        "<div role=spinbutton tabindex=0>Filters</div>",
        "<label><input type=checkbox style='position:absolute;clip-path:inset(100%);width:1px;height:1px'>Filters</label>",
        "<a href=/x>Filters</a>",
        "<button><span>Filters</span></button>",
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
        "link",
        "nested-button-label",
    ],
)
def test_a_covered_control_still_counts_for_comparison(
    tmp_path: Path, site: str, browser: ModuleType, control: str
) -> None:
    before, after = (
        bar_page(y).replace("<p>Recent activity</p>", control) for y in (800, 856)
    )
    from ui_regress import view_of

    lines, head = worse(tmp_path, site, browser, before, after)
    nested = {"Filters (1 of 2)", "Filters (2 of 2)"}
    assert keys(lines) == (nested if "<span>" in control else {"Filters"})
    facts = view_of(head)
    assert facts is not None and facts.versioned_covers == set()
    for height, count in ((2000, 0), (900, 1)):
        page = bar_page(856, height=height).replace("<p>Recent activity</p>", control)
        record = measure_page_text(tmp_path, site, browser, page, name=f"h{height}")
        assert len(found(record, "covered-text")) == count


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


def test_a_scrollport_own_clip_limits_clearance(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        800,
        style="html{overflow:hidden}.pane{height:100px;overflow:auto;clip-path:inset(30px 0 0)}.pane::after{content:'';display:block;height:240px}",
    ).replace(
        "<p>Recent activity</p>",
        "<div class=pane><div style='height:56px'></div>Recent activity</div>",
    )
    assert found(measure_page_text(tmp_path, site, browser, page), "covered-text")


def test_propagated_body_overflow_keeps_the_last_line_covered(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        886, height=960, style="body{height:100vh;overflow-x:hidden}p{line-height:18px}"
    )
    assert found(measure_page_text(tmp_path, site, browser, page), "covered-text")


def test_an_inverted_scrollport_does_not_clear_a_cover_in_the_wrong_direction(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        800,
        style="html{overflow:hidden}.pane{height:100px;overflow:auto;transform:scaleY(-1)}.pane p{transform:scaleY(-1)}.pane::after{content:'';display:block;height:240px}",
    ).replace("<p>Recent activity</p>", "<div class=pane><p>Recent activity</p></div>")
    assert found(measure_page_text(tmp_path, site, browser, page), "covered-text")


def test_scrolling_can_clear_the_visible_edge_of_a_clipped_footer(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(872, height=940, style=".bar{clip-path:inset(24px 0 0)}")
    assert found(measure_page_text(tmp_path, site, browser, page), "covered-text") == []


@pytest.mark.parametrize(
    "style", GENERATED_COVER_CASES.values(), ids=list(GENERATED_COVER_CASES)
)
def test_generated_content_can_keep_text_covered(
    tmp_path: Path, site: str, browser: ModuleType, style: str
) -> None:
    page = bar_page(856, height=940, style=style).replace(
        "activity</p>", "activity<span></span></p>"
    )
    record = measure_page_text(tmp_path, site, browser, page)
    assert [item["at"] for item in found(record, "covered-text")] == ["Recent activity"]


@pytest.mark.parametrize(
    "style", GENERATED_CLEAR_CASES.values(), ids=list(GENERATED_CLEAR_CASES)
)
def test_generated_content_without_visible_extension_does_not_keep_a_cover(
    tmp_path: Path, site: str, browser: ModuleType, style: str
) -> None:
    from ui_regress import view_of

    page = generated_clear_page(style)
    record = measure_page_text(tmp_path, site, browser, page)
    assert found(record, "covered-text") == []
    view = view_of(record)
    assert view and view.items[("Recent activity", 0)][2] == ""


@pytest.mark.parametrize("surface", ["raised", "bar"])
def test_a_host_can_clip_footer_paint(
    tmp_path: Path, site: str, browser: ModuleType, surface: str
) -> None:
    page = clipped_footer_host_page(surface)
    at_end = measure_page_text(
        tmp_path,
        site,
        browser,
        page,
        name="at-end",
        steps=(("eval", "window.scrollTo(0, document.body.scrollHeight)"),),
    )
    assert found(at_end, "covered-text")
    assert found(measure_page_text(tmp_path, site, browser, page), "covered-text")


@pytest.mark.parametrize(
    ("paint", "covered"), RAISED_PAINT_CASES.items(), ids=RAISED_PAINT_CASES
)
def test_raised_bar_paint_keeps_a_cover_when_it_crosses_the_text_column(
    tmp_path: Path, site: str, browser: ModuleType, paint: str, covered: bool
) -> None:
    record = measure_page_text(tmp_path, site, browser, raised_paint_page(paint))
    expected = ["Recent activity"] if covered else []
    assert [item["at"] for item in found(record, "covered-text")] == expected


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
        style="p{text-align:center}.paint{position:absolute;top:-24px;inset-inline:0;height:84px;background:#fff}"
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
        style="p{text-align:center}.wrap{position:absolute;left:0;top:-24px;width:120px;height:84px;overflow:hidden}.strip{width:1280px;height:84px;background:#fff}",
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


@pytest.mark.parametrize("control", ["button", "label", "spinner", "tint"])
def test_a_small_badge_does_not_turn_a_standalone_control_into_a_bar(
    tmp_path: Path, site: str, browser: ModuleType, control: str
) -> None:
    action = (
        '<label for="file">Upload</label>'
        if control == "label"
        else "<button>Checkout</button>"
    )
    badge = (
        '<div class="badge spinner"></div>'
        if control == "spinner"
        else "<div class=badge>Secure</div>"
    )
    page = bar_page(
        856,
        rows='<form><input id="file" type="file" hidden></form>'
        if control == "label"
        else "",
        style=".bar{background:none}.badge{position:absolute;top:0;left:0;background:#fff}.bar :is(button,label){width:100%;height:60px;background:#fff}.badge.spinner{inset:50% auto auto 50%;translate:-50% -50%;width:24px;height:24px;background:#333}"
        + (".bar{background:rgba(0,0,0,.05)}" if control == "tint" else ""),
    ).replace("<span>Menu</span>", badge + action)
    assert "Recent activity" in {
        item["at"]
        for item in found(
            measure_page_text(tmp_path, site, browser, page), "covered-text"
        )
    }


def test_a_legacy_mock_still_shows_the_cover_of_an_inset_toolbar(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    from ui_regress import view_of, worse_lines

    before = measure_page_text(tmp_path, site, browser, bar_page(800), name="base")
    after = measure_page_text(tmp_path, site, browser, inset_toolbar_under_footer())
    facts = view_of(after)
    assert facts and facts.items[("Recent activity", 0)][2] == "Menu"
    measured = cast(dict[str, dict[str, object]], after["measured"])
    view = {key: value for key, value in measured["view"].items() if key != "coverRule"}
    mock = {**after, "measured": {"view": view}}
    assert "Recent activity" not in keys(worse_lines(before, after, mock))


@pytest.mark.parametrize("height", [84, 24])
def test_a_raised_tray_can_clear_text_beside_a_compact_footer(
    tmp_path: Path, site: str, browser: ModuleType, height: int
) -> None:
    page = bar_page(
        820,
        style=f"p{{width:360px}}.bar{{width:240px;margin-inline:auto}}.bar span{{position:absolute;left:-500px;top:-24px;width:960px;height:{height}px;background:#fff}}",
    )
    assert found(measure_page_text(tmp_path, site, browser, page), "covered-text") == []


def test_a_detached_toast_keeps_its_cover_next_to_a_footer(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        856,
        style="p{width:400px}.bar{width:240px;margin-inline:auto}.bar span{position:absolute;left:-360px;top:0;width:100px;height:60px;background:#fff}",
    )
    assert [
        item["at"]
        for item in found(
            measure_page_text(tmp_path, site, browser, page), "covered-text"
        )
    ] == ["Recent activity"]


def test_half_clipped_raised_paint_can_keep_text_covered(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page = bar_page(
        856,
        height=940,
        style=".paint{position:absolute;top:-64px;inset-inline:0;height:80px;background:#fff;clip-path:inset(50% 0 0)}",
    ).replace("<span>Menu", "<div class=paint></div><span>Menu")
    assert [
        item["at"]
        for item in found(
            measure_page_text(tmp_path, site, browser, page), "covered-text"
        )
    ] == ["Recent activity"]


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


@pytest.mark.parametrize("layout", STICKY_TRAVEL_CASES)
def test_sticky_bar_travel_uses_the_flex_content_box(
    tmp_path: Path, site: str, browser: ModuleType, layout: str
) -> None:
    row, height, style = STICKY_TRAVEL_CASES[layout]
    page = bar_page(row, height=height, position="sticky", style=RAISED_PAINT + style)
    if layout in STICKY_NOTICES:
        page = page.replace(*STICKY_NOTICES[layout])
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
