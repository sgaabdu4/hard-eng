"""HE-UI what a page shows while its data requests are held: a busy region that paints nothing, a fixed control that comes late and a heading whose words change."""

import json
from pathlib import Path
from types import ModuleType

import pytest
from test_ui_loading_browser import BONES, HEADER, write_site
from ui_capture import capture

RULES = ("empty-busy", "late-control", "changed-heading")
READY = (
    "const rows = document.getElementById('rows');"
    " const show = (text) => { rows.removeAttribute('aria-busy'); rows.innerHTML = `<p>${text}</p>`; };"
    " fetch('/rows.json').then((reply) => reply.json()).then((data) => {"
    " show(data.join(', ') || 'No plots yet'); }, () => show('Plots could not load'));"
)
EMPTY = "<section id=rows aria-busy=true style='min-height:100svh'></section>"


def main(body: str) -> str:
    return f"{HEADER}<main><h1>Plots</h1>{body}</main>"


def shapes(
    tmp_path: Path, site: str, browser: ModuleType, body: str, script: str
) -> dict[int, list[tuple[object, object]]]:
    """The findings of the three rules in one capture, as rule and element at each width."""
    write_site(tmp_path, main(body), script)
    capture(browser, tmp_path, site, "plots")
    folder = tmp_path / ".hard-eng/browser"
    return {
        width: sorted(
            (item["rule"], item["at"])
            for item in json.loads((folder / f"plots-{width}.json").read_text())[
                "findings"
            ]
            if item["rule"] in RULES
        )
        for width in browser.WIDTHS
    }


@pytest.mark.parametrize(
    ("body", "script", "expected"),
    [
        (EMPTY, READY, ["section 1"]),
        (
            EMPTY.replace(
                "></section>",
                "><p style='position:absolute;width:1px;height:1px;overflow:hidden;"
                "clip-path:inset(50%)'>Plots are on the way</p>"
                "<p style='color:transparent'>Plots</p></section>",
            ),
            READY,
            ["section 1"],
        ),
        (EMPTY.replace("></section>", f">{BONES}</section>"), READY, []),
        ("<div id=rows class=bone aria-busy=true></div>", READY, []),
        (
            "<style>.ring{width:24px;height:24px;border:2px solid #555;border-radius:50%}"
            ".sheen{position:relative;height:40px}"
            ".sheen::after{content:'';position:absolute;inset:0;background:#ddd}</style>"
            "<div id=rows aria-busy=true><div class=ring></div></div>"
            "<div aria-busy=true class=sheen></div>"
            "<div aria-busy=true><svg width=24 height=24><circle cx=12 cy=12 r=9 /></svg></div>"
            "<div aria-busy=true>Plots are on the way</div>"
            "<div aria-busy=true></div>",
            READY,
            [],
        ),
        (EMPTY, "", []),
        (f"<div style='height:1200px'></div>{EMPTY}", READY, []),
    ],
    ids=[
        "nothing-inside",
        "only-text-that-no-one-sees",
        "painted-skeleton-inside",
        "is-the-skeleton",
        "ring-sheen-drawing-words-and-no-height",
        "no-data-request",
        "below-the-first-screen",
    ],
)
def test_a_busy_region_that_paints_nothing_is_a_finding(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    body: str,
    script: str,
    expected: list[str],
) -> None:
    assert shapes(tmp_path, site, browser, body, script) == {
        width: [("empty-busy", at) for at in expected] for width in browser.WIDTHS
    }
