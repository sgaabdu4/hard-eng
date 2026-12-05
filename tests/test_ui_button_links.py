"""A link styled as a button is measured as a button: its tap floor, its button group and its size beside its sibling buttons."""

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


def counts(
    tmp_path: Path, site: str, browser: ModuleType, body: str, rule: str
) -> list[int]:
    (tmp_path / "pages/page.html").write_text(
        "<!doctype html><html lang=en><title>Page</title>"
        f"<style>body{{margin:0;font:16px sans-serif}}</style><body>{body}</body>"
    )
    found = capture(browser, tmp_path, site, "page")
    return [found[width][rule] for width in WIDTHS]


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
    "two-bordered-links-with-one-label": (
        bar(
            link(
                "Open",
                f"{LINK};height:44px;min-width:44px;border:1px solid #333;color:#111",
            ),
            link(
                "Open",
                f"{LINK};height:44px;min-width:44px;border:1px solid #333;color:#111",
            ),
        ),
        "duplicate-buttons",
        1,
    ),
    "two-bordered-links-with-two-labels": (
        bar(
            link(
                "Open",
                f"{LINK};height:44px;min-width:44px;border:1px solid #333;color:#111",
            ),
            link(
                "Edit",
                f"{LINK};height:44px;min-width:44px;border:1px solid #333;color:#111",
            ),
        ),
        "duplicate-buttons",
        0,
    ),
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
SIBLINGS = {
    "link-shorter-and-smaller-with-another-radius": (ACTION_BAR, 1),
    "same-size-font-and-radius": (
        bar(
            link(style=f"{LINK};{SAME};color:#fff;background:#2d6a4f"),
            button("Secondary action"),
            button("Other action"),
        ),
        0,
    ),
    "radius-only": (
        bar(
            link(
                style=f"{LINK};{SAME};border-radius:8px;color:#fff;background:#2d6a4f"
            ),
            button("Secondary action"),
        ),
        1,
    ),
    "font-only": (
        bar(
            link(style=f"{LINK};{SAME};font-size:12px;color:#fff;background:#2d6a4f"),
            button("Secondary action"),
        ),
        1,
    ),
    "height-within-four-pixels": (
        bar(
            link(style=f"{LINK};{SAME};height:46px;color:#fff;background:#2d6a4f"),
            button("Secondary action"),
        ),
        0,
    ),
    "icon-only-link-is-left-out": (
        bar(
            link(
                "",
                f"{LINK};height:44px;width:44px;font-size:14px;border-radius:50%;color:#111;border:1px solid #333",
            ),
            button("Secondary action"),
        ),
        0,
    ),
    "plain-text-link-is-left-out": (
        bar(
            link("Read more", f"{LINK};height:28px;font-size:12px;color:#1d4ed8"),
            button("Secondary action"),
        ),
        0,
    ),
}


@pytest.mark.parametrize(("body", "count"), SIBLINGS.values(), ids=SIBLINGS)
def test_sibling_action_buttons_share_a_size_font_and_radius(
    tmp_path: Path, site: str, browser: ModuleType, body: str, count: int
) -> None:
    assert counts(tmp_path, site, browser, body, "unequal-buttons") == [count] * len(
        WIDTHS
    )
