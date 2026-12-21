"""HE-UI widths in a capture: the page is also measured at the ends of the screen range, with no picture."""

import json
from pathlib import Path
from types import ModuleType

import pytest
from test_browser import session
from test_ui_loading_browser import HEADER, capture_findings, write_site
from ui_regress import compare_findings

WORDS = "Seeds and soil for the plot by the south wall. " * 12
WIDE_BOX = "<div style='width:360px;max-width:none;height:40px;margin:0 -24px;background:#555'></div>"
LONG = f"<p style='width:40vw'>{WORDS}</p>"
SMALL_BUTTON = (
    "<style>@media(max-width:340px){#go{min-height:0;height:30px}}</style>"
    "<button id=go>Save plots</button>"
)
CUT_BUTTON = (
    "<style>@media(max-width:340px){#go{width:70px;overflow:hidden;white-space:nowrap}}</style>"
    "<button id=go>Save all the plots</button>"
)
TOO_WIDE = "<div style='width:4200px;height:40px;background:#555'></div>"
SIGNED_OUT = "if (innerWidth < 390) location.replace('/signin.html');"


def main(body: str) -> str:
    return f"{HEADER}<main><h1>Plots</h1>{body}</main>"


def ends(found: dict[int, list[dict[str, object]]]) -> dict[int, list[object]]:
    return {
        width: [
            (item["state"], item["rule"])
            for item in items
            if str(item.get("state")).endswith(" px")
        ]
        for width, items in found.items()
    }


@pytest.mark.parametrize(
    ("body", "expected"),
    [
        (WIDE_BOX, {390: [("320 px", "overflow")], 768: [], 1280: []}),
        (SMALL_BUTTON, {390: [("320 px", "tap-size")], 768: [], 1280: []}),
        (CUT_BUTTON, {390: [("320 px", "clipped-control")], 768: [], 1280: []}),
        (LONG, {390: [], 768: [], 1280: [("3840 px", "long-line")]}),
        (TOO_WIDE, {390: [], 768: [], 1280: []}),
        ("<p>North bed has tomatoes</p>", {390: [], 768: [], 1280: []}),
    ],
    ids=[
        "wide-box",
        "small-button",
        "cut-button",
        "long-line",
        "same-fault-at-the-width",
        "clean",
    ],
)
def test_a_fault_that_only_an_end_of_the_range_shows_is_a_finding(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    body: str,
    expected: dict[int, list[object]],
) -> None:
    write_site(tmp_path, main(body), "")
    found = capture_findings(tmp_path, site, browser)
    assert ends(found) == expected
    images = {path.name for path in (tmp_path / ".hard-eng/browser").glob("*.png")}
    assert images == {f"plots-{width}.png" for width in browser.WIDTHS}


def test_an_end_that_leaves_the_page_is_named_and_not_judged(
    tmp_path: Path, site: str, browser: ModuleType, capsys: pytest.CaptureFixture[str]
) -> None:
    write_site(tmp_path, main("<p>North bed has tomatoes</p>"), SIGNED_OUT)
    (tmp_path / "pages/signin.html").write_text("<h1>Sign in</h1>")
    found = capture_findings(tmp_path, site, browser)
    assert ends(found) == {390: [], 768: [], 1280: []}
    record = json.loads((tmp_path / ".hard-eng/browser/plots-390.json").read_text())
    assert record["states_not_reached"] == ["320 px"]
    assert "320 px state at width 390" in capsys.readouterr().err


def test_a_page_that_waits_for_a_part_is_judged_at_the_ends_after_the_part(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    late = f"setTimeout(() => {{ document.querySelector('main').insertAdjacentHTML('beforeend', `<div id=late>{WIDE_BOX}</div>`); }}, 1200);"
    write_site(tmp_path, main("<p>North bed has tomatoes</p>"), late)
    states = tmp_path / "states.json"
    states.write_text(
        json.dumps(
            [
                {
                    "name": "plots",
                    "url": f"{site}/plots.html",
                    "steps": [["wait", "#late"]],
                }
            ]
        )
    )
    browser.browser_command(
        tmp_path, ["capture", "--states", str(states), "--session", session()]
    )
    record = json.loads((tmp_path / ".hard-eng/browser/plots-390.json").read_text())
    assert ends({390: record["findings"]}) == {390: [("320 px", "overflow")]}


def test_an_old_fault_at_an_end_is_not_new_to_the_comparison() -> None:
    at_end = {"rule": "overflow", "at": "page", "state": "320 px"}
    at_width = {"rule": "overflow", "at": "page"}
    head = {"findings": [at_end]}
    assert compare_findings(head, {"findings": [at_end]})[0] == []
    assert compare_findings(head, {"findings": [at_width]})[0] == [at_end]
