"""A link styled as a button is measured as a button: its tap floor, its button group and its size beside its sibling buttons."""

import json
from collections import Counter
from pathlib import Path
from types import ModuleType

import pytest
from ui_capture import WIDTHS, capture

LINK = "display:inline-flex;align-items:center;padding:0 12px;text-decoration:none;box-sizing:border-box"
FILLED_LINK = (
    f"{LINK};height:28px;font-size:12px;border-radius:8px;color:#fff;background:#2d6a4f"
)
OUTLINED = "min-width:44px;height:44px;font-size:14px;border-radius:12px;background:transparent;border:1px solid #333;color:#111"
FILLED_BUTTON = f"{OUTLINED};color:#fff;background:#1d4ed8"


def link(label: str = "Primary CTA", style: str = FILLED_LINK) -> str:
    return f"<a href='/next' style='{style}'>{label}</a>"


def button(label: str, style: str = OUTLINED) -> str:
    return f"<button style='{style}'>{label}</button>"


def bar(*controls: str) -> str:
    return f"<div style='display:flex;gap:8px;align-items:center'>{''.join(controls)}</div>"


def visit(
    tmp_path: Path, site: str, browser: ModuleType, body: str, style: str = ""
) -> dict[int, Counter[str]]:
    (tmp_path / "pages/page.html").write_text(
        "<!doctype html><html lang=en><title>Page</title>"
        f"<style>body{{margin:0;font:16px sans-serif}}{style}</style><body>{body}</body>"
    )
    return capture(browser, tmp_path, site, "page")


def counts(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    body: str,
    rule: str,
    style: str = "",
) -> list[int]:
    found = visit(tmp_path, site, browser, body, style)
    return [found[width][rule] for width in WIDTHS]


def record_text(tmp_path: Path, width: int) -> str:
    return (tmp_path / f".hard-eng/browser/page-{width}.json").read_text()


INLINE = "<a href='/help' style='display:inline;padding:6px 12px;font-size:12px;color:#fff;background:#2d6a4f;text-decoration:none'>"
CHIPPED = f"{LINK};height:44px;min-width:44px;border:1px solid #333;color:#111"
PILLS = bar(
    link("Tag", f"{FILLED_LINK};height:44px;min-width:44px"),
    link("Tag", f"{FILLED_LINK};height:30px;min-width:44px;border-radius:15px"),
    link("Other", f"{FILLED_LINK};height:44px;min-width:44px;background:#1d4ed8"),
)
ACTION_BAR = bar(link(), button("Secondary action"), button("Other action"))
DESKTOP = {
    "filled-link-in-an-action-bar": (ACTION_BAR, 1),
    "bordered-link": (
        bar(
            link(
                style=f"{LINK};height:28px;font-size:12px;border:1px solid #333;color:#111"
            )
        ),
        1,
    ),
    "plain-text-link": (
        bar(link("Read more", f"{LINK};height:28px;font-size:12px;color:#1d4ed8")),
        0,
    ),
    "filled-link-at-the-floor": (
        bar(link(style=f"{FILLED_LINK};height:44px;min-width:44px")),
        0,
    ),
    "gradient-link": (
        bar(
            link(
                style=f"{LINK};height:28px;font-size:12px;color:#fff;background:linear-gradient(#2d6a4f,#1b4332)"
            )
        ),
        1,
    ),
    "transparent-border-link": (
        bar(
            link(
                "Docs",
                f"{LINK};height:28px;font-size:12px;border:1px solid transparent;color:#1d4ed8",
            )
        ),
        0,
    ),
    "styled-link-alone-on-a-line-after-a-break": (
        f"<p style='margin:0'>Need help?<br>{INLINE}Contact support</a></p>",
        1,
    ),
    "styled-link-alone-on-its-line-before-a-block": (
        (
            f"<div style='margin:0'>Need help?<br>{INLINE}Contact support</a>"
            "<div>Office hours 9 to 5</div></div>"
        ),
        1,
    ),
    "styled-link-before-an-inline-span-on-its-line": (
        (
            f"<div style='margin:0'>Need help?<br>{INLINE}Contact support</a>"
            "<span> any time</span></div>"
        ),
        0,
    ),
    "styled-link-in-a-page-bar": (
        f"<header style='padding:8px 16px'>{link()}</header>",
        0,
    ),
    "styled-link-in-a-toolbar": (f"<div role=toolbar>{link()}</div>", 1),
    "styled-link-in-a-sticky-footer": (
        f"<footer style='position:sticky;bottom:0;padding:8px 16px'>{link()}</footer>",
        1,
    ),
    "styled-link-on-a-sentence-line": (
        f"<p style='margin:0'>Need help? {INLINE}Contact support</a> any time.</p>",
        0,
    ),
}


@pytest.mark.parametrize(("body", "count"), DESKTOP.values(), ids=DESKTOP)
def test_a_button_styled_link_keeps_the_button_tap_floor_on_a_desktop_width(
    tmp_path: Path, site: str, browser: ModuleType, body: str, count: int
) -> None:
    assert counts(tmp_path, site, browser, body, "tap-size")[-1] == count


GROUPS = {
    "filled-link-beside-a-filled-button": (
        bar(
            link(style=f"{FILLED_LINK};height:44px;min-width:44px"),
            button("Save", FILLED_BUTTON),
        ),
        "competing-buttons",
        1,
    ),
    "filled-link-beside-a-filled-button-in-a-sticky-footer": (
        "<footer style='position:sticky;bottom:0'>"
        + bar(
            link(style=f"{FILLED_LINK};height:44px;min-width:44px"),
            button("Save", FILLED_BUTTON),
        )
        + "</footer>",
        "competing-buttons",
        1,
    ),
    "filled-link-beside-an-outlined-button": (
        bar(link(style=f"{FILLED_LINK};height:44px;min-width:44px"), button("Save")),
        "competing-buttons",
        0,
    ),
    "plain-link-beside-a-filled-button": (
        bar(
            link("Read more", f"{LINK};height:44px;color:#1d4ed8"),
            button("Save", FILLED_BUTTON),
        ),
        "competing-buttons",
        0,
    ),
    "two-bordered-links-with-one-label-beside-a-button": (
        bar(
            link("Open", CHIPPED),
            link("Open", CHIPPED),
            button("Save"),
        ),
        "duplicate-buttons",
        1,
    ),
    "two-bordered-links-with-two-labels-beside-a-button": (
        bar(
            link("Open", CHIPPED),
            link("Edit", CHIPPED),
            button("Save"),
        ),
        "duplicate-buttons",
        0,
    ),
    "pill-links-with-no-button-compete": (PILLS, "competing-buttons", 0),
    "pill-links-with-no-button-repeat-a-label": (PILLS, "duplicate-buttons", 0),
    "two-plain-links-with-one-label": (
        bar(
            link("Open", f"{LINK};height:44px;color:#1d4ed8"),
            link("Open", f"{LINK};height:44px;color:#1d4ed8"),
        ),
        "duplicate-buttons",
        0,
    ),
}


@pytest.mark.parametrize(("body", "rule", "count"), GROUPS.values(), ids=GROUPS)
def test_a_button_styled_link_joins_the_button_group_rules(
    tmp_path: Path, site: str, browser: ModuleType, body: str, rule: str, count: int
) -> None:
    assert counts(tmp_path, site, browser, body, rule) == [count] * len(WIDTHS)


SAME = (
    "height:44px;min-width:44px;font-size:14px;border-radius:12px;box-sizing:border-box"
)
PAINTED = "color:#fff;background:#2d6a4f"
BORDERED = "border:1px solid #333;color:#111;background:transparent"
HIDDEN = "position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0 0 0 0);white-space:nowrap"
SIBLINGS = {
    "link-shorter-and-smaller-with-another-radius": (
        ACTION_BAR,
        1,
    ),
    "same-size-font-and-radius": (
        bar(
            link(style=f"{LINK};{SAME};{PAINTED}"),
            button("Secondary action"),
            button("Other action"),
        ),
        0,
    ),
    "radius-only": (
        bar(
            link(style=f"{LINK};{SAME};border-radius:8px;{PAINTED}"),
            button("Secondary action"),
        ),
        1,
    ),
    "font-only": (
        bar(
            link(style=f"{LINK};{SAME};font-size:12px;{PAINTED}"),
            button("Secondary action"),
        ),
        1,
    ),
    "height-only": (
        bar(
            link(style=f"{LINK};{SAME};height:52px;{PAINTED}"),
            button("Secondary action"),
        ),
        1,
    ),
    "height-within-four-pixels": (
        bar(
            link(style=f"{LINK};{SAME};height:46px;{PAINTED}"),
            button("Secondary action"),
        ),
        0,
    ),
    "same-radius-on-two-heights-within-the-limit": (
        bar(
            link(style=f"{LINK};{SAME};height:46px;border-radius:22px;{BORDERED}"),
            button("Secondary action", f"{OUTLINED};border-radius:22px"),
        ),
        0,
    ),
    "two-square-corners-beside-a-rounded-button": (
        bar(
            link(style=f"{LINK};{SAME};border-radius:12px 12px 0 0;{BORDERED}"),
            button("Secondary action"),
        ),
        1,
    ),
    "icon-only-link-is-left-out": (
        bar(
            link(
                "",
                f"{LINK};height:44px;width:44px;font-size:14px;border-radius:50%;{BORDERED}",
            ),
            button("Secondary action"),
        ),
        0,
    ),
    "icon-font-link-is-left-out": (
        bar(
            "<a href='/next' class=icon style='"
            f"{LINK};height:44px;width:44px;font-size:14px;border-radius:50%;{BORDERED}'></a>",
            button("Secondary action"),
        ),
        0,
    ),
    "round-link-with-a-screen-reader-label-is-icon-only": (
        bar(
            link(
                f"<span style='{HIDDEN}'>Settings</span>",
                f"{LINK};height:44px;width:44px;font-size:14px;border-radius:50%;{BORDERED}",
            ),
            button("Secondary action"),
        ),
        0,
    ),
    "round-link-with-an-aria-hidden-label-is-icon-only": (
        bar(
            link(
                "<span aria-hidden=true>Settings</span>",
                f"{LINK};height:44px;width:44px;font-size:14px;border-radius:50%;{BORDERED}",
            ),
            button("Secondary action"),
        ),
        0,
    ),
    "round-link-with-an-indented-out-label-is-icon-only": (
        bar(
            link(
                "Settings",
                f"{LINK};height:44px;width:44px;font-size:14px;border-radius:50%;"
                f"text-indent:-9999px;overflow:hidden;{BORDERED}",
            ),
            button("Secondary action"),
        ),
        0,
    ),
    "round-link-with-a-visible-label-is-compared": (
        bar(
            link(
                "Settings",
                f"{LINK};height:44px;min-width:44px;font-size:14px;border-radius:50%;{BORDERED}",
            ),
            button("Secondary action"),
        ),
        1,
    ),
    "plain-text-link-is-left-out": (
        bar(
            link("Read more", f"{LINK};height:28px;font-size:12px;color:#1d4ed8"),
            button("Secondary action"),
        ),
        0,
    ),
    "pill-links-with-no-button": (PILLS, 0),
    "native-buttons-only": (
        bar(
            button("First", f"{OUTLINED};height:44px"),
            button("Second", f"{OUTLINED};height:60px"),
        ),
        0,
    ),
}


@pytest.mark.parametrize(("body", "count"), SIBLINGS.values(), ids=SIBLINGS)
def test_the_buttons_of_one_group_share_a_height_radius_and_text_size(
    tmp_path: Path, site: str, browser: ModuleType, body: str, count: int
) -> None:
    found = visit(tmp_path, site, browser, body, ".icon::before{content:'+'}")
    assert [found[width]["unequal-buttons"] for width in WIDTHS] == [count] * len(
        WIDTHS
    )


def test_the_finding_names_what_differs_in_the_issue_action_bar(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    visit(tmp_path, site, browser, ACTION_BAR)
    for width in WIDTHS:
        findings = json.loads(record_text(tmp_path, width))["findings"]
        unequal = [item for item in findings if item["rule"] == "unequal-buttons"]
        assert [item["differs"] for item in unequal] == [
            ["height", "font size", "radius"]
        ]


def test_a_styled_link_does_not_join_the_accent_and_edge_rules(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    accents = (
        "<div><p style='color:#b00;margin:0'>a</p><p style='color:#060;margin:0'>b</p>"
        + bar(button("Save"), link(style=f"{FILLED_LINK};height:44px;background:#00b"))
        + "</div>"
    )
    edge = (
        "<div style='padding:16px'><h2 style='margin:0;font-size:20px'>Plan</h2>"
        "<div style='display:flex;justify-content:flex-end'>"
        + link(style=f"{FILLED_LINK};height:44px;min-width:44px")
        + "</div></div>"
    )
    assert counts(tmp_path, site, browser, accents, "accent-colours") == [0, 0, 0]
    assert counts(tmp_path, site, browser, edge, "shared-edge") == [0, 0, 0]
